// Port of KiCad 10.0.8 pcbnew/dialogs/dialog_plot.cpp (the layer list of DIALOG_PLOT, m_layerCheckListBox, with its Select all and Deselect all buttons): a field that holds a tick for each of its picks.

use rune::{Color, Cursor, El, col, el, icon, row, text};
use rune_kit::glyphs;

use super::super::State;
use super::form::{Field, Input, changed};
use crate::theme::{Colors, motion, radius, text as ty};

const ITEM_W: f32 = 148.0;

fn quick(key: String, label: &'static str, on: bool, c: &Colors) -> El {
    el().key(key)
        .h(24.0)
        .px(10.0)
        .center()
        .radius(radius::ROW)
        .fill(if on { c.active } else { Color::TRANSPARENT })
        .border(0.5, if on { c.edge } else { c.rule })
        .hover(c.hover)
        .press(c.active)
        .cursor(Cursor::Pointer)
        .focusable(true)
        .role("button")
        .motion(motion::FAST)
        .child(text(label).font(ty::LABEL_STRONG).color(if on { c.ink } else { c.ink_muted }))
}

fn item(key: String, label: &str, swatch: Option<Color>, on: bool, c: &Colors) -> El {
    let mark = el()
        .size(16.0, 16.0)
        .center()
        .radius(radius::KEYCAP)
        .border(1.0, if on { c.accent } else { c.edge })
        .fill(if on { c.accent } else { Color::TRANSPARENT })
        .motion(motion::FAST)
        .children(on.then(|| icon(&glyphs::CHECK_SMALL, 12.0).color(c.accent_ink)));
    row().key(key)
        .w(ITEM_W)
        .h(28.0)
        .px(6.0)
        .gap(8.0)
        .items_center()
        .radius(radius::ROW)
        .hover(c.hover)
        .press(c.active)
        .cursor(Cursor::Pointer)
        .focusable(true)
        .role("checkbox")
        .checked(on)
        .label(label.to_owned())
        .motion(motion::FAST)
        .child(mark)
        .child(el().size(8.0, 8.0).radius(4.0).fill(swatch.unwrap_or(Color::TRANSPARENT)))
        .child(text(label.to_owned()).font(ty::LABEL).color(if on { c.ink } else { c.ink_muted }))
}

fn set_all(s: &mut State, index: usize, name: &'static str, on: impl Fn(&str) -> bool) {
    if let Some(form) = s.palette.form.as_mut() {
        let field = &mut form.fields[index];
        if let Input::Many(ticked) = &mut field.input {
            for (tick, pick) in ticked.iter_mut().zip(&field.picks) {
                *tick = on(&pick.value);
            }
        }
    }
    changed(s, name);
}

pub fn many_field(field: &Field, index: usize, ticked: &[bool], c: &Colors) -> El {
    let name = field.def.name;
    let count = ticked.iter().filter(|on| **on).count();
    let has_copper = field.picks.iter().any(|pick| pick.value.ends_with(".Cu"));
    let all = count == ticked.len() && count > 0;
    let none = count == 0;
    let copper_only = has_copper && count > 0 && field.picks.iter().zip(ticked).all(|(pick, on)| *on == pick.value.ends_with(".Cu"));
    let quick_row = row()
        .gap(6.0)
        .items_center()
        .child(quick(format!("arg-{name}-all"), "All", all, c).on_press(move |s: &mut State| set_all(s, index, name, |_| true)))
        .children(has_copper.then(|| quick(format!("arg-{name}-copper"), "Copper", copper_only, c).on_press(move |s: &mut State| set_all(s, index, name, |value| value.ends_with(".Cu")))))
        .child(quick(format!("arg-{name}-none"), "None", none, c).on_press(move |s: &mut State| set_all(s, index, name, |_| false)))
        .child(el().grow(1.0))
        .child(text(format!("{count} of {}", ticked.len())).font(ty::FIGURE).color(if none { c.warning } else { c.ink_muted }));
    let items = field.picks.iter().zip(ticked).enumerate().map(|(i, (pick, on))| {
        item(format!("arg-{name}-{i}"), &pick.label, pick.color, *on, c).on_press(move |s: &mut State| {
            if let Some(Input::Many(ticked)) = s.palette.form.as_mut().map(|f| &mut f.fields[index].input) {
                ticked[i] = !ticked[i];
            }
            changed(s, name);
        })
    });
    col().role("group").label(field.label).gap(8.0).w_full().child(quick_row).child(row().flex_wrap().gap(2.0).children(items))
}
