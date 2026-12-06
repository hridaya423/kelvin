use rune::{Cursor, El, col, row, spacer, text};

use super::State;
use super::chrome::{caps, surface};
use super::keymap::Action;
use crate::theme::{motion, radius, space, text as ty};

pub const LIFETIME: f64 = 4.0;
pub const LEAVE: f64 = 0.15;
pub const LIFT: f32 = space::CONTROL + 8.0;
const PAD_Y: f32 = 12.0;
const GAP: f32 = 2.0;
pub const LANE: f32 = LIFT + PAD_Y * 2.0 + 16.0 + GAP + 16.0 + 8.0;
const STACK_GAP: f32 = 8.0;
const TOAST_HEIGHT: f32 = PAD_Y * 2.0 + 16.0 + GAP + 16.0;

pub fn lane(s: &State) -> f32 {
    let estimate = LANE + s.ui.toasts.len().saturating_sub(1) as f32 * (TOAST_HEIGHT + STACK_GAP);
    let laid_out = rune::memo::layout_size("toasts").filter(|_| !s.ui.toasts.is_empty()).map_or(0.0, |[_, h]| LIFT + h + 8.0);
    estimate.max(laid_out)
}

#[derive(Clone, Debug, PartialEq)]
pub struct Toast {
    pub id: u64,
    pub title: String,
    pub detail: String,
    pub undo: bool,
    pub action: Option<(&'static str, Action)>,
    pub born: f64,
    pub leaving: bool,
}

pub fn expire(toasts: &mut Vec<Toast>, now: f64) -> bool {
    let mut changed = false;
    for toast in toasts.iter_mut().filter(|t| !t.leaving && now - t.born >= LIFETIME) {
        toast.leaving = true;
        changed = true;
    }
    let before = toasts.len();
    toasts.retain(|t| now - t.born < LIFETIME + LEAVE);
    changed || before != toasts.len()
}

pub fn view(s: &State) -> El {
    let c = &s.theme.c;
    col().key("toasts").gap(8.0).items_end().children(s.ui.toasts.iter().map(|t| {
        surface(c)
            .key(format!("toast{}", t.id))
            .w(320.0)
            .px(14.0)
            .py(PAD_Y)
            .gap(GAP)
            .role("status")
            .motion(motion::MODERATE)
            .opacity(if t.leaving { 0.0 } else { 1.0 })
            .opacity_motion(motion::exit_tween(motion::MODERATE_EXIT))
            .transition(motion::rise(motion::MODERATE, motion::MODERATE_EXIT, 8.0))
            .child(row().gap(8.0).items_start().child(text(t.title.clone()).font(ty::LABEL_STRONG).color(c.ink).max_lines(2).min_w(0.0).shrink()).child(spacer()).children(t.undo.then(|| {
                row().key(format!("toast-undo{}", t.id)).gap(6.0).items_center().child(text("Undo").font(ty::LABEL).color(c.ink_muted)).child(caps(c, &s.keymap.caps(Action::Undo)))
            })))
            .child(text(t.detail.clone()).font(ty::LABEL).color(c.ink_muted).wrap())
            .children(t.action.map(|(label, action)| {
                let id = t.id;
                row()
                    .key(format!("toast-action{id}"))
                    .self_start()
                    .mt(4.0)
                    .radius(radius::KEYCAP)
                    .role("button")
                    .label(label)
                    .cursor(Cursor::Pointer)
                    .focusable(true)
                    .focus_ring(2.0, 2.0, c.accent)
                    .preserve_focus_on_press(true)
                    .press_scale(motion::PRESS_SCALE)
                    .on_press(move |s: &mut State| {
                        s.ui.toasts.retain(|toast| toast.id != id);
                        s.run(action);
                    })
                    .child(text(label).font(ty::LABEL_STRONG).color(c.accent))
            }))
    }))
}
