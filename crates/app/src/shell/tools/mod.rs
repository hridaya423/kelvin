// Port of KiCad 10.0.8 common/tool/tool_manager.cpp and common/tool/tool_interactive.cpp: the tool stack (one
// interactive tool above the selection tool, which takes the events when the stack is empty), cancel and commit as
// the tool loops of common/tool/selection_tool.cpp and pcbnew/tools/pcb_viewer_tools.cpp do them, and the tool name
// in the status bar (`EDA_DRAW_FRAME::PushTool`).

mod autoroute_card;
pub mod hover;
mod cursors;
pub mod edit_keys;
mod block;
pub(crate) mod board;
mod clarify;
mod courtyard;
pub use courtyard::scene as courtyard_scene;
#[cfg(test)]
pub use courtyard::conflicting_pair;

pub fn take_courtyards(s: &mut State) -> bool {
    if !courtyard::landed(s) {
        return false;
    }
    edit::refresh_shades(s);
    route::reshade(s);
    true
}
mod draw;
mod drill_origin;
mod zoom_area;
mod point_edit;
mod autostart;
pub(super) mod group_frame;
mod angle_item;
mod board_prune;
mod construction;
pub use construction::now_ms;
pub(super) mod bounding_boxes;
mod box_grid;
pub mod cursor_view;
pub mod grid_view;
mod inline_drag;
mod net_collision;
mod draw_dimension;
mod draw_marks;
mod draw_import;
mod draw_table;
mod pair_card;
mod break_card;
mod inspect_pick;
mod via_card;
mod via_net_card;
mod size_card;
mod smart_guides;
pub mod zone_settings;
pub(in crate::shell) mod edit;
mod filter;
pub(in crate::shell) mod grid;
mod delete_tool;
mod highlight_net;
pub(super) mod hint;
mod local_ratsnest;
mod meander;
mod microwave_line;
mod footprint_place;
#[cfg(test)]
mod board_pick_tests;
#[cfg(test)]
mod microwave_tests;
#[cfg(test)]
mod offset_tests;
#[cfg(test)]
mod paste_tests;
#[cfg(test)]
mod carry_tests;
#[cfg(test)]
mod symbol_text_tests;
pub mod pad_tool;
mod pair_fixture;
mod pick;
mod reference;
mod measure;
mod probe;
pub(crate) mod route;
mod route_hud;
#[cfg(test)]
mod rubber_tests;
pub(in crate::shell) mod select;
mod unconnected;
mod sheet;
mod sheet_draw;
mod snap_cache;
#[cfg(test)]
mod pin_select_tests;
#[cfg(test)]
mod sheet_sub_tests;
mod symbol;
mod symbol_draw;

use kelvin_app::canvas::Canvas;
use kelvin_engine::geom::V2;
use kelvin_engine::kiid::Kiid;
use kelvin_render::Handle;
use rune::{Drag, El, KeyEvent, Mods, Phase, PointerEvent, Tx};

use super::keymap::Action;
use super::{BOARD, FOOTPRINT, State, View};

pub use board::{BoardEditor, description, engine_item};
pub use draw::set_angle_snap_mode;
pub use sheet_draw::Kind as SheetDrawKind;
pub use symbol_draw::Kind as SymbolDrawKind;
pub use filter::Row;
pub use grid::Anchor;
pub use select::lone_field as owner_of_field;
pub use select::{Area, Lasso, Mode, Modifiers, Picked, select_poly};
pub use sheet::{SheetEditor, label_of as sheet_item_label};
pub use symbol::SymbolEditor;

pub trait Editor {
    fn canvas(&self) -> usize;
    fn nm_per_iu(&self) -> f64;
    fn filter_rows(&self) -> &'static [Row];
    fn point(&self, s: &State, at: V2, accuracy: f64, mods: Modifiers) -> Picked;
    fn area(&self, s: &State, area: &Area) -> Vec<Kiid>;
    fn anchors(&self, s: &State, lo: V2, hi: V2, keep: &dyn Fn(Kiid) -> bool) -> Vec<Anchor>;
    fn grid_origin(&self, s: &State) -> V2;
    fn moving(&self, s: &State) -> Moving;
    fn mirror(&self, s: &State, p: V2) -> V2;
}

#[derive(Debug, Default)]
pub struct Moving {
    pub ids: Vec<Kiid>,
    pub handles: Vec<Handle>,
    pub locked: usize,
}

pub fn editor(s: &State) -> &'static dyn Editor {
    match s.ui.view {
        View::Board | View::Board3d | View::Gerber => &BoardEditor(BOARD),
        View::Footprint => &BoardEditor(FOOTPRINT),
        View::Schematic => &SheetEditor,
        View::Symbol => &SymbolEditor,
    }
}

fn editing(s: &State) -> bool {
    matches!(s.ui.view, View::Board | View::Schematic | View::Footprint | View::Symbol)
}

pub enum Active {
    SymbolDraw(symbol_draw::Draw),
    SheetDraw(sheet_draw::Draw),
    Measure(measure::Measure),
    MicrowaveLine(microwave_line::Line),
    Move(edit::Move),
    Route(route::Route),
    Meander(meander::Meander),
    Pad(pad_tool::PadTool),
    PlaceFootprint(footprint_place::PlaceFootprint),
    Draw(draw::Draw),
    Pick(Box<pick::Pick>),
    Reference(reference::Reference),
    Block(block::Block),
    Delete,
    Probe,
    Tune,
    HighlightNets,
    LocalRatsnest,
    InspectPick(inspect_pick::InspectPick),
    Origin(&'static str),
    ZoomArea,
    PointEdit(point_edit::PointEdit),
}

#[derive(Default)]
pub struct Tools {
    pub active: Option<Active>,
    courtyards: courtyard::Build,
    pub(super) snapped: snap_cache::SnapCache,
    zone_net: Option<i32>,
    sizes: Option<size_card::SizeCard>,
    pair_card: bool,
    pair_names: Vec<rune::TextEdit>,
    break_ask: Option<break_card::BreakAsk>,
    via_card: Option<&'static str>,
    via_nets: Option<via_net_card::ViaNets>,
    autoroute_card: Option<autoroute_card::AutorouteCard>,
    autoroute_run: Option<route::AutorouteRun>,
    pub select: select::Select,
    router_mode: route::Mode,
    tuning: Option<Box<serde_json::Value>>,
    camera: Option<(usize, [f64; 2], f64)>,
    flashing: bool,
    pub last_text: serde_json::Map<String, serde_json::Value>,
    pub symbol_history: Vec<String>,
    pub footprint_history: Vec<String>,
    pub design_block_history: Vec<String>,
    pub design_block_search: String,
    sheet_file_requested: Option<bool>,
    pub press: Option<Drag>,
    pub keyed: Option<[f32; 2]>,
    pub hint: hint::Hint,
    router: Option<route::Worker>,
}

fn canvas(s: &State) -> &Canvas {
    &s.canvases[grid_view::frame(s).0]
}

const MARKER_HIT_POINTS: f64 = 6.0;
const MARKER_BODY: f64 = 13.0;
const SCH_MARKER_SCALE: f64 = 1500.0;
const BOARD_MARKER_SCALE_NM: f64 = 162_500.0;

pub(super) fn marker_at(s: &State, local: [f32; 2]) -> Option<u32> {
    let board = match s.ui.view {
        View::Board => true,
        View::Schematic => false,
        _ => return None,
    };
    if (s.checks.shown == super::checks::Checker::Design) != board {
        return None;
    }
    let points_per_nm = canvas(s).points_per_nm;
    let scale = if board { BOARD_MARKER_SCALE_NM / (points_per_nm * 25.4e6 / 72.0).sqrt() } else { SCH_MARKER_SCALE };
    let (body, pad) = (MARKER_BODY * scale, MARKER_HIT_POINTS / points_per_nm);
    let sheet = s.sheets.as_ref().and_then(|sheets| sheets.entries.get(sheets.current)).map(|entry| entry.path.as_str());
    let at = editor(s).mirror(s, world(s, local));
    let listed = |id: u32| s.checks.rows.iter().any(|row| matches!(row, super::checks::Row::Marker(m) if *m == id));
    s.doc
        .violations
        .iter()
        .filter(|v| match &v.place {
            super::model::Place::Board { marker } => board && *marker,
            super::model::Place::Sheet(path) => !board && Some(path.as_str()) == sheet,
        })
        .filter(|v| listed(v.id))
        .filter_map(|v| {
            let (dx, dy) = (f64::from(at.x - v.at.x), f64::from(at.y - v.at.y));
            (dx.abs() <= body + pad && dy >= -pad && dy <= body + pad).then_some((v.id, dx.hypot(dy)))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(id, _)| id)
}

pub fn world(s: &State, point: [f32; 2]) -> V2 {
    let w = canvas(s).world_at([f64::from(point[0]), f64::from(point[1])]);
    V2::new(w[0].round() as i32, w[1].round() as i32)
}

pub fn screen(s: &State, at: V2) -> [f32; 2] {
    screen_on(canvas(s), at)
}

fn screen_on(c: &Canvas, at: V2) -> [f32; 2] {
    let viewport = c.viewport();
    [
        ((f64::from(at.x) - c.center[0]) * c.points_per_nm + viewport[0] / 2.0) as f32,
        ((f64::from(at.y) - c.center[1]) * c.points_per_nm + viewport[1] / 2.0) as f32,
    ]
}

pub fn per_point(s: &State) -> f64 {
    1.0 / canvas(s).points_per_nm
}

pub enum ToolEvent {
    Primary(Drag),
    Secondary(PointerEvent),
    Moved([f32; 2]),
    Key(KeyEvent),
    Cancel,
}

pub fn dispatch(s: &mut State, event: ToolEvent, tx: &mut Tx) -> bool {
    let handled = match event {
        ToolEvent::Primary(d) => {
            on_primary(s, &d, tx);
            true
        }
        ToolEvent::Secondary(e) => {
            on_secondary(s, e, tx);
            true
        }
        ToolEvent::Moved(point) => {
            on_moved(s, point, tx);
            true
        }
        ToolEvent::Key(ev) => on_tool_key(s, &ev, tx),
        ToolEvent::Cancel => {
            on_cancel(s);
            true
        }
    };
    inline_drag::sync_block(s);
    handled
}

pub fn primary(s: &mut State, d: &Drag, tx: &mut Tx) {
    s.palette.alt_down = None;
    s.finish_edit();
    if matches!(d.phase, Phase::Down) {
        hover::clear(s);
        if s.tools.active.is_some() {
            s.finish_board_rebuild();
        }
        s.tools.press = Some(*d);
        if s.tools.active.is_some() {
            s.tools.hint.engage();
        }
    }
    dispatch(s, ToolEvent::Primary(*d), tx);
    if s.edit_tail_pending() {
        tx.live_only();
    }
}

pub fn secondary(s: &mut State, e: PointerEvent, tx: &mut Tx) {
    s.finish_edit();
    s.finish_board_rebuild();
    dispatch(s, ToolEvent::Secondary(e), tx);
}

pub fn moved(s: &mut State, point: [f32; 2], tx: &mut Tx) {
    s.finish_edit();
    dispatch(s, ToolEvent::Moved(point), tx);
}

pub fn cancel(s: &mut State) {
    dispatch(s, ToolEvent::Cancel, &mut Tx::default());
}

pub fn on_key(s: &mut State, ev: &KeyEvent, tx: &mut Tx) -> bool {
    dispatch(s, ToolEvent::Key(ev.clone()), tx)
}

fn on_primary(s: &mut State, d: &Drag, tx: &mut Tx) {
    if s.agents.pending.is_some() || s.native.running() {
        return;
    }
    if !editing(s) {
        if s.ui.view == View::Gerber && matches!(d.phase, Phase::Up) && !d.cancelled() && d.dx.hypot(d.dy) <= select::DRAG_SLOP {
            s.select_gerber_at([d.x, d.y]);
        }
        return;
    }
    match s.tools.active {
        Some(Active::SymbolDraw(_)) => symbol_draw::primary(s, d, tx),
        Some(Active::SheetDraw(_)) => sheet_draw::primary(s, d, tx),
        Some(Active::Measure(_)) => measure::primary(s, d, tx.mods()),
        Some(Active::MicrowaveLine(_)) => microwave_line::primary(s, d, tx.mods()),
        Some(Active::Block(_)) => block::primary(s, d, tx.mods()),
        Some(Active::Move(_)) => edit::primary(s, d, tx.mods()),
        Some(Active::Route(_)) => route::primary(s, d, tx.mods()),
        Some(Active::Meander(_)) => meander::primary(s, d, tx.mods()),
        Some(Active::Pad(_)) => pad_tool::primary(s, d, tx.mods()),
        Some(Active::PlaceFootprint(_)) => footprint_place::primary(s, d),
        Some(Active::Draw(_)) => draw::primary(s, d, tx),
        Some(Active::Pick(_)) => pick::primary(s, d, tx.mods()),
        Some(Active::Reference(_)) => reference::primary(s, d, tx.mods()),
        Some(Active::Delete) => delete_tool::primary(s, d),
        Some(Active::Probe) => probe::primary(s, d, false),
        Some(Active::Tune) => probe::primary(s, d, true),
        Some(Active::HighlightNets) => highlight_net::primary(s, d),
        Some(Active::Origin(kind)) => drill_origin::primary(s, d, tx.mods(), kind),
        Some(Active::ZoomArea) => zoom_area::primary(s, d),
        Some(Active::PointEdit(_)) => point_edit::primary(s, d, tx.mods()),
        Some(Active::LocalRatsnest) => local_ratsnest::primary(s, d),
        Some(Active::InspectPick(_)) => inspect_pick::primary(s, d),
        None => select::primary(s, d, tx),
    }
}

fn on_secondary(s: &mut State, e: PointerEvent, tx: &mut Tx) {
    let window = e.window();
    secondary_at(s, [e.x, e.y], [window.x, window.y], tx);
}

pub fn show_context_menu(s: &mut State) {
    if let Some((local, window)) = s.ui.pointer.zip(s.ui.pointer_window) {
        secondary_at(s, local, window, &mut Tx::default());
    }
}

fn secondary_at(s: &mut State, local: [f32; 2], window: [f32; 2], tx: &mut Tx) {
    s.palette.alt_down = None;
    if s.agents.pending.is_some() {
        return;
    }
    if s.ui.view == View::Gerber && s.gerbview.measure.is_none() {
        tx.instant();
        s.select_gerber_at(local);
        super::palette::menu::open(s, window);
        return;
    }
    if !editing(s) {
        return;
    }
    tx.instant();
    if s.tools.active.is_none() && let Some(id) = marker_at(s, local) {
        super::checks::edit::marker_menu(s, id, [window[0], window[1], window[0], window[1]]);
        return;
    }
    if s.tools.active.is_none() {
        select::secondary(s, local);
        super::palette::menu::open(s, window);
    } else if routing_tool(s) || drawing_tool(s) || super::palette::menu::is_sheet_tool(s) {
        super::palette::menu::open(s, window);
    }
}

fn on_moved(s: &mut State, point: [f32; 2], tx: &mut Tx) {
    s.ui.pointer = Some(point);
    s.ui.pointer_held = Some(point);
    let changed = match s.tools.active {
        Some(Active::SymbolDraw(_)) => symbol_draw::moved(s, point, tx.mods()),
        Some(Active::SheetDraw(_)) => sheet_draw::moved(s, point, tx.mods()),
        Some(Active::Measure(_)) => measure::moved(s, point, tx.mods()),
        Some(Active::MicrowaveLine(_)) => microwave_line::moved(s, point, tx.mods()),
        Some(Active::Move(_)) => edit::moved(s, point, tx.mods()),
        Some(Active::Route(_)) => route::moved(s, point, tx.mods()),
        Some(Active::Meander(_)) => meander::moved(s, point, tx.mods()),
        Some(Active::Pad(_)) => pad_tool::moved(s, point, tx.mods()),
        Some(Active::Draw(_)) => draw::moved(s, point, tx.mods()),
        Some(Active::Pick(_)) => pick::moved(s, point, tx.mods()),
        Some(Active::Block(_)) => block::moved(s, point, tx.mods()),
        Some(Active::InspectPick(_)) => inspect_pick::moved(s, point),
        Some(Active::Reference(_)) => reference::moved(s, point, tx.mods()),
        Some(Active::Probe) => probe::moved(s, point),
        Some(Active::PointEdit(_)) => point_edit::moved(s, point, tx.mods()),
        Some(Active::Delete | Active::Tune | Active::HighlightNets | Active::LocalRatsnest | Active::Origin(_) | Active::ZoomArea | Active::PlaceFootprint(_)) => false,
        None => select::moved(s, point),
    };
    let shape = cursors::shape(s);
    let cursor_changed = std::mem::replace(&mut s.tools.select.cursor, shape) != shape;
    if !changed && !cursor_changed && !cursor_view::visible(s) {
        tx.live_only();
    }
}

fn on_cancel(s: &mut State) {
    if s.tools.select.clarify.is_some() || s.tools.select.lasso.is_some() {
        s.tools.select.cancel();
        s.emphasize();
        return;
    }
    let clears_net_highlight = esc_clears_net_highlight(s);
    let in_group = s.entered_group().is_some();
    match &mut s.tools.active {
        Some(Active::SymbolDraw(_)) => symbol_draw::cancel(s),
        Some(Active::SheetDraw(_)) => sheet_draw::cancel(s),
        Some(Active::Measure(m)) if m.measuring() => m.cancel(),
        Some(Active::MicrowaveLine(_)) => microwave_line::cancel(s),
        Some(Active::Move(_)) => edit::cancel(s),
        Some(Active::Route(_)) => route::cancel(s),
        Some(Active::Meander(_)) => meander::cancel(s),
        Some(Active::Pad(_)) => pad_tool::cancel(s),
        Some(Active::Draw(_)) => draw::cancel(s),
        Some(Active::Pick(_)) => pick::cancel(s),
        Some(Active::Reference(_)) => reference::cancel(s),
        Some(Active::LocalRatsnest) => local_ratsnest::cancel(s),
        Some(Active::InspectPick(_)) => inspect_pick::cancel(s),
        Some(Active::ZoomArea) => zoom_area::cancel(s),
        Some(Active::PointEdit(_)) => point_edit::cancel(s),
        Some(Active::Probe) => probe::cancel(s),
        Some(_) => s.tools.active = None,
        None if s.tools.autoroute_run.is_some() => {
            route::stop_autoroute(s);
        }
        None if s.tools.autoroute_card.is_some() => autoroute_card::close(s),
        None if !s.selected.is_empty() => s.set_selection(Default::default()),
        None if in_group => s.leave_group(false),
        None if clears_net_highlight && s.sheets.as_ref().is_some_and(|x| !x.highlighted.is_empty()) => super::sch_highlight::clear(s),
        None if clears_net_highlight => s.set_net(None),
        None => {}
    }
}

fn esc_clears_net_highlight(s: &State) -> bool {
    match s.ui.view {
        View::Schematic => s.ui.eeschema.input_esc_clears_net_highlight,
        _ => s.ui.pcbnew.editing_esc_clears_net_highlight,
    }
}

pub fn any_active(s: &State) -> bool {
    s.tools.active.is_some()
}

pub fn revision(s: &State) -> Option<u64> {
    s.engine.as_ref().map(|engine| engine.revision())
}

fn on_top(s: &State, held: Option<u64>) -> bool {
    held.is_some() && held == revision(s)
}

pub fn turn(s: &mut State, command: &str, args: serde_json::Value) -> bool {
    edit::turn(s, command, args)
}

pub fn delete_moving(s: &mut State) {
    edit::delete(s);
}

pub fn moving(s: &State) -> bool {
    matches!(s.tools.active, Some(Active::Move(_)))
}

fn on_tool_key(s: &mut State, ev: &KeyEvent, tx: &mut Tx) -> bool {
    if size_card::on_key(s, ev, tx) {
        return true;
    }
    if pair_card::on_key(s, ev, tx) {
        return true;
    }
    if break_card::on_key(s, ev, tx) {
        return true;
    }
    if super::layers_panel::presets::on_key(s, ev, tx) {
        return true;
    }
    if via_card::on_key(s, ev, tx) {
        return true;
    }
    if via_net_card::on_key(s, ev, tx) {
        return true;
    }
    if s.tools.select.clarify.is_some() {
        tx.instant();
        return clarify::on_key(s, ev);
    }
    if s.tools.select.lasso.is_some() {
        return select::lasso_key(s, ev);
    }
    if matches!(ev.key, rune::Key::Modifier { .. }) && s.ui.view == View::Board && matches!(s.tools.active, Some(Active::Move(_))) {
        if let Some(point) = s.ui.pointer {
            tx.instant();
            edit::moved(s, point, ev.mods);
        }
        return false;
    }
    symbol_draw::on_key(s, &ev.key, tx) || sheet_draw::on_key(s, &ev.key)
}

pub fn finishing_tool(s: &State) -> bool {
    match &s.tools.active {
        Some(Active::SymbolDraw(d)) => d.finishable(),
        Some(Active::SheetDraw(d)) => d.drawing(),
        _ => false,
    }
}

pub fn finish_interactive(s: &mut State) {
    let _ = symbol_draw::on_key(s, &rune::Key::End, &mut Tx::default()) || sheet_draw::on_key(s, &rune::Key::End);
}

pub fn start_measure(s: &mut State) {
    if matches!(s.ui.view, View::Board | View::Footprint) && !matches!(s.tools.active, Some(Active::Measure(_))) {
        s.tools.select.cancel();
        s.tools.active = Some(Active::Measure(measure::Measure::default()));
    }
}

pub fn start_offset(s: &mut State) {
    if !matches!(s.ui.view, View::Board | View::Footprint) || matches!(s.tools.active, Some(Active::Measure(_))) {
        return;
    }
    if s.shown_selection().is_empty() {
        s.toast("Interactive Offset Tool", "Select the items to offset first.", false);
        return;
    }
    s.tools.select.cancel();
    s.tools.active = Some(Active::Measure(measure::Measure::offsetting()));
}

pub fn offset_scene(s: &mut State, from: [f32; 2], to: [f32; 2]) {
    start_offset(s);
    measure::click(s, from, Mods::default());
    measure::click(s, to, Mods::default());
}

pub fn offset_pending(s: &State) -> Option<(kelvin_engine::geom::V2, kelvin_engine::geom::V2)> {
    match &s.tools.active {
        Some(Active::Measure(m)) => m.pending(),
        _ => None,
    }
}

pub fn offset_done(s: &mut State) {
    if let Some(Active::Measure(m)) = s.tools.active.as_mut() {
        m.finish_offset();
        m.cancel();
    }
}

pub fn start_microwave_line(s: &mut State) {
    microwave_line::start(s);
}

pub fn microwave_line_scene(s: &mut State, from: [f32; 2], to: [f32; 2]) {
    microwave_line::click(s, from, Mods::default());
    microwave_line::moved(s, to, Mods::default());
}

pub fn probing(s: &State) -> bool {
    matches!(s.tools.active, Some(Active::Probe))
}

pub use hover::touched;

pub fn cursor_shape(s: &State) -> rune::Cursor {
    cursors::shape(s)
}

pub fn tuning(s: &State) -> bool {
    matches!(s.tools.active, Some(Active::Tune))
}

pub fn pick_hover(s: &mut State, at: V2) {
    pick::hover(s, at, Mods::default());
}

pub fn pick_click(s: &mut State, at: V2) {
    let point = screen(s, at);
    pick::click(s, point, Mods::default());
}

pub use pick::pointer_snapped;

#[cfg(test)]
pub fn commit_move(s: &mut State) {
    edit::commit(s);
}

#[cfg(test)]
pub fn reference_click(s: &mut State, at: V2) {
    let point = screen(s, at);
    reference::click(s, point, Mods::default());
}

#[cfg(test)]
pub fn picking_reference(s: &State) -> bool {
    matches!(s.tools.active, Some(Active::Reference(_)))
}

#[cfg(test)]
pub fn drill_origin_click(s: &mut State, at: V2) {
    let point = screen(s, at);
    drill_origin::click(s, point, Mods::default(), "drill");
}

pub fn start_pick(s: &mut State, item: bool, x: &'static str, y: &'static str, then: Option<(&'static str, &'static str)>) {
    pick::start(s, item, x, y, then);
}

pub fn start_pick_area(s: &mut State) {
    pick::start_area(s);
}

pub fn start_pick_member(s: &mut State) {
    pick::start_member(s);
}

#[cfg(test)]
pub fn dynamic_ratsnest_lines(s: &State) -> usize {
    match &s.tools.active {
        Some(Active::Route(r)) => r.dynamic_ratsnest_lines(),
        Some(Active::Move(m)) => m.dynamic_ratsnest.len(),
        _ => 0,
    }
}

#[cfg(test)]
pub fn pattern_preview_shown(s: &State) -> bool {
    matches!(&s.tools.active, Some(Active::Move(m)) if m.pattern_preview.is_some())
}

#[cfg(test)]
pub fn courtyard_shades(s: &State) -> usize {
    courtyard_outlines(s).len()
}

#[cfg(test)]
pub fn courtyard_outlines(s: &State) -> &[Vec<V2>] {
    match &s.tools.active {
        Some(Active::Move(m)) => &m.shades,
        Some(Active::Route(r)) => &r.shades,
        _ => &[],
    }
}

#[cfg(test)]
pub fn place_board_block(s: &mut State, at: V2) {
    block::place_at(s, at);
}

pub fn move_board_block(s: &mut State, point: [f32; 2]) -> bool {
    block::moved(s, point, Mods::default())
}

pub fn start_board_block(s: &mut State, id: String, linked: bool) {
    block::start(s, id, linked);
}

pub fn start_delete_tool(s: &mut State) {
    delete_tool::start(s);
}

#[cfg(test)]
pub fn delete_at_for_tests(s: &mut State, point: [f32; 2]) -> bool {
    delete_tool::delete_at(s, point)
}

pub fn start_probe(s: &mut State) {
    probe::start(s, Active::Probe);
}

pub fn start_tune(s: &mut State) {
    probe::start(s, Active::Tune);
}

pub fn start_local_ratsnest(s: &mut State) {
    local_ratsnest::start(s);
}

#[cfg(test)]
pub fn local_ratsnest_active(s: &State) -> bool {
    matches!(s.tools.active, Some(Active::LocalRatsnest))
}

pub fn inspect_pick_scene(s: &mut State) {
    inspect_pick::scene(s);
}

pub fn start_inspect_pick(s: &mut State, clearance: bool, first: Option<Kiid>) {
    inspect_pick::start(s, clearance, first);
}

pub fn brightened(s: &State) -> Option<Kiid> {
    inspect_pick::brightened(s)
}

pub fn start_drill_origin(s: &mut State) {
    drill_origin::start(s, "drill");
}

pub fn arc_edit_mode(s: &State) -> i32 {
    point_edit::arc_edit_mode(s)
}

pub fn set_arc_edit_mode(s: &mut State, mode: i32) {
    point_edit::set_arc_edit_mode(s, mode);
}

pub fn handle_under_pointer(s: &State, midpoint: bool) -> Option<(kelvin_engine::kiid::Kiid, usize, V2)> {
    point_edit::handle_under_pointer(s, midpoint)
}

pub fn corner_under_pointer(s: &State) -> Option<V2> {
    point_edit::corner_under_pointer(s)
}

pub fn cycle_arc_edit_mode(s: &mut State) {
    point_edit::cycle_arc_edit_mode(s);
}

pub fn sheet_point_edit_scene(s: &mut State) {
    point_edit::sheet_scene(s);
}

pub fn sheet_image_point_edit_scene(s: &mut State) {
    point_edit::sheet_image_scene(s);
}

pub fn sheet_line_point_edit_scene(s: &mut State) {
    point_edit::sheet_line_scene(s);
}

pub fn hierarchical_sheet_point_edit_scene(s: &mut State) {
    point_edit::hierarchical_sheet_scene(s);
}

pub fn symbol_point_edit_scene(s: &mut State) {
    point_edit::symbol_scene(s);
}

pub fn polygon_point_edit_scene(s: &mut State) {
    point_edit::polygon_scene(s);
}

pub fn fixed_length_point_edit_scene(s: &mut State) {
    point_edit::fixed_length_scene(s);
}

pub fn point_edit_snap_lines_scene(s: &mut State) {
    point_edit::snap_lines_scene(s);
}

pub fn point_edit_anchors_debug_scene(s: &mut State) {
    point_edit::anchors_debug_scene(s);
}

pub fn point_edit_extension_snap_scene(s: &mut State) {
    point_edit::extension_snap_scene(s);
}

pub fn point_edit_arc_scene(s: &mut State, mode: i32) {
    point_edit::arc_scene(s, mode);
}

pub fn move_corner_scene(s: &mut State) {
    point_edit::move_corner_scene(s);
}

pub fn point_edit_scene(s: &mut State) {
    point_edit::scene(s);
}

pub fn start_zoom_area(s: &mut State) {
    zoom_area::start(s);
}

#[cfg(test)]
pub fn finish_zoom_area(s: &mut State, from: [f32; 2], to: [f32; 2]) {
    zoom_area::finish(s, from, to);
}

pub fn carry_placed(s: &mut State, call: kelvin_engine::core::Call) {
    edit::carry_placed(s, call);
}

pub fn carry_pasted(s: &mut State, call: kelvin_engine::core::Call, at: V2) {
    edit::carry_pasted(s, call, at);
}

pub fn duplicate(s: &mut State) {
    edit::duplicate(s);
}

pub fn carry_symbol_item(s: &mut State, call: kelvin_engine::core::Call, at: V2) {
    edit::carry_symbol_item(s, call, at);
}

pub fn start_grid_origin(s: &mut State) {
    drill_origin::start(s, "grid");
}

#[cfg(test)]
pub fn grid_origin_click(s: &mut State, at: V2) {
    let point = screen(s, at);
    drill_origin::click(s, point, Mods::default(), "grid");
}

pub fn set_drill_origin(s: &mut State, at: V2) {
    drill_origin::set(s, at, "drill");
}

pub fn reset_grid_origin(s: &mut State) {
    drill_origin::reset_grid(s);
}

pub fn start_highlight_nets(s: &mut State) {
    highlight_net::start(s);
}

#[cfg(test)]
#[cfg(test)]
pub fn highlighting_nets(s: &State) -> bool {
    matches!(s.tools.active, Some(Active::HighlightNets))
}

fn restart_move(s: &mut State, keep_connections: bool) -> bool {
    let restarts = s.ui.view == View::Schematic && matches!(&s.tools.active, Some(Active::Move(m)) if m.restarts_as(keep_connections));
    if restarts {
        edit::cancel(s);
    }
    restarts
}

pub fn start_move(s: &mut State) {
    let detaching = restart_move(s, false);
    if s.tools.active.is_none()
        && editing(s)
        && let Some(point) = s.ui.pointer
    {
        s.tools.select.cancel();
        edit::start(s, point, false);
        if !detaching && s.ui.view == View::Schematic && s.ui.move_keeps_wires {
            edit::move_with_wires(s);
        }
    }
}

pub fn start_move_individually(s: &mut State) {
    if s.tools.active.is_none()
        && editing(s)
        && let Some(point) = s.ui.pointer
    {
        s.tools.select.cancel();
        edit::start_individually(s, point);
    }
}

pub fn skip(s: &mut State) {
    edit::skip(s);
}

pub fn skippable(s: &State) -> bool {
    matches!(&s.tools.active, Some(Active::Move(m)) if m.individually())
}

pub fn start_reference(s: &mut State, copy: bool) {
    reference::start(s, if copy { reference::Then::Copy } else { reference::Then::Move });
}

pub fn free_pad_scene(s: &mut State) {
    edit::free_pad_scene(s);
}

pub fn individually_scene(s: &mut State) {
    edit::individually_scene(s);
}

pub fn reference_scene(s: &mut State) {
    s.set_view(View::Board);
    let Some(footprint) = s.engine.as_ref().and_then(|e| e.design().board.as_ref()).and_then(|(_, b)| b.footprints.iter().max_by_key(|f| f.pads.len()).map(|f| (f.uuid, f.pos))) else { return };
    s.set_selection(std::iter::once(footprint.0).collect());
    s.ui.pointer = Some(screen(s, footprint.1));
    reference::start(s, reference::Then::Move);
    let at = screen(s, footprint.1 + V2::new(3_000_000, 2_000_000));
    s.ui.pointer = Some(at);
    reference::moved(s, at, Mods::default());
}

pub fn bench_drag_scene(s: &mut State) {
    s.set_view(View::Board);
    let movable = |b: &kelvin_engine::pcb::board::Board, index: usize| !board::locked(b, kelvin_engine::pcb::expr::item::ItemId::Footprint(index as u32));
    let Some((id, at)) = s.engine.as_ref().and_then(|e| e.design().board.as_ref()).and_then(|(_, b)| b.footprints.iter().enumerate().filter(|&(index, _)| movable(b, index)).max_by_key(|(_, f)| f.pads.len()).map(|(_, f)| (f.uuid, f.pos))) else { return };
    s.set_selection(std::iter::once(id).collect());
    s.ui.pointer = Some(screen(s, at));
    start_move(s);
}

pub fn start_move_at_origin(s: &mut State) {
    start_move(s);
    edit::carry_by_origin(s);
}

pub fn start_symbol_draw(s: &mut State, kind: SymbolDrawKind) {
    symbol_draw::start(s, kind);
}

#[cfg(test)]
pub fn finish_symbol_draw(s: &mut State, tx: &mut Tx) {
    symbol_draw::finish(s, tx);
}

pub fn symbol_draw_scene(s: &mut State, kind: SymbolDrawKind, points: &[(i32, i32)], cursor: (i32, i32)) {
    let to = |&(x, y): &(i32, i32)| V2::new(x, y);
    s.tools.active = Some(Active::SymbolDraw(symbol_draw::Draw::rigged(kind, points.iter().map(to).collect(), to(&cursor))));
}

pub fn start_sheet_draw(s: &mut State, kind: SheetDrawKind) {
    sheet_draw::start(s, kind);
}

#[cfg(test)]
pub fn edit_start(s: &mut State, point: [f32; 2], from_drag: bool) {
    edit::start(s, point, from_drag);
}

#[cfg(test)]
pub fn move_keeps_connections(s: &State) -> Option<bool> {
    edit::keeps_connections(s)
}

pub fn wire_end(s: &State, id: Kiid) -> Option<V2> {
    use kelvin_engine::sch::screen::SchItem;
    let sheets = s.sheets.as_ref()?;
    sheets.screen(s.engine.as_ref()?.design().schematic()).items.iter().find_map(|item| match item {
        SchItem::Line(line) if line.uuid == id => Some(line.end),
        _ => None,
    })
}

pub fn carry_pin_wires(s: &mut State, call: kelvin_engine::core::Call, at: V2) {
    edit::carry_pin_wires(s, call, at);
}

pub fn start_drag(s: &mut State) {
    if s.ui.view == View::Schematic {
        restart_move(s, true);
        start_move(s);
        edit::keep_connections(s);
    }
}

pub fn unfold_scene(s: &mut State, chain: bool, label: &str) {
    sheet_draw::scene_unfold(s, chain, label);
}

pub fn refresh_sheet_draw(s: &mut State) {
    sheet_draw::refresh(s);
}

pub fn drag_scene(s: &mut State) {
    sheet_draw::scene_drag(s);
}

pub fn drag_collision_scene(s: &mut State) {
    sheet_draw::scene_drag_collision(s);
}

pub fn drop_scene(s: &mut State) {
    edit::drop_scene(s);
}

pub fn next_unit_scene(s: &mut State) {
    sheet_draw::scene_next_unit(s);
}

pub fn sheet_pin_scene(s: &mut State, labelled: bool, typed: &str) {
    sheet_draw::scene_sheet_pin(s, labelled, typed);
}

pub fn find_bus(s: &State) -> Option<(Kiid, V2)> {
    sheet_draw::find_bus(s)
}

pub fn start_unfold(s: &mut State, bus: Kiid, member: String, at: V2) {
    sheet_draw::start_unfold(s, bus, member, at);
}

pub fn prime(s: &mut State, tx: &mut Tx) {
    if !s.ui.common.input_immediate_actions {
        return;
    }
    let Some(point) = s.ui.pointer else { return };
    match s.tools.active {
        Some(Active::Draw(_)) => draw::prime(s, point, tx),
        Some(Active::Route(_)) => route::prime(s, point, tx.mods()),
        Some(Active::SheetDraw(_)) => sheet_draw::prime(s, point, tx),
        _ => {}
    }
}

pub fn click_at_cursor(s: &mut State, double: bool) {
    let Some(point) = s.ui.pointer else { return };
    if s.tools.active.is_some() {
        return click_running_tool(s, point, double);
    }
    select::click(s, point, double);
}

fn click_running_tool(s: &mut State, point: [f32; 2], double: bool) {
    let template = s.tools.press.unwrap_or_else(|| {
        let viewport = canvas(s).viewport();
        Drag::at_point(Phase::Down, point[0], point[1], viewport[0] as f32, viewport[1] as f32, 1)
    });
    for clicks in 1..=if double { 2 } else { 1 } {
        for phase in [Phase::Down, Phase::Up] {
            let mut d = template;
            (d.phase, d.x, d.y, d.start_x, d.start_y, d.dx, d.dy, d.clicks) = (phase, point[0], point[1], point[0], point[1], 0.0, 0.0, clicks);
            dispatch(s, ToolEvent::Primary(d), &mut Tx::default());
        }
    }
}

pub fn arrow_key(s: &mut State, dx: i8, dy: i8, fast: bool) {
    edit::arrow(s, dx, dy, fast);
}

pub fn start_linked_sheet_block(s: &mut State, group: String) {
    sheet_draw::start_linked_block(s, group);
}

pub fn start_block(s: &mut State, block: String, sheet: bool) {
    sheet_draw::start_block(s, block, sheet);
}

pub fn start_next_unit(s: &mut State) {
    sheet_draw::start_next_unit(s);
}

pub fn start_unit_of(s: &mut State, id: Kiid, unit: i32) {
    sheet_draw::start_unit_of(s, id, unit);
}

pub fn selected_symbol(s: &State) -> Option<(Kiid, String)> {
    sheet_draw::selected_symbol(s)
}

pub fn selected_sheet_symbol(s: &State) -> bool {
    sheet_draw::selected_symbol(s).is_some()
}

pub fn start_symbol_place(s: &mut State, lib_id: String, power: bool) {
    sheet_draw::start_placing(s, lib_id, power);
}

pub fn start_symbol_place_chosen(s: &mut State, lib_id: String, power: bool, keep: bool, all_units: bool, unit: Option<i32>) {
    sheet_draw::start_placing_chosen(s, lib_id, power, keep, all_units, unit);
}

pub fn start_symbol_place_shape(s: &mut State, lib_id: String, unit: i32, body_style: i32) {
    sheet_draw::start_placing_shape(s, lib_id, false, Some(unit), Some(body_style));
}

pub fn sheet_draw_scene_cursor(s: &mut State, at: (i32, i32)) {
    sheet_draw::put_cursor(s, V2::new(at.0, at.1));
}

pub fn sheet_draw_action(s: &mut State, a: Action) -> bool {
    sheet_draw::action(s, a)
}

pub fn sheet_drawing(s: &State) -> bool {
    matches!(&s.tools.active, Some(Active::SheetDraw(d)) if d.drawing())
}

pub fn sheet_drawing_kind(s: &State) -> Option<SheetDrawKind> {
    match &s.tools.active {
        Some(Active::SheetDraw(d)) => Some(d.kind()),
        _ => None,
    }
}

pub fn sheet_form_scene(s: &mut State, browse: bool) {
    sheet_draw::scene_sheet_form(s, browse);
}

pub fn sheet_draw_scene(s: &mut State, kind: SheetDrawKind, points: &[(i32, i32)], cursor: (i32, i32), anchored: bool) {
    let to = |&(x, y): &(i32, i32)| V2::new(x, y);
    let points: Vec<V2> = points.iter().map(to).collect();
    s.tools.active = Some(Active::SheetDraw(sheet_draw::Draw::rigged(kind, &points, to(&cursor), anchored, s.ui.eeschema.drawing_line_mode)));
}

pub fn drawing(s: &State) -> Option<SymbolDrawKind> {
    match &s.tools.active {
        Some(Active::SymbolDraw(d)) => Some(d.kind()),
        _ => None,
    }
}

pub fn selection_tool(s: &mut State) {
    if moving(s) {
        edit::cancel(s);
    }
    if routing(s) {
        route::cancel(s);
    }
    s.tools.active = None;
}

pub fn place_tuning_patterns(s: &mut State, count: usize) {
    meander::place_patterns(s, count);
}

pub fn tune_scene(s: &mut State, state: &str) {
    meander::scene(s, state);
}

pub use autoroute_card::follow_board as autoroute_follow_board;
pub use autoroute_card::running as autoroute_running;

#[cfg(test)]
pub use autoroute_card::{again as autoroute_again, moves as autoroute_moves, necks as autoroute_necks, reach as reach_failed_connection, report as autoroute_card_report, summary as autoroute_summary, toggle_moves as toggle_autoroute_moves};

pub use route::{forget_autoroute, take_autoroute};

#[cfg(test)]
pub use route::autoroute_selected;

#[cfg(test)]
pub fn finish_failed_autoroute(s: &mut State) {
    route::finish_by_hand(s);
}

pub fn clarify_highlight_scene(s: &mut State) {
    clarify::highlight_scene(s);
}

pub fn route_scene(s: &mut State, kind: &str) {
    route::scene(s, kind);
}

pub fn sheet_pin_template_scene(s: &mut State) {
    sheet_draw::scene_sheet_pin_template(s);
}

pub fn class_label_form_scene(s: &mut State) {
    sheet_draw::scene_class_label_form(s);
}

pub fn moved_edit(s: &mut State, point: [f32; 2]) {
    edit::moved(s, point, rune::Mods::default());
}

pub fn symbol_text_follows_scene(s: &mut State) {
    symbol_draw::scene_text_follows(s);
}

pub fn request_sheet_file(s: &mut State, as_sheet: bool) {
    s.tools.sheet_file_requested = Some(as_sheet);
}

pub fn drop_sheet_file(s: &mut State, file: &std::path::Path) {
    sheet_draw::sheet_file_chosen(s, file);
}

pub fn drop_image_file(s: &mut State, file: &std::path::Path) {
    sheet_draw::start(s, sheet_draw::Kind::Image);
    sheet_draw::image_chosen(s, file, pointer_snapped(s).unwrap_or(V2::ZERO));
}

pub fn take_sheet_file(s: &mut State, tx: &mut Tx) -> bool {
    let Some(as_sheet) = s.tools.sheet_file_requested.take() else { return false };
    sheet_draw::ask_sheet_file(s, as_sheet, tx);
    true
}

pub fn sheet_import_staged_scene(s: &mut State) {
    sheet_draw::scene_sheet_import_staged(s);
}

pub fn sheet_from_file_scene(s: &mut State) {
    sheet_draw::scene_sheet_from_file(s);
}

pub fn image_staged_scene(s: &mut State) {
    sheet_draw::scene_image_staged(s);
}

pub fn label_staged_scene(s: &mut State) {
    sheet_draw::scene_label_staged(s);
}

pub fn stage_label(s: &mut State, call: kelvin_engine::core::Call) {
    sheet_draw::stage(s, call);
}

pub fn remember_placed(s: &mut State, call: &kelvin_engine::core::Call) {
    sheet_draw::remember(s, call);
}

pub fn sheet_cursor(s: &mut State, at: kelvin_engine::geom::V2) {
    sheet_draw::put_cursor(s, at);
}

pub fn stage_sheet_import(s: &mut State, call: kelvin_engine::core::Call, at: kelvin_engine::geom::V2) {
    sheet_draw::stage_import(s, call, at);
}

pub fn begin_import(s: &mut State, args: serde_json::Value) {
    draw_import::start(s, args);
}

pub fn draw_scene(s: &mut State, kind: &str, state: &str) {
    let kind = match kind {
        "line" => draw::Kind::Line,
        "rectangle" => draw::Kind::Rectangle,
        "circle" => draw::Kind::Circle,
        "polygon" => draw::Kind::Polygon,
        "zone" => draw::Kind::Zone,
        "zone-cutout" => draw::Kind::ZoneCutout,
        "zone-similar" => draw::Kind::ZoneSimilar,
        "rule-area" => draw::Kind::RuleArea,
        "bezier" => draw::Kind::Bezier,
        "aligned" => draw::Kind::DimAligned,
        "via" => draw::Kind::Via,
        "point" => draw::Kind::Point,
        "table" => draw::Kind::Table,
        "barcode" => draw::Kind::Barcode,
        "image" => draw::Kind::ReferenceImage,
        "characteristics" => draw::Kind::Characteristics,
        "stackup" => draw::Kind::StackupTable,
        "textbox" => draw::Kind::TextBox,
        "orthogonal" => draw::Kind::DimOrthogonal,
        "center" => draw::Kind::DimCenter,
        "radial" => draw::Kind::DimRadial,
        "leader" => draw::Kind::DimLeader,
        _ => draw::Kind::Arc,
    };
    draw::scene(s, kind, state);
}

pub fn via_track_scene(s: &mut State) {
    draw::via_track_scene(s);
}

pub fn import_scene(s: &mut State, state: &str) {
    draw_import::scene(s, state);
}

pub fn cell_of(board: &kelvin_engine::pcb::board::Board, id: kelvin_engine::kiid::Kiid) -> Option<(usize, usize)> {
    board::cell_of(board, id)
}

pub fn table_cells_scene(s: &mut State) {
    select::table_cells_scene(s);
}

pub fn table_cell_point_editor_scene(s: &mut State) {
    select::table_cell_point_editor_scene(s);
}

pub fn draw_action(s: &mut State, a: Action) -> bool {
    draw::action(s, a)
}

pub fn drawing_tool(s: &State) -> bool {
    matches!(s.tools.active, Some(Active::Draw(_)))
}

pub fn selected_zone(s: &State) -> Option<kelvin_engine::kiid::Kiid> {
    draw::selected_zone(s)
}

pub fn draw_tool(s: &State) -> Option<&draw::Draw> {
    match &s.tools.active {
        Some(Active::Draw(d)) => Some(d),
        _ => None,
    }
}

pub fn routing(s: &State) -> bool {
    matches!(&s.tools.active, Some(Active::Route(r)) if r.routing())
}

pub fn routing_now(s: &State) -> bool {
    route::routing_now(s)
}

pub fn route_has_other_end(s: &State) -> bool {
    routing_now(s) && s.net.zip(s.pcb.as_ref()).is_some_and(|(net, pcb)| pcb.has_unconnected(net))
}

pub fn route_corner_mode(s: &State) -> Option<String> {
    route::corner_mode(s)
}

pub fn via_tool(s: &State) -> bool {
    matches!(&s.tools.active, Some(Active::Draw(d)) if d.kind() == draw::Kind::Via)
}

pub fn route_looping(s: &State) -> bool {
    matches!(&s.tools.active, Some(Active::Route(r)) if r.looping())
}

pub fn routing_diff_pair(s: &State) -> bool {
    matches!(&s.tools.active, Some(Active::Route(r)) if r.diff_pair())
}

pub fn routing_tool(s: &State) -> bool {
    matches!(s.tools.active, Some(Active::Route(_)))
}

pub fn board_tool(s: &State) -> Option<Action> {
    match &s.tools.active {
        Some(Active::Draw(d)) => Some(d.kind().action()),
        Some(Active::Measure(m)) if m.is_offset() => Some(Action::InteractiveOffset),
        Some(Active::Measure(_)) => Some(Action::Measure),
        Some(Active::Route(r)) if !r.dragging() && r.diff_pair() => Some(Action::RouteDiffPair),
        Some(Active::Route(r)) if !r.dragging() => Some(Action::RouteSingleTrack),
        _ => None,
    }
}

pub fn breakable_track(s: &State) -> bool {
    route::breakable(s)
}

pub fn steppable_selection(s: &State) -> bool {
    route::steppable(s).is_some()
}

pub fn pad_scene(s: &mut State, state: &str) {
    pad_tool::scene(s, state);
}

pub fn pad_action(s: &mut State, a: Action) -> bool {
    pad_tool::action(s, a)
}

pub fn entered_pad(s: &State) -> Option<Kiid> {
    pad_tool::entered_pad(s)
}

pub fn editable_pad(s: &State) -> Option<Kiid> {
    pad_tool::editable_pad(s)
}

pub fn pair_dimensions_scene(s: &mut State) {
    route::pair_dimensions_scene(s);
}

pub fn route_settings_scene(s: &mut State, mode: &str) {
    route::settings_scene(s, mode);
}

pub fn tuning_settings_settled(s: &mut State, settings: serde_json::Value) {
    meander::settings_settled(s, settings);
}

pub fn tuning_settings_scene(s: &mut State, target: bool) {
    meander::settings_scene(s, target);
}

pub fn tuning_settings_delay_scene(s: &mut State) {
    meander::delay_scene(s);
}

pub fn tuning_tool(s: &State) -> bool {
    matches!(s.tools.active, Some(Active::Meander(_)))
}

pub fn route_settings_settled(s: &mut State, command: &str, settings: serde_json::Value) {
    route::settings_settled(s, command, settings);
}

pub fn route_action(s: &mut State, a: Action) -> bool {
    footprint_place::action(s, a) || meander::action(s, a) || route::action(s, a)
}

pub fn footprint_place_scene(s: &mut State, state: &str) {
    footprint_place::scene(s, state);
}

pub fn footprint_chosen(s: &mut State, lib_id: String) {
    footprint_place::chosen(s, lib_id);
}

pub fn set_lasso_mode(s: &mut State, lasso: bool) {
    selection_tool(s);
    s.tools.select.mode = if lasso { select::Mode::Lasso } else { select::Mode::Rect };
}

pub fn filter_rows_of_view(s: &State) -> &'static [filter::Row] {
    editor(s).filter_rows()
}

pub fn turn_filter_off(s: &mut State, rows: &[filter::Row]) {
    filter::turn_off(s, rows);
}

pub fn toggle_filter(s: &mut State) {
    s.tools.select.filter_open = !s.tools.select.filter_open;
}

pub fn select_net(s: &mut State) {
    select::select_net(s);
}

pub fn select_node(s: &mut State) {
    select::select_node(s);
}

pub fn select_connection(s: &mut State) {
    select::select_connection(s);
}

pub fn select_same_sheet(s: &mut State) {
    select::select_same_sheet(s);
}

pub fn select_sheet_on_board(s: &mut State, path: &str) {
    select::select_sheet_on_board(s, path);
}

pub fn select_unconnected(s: &mut State) {
    unconnected::select(s);
}

pub fn grab_unconnected(s: &mut State) {
    unconnected::grab(s);
}

pub fn deselect_net(s: &mut State) {
    unconnected::deselect_net(s);
}

fn active_snapper(s: &mut State) -> Option<&mut grid::Snapper> {
    match s.tools.active.as_mut()? {
        Active::Draw(tool) => Some(&mut tool.snapper),
        Active::Move(tool) => Some(&mut tool.snapper),
        Active::PointEdit(tool) => Some(&mut tool.snapper),
        _ => None,
    }
}

fn settle_extension_snaps(s: &mut State, tx: &mut Tx) -> bool {
    let now = construction::now_ms();
    let Some(snapper) = active_snapper(s) else { return false };
    let accepted = snapper.construction.tick(now);
    if let Some(due) = snapper.construction.pending_due_ms() {
        tx.wake_at(tx.clock() + due.saturating_sub(now) as f64 / 1000.0);
    }
    if accepted && let Some(point) = s.ui.pointer {
        moved(s, point, tx);
    }
    accepted
}

pub fn poll(s: &mut State, now: f64, tx: &mut Tx) -> bool {
    size_card::poll(s, tx);
    let routed = route::take_moved(s);
    route::keep_warm(s);
    let accepted = settle_extension_snaps(s, tx);
    let expired = select::poll(s, now) || accepted;
    if let Some(due) = s.tools.select.press_due() {
        tx.wake_at(due);
    }
    let flash = filter::flashing(s, now);
    if let Some(until) = flash {
        tx.wake_at(until);
    }
    let flash_ended = std::mem::replace(&mut s.tools.flashing, flash.is_some()) && flash.is_none();
    let shown = s.tools.active.is_some() || s.tools.select.lasso.is_some();
    let index = editor(s).canvas();
    let c = &s.canvases[index];
    let camera = shown.then_some((index, c.center, c.points_per_nm));
    let moved = camera.is_some() && camera != s.tools.camera;
    s.tools.camera = camera;
    routed | expired | moved | flash_ended | hint::watch(s)
}

pub fn grid(s: &State) -> Option<El> {
    grid_view::view(s)
}

pub fn cursor(s: &State) -> Option<El> {
    cursor_view::view(s)
}

pub fn set_cursor_mode(s: &mut State, mode: i32) {
    cursor_view::set_mode(s, mode);
}

pub fn toggle_cursor(s: &mut State) {
    cursor_view::toggle_always(s);
}

pub fn window(s: &State) -> Option<&kelvin_engine::settings::app_settings::WindowSettings> {
    grid_view::window(s)
}

pub fn grid_shown(s: &State) -> bool {
    grid_view::shown(s)
}

pub fn grid_snapping(s: &State) -> bool {
    grid_view::snapping(s)
}

pub fn toggle_grid(s: &mut State) {
    grid_view::toggle(s);
}

pub fn grid_overridden(s: &State) -> bool {
    grid_view::overridden(s)
}

pub fn toggle_grid_overrides(s: &mut State) {
    grid_view::toggle_overrides(s);
}

pub fn bounding_boxes(s: &State) -> Vec<((V2, V2), rune::Color)> {
    bounding_boxes::boxes(s)
}

pub fn bounding_hulls(s: &State) -> Vec<(Vec<kelvin_engine::geom::V2>, rune::Color)> {
    bounding_boxes::hulls(s)
}

pub fn toggle_bounding_boxes(s: &mut State) {
    bounding_boxes::toggle(s);
}

pub fn overlay(s: &State) -> Vec<El> {
    let mut out = tool_overlay(s);
    out.extend(super::ghost_diff::overlay(s));
    out.extend(bounding_boxes::overlay(s));
    out.extend(group_frame::overlay(s));
    out.extend(autoroute_card::overlay(s));
    out.extend(hint::view(s));
    out
}

fn tool_overlay(s: &State) -> Vec<El> {
    match &s.tools.active {
        Some(Active::SymbolDraw(d)) => symbol_draw::overlay(s, d),
        Some(Active::SheetDraw(d)) => sheet_draw::overlay(s, d),
        Some(Active::Measure(m)) => measure::overlay(s, m),
        Some(Active::MicrowaveLine(line)) => microwave_line::overlay(s, line),
        Some(Active::Move(m)) => edit::overlay(s, m),
        Some(Active::Route(r)) => route::overlay(s, r),
        Some(Active::Meander(m)) => meander::overlay(s, m),
        Some(Active::Pad(p)) => pad_tool::overlay(s, p),
        Some(Active::Draw(d)) => draw::overlay(s, d),
        Some(Active::Pick(p)) => pick::overlay(s, p),
        Some(Active::Block(b)) => block::overlay(s, b),
        Some(Active::Reference(r)) => reference::overlay(s, r),
        Some(Active::Delete | Active::Probe | Active::Tune | Active::HighlightNets | Active::LocalRatsnest | Active::InspectPick(_) | Active::Origin(_) | Active::ZoomArea | Active::PlaceFootprint(_)) => Vec::new(),
        Some(Active::PointEdit(_)) => point_edit::overlay(s),
        None => select::overlay(s),
    }
}

pub fn layer(s: &State) -> Vec<El> {
    let mut out = Vec::new();
    if s.tools.select.filter_open {
        out.push(filter::view(s, s.ui.now));
    }
    if let Some(menu) = &s.tools.select.clarify {
        out.push(clarify::view(s, menu));
    }
    if let Some(card) = &s.tools.sizes {
        out.extend(size_card::view(s, card));
    }
    out.extend(pair_card::view(s));
    out.extend(break_card::view(s));
    out.extend(super::layers_panel::presets::view(s));
    out.extend(via_card::view(s));
    out.extend(via_net_card::view(s));
    out.extend(autoroute_card::view(s));
    out
}

pub fn guides_scene(s: &mut State, at: [f64; 2], points_per_mm: f64) {
    smart_guides::scene(s, at, points_per_mm);
}

pub fn gap_guides_scene(s: &mut State, gap: i32, axis: usize, points_per_mm: f64) {
    smart_guides::gap_scene(s, gap, axis, points_per_mm);
}

pub fn sheet_scene_at(s: &mut State, at: [f64; 2], points_per_mm: f64) {
    s.set_view(View::Schematic);
    s.canvases[super::SHEET].jump_to(([at[0] * 1e4, at[1] * 1e4], points_per_mm * 1e-4));
}

pub fn sizes_scene(s: &mut State, kind: &str) {
    size_card::scene(s, kind);
}

pub fn via_nets_scene(s: &mut State) {
    via_net_card::scene(s);
}

pub fn via_scene(s: &mut State) {
    route_scene(s, "head");
    via_card::open(s, "through");
}

pub fn break_scene(s: &mut State) {
    break_card::scene(s);
}

pub fn pair_scene(s: &mut State, kind: &str) {
    pair_card::scene(s, kind);
}

pub fn status(s: &State) -> Option<String> {
    if let Some(Active::Draw(d)) = &s.tools.active {
        return Some(draw::status(s, d));
    }
    if let Some(Active::Meander(m)) = &s.tools.active {
        return Some(meander::status(s, m));
    }
    if let Some(Active::Pad(p)) = &s.tools.active {
        return Some(pad_tool::status(s, p));
    }
    if s.tools.active.is_none() && let Some(line) = pad_tool::edit_status(s) {
        return Some(line);
    }
    let action = match &s.tools.active {
        Some(Active::SymbolDraw(d)) => d.kind().action(),
        Some(Active::SheetDraw(d)) => d.action(),
        Some(Active::Measure(m)) if m.is_offset() => {
            let name = s.action_name(Action::InteractiveOffset);
            let hint = if m.awaiting_second_point() { "Select the point to define the new offset from" } else { "Select the reference point on the item to move" };
            return Some(format!("{name} · {hint} · Esc ends"));
        }
        Some(Active::Measure(_)) => Action::Measure,
        Some(Active::MicrowaveLine(line)) => return Some(microwave_line::status(line).to_owned()),
        Some(Active::Move(m)) if m.pasting() => return Some("Paste · click to place · Esc cancels the paste".to_owned()),
        Some(Active::Move(m)) if m.duplicating() => return Some("Duplicate · click to place the copy · Esc cancels the duplicate".to_owned()),
        Some(Active::Move(m)) if m.placed_command().and_then(kelvin_engine::core::find_command).is_some() => {
            let title = m.placed_command().and_then(kelvin_engine::core::find_command).map_or("", |command| command.title);
            return Some(format!("{title} · click to place · Esc puts it back"));
        }
        Some(Active::Move(m)) if m.pin_wiring() => return Some("Wire Pins · click to place the wire ends · Esc removes the wires".to_owned()),
        Some(Active::Move(m)) if m.placing() => return Some(footprint_place::placing_status(s)),
        Some(Active::Move(m)) if m.individually() => return Some(edit::individual_status(s, m)),
        Some(Active::Move(m)) if m.moves_with_wires() => {
            let again = s.keymap.caps(Action::Move).join("+");
            return Some(format!("{} \u{b7} wires follow; {again} again leaves them behind", s.action_name(Action::Move)));
        }
        Some(Active::Move(m)) if m.keeps_connections() => Action::DragKeep,
        Some(Active::Move(_)) => Action::Move,
        Some(Active::Route(r)) if r.dragging() && r.free_angle() => Action::DragTrackFree,
        Some(Active::Route(r)) if r.dragging() => Action::DragTrack45,
        Some(Active::Route(r)) if r.looping() && r.from_end() => Action::RouteSelectedFromEnd,
        Some(Active::Route(r)) if r.looping() => Action::RouteSelected,
        Some(Active::Route(r)) if r.diff_pair() => Action::RouteDiffPair,
        Some(Active::Route(_)) => Action::RouteSingleTrack,
        Some(Active::Draw(_) | Active::Meander(_) | Active::Pad(_)) => return None,
        Some(Active::PlaceFootprint(_)) => return Some(footprint_place::status(s)),
        Some(Active::Pick(p)) => return Some(pick::hint(p).to_owned()),
        Some(Active::Reference(r)) => return Some(reference::hint(r).to_owned()),
        Some(Active::Block(b)) => return Some(format!("{} · {} · Esc ends", s.keymap.binding(Action::PlaceDesignBlock).name.trim_end_matches("..."), b.label())),
        Some(Active::Delete) => return Some(format!("{} · click an item to delete it · Esc ends", s.keymap.binding(Action::DeleteTool).name.trim_end_matches("..."))),
        Some(Active::Tune) => return Some(format!("{} · click a resistor, capacitor, inductor or source to tune its value · Esc ends", s.keymap.binding(Action::SimTune).name.trim_end_matches("..."))),
        Some(Active::Probe) => return Some(format!("{} · click a wire to plot its voltage, a pin to plot its current · Esc ends", s.keymap.binding(Action::SimProbe).name.trim_end_matches("..."))),
        Some(Active::HighlightNets) => return Some(format!("{} · click a wire, pin or label to highlight its net · click it again to toggle its bus members · Esc ends", s.keymap.binding(Action::SchHighlightNets).name.trim_end_matches("..."))),
        Some(Active::InspectPick(p)) => return Some(inspect_pick::hint(p).to_owned()),
        Some(Active::PointEdit(_)) => return Some("Point editor · drag to the new place · Esc puts the point back".to_owned()),
        Some(Active::ZoomArea) => return Some(format!("{} · drag a rectangle to zoom to it · Esc ends", s.keymap.binding(Action::ZoomTool).name)),
        Some(Active::Origin("grid")) => return Some(format!("{} · click to place the grid origin · Esc ends", s.keymap.binding(Action::GridSetOrigin).name)),
        Some(Active::Origin(_)) => return Some(format!("{} · click to place the origin of the drill and place files · Esc ends", s.keymap.binding(Action::DrillOrigin).name)),
        Some(Active::LocalRatsnest) => return Some(format!("{} · click a pad or a footprint to toggle its ratsnest, click on nothing to restore all · Esc ends", s.keymap.binding(Action::LocalRatsnest).name)),
        None => return s.entered_group_name().map(|name| if name.is_empty() { "Inside an unnamed group · Esc leaves it".to_string() } else { format!("Inside group {name} · Esc leaves it") }),
    };
    let name = s.action_name(action);
    Some(match &s.tools.active {
        Some(Active::Route(r)) if r.placing_via() => format!("{name} · Via at the end of the track · click places it and changes the layer · V takes it back"),
        Some(Active::Route(r)) if r.routing() => format!("{name} · {}{}", s.tools.router_mode.label(), pair_card::suffix(s)),
        Some(Active::Route(_)) => format!("{name} · {}{} · click a pad, via or track to start", s.tools.router_mode.label(), pair_card::suffix(s)),
        Some(Active::SymbolDraw(d)) => format!("{name} · {}", d.hint()),
        Some(Active::SheetDraw(d)) => match super::sheet_sync::template(s, true) {
            Some((_, pin, _)) if sheet_drawing_kind(s) == Some(SheetDrawKind::SheetPin) => format!("{name} · click on the edge of the sheet to place {pin}"),
            _ => format!("{name} · {}", d.hint()),
        },
        _ => name,
    })
}

pub fn table_properties_scene(s: &mut State, filled: bool) {
    let layer = s.doc.layer(s.doc.active_layer).map(|row| row.name.clone()).unwrap_or_default();
    s.engine_call(kelvin_engine::core::Call { command: "board.add_table".into(), args: serde_json::json!({ "layer": layer, "start": [146_000_000, 80_000_000], "end": [236_000_000, 98_000_000] }) });
    let added = std::mem::take(&mut s.last_added).into_iter().collect();
    s.set_selection(added);
    s.item_action(super::model::ItemAction::TableProperties);
    let samples = ["Layer", "Width", "Clearance", "Note", "F.Cu", "0.25", "0.2", "Signal", "In1.Cu", "0.2", "0.2", "Ground\\nplane", "B.Cu", "0.25", "${R1:VALUE}", ""];
    if let Some(draft) = s.palette.form.as_mut().and_then(|form| form.table.as_mut()).filter(|_| filled) {
        for (cell, sample) in draft.cells.iter_mut().zip(samples) {
            *cell = rune::TextEdit::new(sample);
        }
    }
    crate::shell::palette::form::check(s);
}

pub fn group_properties_scene(s: &mut State) {
    let mut ids = Vec::new();
    for (y, width) in [(90_000_000_i64, 250_000_i64), (93_000_000, 400_000)] {
        s.engine_call(kelvin_engine::core::Call { command: "board.add_track".into(), args: serde_json::json!({ "layer": "F.Cu", "start": [150_000_000, y], "end": [160_000_000, y], "width": width }) });
        ids.extend(std::mem::take(&mut s.last_added));
    }
    let ids: Vec<String> = ids.iter().map(ToString::to_string).collect();
    s.engine_call(kelvin_engine::core::Call { command: "board_item.group".into(), args: serde_json::json!({ "ids": ids }) });
    s.engine_call(kelvin_engine::core::Call { command: "board_group.set".into(), args: serde_json::json!({ "id": s.engine.as_ref().map(|engine| engine.design().pcb().groups[0].uuid.to_string()), "name": "Power stage", "library_link": "Blocks:Buck" }) });
    let member = s.engine.as_ref().and_then(|engine| engine.design().pcb().groups[0].members.first().copied());
    s.set_selection(member.into_iter().collect());
    s.run(crate::shell::keymap::Action::GroupProperties);
    if let Some(details) = s.palette.form.as_mut().and_then(|form| form.details.as_deref_mut()) {
        details.selected = Some(1);
    }
}

pub fn image_properties_scene(s: &mut State) {
    let directory = std::env::temp_dir().join("kelvin-image-properties-scene");
    let _ = std::fs::create_dir_all(&directory);
    let file = directory.join("picture.png");
    let picture = image::RgbImage::from_fn(240, 140, |x, y| image::Rgb([(x * 255 / 239) as u8, (y * 255 / 139) as u8, 90]));
    if picture.save(&file).is_err() {
        return;
    }
    s.engine_call(kelvin_engine::core::Call { command: "board.add_reference_image".into(), args: serde_json::json!({ "layer": "F.SilkS", "file": file.to_string_lossy(), "at": [150_000_000, 100_000_000] }) });
    let image = std::mem::take(&mut s.last_added);
    s.set_selection(image.into_iter().collect());
    s.run(crate::shell::keymap::Action::Properties);
    if let Some(form) = s.palette.form.as_mut() {
        form.fill("scale", "0.5");
    }
    (crate::dialogs::sch::IMAGE_PROPERTIES.buttons[0].press)(s);
}
