// Port of KiCad 10.0.8 cvpcb/cvpcb_mainframe.cpp (the three panes of CVPCB_MAINFRAME::ReCreateHToolbar and the status bar) in Kelvin's look.

use std::borrow::Cow;

use rune::{Color, Cursor, El, GrowthSpec, Key, KeyEvent, ScrollSpec, Tx, col, el, row, spacer, text};
use rune_kit::{Button, ButtonVariant, ControlSize, TextInput};

use super::{Ask, Assign, TITLE};
use crate::shell::State;
use crate::shell::PREVIEW;
use crate::shell::chrome::{caps, group_label};
use crate::theme::{Colors, motion, radius, space, text as ty};
use kelvin_app::canvas::CANVAS_MARK;

const WIDTH: f32 = 1240.0;
const HEIGHT: f32 = 760.0;
const HEADER_H: f32 = 48.0;
const TOOLBAR_H: f32 = 52.0;
const FOOTER_H: f32 = 56.0;
const ROW_H: f32 = 28.0;
const LIBRARY_W: f32 = 220.0;
const SYMBOLS_W: f32 = 470.0;
const PREVIEW_H: f32 = 200.0;
const REFERENCE_W: f32 = 64.0;
const VALUE_W: f32 = 116.0;

fn assign(s: &State) -> Option<&Assign> {
    s.assign.as_deref()
}

fn pill(c: &Colors, key: &str, label: &str, on: bool, press: impl Fn(&mut State) + 'static) -> El {
    el().key(format!("fp-pill-{key}"))
        .h(28.0)
        .px(12.0)
        .items_center()
        .radius(radius::ROW)
        .cursor(Cursor::Pointer)
        .hover(c.hover)
        .motion(motion::FAST)
        .fill(if on { c.accent_wash } else { Color::TRANSPARENT })
        .role("button")
        .checked(on)
        .label(label.to_owned())
        .on_press(move |s: &mut State| press(s))
        .child(text(label.to_owned()).font(if on { ty::LABEL_STRONG } else { ty::LABEL }).color(if on { c.ink } else { c.ink_muted }))
}

fn button(a: &Assign, key: &'static str, title: &'static str, enabled: bool, press: fn(&mut State)) -> El {
    Button::new(title).variant(ButtonVariant::Outline).control_size(ControlSize::Small).disabled(!enabled).on_press(press).build(&a.kit).key(key)
}

fn move_cursor(s: &mut State, down: bool, symbols: bool) {
    let Some(a) = assign(s) else { return };
    if symbols {
        let next = if down { a.cursor + 1 } else { a.cursor.saturating_sub(1) };
        if next < a.model.netlist.components.len() {
            s.fp_select(next);
        }
    } else {
        let next = if down { a.chosen + 1 } else { a.chosen.saturating_sub(1) };
        if next < a.candidates.len() {
            s.fp_choose(next);
        }
    }
}

fn list_keys(s: &mut State, ev: &KeyEvent, tx: &mut Tx, symbols: bool) -> bool {
    match ev.key {
        Key::Down | Key::Up => move_cursor(s, ev.key == Key::Down, symbols),
        Key::Enter => s.fp_assign(),
        Key::Delete => s.fp_delete(),
        Key::Command('s') => {
            s.fp_save(false);
        }
        Key::Command('z') => s.fp_undo(ev.mods.shift),
        _ => return false,
    }
    tx.instant();
    true
}

pub fn symbol_row_key(a: &Assign, index: usize) -> String {
    format!("fp-symbol-{index}-{}", a.model.netlist.components.get(index).map_or("", |component| component.reference.as_str()))
}

pub fn candidate_row_key(a: &Assign, index: usize) -> String {
    format!("fp-candidate-{index}-{}", a.candidates.get(index).map_or("", |row| row.id.as_str()))
}

fn symbol_line_key(s: &State, index: usize) -> Cow<'_, str> {
    assign(s).map_or(Cow::Borrowed(""), |a| Cow::Owned(symbol_row_key(a, index)))
}

fn symbol_line(s: &State, index: usize) -> El {
    let (Some(a), c) = (assign(s), &s.theme.c) else { return el() };
    let Some(component) = a.model.netlist.components.get(index) else { return el() };
    let on = index == a.cursor;
    let footprint = component.fpid.format();
    let missing = !footprint.is_empty() && a.missing(index);
    let (shown, ink) = if footprint.is_empty() { ("not assigned".to_owned(), c.ink_muted.alpha(0.7)) } else if missing { (footprint, c.error) } else { (footprint, c.ink_muted) };
    let changed = a.original.get(index).is_some_and(|original| *original != component.fpid.format());
    row().h(ROW_H)
        .px(12.0)
        .gap(8.0)
        .items_center()
        .radius(radius::ROW)
        .fill(if on { c.accent_wash } else { Color::TRANSPARENT })
        .cursor(Cursor::Pointer)
        .focusable(true)
        .role("row")
        .checked(on)
        .label(format!("{} {} {}", component.reference, component.value, shown))
        .on_key(|s: &mut State, ev: &KeyEvent, tx: &mut Tx| list_keys(s, ev, tx, true))
        .on_press(move |s: &mut State| s.fp_select(index))
        .child(text(component.reference.clone()).font(ty::LABEL_STRONG).color(c.ink).w(REFERENCE_W).shrink().truncate())
        .child(text(component.value.clone()).font(ty::LABEL).color(c.ink).w(VALUE_W).shrink().truncate())
        .child(text(shown).font(if changed { ty::LABEL_STRONG } else { ty::LABEL }).color(ink).truncate().min_w(0.0).grow(1.0))
}

fn candidate_line_key(s: &State, index: usize) -> Cow<'_, str> {
    assign(s).map_or(Cow::Borrowed(""), |a| Cow::Owned(candidate_row_key(a, index)))
}

fn candidate_line(s: &State, index: usize) -> El {
    let (Some(a), c) = (assign(s), &s.theme.c) else { return el() };
    let Some(candidate) = a.candidates.get(index) else { return el() };
    let on = index == a.chosen;
    row().h(ROW_H)
        .px(12.0)
        .gap(8.0)
        .items_center()
        .radius(radius::ROW)
        .fill(if on { c.accent_wash } else { Color::TRANSPARENT })
        .cursor(Cursor::Pointer)
        .focusable(true)
        .role("row")
        .checked(on)
        .label(candidate.id.clone())
        .on_key(|s: &mut State, ev: &KeyEvent, tx: &mut Tx| list_keys(s, ev, tx, false))
        .on_press(move |s: &mut State| s.fp_choose(index))
        .child(text(candidate.name.clone()).font(if on { ty::LABEL_STRONG } else { ty::LABEL }).color(c.ink).truncate().min_w(0.0).grow(1.0))
        .child(text(candidate.library.clone()).font(ty::LABEL).color(c.ink_muted).w(150.0).shrink().truncate())
        .child(text(candidate.pads.to_string()).font(ty::FIGURE).color(c.ink_muted).w(28.0).shrink())
}

fn library_line(s: &State, a: &Assign, index: usize) -> El {
    let c = &s.theme.c;
    let (name, count) = &a.libraries[index];
    let on = a.library == *name;
    let pick = name.clone();
    row().key(format!("fp-library-{name}"))
        .h(ROW_H)
        .px(12.0)
        .gap(8.0)
        .items_center()
        .radius(radius::ROW)
        .fill(if on { c.accent_wash } else { Color::TRANSPARENT })
        .cursor(Cursor::Pointer)
        .hover(c.hover)
        .role("row")
        .checked(on)
        .label(format!("Library {name}"))
        .on_press(move |s: &mut State| s.fp_pick_library(&pick))
        .child(text(name.clone()).font(if on { ty::LABEL_STRONG } else { ty::LABEL }).color(c.ink).truncate().min_w(0.0).grow(1.0))
        .child(text(count.to_string()).font(ty::FIGURE).color(c.ink_muted))
}

fn libraries(s: &State, a: &Assign) -> El {
    let c = &s.theme.c;
    let rows = (0..a.libraries.len()).map(|index| library_line(s, a, index));
    col().w(LIBRARY_W)
        .shrink()
        .border_sides([0.0, 0.0, 0.0, 0.5], c.rule)
        .child(group_label(c, "Libraries"))
        .child(col().grow(1.0).min_h(0.0).px(4.0).scroll(ScrollSpec { stick_bottom: false }).children(rows))
}

fn symbols(s: &State, a: &Assign) -> El {
    let c = &s.theme.c;
    let rows = col().key("fp-symbol-rows").growth(GrowthSpec::default()).virtual_rows(a.model.netlist.components.len(), ROW_H, symbol_line_key, symbol_line);
    col().w(SYMBOLS_W)
        .shrink()
        .border_sides([0.0, 0.0, 0.0, 0.5], c.rule)
        .child(group_label(c, &format!("Symbols \u{b7} {} without a footprint", a.unassigned())))
        .child(col().grow(1.0).min_h(0.0).px(4.0).scroll(ScrollSpec { stick_bottom: false }).child(rows))
}

fn preview(s: &State, a: &Assign) -> El {
    let c = &s.theme.c;
    let chosen = a.candidates.get(a.chosen);
    let well = el().key("fp-preview").h(PREVIEW_H).grow(1.0).radius(radius::ROW).fill(c.well).clip_rounded(radius::ROW).children(a.drawn.then(|| rune::effect(CANVAS_MARK + PREVIEW as u32).w_full().h_full()));
    let caption = chosen.map(|row| {
        col().gap(2.0).child(text(row.id.clone()).font(ty::LABEL_STRONG).color(c.ink).truncate()).children((!row.description.is_empty()).then(|| text(row.description.clone()).font(ty::LABEL).color(c.ink_muted).truncate()))
    });
    col().key("fp-preview-pane").px(12.0).py(8.0).gap(8.0).border_sides([0.5, 0.0, 0.0, 0.0], c.rule).child(row().child(well)).children(caption)
}

fn footprints(s: &State, a: &Assign) -> El {
    let c = &s.theme.c;
    let rows = col().key("fp-candidate-rows").growth(GrowthSpec::default()).virtual_rows(a.candidates.len(), ROW_H, candidate_line_key, candidate_line);
    let note = (a.total > a.candidates.len()).then(|| text(format!("The first {} of {} footprints are listed; narrow the search.", a.candidates.len(), a.total)).font(ty::LABEL).color(c.ink_muted));
    col().grow(1.0)
        .min_w(0.0)
        .child(group_label(c, "Footprints"))
        .child(col().px(12.0).pb(4.0).child(text(a.status.clone()).font(ty::LABEL).color(c.ink_muted).wrap()))
        .child(col().grow(1.0).min_h(0.0).px(4.0).scroll(ScrollSpec { stick_bottom: false }).child(rows))
        .children(note.map(|note| col().px(12.0).py(4.0).child(note)))
        .child(preview(s, a))
}

fn toolbar(s: &State, a: &Assign) -> El {
    let c = &s.theme.c;
    let search = TextInput::new(&a.search)
        .width(Some(260.0))
        .label("Search footprints")
        .placeholder("Search footprints")
        .text_style(ty::LABEL)
        .height(28.0)
        .on_edit(|s: &mut State| &mut s.assign.as_mut().expect("the tool is open while its input shows").search)
        .on_change(|s: &mut State, _| s.fp_refresh(false))
        .on_key(|s: &mut State, ev: &KeyEvent, tx: &mut Tx| match ev.key {
            Key::Down | Key::Up | Key::Enter | Key::Command(_) => list_keys(s, ev, tx, false),
            _ => false,
        })
        .build(&a.kit)
        .key("fp-search")
        .autofocus();
    row().h(TOOLBAR_H)
        .px(16.0)
        .gap(6.0)
        .items_center()
        .border_sides([0.0, 0.0, 0.5, 0.0], c.rule)
        .child(button(a, "fp-assign", "Assign", !a.candidates.is_empty() && a.loading.is_none(), |s| s.fp_assign()))
        .child(button(a, "fp-auto", "Auto Assign", a.loading.is_none(), |s| s.fp_auto()))
        .child(button(a, "fp-delete", "Delete Assignment", true, |s| s.fp_delete()))
        .child(button(a, "fp-delete-all", "Delete All", true, |s| s.fp_ask_delete_all()))
        .child(button(a, "fp-previous", "Previous Unassigned", a.unassigned() > 0, |s| s.fp_step_unassigned(false)))
        .child(button(a, "fp-next", "Next Unassigned", a.unassigned() > 0, |s| s.fp_step_unassigned(true)))
        .child(spacer())
        .child(pill(c, "filters", "Symbol filters", a.filters.by_footprint_filters, |s| s.fp_toggle_filter(0)))
        .child(pill(c, "pins", "Pin count", a.filters.by_pin_count, |s| s.fp_toggle_filter(1)))
        .child(pill(c, "library", "Library", a.filters.by_library, |s| s.fp_toggle_filter(2)))
        .child(search)
}

fn footer(s: &State, a: &Assign) -> El {
    let c = &s.theme.c;
    let line = match (a.ask, &a.message) {
        (Some(Ask::DeleteAll), _) => "Delete all associations?".to_owned(),
        (Some(Ask::Discard), _) => format!("Discard {} changed assignments?", a.changes()),
        (None, Some(message)) => message.clone(),
        (None, None) => format!("{} symbols, {} changed", a.model.netlist.components.len(), a.changes()),
    };
    let buttons = match a.ask {
        Some(Ask::DeleteAll) => vec![
            Button::new("Keep").variant(ButtonVariant::Outline).on_press(|s: &mut State| s.fp_keep_editing()).build(&a.kit).key("fp-keep"),
            Button::new("Delete All").variant(ButtonVariant::Submit).on_press(|s: &mut State| s.fp_delete_all()).build(&a.kit).key("fp-confirm-delete-all"),
        ],
        Some(Ask::Discard) => vec![
            Button::new("Keep Editing").variant(ButtonVariant::Outline).on_press(|s: &mut State| s.fp_keep_editing()).build(&a.kit).key("fp-keep"),
            Button::new("Discard").variant(ButtonVariant::Submit).on_press(|s: &mut State| s.fp_discard()).build(&a.kit).key("fp-discard"),
        ],
        None => vec![
            Button::new("Undo").variant(ButtonVariant::Outline).disabled(!a.model.can_undo()).on_press(|s: &mut State| s.fp_undo(false)).build(&a.kit).key("fp-undo"),
            Button::new("Redo").variant(ButtonVariant::Outline).disabled(!a.model.can_redo()).on_press(|s: &mut State| s.fp_undo(true)).build(&a.kit).key("fp-redo"),
            Button::new("Save to Schematic").variant(ButtonVariant::Outline).on_press(|s: &mut State| {
                s.fp_save(false);
            }).build(&a.kit).key("fp-save"),
            Button::new("Save to Schematic and File").variant(ButtonVariant::Outline).on_press(|s: &mut State| {
                s.fp_save(true);
            }).build(&a.kit).key("fp-save-file"),
            Button::new("Cancel").variant(ButtonVariant::Outline).on_press(|s: &mut State| s.fp_close()).build(&a.kit).key("fp-cancel"),
            Button::new("OK").variant(ButtonVariant::Submit).on_press(|s: &mut State| s.fp_save_and_close()).build(&a.kit).key("fp-ok"),
        ],
    };
    row().h(FOOTER_H)
        .px(16.0)
        .gap(8.0)
        .items_center()
        .border_sides([0.5, 0.0, 0.0, 0.0], c.rule)
        .child(text(line).font(ty::LABEL).color(c.ink_muted).truncate().min_w(0.0).shrink())
        .child(spacer())
        .children(buttons)
}

pub fn view(s: &State, window: [f32; 2]) -> El {
    let c = &s.theme.c;
    let Some(a) = assign(s) else { return el() };
    let w = WIDTH.min(window[0] - 2.0 * space::EDGE);
    let h = HEIGHT.min(window[1] - 2.0 * space::EDGE);
    let title = row().h(HEADER_H).px(16.0).gap(16.0).items_center().child(text(TITLE).font(ty::BODY_STRONG).color(c.ink)).child(spacer()).child(caps(c, &["Esc".into()]));
    let sheet = col()
        .key("footprint-assignment")
        .w(w)
        .h(h)
        .fill(c.raised)
        .radius(radius::SHEET)
        .border(0.5, c.edge)
        .shadow(24.0, 64.0, c.shadow)
        .clip_rounded(radius::SHEET)
        .role("dialog")
        .label(TITLE)
        .child(title)
        .child(toolbar(s, a))
        .child(row().grow(1.0).min_h(0.0).child(libraries(s, a)).child(symbols(s, a)).child(footprints(s, a)))
        .child(footer(s, a));
    el().key("footprint-assignment-scrim")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .fill(c.scrim)
        .modal_tx(false, |s: &mut State, tx| {
            tx.instant();
            s.fp_close();
        })
        .center()
        .child(sheet)
}
