// Port of KiCad 10.0.8 eeschema/symbol_edit_frame.cpp (the unit and body style choices of the toolbar) and
// eeschema/lib_symbol.cpp (GetUnitDisplayName, GetBodyStyleDescription).

use rune::{Cursor, El, col, el, icon, row, text};
use rune_kit::glyphs;

use crate::shell::chrome::surface;
use crate::shell::State;
use crate::theme::{radius, space, text as ty};

fn stepper(s: &State, key: &'static str, label: String, count: i32, shown: i32, help: &'static str, keys: [&'static str; 2], step: fn(&mut State, i32)) -> El {
    let c = &s.theme.c;
    let arrow = |key: String, turn: f32, by: i32, key_name: &'static str| {
        let chevron = icon(&glyphs::CHEVRON_DOWN, 14.0).color(c.ink_muted).rotate(turn);
        el().key(key)
            .size(space::CONTROL, space::CONTROL)
            .center()
            .radius(radius::ROW)
            .cursor(Cursor::Pointer)
            .hover(c.hover)
            .help(help)
            .help_keys([key_name])
            .on_press(move |s: &mut State| step(s, by))
            .child(chevron)
    };
    row().key(key)
        .h(space::CONTROL)
        .items_center()
        .child(arrow(format!("{key}-prev"), std::f32::consts::FRAC_PI_2, -1, keys[0]))
        .child(el().grow(1.0).min_w(0.0).child(text(label).font(ty::LABEL).color(c.ink).truncate()))
        .child(text(format!("{shown} of {count}")).font(ty::FIGURE).color(c.ink_muted))
        .child(arrow(format!("{key}-next"), -std::f32::consts::FRAC_PI_2, 1, keys[1]))
}

/// The open symbol: its name and kind, its description, its pins, and the unit and body style that the canvas shows.
pub(super) fn card(s: &State) -> El {
    let c = &s.theme.c;
    let editor = &s.symbol_editor;
    let lib_id = editor.open.as_deref().unwrap_or_default();
    let name = lib_id.split_once(':').map_or(lib_id, |(_, name)| name);
    let kind = [(!editor.parent.is_empty()).then(|| format!("derived from {}", editor.parent)), editor.power.map(str::to_owned)].into_iter().flatten().collect::<Vec<_>>().join(" \u{b7} ");
    let title = row()
        .gap(8.0)
        .items_center()
        .child(el().grow(1.0).min_w(0.0).child(text(name.to_owned()).font(ty::LABEL_STRONG).color(c.ink).truncate()))
        .children(editor.edited.then(|| text("Edited").font(ty::LABEL).color(c.ink_muted).help("The library holds changes").help_keys(s.keymap.caps(crate::shell::keymap::Action::Save))));
    let pins = format!("{} {}", editor.pins, if editor.pins == 1 { "pin" } else { "pins" });
    let shown = [(!kind.is_empty()).then_some(kind), Some(pins)].into_iter().flatten().collect::<Vec<_>>().join(" \u{b7} ");
    let view = &editor.view;
    let unit = match view.unit_display_names.get(&editor.unit) {
        Some(name) => name.clone(),
        None => format!("Unit {}", view.unit_display_name(editor.unit)),
    };
    let strip = [
        (editor.units > 1).then(|| stepper(s, "sym-unit", unit, editor.units, editor.unit, "Show another unit", ["PageUp", "PageDown"], State::step_symbol_unit)),
        (editor.body_styles > 1).then(|| stepper(s, "sym-body", view.body_style_description(editor.body_style), editor.body_styles, editor.body_style, "Show another body style", ["", ""], State::step_symbol_body_style)),
    ];
    let card = col().key("sym-info").gap(2.0).px(12.0).py(8.0).child(title);
    let card = if editor.description.is_empty() {
        card
    } else {
        card.child(text(editor.description.clone()).font(ty::LABEL).color(c.ink_muted).truncate().help(editor.description.clone()))
    };
    let card = card.child(text(shown).font(ty::FIGURE).color(c.ink_muted));
    let card = strip.into_iter().flatten().fold(card, |card, stepper| card.child(stepper));
    let card = surface(c).w(super::WIDTH).clip_rounded(radius::PANEL).child(card);
    el().pin(None, Some(space::EDGE + space::CONTROL + 8.0), Some(space::EDGE), None).child(card)
}
