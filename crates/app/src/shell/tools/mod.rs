// Port of KiCad 10.0.8 common/tool/tool_manager.cpp and common/tool/tool_interactive.cpp: the tool stack (one
// interactive tool above the selection tool, which takes the events when the stack is empty), cancel and commit as
// the tool loops of common/tool/selection_tool.cpp and pcbnew/tools/pcb_viewer_tools.cpp do them, and the tool name
// in the status bar (`EDA_DRAW_FRAME::PushTool`).

mod board;
mod clarify;
mod filter;
mod grid;
mod measure;
mod select;
mod sheet;

use kelvin_app::canvas::Canvas;
use kelvin_engine::geom::V2;
use rune::{Drag, El, KeyEvent, PointerEvent, Tx};

use super::{BOARD, SHEET, State, View};

pub use board::engine_item;

/// The tool on top of the selection tool.
pub enum Active {
    Measure(measure::Measure),
}

#[derive(Default)]
pub struct Tools {
    pub active: Option<Active>,
    pub select: select::Select,
    /// The camera that the overlay was laid out for, so that a pan or zoom lays it out again.
    camera: Option<(usize, [f64; 2], f64)>,
    /// The selection filter marks rows, so that the view drops the marks when they end.
    flashing: bool,
}

pub fn index_of(view: View) -> usize {
    match view {
        View::Board => BOARD,
        View::Schematic => SHEET,
    }
}

fn canvas(s: &State) -> &Canvas {
    &s.canvases[index_of(s.ui.view)]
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

/// Nanometres per internal unit: 1 on the board, 100 in the schematic.
pub fn nm_per_iu(view: View) -> f64 {
    match view {
        View::Board => 1.0,
        View::Schematic => 100.0,
    }
}

pub fn primary(s: &mut State, d: &Drag, tx: &mut Tx) {
    if s.agents.pending.is_some() {
        return;
    }
    match s.tools.active {
        Some(Active::Measure(_)) => measure::primary(s, d, tx.mods()),
        None => select::primary(s, d, tx),
    }
}

pub fn secondary(s: &mut State, e: PointerEvent, tx: &mut Tx) {
    if s.agents.pending.is_some() {
        return;
    }
    tx.instant();
    if s.tools.active.is_none() {
        select::secondary(s, [e.x, e.y]);
    }
}

pub fn moved(s: &mut State, point: [f32; 2], tx: &mut Tx) {
    s.ui.pointer = Some(point);
    let changed = match s.tools.active {
        Some(Active::Measure(_)) => measure::moved(s, point, tx.mods()),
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
        Some(Active::Measure(m)) if m.measuring() => m.cancel(),
        Some(_) => s.tools.active = None,
        None if !s.selected.is_empty() => s.set_selection(Default::default()),
        None => s.set_net(None),
    }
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
    false
}

/// `ACTIONS::measureTool`: pushes the measure tool on the board, unless it is the current tool. The schematic editor
/// has no measure tool.
pub fn start_measure(s: &mut State) {
    if s.ui.view == View::Board && !matches!(s.tools.active, Some(Active::Measure(_))) {
        s.tools.select.cancel();
        s.tools.active = Some(Active::Measure(measure::Measure::default()));
    }
}

/// `ACTIONS::selectionTool`: leaves every tool on the stack.
pub fn selection_tool(s: &mut State) {
    s.tools.active = None;
}

/// `ACTIONS::selectSetRect` and `ACTIONS::selectSetLasso`.
pub fn set_lasso_mode(s: &mut State, lasso: bool) {
    s.tools.active = None;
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
    let index = index_of(s.ui.view);
    let c = &s.canvases[index];
    let camera = shown.then_some((index, c.center, c.points_per_nm));
    let moved = camera.is_some() && camera != s.tools.camera;
    s.tools.camera = camera;
    expired || moved || flash_ended
}

/// The tool graphics over the canvas, in canvas points: KiCad's preview items.
pub fn overlay(s: &State) -> Vec<El> {
    match &s.tools.active {
        Some(Active::Measure(m)) => measure::overlay(s, m),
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
    match &s.tools.active {
        Some(Active::Measure(_)) => Some(s.keymap.binding(super::keymap::Action::Measure).name.clone()),
        None => None,
    }
}
