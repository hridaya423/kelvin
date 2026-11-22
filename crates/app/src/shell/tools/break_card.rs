// Port of KiCad 10.0.8 pcbnew/router/router_tool.cpp (ROUTER_TOOL::InlineBreakTrack: the confirmation for a locked item).

use rune::{Cursor, El, Key, KeyEvent, Tx, col, row, spacer, text};

use super::super::chrome::surface;
use super::super::{State, View};
use super::route;
use crate::theme::{motion, radius, space, text as ty};
use kelvin_engine::kiid::Kiid;

const CARD_W: f32 = 300.0;

#[derive(Clone, Copy)]
pub struct BreakAsk {
    pub track: Kiid,
    pub pointer: [f32; 2],
}

pub fn ask(s: &mut State, track: Kiid, pointer: [f32; 2]) {
    s.tools.break_ask = Some(BreakAsk { track, pointer });
}

pub fn close(s: &mut State) {
    s.tools.break_ask = None;
}

fn confirm(s: &mut State) {
    if let Some(ask) = s.tools.break_ask.take() {
        route::break_at(s, ask.track, ask.pointer);
    }
}

pub fn on_key(s: &mut State, ev: &KeyEvent, tx: &mut Tx) -> bool {
    if s.tools.break_ask.is_none() {
        return false;
    }
    match ev.key {
        Key::Escape => {
            tx.instant();
            close(s);
            true
        }
        Key::Enter => {
            tx.instant();
            confirm(s);
            true
        }
        _ => false,
    }
}

fn button(s: &State, key: &'static str, label: &'static str, primary: bool, press: fn(&mut State)) -> El {
    let c = &s.theme.c;
    let (fill, ink) = if primary { (c.accent, c.accent_ink) } else { (c.hover, c.ink) };
    row().key(key).h(28.0).px(space::ROW_PAD).items_center().justify_center().radius(radius::ROW).fill(fill).cursor(Cursor::Pointer).role("button").on_press(press).child(text(label).font(ty::LABEL_STRONG).color(ink))
}

pub fn view(s: &State) -> Option<El> {
    if s.tools.break_ask.is_none() || s.ui.view != View::Board {
        return None;
    }
    let c = &s.theme.c;
    let panel = surface(c)
        .key("break-card")
        .w(CARD_W)
        .padding(8.0)
        .role("alertdialog")
        .transition(motion::fade(motion::FAST, motion::FAST_EXIT))
        .child(row().h(space::ROW_H).px(space::ROW_PAD).items_center().child(text("Confirmation").font(ty::LABEL_STRONG).color(c.ink)))
        .child(row().px(space::ROW_PAD).py(4.0).child(text("The selected item is locked.").font(ty::BODY).color(c.ink)))
        .child(row().gap(8.0).px(space::ROW_PAD).my(6.0).child(spacer()).child(button(s, "break-cancel", "Cancel", false, close)).child(button(s, "break-confirm", "Break Track", true, confirm)));
    Some(row().key("break-card-row").pin(Some(0.0), Some(space::TOOL_STRIP_TOP + 44.0), Some(0.0), None).justify_center().child(col().child(panel)))
}

pub fn scene(s: &mut State) {
    s.ui.view = View::Board;
    let Some(track) = route::first_long_track(s) else { return };
    s.engine_apply(kelvin_engine::core::Call { command: "board_item.lock".into(), args: serde_json::json!({ "ids": [track.to_string()], "mode": "lock" }) }).ok();
    ask(s, track, s.ui.pointer.unwrap_or([0.0, 0.0]));
}
