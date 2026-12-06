use rune::{Color, Cursor, El, Icon, Shadow, TextStyle, col, el, icon, row, text};
use rune_kit::{Button, ButtonVariant, Kit};

use super::{List, State};
use crate::theme::{Colors, motion, radius, space, text as ty};

fn skin(e: El, c: &Colors) -> El {
    let e = e.fill(c.panel)
        .radius(radius::PANEL)
        .border(0.5, c.edge)
        .box_shadow(Shadow { y: 12.0, blur: 32.0, color: c.shadow, ..Shadow::default() });
    lifted(e, c)
}

pub fn lifted(e: El, c: &Colors) -> El {
    e.box_shadow(Shadow { y: 1.0, blur: 3.0, color: c.shadow.alpha(0.5), ..Shadow::default() })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Weight {
    Primary,
    Secondary,
}

impl Weight {
    pub fn of(primary: bool) -> Weight {
        if primary { Weight::Primary } else { Weight::Secondary }
    }

    pub fn variant(self) -> ButtonVariant {
        match self {
            Weight::Primary => ButtonVariant::Submit,
            Weight::Secondary => ButtonVariant::Neutral,
        }
    }
}

pub fn button(k: &Kit, key: impl Into<String>, label: &str, weight: Weight) -> El {
    Button::new(ellipsis(label)).variant(weight.variant()).build(k).key(key.into()).press_scale(motion::PRESS_SCALE)
}

pub fn button_if(k: &Kit, key: impl Into<String>, label: &str, weight: Weight, enabled: bool) -> El {
    let button = Button::new(ellipsis(label)).variant(weight.variant()).disabled(!enabled).build(k).key(key.into());
    if enabled { button.press_scale(motion::PRESS_SCALE) } else { button }
}

pub fn button_caps(k: &Kit, c: &Colors, key: impl Into<String>, label: &str, caps: Vec<String>, weight: Weight) -> El {
    button_caps_if(k, c, key, label, caps, weight, true)
}

pub fn button_caps_if(k: &Kit, c: &Colors, key: impl Into<String>, label: &str, caps: Vec<String>, weight: Weight, enabled: bool) -> El {
    let (owned, c) = (ellipsis(label), *c);
    let button = Button::new(owned.clone())
        .variant(weight.variant())
        .disabled(!enabled)
        .label_with(move |font, ink| row().gap(8.0).items_center().min_w(0.0).child(text(owned).font(font).color(ink).truncate().min_w(0.0)).child(keycaps(&c, &caps, ink, ink.alpha(0.12))))
        .build(k)
        .key(key.into());
    if enabled { button.press_scale(motion::PRESS_SCALE) } else { button }
}

pub fn surface(c: &Colors) -> El {
    skin(col(), c)
}

pub fn pill(c: &Colors) -> El {
    skin(row(), c).h(space::CONTROL).items_center()
}

pub fn face(e: El, key: &str) -> El {
    e.key(key.to_owned()).transition(motion::fade(motion::MODERATE, motion::FAST_EXIT))
}

pub fn keycaps(c: &Colors, caps: &[String], ink: Color, fill: Color) -> El {
    row().gap(2.0).a11y_hidden().children(caps.iter().map(|k| {
        let font = if k.chars().count() == 1 && k.chars().all(|ch| ch.is_ascii_punctuation()) { ty::PUNCTUATION_CAP } else { ty::MICRO };
        el().min_w(18.0).h(18.0).px(5.0).center().radius(radius::KEYCAP).fill(fill).border(0.5, c.edge).child(text(k.clone()).font(font).color(ink))
    }))
}

pub fn ellipsis(label: &str) -> String {
    label.replace("...", "\u{2026}")
}

pub fn caps(c: &Colors, caps: &[String]) -> El {
    keycaps(c, caps, c.ink_muted, c.ink.alpha(0.05))
}

pub fn weighted(content: &str, regular: TextStyle, strong: TextStyle, on: bool, color: Color) -> El {
    el().child(text(content.to_owned()).font(strong).color(Color::TRANSPARENT).truncate().a11y_hidden())
        .child(text(content.to_owned()).font(if on { strong } else { regular }).color(color).truncate().pin(Some(0.0), Some(0.0), Some(0.0), None))
}

fn swap_face(glyph: &'static Icon, size: f32, color: Color, shown: bool) -> El {
    icon(glyph, size)
        .color(color)
        .absolute(0.0, 0.0)
        .opacity(if shown { 1.0 } else { 0.0 })
        .opacity_motion(motion::flip(shown))
        .scale(if shown { 1.0 } else { 0.6 })
        .scale_motion(motion::FAST)
}

pub fn swap(a: &'static Icon, b: &'static Icon, show_b: bool, size: f32, color: Color) -> El {
    el().size(size, size).child(swap_face(a, size, color, !show_b)).child(swap_face(b, size, color, show_b))
}

pub fn glide(id: List, hovered: Option<usize>, row_h: f32, count: usize, rows: impl IntoIterator<Item = El>, c: &Colors) -> El {
    let highlight = hovered.filter(|&i| i < count).map(|i| {
        el().key("glide")
            .pin(Some(0.0), Some(i as f32 * row_h), Some(0.0), None)
            .h(row_h)
            .radius(radius::ROW)
            .fill(c.hover)
            .motion(motion::FAST)
            .transition(motion::fade(motion::FAST, motion::FAST_EXIT))
    });
    col().children(highlight)
        .children(rows)
        .on_pointer_move_local(move |s: &mut State, ev, tx| {
            let i = ((ev.y / row_h).floor().max(0.0) as usize).min(count.saturating_sub(1));
            if s.ui.hover == Some((id, i)) {
                tx.live_only();
            } else {
                s.ui.hover = Some((id, i));
            }
        })
        .on_hover_change(move |s: &mut State, inside, tx| {
            if !inside && s.ui.hover.is_some_and(|h| h.0 == id) {
                s.ui.hover = None;
            } else {
                tx.live_only();
            }
        })
}

pub fn hovered(s: &State, id: List) -> Option<usize> {
    s.ui.hover.filter(|h| h.0 == id).map(|h| h.1)
}

pub fn stripe(s: &State, index: usize, otherwise: Color) -> Color {
    if s.ui.common.appearance_grid_striping && index % 2 == 1 && otherwise == Color::TRANSPARENT { s.theme.c.ink.alpha(0.05) } else { otherwise }
}

pub fn toolbar_button(s: &super::State) -> f32 {
    s.ui.common.appearance_toolbar_icon_size as f32 + 4.0
}

pub fn tool_button(c: &Colors, key: String, glyph: &'static Icon, size: f32, active: bool) -> El {
    glyph_button(c, key, glyph, size, size * 4.0 / 7.0, active)
}

pub fn step_button(c: &Colors, key: String, glyph: &'static Icon, size: f32) -> El {
    button_face(c, key, size, false).child(icon(glyph, size * 4.0 / 7.0).color(c.ink))
}

pub fn picture_button(c: &Colors, key: String, picture: &rune::Pixels, size: f32, active: bool) -> El {
    let side = size * 4.0 / 7.0;
    button_face(c, key, size, active).child(el().w(side).h(side).pixels_fit(picture, rune::SurfaceFit::Fit))
}

pub fn action_button(c: &Colors, key: String, glyph: Option<&'static Icon>, label: &str, size: f32, active: bool) -> El {
    match glyph {
        Some(glyph) => tool_button(c, key, glyph, size, active),
        None => button_face(c, key, size, active).child(text(initials(label)).font(ty::MICRO).color(if active { c.ink } else { c.ink_muted })),
    }
}

fn initials(label: &str) -> String {
    let words: Vec<&str> = label.split_whitespace().collect();
    let letters: String = if words.len() > 1 { words.iter().filter_map(|word| word.chars().next()).take(2).collect() } else { label.chars().take(2).collect() };
    letters.to_uppercase()
}

pub fn icon_button(c: &Colors, key: String, glyph: &'static Icon, size: f32, active: bool) -> El {
    glyph_button(c, key, glyph, size, 16.0, active)
}

fn glyph_button(c: &Colors, key: String, glyph: &'static Icon, size: f32, glyph_size: f32, active: bool) -> El {
    button_face(c, key, size, active).child(icon(glyph, glyph_size).color(if active { c.ink } else { c.ink_muted }))
}

fn button_face(c: &Colors, key: String, size: f32, active: bool) -> El {
    let r = if size >= space::CONTROL { radius::ROW } else { radius::TIP };
    el().key(key)
        .size(size, size)
        .center()
        .radius(r)
        .fill(if active { c.active } else { Color::TRANSPARENT })
        .hover(c.hover)
        .press(c.pressed)
        .press_scale(motion::PRESS_SCALE)
        .cursor(Cursor::Pointer)
        .motion(motion::FAST)
}

pub fn disclosure(c: &Colors, open: bool) -> El {
    icon(if open { &rune_kit::glyphs::CHEVRON_DOWN } else { &rune_kit::glyphs::CARET_RIGHT }, 12.0).color(c.ink_muted).a11y_hidden()
}

pub fn choice_mark(c: &Colors, open: bool) -> El {
    icon(if open { &rune_kit::glyphs::CHEVRON_UP } else { &rune_kit::glyphs::CHEVRON_DOWN }, 12.0).color(c.ink_muted).a11y_hidden()
}

pub fn sort_mark(c: &Colors, ascending: bool) -> El {
    icon(if ascending { &rune_kit::glyphs::CHEVRON_UP } else { &rune_kit::glyphs::CHEVRON_DOWN }, 12.0).color(c.ink).a11y_hidden()
}

pub fn group_label(c: &Colors, title: &str) -> El {
    row().h(space::ROW_H).px(space::ROW_PAD).items_center().child(text(title.to_owned()).font(ty::MICRO).color(c.ink_muted))
}
