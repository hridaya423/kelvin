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
mod symbol;

use kelvin_app::canvas::Canvas;
use kelvin_engine::geom::V2;
use kelvin_engine::kiid::Kiid;
use kelvin_render::Handle;
use rune::{Drag, El, KeyEvent, Phase, PointerEvent, Tx};

use super::keymap::Action;
use super::{BOARD, FOOTPRINT, State, View};

pub use board::{BoardEditor, description, engine_item};
pub use filter::Row;
pub use grid::Anchor;
pub use select::{Area, Modifiers, Picked};
pub use sheet::SheetEditor;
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
    matches!(s.ui.view, View::Board | View::Schematic | View::Footprint)
}

pub enum Active {
    Measure(measure::Measure),
    Move(edit::Move),
    Route(route::Route),
    Draw(draw::Draw),
}

#[derive(Default)]
pub struct Tools {
    pub active: Option<Active>,
    pub select: select::Select,
    router_mode: route::Mode,
    camera: Option<(usize, [f64; 2], f64)>,
    flashing: bool,
}

fn canvas(s: &State) -> &Canvas {
    &s.canvases[editor(s).canvas()]
}

pub fn world(s: &State, point: [f32; 2]) -> V2 {
    let w = canvas(s).world_at([f64::from(point[0]), f64::from(point[1])]);
    V2::new(w[0].round() as i32, w[1].round() as i32)
}

pub fn screen(s: &State, at: V2) -> [f32; 2] {
    let c = canvas(s);
    let viewport = c.viewport();
    [
        ((f64::from(at.x) - c.center[0]) * c.points_per_nm + viewport[0] / 2.0) as f32,
        ((f64::from(at.y) - c.center[1]) * c.points_per_nm + viewport[1] / 2.0) as f32,
    ]
}

pub fn per_point(s: &State) -> f64 {
    1.0 / canvas(s).points_per_nm
}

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

pub fn moved(s: &mut State, point: [f32; 2], tx: &mut Tx) {
    s.ui.pointer = Some(point);
    let changed = match s.tools.active {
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

pub fn cancel(s: &mut State) {
    if s.tools.select.clarify.is_some() || s.tools.select.lasso.is_some() {
        s.tools.select.cancel();
        s.emphasize();
        return;
    }
    match &mut s.tools.active {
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

pub fn moving(s: &State) -> bool {
    matches!(s.tools.active, Some(Active::Move(_)))
}

pub fn on_key(s: &mut State, ev: &KeyEvent, tx: &mut Tx) -> bool {
    if s.tools.select.clarify.is_some() {
        tx.instant();
        return clarify::on_key(s, ev);
    }
    if s.tools.select.lasso.is_some() {
        return select::lasso_key(s, ev);
    }
    false
}

pub fn start_measure(s: &mut State) {
    if matches!(s.ui.view, View::Board | View::Footprint) && !matches!(s.tools.active, Some(Active::Measure(_))) {
        s.tools.select.cancel();
        s.tools.active = Some(Active::Measure(measure::Measure::default()));
    }
}

pub fn start_move(s: &mut State) {
    if s.tools.active.is_none()
        && editing(s)
        && let Some(point) = s.ui.pointer
    {
        s.tools.select.cancel();
        edit::start(s, point, false);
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

pub fn route_scene(s: &mut State, kind: &str) {
    route::scene(s, kind);
}

pub fn draw_scene(s: &mut State, kind: &str, state: &str) {
    let kind = match kind {
        "line" => draw::Kind::Line,
        "rectangle" => draw::Kind::Rectangle,
        "circle" => draw::Kind::Circle,
        _ => draw::Kind::Arc,
    };
    draw::scene(s, kind, state);
}

pub fn draw_action(s: &mut State, a: Action) -> bool {
    draw::action(s, a)
}

pub fn drawing_tool(s: &State) -> bool {
    matches!(s.tools.active, Some(Active::Draw(_)))
}

pub fn routing(s: &State) -> bool {
    matches!(&s.tools.active, Some(Active::Route(r)) if r.routing())
}

pub fn routing_tool(s: &State) -> bool {
    matches!(s.tools.active, Some(Active::Route(_)))
}

pub fn route_action(s: &mut State, a: Action) -> bool {
    route::action(s, a)
}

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

pub fn overlay(s: &State) -> Vec<El> {
    match &s.tools.active {
        Some(Active::Measure(m)) => measure::overlay(s, m),
        Some(Active::Move(m)) => edit::overlay(s, m),
        Some(Active::Route(r)) => route::overlay(s, r),
        Some(Active::Draw(d)) => draw::overlay(s, d),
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
    out
}

pub fn status(s: &State) -> Option<String> {
    if let Some(Active::Draw(d)) = &s.tools.active {
        return Some(draw::status(s, d));
    }
    let action = match &s.tools.active {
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
        _ => name,
    })
}
