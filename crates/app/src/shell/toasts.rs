use rune::{El, col, row, spacer, text};

use super::State;
use super::chrome::{caps, surface};
use super::keymap::Action;
use crate::theme::{motion, space, text as ty};

pub const LIFETIME: f64 = 4.0;
/// How far the toasts sit above the status strip.
pub const LIFT: f32 = space::CONTROL + 8.0;
const PAD_Y: f32 = 12.0;
const GAP: f32 = 2.0;
/// The height above the status strip that the panels leave to the toasts: the lift and one toast with a title line and a
/// detail line.
pub const LANE: f32 = LIFT + PAD_Y * 2.0 + 16.0 + GAP + 16.0 + 8.0;

#[derive(Clone, Debug, PartialEq)]
pub struct Toast {
    pub id: u64,
    pub title: String,
    pub detail: String,
    pub undo: bool,
    pub born: f64,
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
            .transition(motion::rise(motion::MODERATE, motion::MODERATE_EXIT, 8.0))
            .child(row().gap(8.0).items_center().child(text(t.title.clone()).font(ty::LABEL_STRONG).color(c.ink)).child(spacer()).children(t.undo.then(|| {
                row().gap(6.0).items_center().child(text("Undo").font(ty::LABEL).color(c.ink_muted)).child(caps(c, &s.keymap.caps(Action::Undo)))
            })))
            .child(text(t.detail.clone()).font(ty::LABEL).color(c.ink_muted).wrap())
    }))
}
