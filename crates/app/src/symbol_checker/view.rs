// Port of KiCad 10.0.8 common/html_message_box.cpp (HTML_MESSAGE_BOX: the text of the messages and the Close button) in Kelvin's look.

use rune::{El, ScrollSpec, col, el, row, spacer, text};
use rune_kit::{Button, ButtonVariant};

use super::{NO_ISSUES, SymbolChecker, WARNINGS};
use crate::shell::State;
use crate::shell::chrome::caps;
use crate::theme::{radius, space, text as ty};

const WIDTH: f32 = 640.0;
const HEIGHT: f32 = 420.0;
const HEADER_H: f32 = space::DIALOG_HEADER_H;
const FOOTER_H: f32 = space::DIALOG_FOOTER_H;
const LINE_H: f32 = 20.0;

pub fn view(s: &State, p: &SymbolChecker, window: [f32; 2]) -> El {
    let c = &s.theme.c;
    let clean = p.plain() == [NO_ISSUES];
    let title_text = if clean { "Symbol Checker" } else { WARNINGS };
    let w = WIDTH.min(window[0] - 2.0 * space::EDGE);
    let h = HEIGHT.min(window[1] - 2.0 * space::EDGE);
    let title = row().h(HEADER_H).px(16.0).gap(16.0).items_center().child(text(title_text).font(ty::BODY_STRONG).color(c.ink)).child(spacer()).child(caps(c, &["Esc".into()]));
    let lines = p.lines.iter().enumerate().map(|(at, line)| {
        let mut words: Vec<(String, bool, bool)> = Vec::new();
        let mut spaced = false;
        for (run, bold) in line {
            for (index, word) in run.split(' ').enumerate() {
                spaced |= index > 0;
                if word.is_empty() {
                    continue;
                }
                words.push((word.to_owned(), *bold, spaced && !words.is_empty()));
                spaced = false;
            }
            spaced |= run.ends_with(' ');
        }
        let followed: Vec<bool> = words.iter().skip(1).map(|word| word.2).chain([false]).collect();
        let words = words.into_iter().zip(followed).map(|((word, bold, _), space_after)| {
            let label = text(word).font(if bold { ty::BODY_STRONG } else { ty::BODY }).color(c.ink);
            if space_after { label.mr(4.0) } else { label }
        });
        row().key(format!("symbol-checker-line-{at}")).min_h(LINE_H).px(12.0).flex_wrap().items_center().children(words)
    });
    let body = col().grow(1.0).min_h(0.0).mx(12.0).my(12.0).radius(radius::ROW).fill(c.well).border(0.5, c.edge).py(6.0).role("log").label(title_text).child(col().grow(1.0).min_h(0.0).scroll(ScrollSpec { stick_bottom: false }).children(lines));
    let footer = row()
        .h(FOOTER_H)
        .px(16.0)
        .items_center()
        .border_sides([0.5, 0.0, 0.0, 0.0], c.rule)
        .child(spacer())
        .child(Button::new("Close").variant(ButtonVariant::Neutral).on_press(|s: &mut State| s.close_symbol_checker()).build(&p.kit).key("symbol-checker-close"));
    let sheet = col()
        .key("symbol-checker")
        .w(w)
        .h(if clean { 180.0 } else { h })
        .fill(c.raised)
        .radius(radius::SHEET)
        .border(0.5, c.edge)
        .shadow(24.0, 64.0, c.shadow)
        .clip_rounded(radius::SHEET)
        .role("dialog")
        .label(title_text)
        .child(title)
        .child(body)
        .child(footer);
    el().key("symbol-checker-scrim")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .fill(c.scrim)
        .modal_tx(false, |s: &mut State, tx| {
            tx.instant();
            s.close_symbol_checker();
        })
        .center()
        .child(sheet)
}
