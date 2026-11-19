// Port of KiCad 10.0.8 common/tool/tool_manager.cpp and common/tool/tool_interactive.cpp: the tool stack (one
// interactive tool above the selection tool, which takes the events when the stack is empty), cancel and commit as
// the tool loops of common/tool/selection_tool.cpp and pcbnew/tools/pcb_viewer_tools.cpp do them, and the tool name
// in the status bar (`EDA_DRAW_FRAME::PushTool`).

mod board;
mod clarify;
mod draw;
mod edit;
mod filter;
mod grid;
mod measure;
mod route;
mod select;
mod sheet;
mod sheet_draw;
mod symbol;
mod symbol_draw;

use kelvin_app::canvas::Canvas;
use kelvin_engine::geom::V2;
use kelvin_engine::kiid::Kiid;
use kelvin_render::Handle;
use rune::{Drag, El, KeyEvent, Phase, PointerEvent, Tx};

use super::keymap::Action;
use super::{BOARD, FOOTPRINT, State, View};

pub use board::{BoardEditor, description, engine_item};
pub use sheet_draw::Kind as SheetDrawKind;
pub use symbol_draw::Kind as SymbolDrawKind;
pub use filter::Row;
pub use grid::Anchor;
pub use select::{Area, Modifiers, Picked};
pub use sheet::SheetEditor;
pub use symbol::SymbolEditor;

/// What a canvas gives the tools. The board and the schematic implement it; an editor that hosts the tools on its
/// own canvas implements it too, and `editor` returns it while its view shows.
pub trait Editor {
    /// The index of the canvas in `State::canvases`.
    fn canvas(&self) -> usize;
    /// Nanometres per internal unit of the document: 1 for a board, 100 for a schematic or a symbol.
    fn nm_per_iu(&self) -> f64;
    /// The rows of the editor's selection filter.
    fn filter_rows(&self) -> &'static [Row];
    /// `selectPoint`'s collector at `at`, within `accuracy` internal units, with the filter and the heuristics.
    fn point(&self, s: &State, at: V2, accuracy: f64, mods: Modifiers) -> Picked;
    /// `SelectMultiple`: the items that a box or a lasso takes.
    fn area(&self, s: &State, area: &Area) -> Vec<Kiid>;
    /// The snap anchors of the items whose boxes meet `lo`..`hi`, among the top-level items for which `keep` holds.
    fn anchors(&self, s: &State, lo: V2, hi: V2, keep: &dyn Fn(Kiid) -> bool) -> Vec<Anchor>;
    /// The origin of the grid.
    fn grid_origin(&self, s: &State) -> V2;
    /// The selection as a move takes it: `RequestSelection` with the move's filters.
    fn moving(&self, s: &State) -> Moving;
    /// A point or a vector of the canvas in the document's coordinates, and back: the board view mirrors x while it is
    /// flipped.
    fn mirror(&self, s: &State, p: V2) -> V2;
}

/// The items of a move: the top-level ids that the `item.move` command names, the scene handles that the preview
/// shifts, and the count of locked items left out.
#[derive(Debug, Default)]
pub struct Moving {
    pub ids: Vec<Kiid>,
    pub handles: Vec<Handle>,
    pub locked: usize,
}

/// The editor of the shown view.
pub fn editor(s: &State) -> &'static dyn Editor {
    match s.ui.view {
        View::Board | View::Board3d | View::Gerber => &BoardEditor(BOARD),
        View::Footprint => &BoardEditor(FOOTPRINT),
        View::Schematic => &SheetEditor,
        View::Symbol => &SymbolEditor,
    }
}

/// Whether the shown view is one of the editors that host the tools.
fn editing(s: &State) -> bool {
    matches!(s.ui.view, View::Board | View::Schematic | View::Footprint | View::Symbol)
}

/// The tool on top of the selection tool.
pub enum Active {
    SymbolDraw(symbol_draw::Draw),
    SheetDraw(sheet_draw::Draw),
    Measure(measure::Measure),
    Move(edit::Move),
    Route(route::Route),
    Draw(draw::Draw),
}

#[derive(Default)]
pub struct Tools {
    pub active: Option<Active>,
    pub select: select::Select,
    /// The mode of the router, which the next route starts in.
    router_mode: route::Mode,
    /// The camera that the overlay was laid out for, so that a pan or zoom lays it out again.
    camera: Option<(usize, [f64; 2], f64)>,
    /// The selection filter marks rows, so that the view drops the marks when they end.
    flashing: bool,
}

fn canvas(s: &State) -> &Canvas {
    &s.canvases[editor(s).canvas()]
}

/// The world point under a point of the canvas, in internal units.
pub fn world(s: &State, point: [f32; 2]) -> V2 {
    let w = canvas(s).world_at([f64::from(point[0]), f64::from(point[1])]);
    V2::new(w[0].round() as i32, w[1].round() as i32)
}

/// The canvas point of a world point.
pub fn screen(s: &State, at: V2) -> [f32; 2] {
    let c = canvas(s);
    let viewport = c.viewport();
    [
        ((f64::from(at.x) - c.center[0]) * c.points_per_nm + viewport[0] / 2.0) as f32,
        ((f64::from(at.y) - c.center[1]) * c.points_per_nm + viewport[1] / 2.0) as f32,
    ]
}

/// Internal units per canvas point.
pub fn per_point(s: &State) -> f64 {
    1.0 / canvas(s).points_per_nm
}

/// The left button on the canvas: to the active tool, else to the selection tool.
pub fn primary(s: &mut State, d: &Drag, tx: &mut Tx) {
    if s.agents.pending.is_some() {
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
        Some(Active::Move(_)) => edit::primary(s, d, tx.mods()),
        Some(Active::Route(_)) => route::primary(s, d, tx.mods()),
        Some(Active::Draw(_)) => draw::primary(s, d, tx.mods()),
        None => select::primary(s, d, tx),
    }
}

pub fn secondary(s: &mut State, e: PointerEvent, tx: &mut Tx) {
    if s.agents.pending.is_some() || !editing(s) {
        return;
    }
    tx.instant();
    if s.tools.active.is_none() {
        select::secondary(s, [e.x, e.y]);
        let at = e.window();
        super::palette::menu::open(s, [at.x, at.y]);
    }
}

/// The pointer over the canvas.
pub fn moved(s: &mut State, point: [f32; 2], tx: &mut Tx) {
    s.ui.pointer = Some(point);
    let changed = match s.tools.active {
        Some(Active::SymbolDraw(_)) => symbol_draw::moved(s, point, tx.mods()),
        Some(Active::SheetDraw(_)) => sheet_draw::moved(s, point, tx.mods()),
        Some(Active::Measure(_)) => measure::moved(s, point, tx.mods()),
        Some(Active::Move(_)) => edit::moved(s, point, tx.mods()),
        Some(Active::Route(_)) => route::moved(s, point, tx.mods()),
        Some(Active::Draw(_)) => draw::moved(s, point, tx.mods()),
        None => select::moved(s, point),
    };
    if !changed {
        tx.live_only();
    }
}

/// Escape: the open menu or lasso closes; the active tool cancels its operation, else leaves the stack; the selection
/// tool clears the selection, else the net highlight (`m_ESCClearsNetHighlight`, true by default).
pub fn cancel(s: &mut State) {
    if s.tools.select.clarify.is_some() || s.tools.select.lasso.is_some() {
        s.tools.select.cancel();
        s.emphasize();
        return;
    }
    match &mut s.tools.active {
        Some(Active::SymbolDraw(_)) => symbol_draw::cancel(s),
        Some(Active::SheetDraw(_)) => sheet_draw::cancel(s),
        Some(Active::Measure(m)) if m.measuring() => m.cancel(),
        Some(Active::Move(_)) => edit::cancel(s),
        Some(Active::Route(_)) => route::cancel(s),
        Some(Active::Draw(_)) => draw::cancel(s),
        Some(_) => s.tools.active = None,
        None if !s.selected.is_empty() => s.set_selection(Default::default()),
        None if s.sheets.as_ref().is_some_and(|x| x.entered.is_some()) => s.leave_group(false),
        None => s.set_net(None),
    }
}

/// Whether a move runs, so that undo restores the items instead of stepping the history.
pub fn moving(s: &State) -> bool {
    matches!(s.tools.active, Some(Active::Move(_)))
}

/// Keys that the open menu or the running lasso take before the keymap.
pub fn on_key(s: &mut State, ev: &KeyEvent, tx: &mut Tx) -> bool {
    if s.tools.select.clarify.is_some() {
        tx.instant();
        return clarify::on_key(s, ev);
    }
    if s.tools.select.lasso.is_some() {
        return select::lasso_key(s, ev);
    }
    symbol_draw::on_key(s, &ev.key, tx) || sheet_draw::on_key(s, &ev.key)
}

/// `ACTIONS::measureTool`: pushes the measure tool on the board, unless it is the current tool. The schematic editor
/// has no measure tool.
pub fn start_measure(s: &mut State) {
    if matches!(s.ui.view, View::Board | View::Footprint) && !matches!(s.tools.active, Some(Active::Measure(_))) {
        s.tools.select.cancel();
        s.tools.active = Some(Active::Measure(measure::Measure::default()));
    }
}

/// `PCB_ACTIONS::move` and `SCH_ACTIONS::move`: moves the selection, or the item under the pointer, with the pointer.
pub fn start_move(s: &mut State) {
    if s.tools.active.is_none()
        && editing(s)
        && let Some(point) = s.ui.pointer
    {
        s.tools.select.cancel();
        edit::start(s, point, false);
    }
}

/// The drawing tools of the symbol editor: `placeSymbolPin`, `placeSymbolText`, `drawSymbolLines` and the shape tools.
pub fn start_symbol_draw(s: &mut State, kind: SymbolDrawKind) {
    symbol_draw::start(s, kind);
}

/// A snapshot scene: the drawing tool of `kind` with `points` placed and the cursor at `cursor`, in internal units.
pub fn symbol_draw_scene(s: &mut State, kind: SymbolDrawKind, points: &[(i32, i32)], cursor: (i32, i32)) {
    let to = |&(x, y): &(i32, i32)| V2::new(x, y);
    s.tools.active = Some(Active::SymbolDraw(symbol_draw::Draw::rigged(kind, points.iter().map(to).collect(), to(&cursor))));
}

/// The drawing tools of the schematic editor: wires, buses, graphic lines, junctions, no-connect flags and labels.
pub fn start_sheet_draw(s: &mut State, kind: SheetDrawKind) {
    sheet_draw::start(s, kind);
}

/// The actions of the schematic's drawing tool; true when the tool took the action.
pub fn sheet_draw_action(s: &mut State, a: Action) -> bool {
    sheet_draw::action(s, a)
}

/// Whether the wire, bus or line tool has a chain under way, or runs at all.
pub fn sheet_drawing(s: &State) -> bool {
    matches!(&s.tools.active, Some(Active::SheetDraw(d)) if d.drawing())
}

/// The kind of the schematic's drawing tool that runs, if one does.
pub fn sheet_drawing_kind(s: &State) -> Option<SheetDrawKind> {
    match &s.tools.active {
        Some(Active::SheetDraw(d)) => Some(d.kind()),
        _ => None,
    }
}

/// A snapshot scene: the schematic's drawing tool of `kind` with the corners `points` placed and the cursor at `cursor`.
pub fn sheet_draw_scene(s: &mut State, kind: SheetDrawKind, points: &[(i32, i32)], cursor: (i32, i32), anchored: bool) {
    let to = |&(x, y): &(i32, i32)| V2::new(x, y);
    let points: Vec<V2> = points.iter().map(to).collect();
    s.tools.active = Some(Active::SheetDraw(sheet_draw::Draw::rigged(kind, &points, to(&cursor), anchored)));
}

/// The kind of the drawing tool that runs, if one does.
pub fn drawing(s: &State) -> Option<SymbolDrawKind> {
    match &s.tools.active {
        Some(Active::SymbolDraw(d)) => Some(d.kind()),
        _ => None,
    }
}

/// `ACTIONS::selectionTool`: leaves every tool on the stack.
pub fn selection_tool(s: &mut State) {
    if moving(s) {
        edit::cancel(s);
    }
    if routing(s) {
        route::cancel(s);
    }
    s.tools.active = None;
}

/// The scenes of the routing tool.
pub fn route_scene(s: &mut State, kind: &str) {
    route::scene(s, kind);
}

/// The scenes of the drawing tools.
pub fn draw_scene(s: &mut State, kind: &str, state: &str) {
    let kind = match kind {
        "line" => draw::Kind::Line,
        "rectangle" => draw::Kind::Rectangle,
        "circle" => draw::Kind::Circle,
        _ => draw::Kind::Arc,
    };
    draw::scene(s, kind, state);
}

/// The actions of the drawing tools, which take the keys of the routing tool while one of them is the tool.
pub fn draw_action(s: &mut State, a: Action) -> bool {
    draw::action(s, a)
}

/// Whether a drawing tool is the active tool.
pub fn drawing_tool(s: &State) -> bool {
    matches!(s.tools.active, Some(Active::Draw(_)))
}

/// Whether a route is in progress.
pub fn routing(s: &State) -> bool {
    matches!(&s.tools.active, Some(Active::Route(r)) if r.routing())
}

/// Whether the routing tool is the active tool.
pub fn routing_tool(s: &State) -> bool {
    matches!(s.tools.active, Some(Active::Route(_)))
}

/// The actions of the routing tool, and the layer actions while a route is in progress. True when the tool took it.
pub fn route_action(s: &mut State, a: Action) -> bool {
    route::action(s, a)
}

/// `ACTIONS::selectSetRect` and `ACTIONS::selectSetLasso`.
pub fn set_lasso_mode(s: &mut State, lasso: bool) {
    selection_tool(s);
    s.tools.select.mode = if lasso { select::Mode::Lasso } else { select::Mode::Rect };
}

pub fn toggle_filter(s: &mut State) {
    s.tools.select.filter_open = !s.tools.select.filter_open;
}

pub fn select_net(s: &mut State) {
    select::select_net(s);
}

/// The long-press timer of the selection tool, the flash of the selection filter, and a layout of the overlay after a
/// camera move.
pub fn poll(s: &mut State, now: f64, tx: &mut Tx) -> bool {
    let expired = select::poll(s, now);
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
    expired || moved || flash_ended
}

/// The tool graphics over the canvas, in canvas points: KiCad's preview items.
pub fn overlay(s: &State) -> Vec<El> {
    match &s.tools.active {
        Some(Active::SymbolDraw(d)) => symbol_draw::overlay(s, d),
        Some(Active::SheetDraw(d)) => sheet_draw::overlay(s, d),
        Some(Active::Measure(m)) => measure::overlay(s, m),
        Some(Active::Move(m)) => edit::overlay(s, m),
        Some(Active::Route(r)) => route::overlay(s, r),
        Some(Active::Draw(d)) => draw::overlay(s, d),
        None => select::overlay(s),
    }
}

/// Floating parts of the tools above the panels: the disambiguation menu and the selection filter.
pub fn layer(s: &State) -> Vec<El> {
    let mut out = Vec::new();
    if s.tools.select.filter_open {
        out.push(filter::view(s, s.ui.now));
    }
    if let Some(menu) = &s.tools.select.clarify {
        out.push(clarify::view(s, menu));
    }
    out
}

/// The tool name in the status strip, as `PushTool` shows the action's friendly name.
pub fn status(s: &State) -> Option<String> {
    if let Some(Active::Draw(d)) = &s.tools.active {
        return Some(draw::status(s, d));
    }
    let action = match &s.tools.active {
        Some(Active::SymbolDraw(d)) => d.kind().action(),
        Some(Active::SheetDraw(d)) => d.kind().action(),
        Some(Active::Measure(_)) => Action::Measure,
        Some(Active::Move(_)) => Action::Move,
        Some(Active::Route(r)) if r.dragging() && r.free_angle() => Action::DragTrackFree,
        Some(Active::Route(r)) if r.dragging() => Action::DragTrack45,
        Some(Active::Route(_)) => Action::RouteSingleTrack,
        Some(Active::Draw(_)) => return None,
        None => return s.entered_group_name().map(|name| if name.is_empty() { "Inside an unnamed group · Esc leaves it".to_string() } else { format!("Inside group {name} · Esc leaves it") }),
    };
    let name = s.keymap.binding(action).name.clone();
    Some(match &s.tools.active {
        Some(Active::Route(r)) if r.routing() => format!("{name} · {}", s.tools.router_mode.label()),
        Some(Active::Route(_)) => format!("{name} · {} · click a pad, via or track to start", s.tools.router_mode.label()),
        Some(Active::SymbolDraw(d)) => format!("{name} · {}", d.hint()),
        Some(Active::SheetDraw(d)) => format!("{name} · {}", d.hint()),
        _ => name,
    })
}
