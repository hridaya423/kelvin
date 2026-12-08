use rune::{Cursor, Drag, El, Key, KeyEvent, Phase, PointerEvent, Tx, el, row};

use super::super::open::Opening;
use super::super::{BOARD, SHEET, State, View, stage, tools, viewer3d};
use crate::theme::{motion, radius, size, space, stroke};

pub const DIVIDER: f32 = 9.0;
const NARROWEST: f32 = 0.18;
const NUDGE: f32 = 0.05;
const SYNC_TOP: f32 = super::super::board_strip::BOTTOM + 8.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Split {
    pub on: bool,
    pub model: bool,
    pub left_share: f32,
    pub full: Option<View>,
}

impl Default for Split {
    fn default() -> Split {
        Split { on: false, model: false, left_share: 0.5, full: None }
    }
}

fn split(s: &State) -> Split {
    s.workspace.split
}

pub fn possible(s: &State) -> bool {
    matches!(s.opening, Opening::Ready) && s.sheets.is_some() && s.board_drawn()
}

fn model_possible(s: &State) -> bool {
    matches!(s.opening, Opening::Ready) && s.board_drawn()
}

pub fn active(s: &State) -> bool {
    let Split { on, model, .. } = split(s);
    on && if model { model_possible(s) && s.ui.view == View::Board } else { possible(s) && matches!(s.ui.view, View::Board | View::Schematic) }
}

pub fn showing_both(s: &State) -> bool {
    active(s) && split(s).full.is_none()
}

pub fn sheet_beside(s: &State) -> bool {
    showing_both(s) && !split(s).model
}

pub fn model_beside(s: &State) -> bool {
    showing_both(s) && split(s).model
}

pub fn shows(s: &State, view: View) -> bool {
    s.ui.view == view || (sheet_beside(s) && matches!(view, View::Board | View::Schematic))
}

pub fn toggle(s: &mut State) {
    if active(s) && split(s).model {
        s.workspace.split.on = false;
        return;
    }
    if !possible(s) {
        let why = if s.engine.is_none() { "Open a project with a schematic and a board." } else if s.sheets.is_none() { "This project has no schematic." } else { "This project has no board." };
        s.toast("Split view needs both editors", why, false);
        return;
    }
    let on = !(split(s).on && !split(s).model);
    s.workspace.split = Split { on, model: false, full: None, ..s.workspace.split };
    if on && !matches!(s.ui.view, View::Board | View::Schematic) {
        s.set_view(View::Board);
    }
    s.catch_up_sheet_emphasis();
}

pub fn toggle_model(s: &mut State) {
    if active(s) && split(s).model {
        s.workspace.split.on = false;
        return;
    }
    if !model_possible(s) {
        let why = if s.engine.is_none() { "Open a project with a board." } else { "This project has no board." };
        s.toast("Split view with 3D needs a board", why, false);
        return;
    }
    s.workspace.split = Split { on: true, model: true, full: None, ..s.workspace.split };
    s.set_view(View::Board);
    s.start_3d_build(false);
}

pub fn build_model(s: &mut State) -> bool {
    if !model_beside(s) || s.viewer3d.built.is_some() || s.viewer3d.failed.is_some() || s.viewer3d.building() {
        return false;
    }
    s.start_3d_build(false);
    s.viewer3d.building()
}

pub fn full_width(s: &mut State) {
    if !active(s) {
        return toggle(s);
    }
    let view = s.ui.view;
    s.workspace.split.full = if s.workspace.split.full == Some(view) { None } else { Some(view) };
    s.catch_up_sheet_emphasis();
}

pub fn beside_focused(s: &State) -> f32 {
    let board = rune::memo::layout_size(&format!("pane-{}", View::Board.name()));
    match board {
        Some([width, _]) if sheet_beside(s) && s.ui.view == View::Schematic && !super::super::hud::compact() => width + DIVIDER,
        _ => 0.0,
    }
}

pub fn focus(s: &mut State, view: View) {
    if s.ui.view != view && active(s) {
        s.set_view(view);
    }
}

fn index_view(index: usize) -> View {
    if index == SHEET { View::Schematic } else { View::Board }
}

pub fn primary_at<const INDEX: usize>(s: &mut State, d: &Drag, tx: &mut Tx) {
    if d.phase == Phase::Down {
        focus(s, index_view(INDEX));
    }
    if s.ui.view == index_view(INDEX) {
        tools::primary(s, d, tx);
    }
}

pub fn secondary_at(s: &mut State, index: usize, e: PointerEvent, tx: &mut Tx) {
    focus(s, index_view(index));
    tools::secondary(s, e, tx);
}

pub fn takes_pointer(s: &State, index: usize) -> bool {
    !active(s) || s.ui.view == index_view(index)
}

fn pane(s: &State, view: View, share: Option<f32>) -> El {
    let index = if view == View::Schematic { SHEET } else { BOARD };
    let focused = s.ui.view == view;
    let canvas = stage::slot(s, index).secondary_on_down(stage::menu_on_press(s));
    let body = el().key(format!("pane-{}", view.name())).h_full().clip_rounded(0.0).child(canvas);
    let body = match share {
        Some(share) => body.w_frac(share),
        None => body.grow(1.0).min_w(0.0),
    };
    let body = if focused { body.children(stage::canvas_overlays(s, true)) } else { body };
    let body = body.children((focused && showing_both(s)).then(|| active_mark(s)));
    let room = rune::memo::layout_size(&format!("pane-{}", View::Board.name())).map_or(size::POPOVER_W, |[width, _]| (width - space::EDGE * 2.0).min(size::POPOVER_W));
    let sync = (view == View::Board).then(|| super::sync::view(s)).flatten().map(|badge| badge.max_w(room));
    body.children(sync.map(|badge| row().key("sync-row").pin(Some(space::EDGE), Some(SYNC_TOP), Some(space::EDGE), None).justify_center().child(badge)))
}

fn active_mark(s: &State) -> El {
    el().key("pane-active")
        .pin(Some(0.0), Some(0.0), Some(0.0), None)
        .h(size::PANE_MARK)
        .fill(s.theme.c.accent)
        .transition(motion::at_once())
        .a11y_hidden()
}

fn model_pane(s: &State) -> El {
    el().key(format!("pane-{}", View::Board3d.name())).h_full().grow(1.0).min_w(0.0).clip_rounded(0.0).child(viewer3d::pane(s))
}

fn divider_key(s: &mut State, event: &KeyEvent, tx: &mut Tx) -> bool {
    if event.mods.cmd || event.mods.ctrl || event.mods.alt {
        return false;
    }
    let share = s.workspace.split.left_share;
    let next = match &event.key {
        Key::Left => share - NUDGE,
        Key::Right => share + NUDGE,
        Key::Enter => 0.5,
        Key::Text(text) if text == " " => 0.5,
        _ => return false,
    };
    s.workspace.split.left_share = next.clamp(NARROWEST, 1.0 - NARROWEST);
    tx.instant();
    true
}

fn divider(s: &State) -> El {
    let c = &s.theme.c;
    let line = || el().w(stroke::HAIRLINE).grow(1.0).fill(c.rule);
    let grip = el().key("split-grip").size(size::GRIP_W, size::GRIP_H).radius(radius::FULL).fill(c.ink_muted);
    let total = rune::memo::layout_size("split").map_or(0.0, |[width, _]| width);
    rune::col().key("split-divider")
        .w(DIVIDER)
        .h_full()
        .items_center()
        .gap(space::STRIP_GAP)
        .role("separator")
        .label("Split divider")
        .help("Drag or use the arrow keys to resize; double-click or press Enter to share evenly")
        .cursor(Cursor::ResizeColumn)
        .focusable(true)
        .tab_index(5)
        .focus_ring(2.0, 0.0, c.accent)
        .preserve_focus_on_press(true)
        .on_key(divider_key)
        .hover(c.hover)
        .press(c.pressed)
        .motion(motion::FAST)
        .on_drag(move |s: &mut State, d: &mut Drag, tx: &mut Tx| {
            tx.instant();
            if total <= DIVIDER {
                return;
            }
            if d.phase == Phase::Down {
                d.data = s.workspace.split.left_share * total;
                if d.clicks == 2 {
                    s.workspace.split.left_share = 0.5;
                    return;
                }
            }
            s.workspace.split.left_share = ((d.data + d.dx) / total).clamp(NARROWEST, 1.0 - NARROWEST);
        })
        .child(line())
        .child(grip)
        .child(line())
}

pub fn view(s: &State) -> El {
    let Split { model, left_share, full, .. } = split(s);
    let both = row().key("split").w_full().h_full();
    match full {
        Some(view) => both.child(pane(s, view, None)),
        None if model => both.child(pane(s, View::Board, Some(left_share))).child(divider(s)).child(model_pane(s)),
        None => both.child(pane(s, View::Schematic, Some(left_share))).child(divider(s)).child(pane(s, View::Board, None)),
    }
}

pub fn follow(s: &mut State) -> bool {
    if !sheet_beside(s) || !s.probe_other {
        return false;
    }
    s.probe_other = false;
    if !s.cross_probing().cross_probing_on_selection {
        return false;
    }
    let other = if s.ui.view == View::Board { View::Schematic } else { View::Board };
    let receiver = if other == View::Board { &s.ui.pcbnew.base.params } else { &s.ui.eeschema.base.params };
    let (center, zoom) = (receiver.cross_probing_center_on_items, receiver.cross_probing_zoom_to_fit);
    if other == View::Schematic {
        s.go_to_selected_sheet();
    }
    if center && let Some((lo, hi)) = s.selection_bounds_in(other) {
        s.probe_in(other, lo, hi, false, zoom);
    }
    true
}
