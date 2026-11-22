// Port of KiCad 10.0.8 include/html_message_box.h (HTML_MESSAGE_BOX): the Syntax Help window in Kelvin's look.

use rune::{El, ScrollSpec, TextStyle, col, el, row, spacer, text};
use rune_kit::{Button, ButtonVariant};

use super::{Line, Span, SyntaxHelp};
use crate::shell::State;
use crate::shell::chrome::caps;
use crate::theme::{Colors, radius, space, text as ty};

const WIDTH: f32 = 760.0;
const HEIGHT: f32 = 640.0;
const HEADER_H: f32 = 48.0;
const FOOTER_H: f32 = 56.0;
const MARKUP_W: f32 = 330.0;
const ROW_H: f32 = 22.0;
const BULLET: &str = "\u{2022}";
const SMALL_MONO: TextStyle = TextStyle::new(9.0, 400.0).lh(12.0).mono();

fn span(c: &Colors, item: &Span) -> El {
    match item {
        Span::T(words) => text(*words).font(ty::MONO).color(c.ink),
        Span::It(words) => text(*words).font(ty::MONO).color(c.ink_muted),
        Span::Sup(words) => col().h(ROW_H).child(text(*words).font(SMALL_MONO).color(c.ink)),
        Span::Sub(words) => col().h(ROW_H).pt(7.0).child(text(*words).font(SMALL_MONO).color(c.ink)),
        Span::Over(words) => row().border_sides([1.0, 0.0, 0.0, 0.0], c.ink).child(text(*words).font(ty::MONO).color(c.ink)),
    }
}

fn line(c: &Colors, item: &Line) -> El {
    match item {
        Line::Header(markup, result) => row().h(28.0).items_center().child(text(*markup).font(ty::LABEL_STRONG).color(c.ink).w(MARKUP_W)).child(text(*result).font(ty::LABEL_STRONG).color(c.ink)),
        Line::Row(markup, result) => row().min_h(ROW_H).items_center().child(text(*markup).font(ty::MONO).color(c.ink).w(MARKUP_W)).child(row().items_center().children(result.iter().map(|item| span(c, item)))),
        Line::Gap => el().h(10.0),
        Line::Note(words) => text(*words).font(ty::LABEL).color(c.ink_muted).wrap(),
        Line::Paragraph(label, words) => col().gap(2.0).child(text(*label).font(ty::LABEL_STRONG).color(c.ink)).children((!words.is_empty()).then(|| text(*words).font(ty::LABEL).color(c.ink).wrap())),
        Line::Heading(words) => text(*words).font(ty::BODY_STRONG).color(c.ink).pt(8.0),
        Line::Bullet(words) => row().gap(8.0).child(text(BULLET).font(ty::LABEL).color(c.ink_muted)).child(text(*words).font(ty::LABEL).color(c.ink).wrap().grow(1.0).min_w(0.0)),
        Line::Code(block) => col().fill(c.well).radius(radius::ROW).border(0.5, c.edge).px(10.0).py(8.0).children(block.lines().map(|code| text(code).font(ty::MONO).color(c.ink))),
        Line::Quote(words) => row().px(14.0).child(text(*words).font(ty::LABEL).color(c.ink).wrap().grow(1.0).min_w(0.0)),
        Line::Text(words) => text(*words).font(ty::LABEL).color(c.ink).wrap(),
        Line::Item(words) => row().gap(8.0).child(text("\u{2022}").font(ty::LABEL).color(c.ink_muted)).child(text(*words).font(ty::MONO).color(c.ink).wrap().grow(1.0).min_w(0.0)),
    }
}

pub fn view(s: &State, p: &SyntaxHelp, window: [f32; 2]) -> El {
    let c = &s.theme.c;
    let w = WIDTH.min(window[0] - 2.0 * space::EDGE);
    let h = HEIGHT.min(window[1] - 2.0 * space::EDGE);
    let title = row().h(HEADER_H).px(16.0).gap(16.0).items_center().child(text(p.document.title()).font(ty::BODY_STRONG).color(c.ink)).child(spacer()).child(caps(c, &["Esc".into()]));
    let body = col().key("syntax-help-body").grow(1.0).min_h(0.0).px(16.0).py(12.0).gap(4.0).scroll(ScrollSpec { stick_bottom: false }).children(p.document.lines().iter().map(|item| line(c, item)));
    let footer = row().h(FOOTER_H).px(16.0).gap(12.0).items_center().border_sides([0.5, 0.0, 0.0, 0.0], c.rule).child(spacer()).child(Button::new("Close").variant(ButtonVariant::Outline).on_press(|s: &mut State| s.close_syntax_help()).build(&p.kit).key("syntax-help-close"));
    let sheet = col()
        .key("syntax-help")
        .w(w)
        .h(h)
        .fill(c.raised)
        .radius(radius::SHEET)
        .border(0.5, c.edge)
        .shadow(24.0, 64.0, c.shadow)
        .clip_rounded(radius::SHEET)
        .role("dialog")
        .label(p.document.title())
        .child(title)
        .child(body)
        .child(footer);
    el().key("syntax-help-scrim")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .fill(c.scrim)
        .modal_tx(false, |s: &mut State, tx| {
            tx.instant();
            s.close_syntax_help();
        })
        .center()
        .child(sheet)
}
