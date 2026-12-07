use std::path::PathBuf;

use kelvin_engine::project::user_settings_dir;
use rune::{Color, Cursor, El, FileDialogOptions, GrowthSpec, Key, ScrollSpec, TextEdit, Tx, col, edit_access, el, row, spacer, text, text_input};

use super::super::chrome::caps;
use super::super::keymap::editor::{Editor, Line, keycode_of};
use super::super::keymap::{Keymap, Preset};
use super::super::State;
use crate::theme::{Colors, motion, radius, space, text as ty};

pub const WIDTH: f32 = 860.0;
const ROW_H: f32 = space::ROW_H;
const KEY_W: f32 = 132.0;
const COMMAND_W: f32 = 300.0;
const CAPTURE: &str = "hotkey-capture";
const PAGE_LIST_H: f32 = 340.0;

fn on_page(s: &State) -> bool {
    s.preferences.as_ref().is_some_and(|p| p.hotkeys.is_some())
}

fn editor(s: &mut State) -> Option<&mut Editor> {
    if on_page(s) { s.preferences.as_mut().and_then(|p| p.hotkeys.as_mut()) } else { s.palette.hotkeys.as_mut() }
}

fn current(s: &State) -> Option<&Editor> {
    if on_page(s) { s.preferences.as_ref().and_then(|p| p.hotkeys.as_ref()) } else { s.palette.hotkeys.as_ref() }
}

fn filter_of(s: &mut State) -> &mut TextEdit {
    if on_page(s) {
        return &mut s.preferences.as_mut().and_then(|p| p.hotkeys.as_mut()).expect("the page holds the editor").filter;
    }
    match s.palette.hotkeys.as_mut() {
        Some(e) => &mut e.filter,
        None => &mut s.palette.spare,
    }
}

pub fn open(s: &mut State) {
    s.ui.palette_open = true;
    s.palette.form = None;
    let mut editor = Editor::new();
    editor.translations = s.translations.clone();
    editor.update_shown_items();
    s.palette.hotkeys = Some(editor);
}

fn user_file() -> Option<PathBuf> {
    user_settings_dir().map(|dir| dir.join("user.hotkeys"))
}

fn save(s: &mut State) {
    let Some(file) = user_file() else {
        s.toast("Not saved", "No user settings folder for KiCad's hotkeys.", false);
        return;
    };
    let result = std::fs::create_dir_all(file.parent().unwrap_or(&file)).and_then(|()| editor(s).map_or(Ok(()), |e| e.write(&file)));
    match result {
        Ok(()) => {
            s.palette.hotkeys = None;
            s.ui.palette_open = false;
            s.keymap = Keymap::new(s.keymap.preset);
            s.toast("Hotkeys saved", file.display().to_string(), false);
        }
        Err(error) => s.toast("Not saved", format!("{}: {error}", file.display()), false),
    }
}

fn import(_: &mut State, tx: &mut Tx) {
    let options = FileDialogOptions { title: "Import Hotkeys File:".into(), directory: user_settings_dir(), ..Default::default() }.filter("Hotkey file", &["hotkeys"]);
    tx.open_file(options, |s: &mut State, result, _| match (result, editor(s)) {
        (Ok(Some(path)), Some(e)) => e.import(&path),
        (Err(error), Some(e)) => e.notice = Some(error.to_string()),
        _ => {}
    });
}

fn export(_: &mut State, tx: &mut Tx) {
    let options = FileDialogOptions { title: "Export Hotkeys File:".into(), file_name: Some("user.hotkeys".into()), ..Default::default() }.filter("Hotkey file", &["hotkeys"]);
    tx.save_file(options, |s: &mut State, result, _| {
        let Some(e) = editor(s) else { return };
        match result {
            Ok(Some(path)) => e.notice = Some(match e.write(&path) {
                Ok(()) => format!("Exported to {}.", path.display()),
                Err(error) => format!("{}: {error}", path.display()),
            }),
            Ok(None) => {}
            Err(error) => e.notice = Some(error.to_string()),
        }
    });
}

fn start_capture(s: &mut State, tx: &mut Tx, alternate: bool) {
    let Some(e) = editor(s) else { return };
    let Some(at) = e.selected else { return };
    e.capture = Some((at, alternate));
    e.notice = None;
    tx.focus_when_shown(CAPTURE, false);
}

pub(in crate::shell) fn button(key: &str, label: &str, primary: bool, k: &rune_kit::Kit) -> El {
    super::super::chrome::button(k, key, label, super::super::chrome::Weight::of(primary))
}

pub(super) fn chip(key: &str, label: &str, on: bool, c: &Colors) -> El {
    el().key(key.to_owned())
        .h(28.0)
        .px(crate::theme::step::S2H)
        .center()
        .radius(radius::ROW)
        .fill(if on { c.active } else { Color::TRANSPARENT })
        .hover(c.hover).press(c.pressed)
        .cursor(Cursor::Pointer)
        .focusable(true)
        .role("radio")
        .checked(on)
        .motion(motion::FAST)
        .child(text(label.to_owned()).font(ty::LABEL_STRONG).color(if on { c.ink } else { c.ink_muted }))
}

fn header(s: &State, c: &Colors) -> El {
    let preset = s.keymap.preset;
    let pick = |p: Preset| {
        chip(&format!("preset-{p:?}"), p.name(), preset == p, c).on_press(move |s: &mut State| {
            if s.keymap.preset != p {
                s.keymap = Keymap::new(p);
            }
        })
    };
    row().h(space::DIALOG_HEADER_H)
        .px(space::DIALOG_PAD)
        .gap(8.0)
        .items_center()
        .child(text("Hotkey List").font(ty::BODY_STRONG).color(c.ink))
        .child(spacer())
        .child(row().role("radiogroup").label("Keymap preset").gap(4.0).child(pick(Preset::Kelvin)).child(pick(Preset::KiCad)))
        .child(caps(c, &["Esc".into()]).ml(8.0))
}

fn filter(e: &Editor, c: &Colors) -> El {
    let input = text_input(&e.filter, ty::BODY).color(c.ink)
        .key("hotkey-filter")
        .label("Filter")
        .single_line()
        .autofocus()
        .grow(1.0)
        .placeholder("Type filter text", c.ink_muted)
        .caret(c.accent, c.accent_wash)
        .on_edit(edit_access(filter_of))
        .on_input_change(|s: &mut State, _| {
            if let Some(e) = editor(s) {
                e.update_shown_items();
            }
        })
        .on_input_key(|s: &mut State, ev, tx| match ev.key {
            Key::Enter => {
                start_capture(s, tx, false);
                true
            }
            Key::Down | Key::Up => {
                let Some(e) = editor(s) else { return false };
                step(e, if ev.key == Key::Down { 1 } else { -1 });
                tx.scroll_into_view(row_key(e.selected));
                true
            }
            _ => false,
        });
    row().h(32.0)
        .mx(space::DIALOG_PAD)
        .px(crate::theme::step::S2H)
        .items_center()
        .fill(c.well)
        .radius(radius::ROW)
        .border(0.5, c.edge)
        .focus_within_ring(1.0, -1.0, c.accent)
        .child(input)
}

fn step(e: &mut Editor, delta: isize) {
    let rows: Vec<(usize, usize)> = e.shown.iter().filter_map(|l| if let Line::Hotkey(i, j) = l { Some((*i, *j)) } else { None }).collect();
    if rows.is_empty() {
        return;
    }
    let at = e.selected.and_then(|s| rows.iter().position(|r| *r == s)).map_or(if delta > 0 { 0 } else { rows.len() - 1 }, |p| (p as isize + delta).clamp(0, rows.len() as isize - 1) as usize);
    e.selected = Some(rows[at]);
}

fn row_key(at: Option<(usize, usize)>) -> String {
    at.map_or_else(|| "hk-none".to_owned(), |(i, j)| format!("hk-{i}-{j}"))
}

fn columns_head(c: &Colors) -> El {
    let head = |label: &str| text(label.to_owned()).font(ty::MICRO).color(c.ink_muted);
    row().h(ROW_H)
        .px(24.0)
        .gap(12.0)
        .items_center()
        .child(el().w(COMMAND_W).child(head("Command (double-click to edit)")))
        .child(el().w(KEY_W).child(head("Hotkey")))
        .child(el().w(KEY_W).child(head("Alternate")))
        .child(head("Description"))
}

fn line(s: &State, index: usize) -> El {
    let c = &s.theme.c;
    let Some(e) = current(s) else { return el() };
    match e.shown[index] {
        Line::Section(i) => row().h(ROW_H).px(8.0).items_end().pb(4.0).child(text(e.section_name(i).to_owned()).font(ty::MICRO).color(c.ink_muted)),
        Line::Hotkey(i, j) => {
            let [label, key, alt, description] = e.columns((i, j));
            let on = e.selected == Some((i, j));
            let mono = |t: String| el().w(KEY_W).child(text(t).font(ty::MONO).color(c.ink).max_lines(1).truncate());
            row().key(row_key(Some((i, j))))
                .h(ROW_H)
                .px(8.0)
                .gap(12.0)
                .items_center()
                .radius(radius::SHEET_ROW)
                .fill(if on { c.active } else { Color::TRANSPARENT })
                .hover(c.hover).press(c.pressed)
                .cursor(Cursor::Pointer)
                .role("row")
                .label(label.clone())
                .on_press(move |s: &mut State| {
                    if let Some(e) = editor(s) {
                        e.selected = Some((i, j));
                    }
                })
                .on_double_press_tx(move |s: &mut State, tx| {
                    if let Some(e) = editor(s) {
                        e.selected = Some((i, j));
                    }
                    start_capture(s, tx, false);
                })
                .child(el().w(COMMAND_W).child(text(label).font(ty::BODY).color(c.ink).max_lines(1).truncate()))
                .child(mono(key))
                .child(mono(alt))
                .child(el().grow(1.0).min_w(0.0).child(text(description.clone()).font(ty::LABEL).color(c.ink_muted).max_lines(1).truncate().help_when_truncated(description)))
        }
    }
}

fn list(e: &Editor, room: f32) -> El {
    let count = e.shown.len();
    let version = (e.filter.text.clone(), e.selected);
    let rows = col()
        .key("hotkey-rows")
        .growth(GrowthSpec::default())
        .virtual_rows(
            count,
            ROW_H,
            |s: &State, i| {
                current(s).map_or_else(|| "hk-gone".into(), |e| match e.shown[i] {
                    Line::Section(k) => format!("hs-{k}").into(),
                    Line::Hotkey(k, j) => row_key(Some((k, j))).into(),
                })
            },
            line,
        )
        .virtual_rows_version(version);
    col().key("hotkey-list").px(8.0).h(room).scroll(ScrollSpec { stick_bottom: false }).child(rows)
}

fn row_actions(e: &Editor, t: &crate::theme::Theme) -> El {
    let at = e.selected;
    let act = |key: &str, label: &str, f: fn(&mut Editor, (usize, usize))| {
        button(key, label, false, &t.kit).opacity(if at.is_some() { 1.0 } else { 0.4 }).on_press(move |s: &mut State| {
            if let Some(e) = editor(s)
                && let Some(at) = e.selected
            {
                f(e, at);
            }
        })
    };
    row().gap(crate::theme::step::S1H)
        .w_full()
        .items_center()
        .flex_wrap()
        .child(button("hk-edit", "Edit\u{2026}", false, &t.kit).opacity(if at.is_some() { 1.0 } else { 0.4 }).on_press_tx(|s: &mut State, tx| start_capture(s, tx, false)))
        .child(button("hk-edit-alt", "Edit Alternate\u{2026}", false, &t.kit).opacity(if at.is_some() { 1.0 } else { 0.4 }).on_press_tx(|s: &mut State, tx| start_capture(s, tx, true)))
        .child(act("hk-undo", "Undo Changes", Editor::undo_changes))
        .child(act("hk-clear", "Clear Assigned Hotkey", |e, at| e.clear(at, false)))
        .child(act("hk-clear-alt", "Clear Assigned Alternate", |e, at| e.clear(at, true)))
        .child(act("hk-default", "Restore Defaults", Editor::restore_defaults).help("Restore the default hotkeys of the selected command"))
}

fn prompt(e: &Editor, t: &crate::theme::Theme) -> El {
    let c = &t.c;
    let ((at, alternate), current) = match e.capture {
        Some((at, alternate)) => ((at, alternate), e.columns(at)[if alternate { 2 } else { 1 }].clone()),
        None => return el(),
    };
    let name = e.columns(at)[0].clone();
    let pair = |k: &str, v: String| row().gap(8.0).child(text(k.to_owned()).font(ty::LABEL).color(c.ink_muted)).child(text(v).font(ty::LABEL_STRONG).color(c.ink));
    col().key(CAPTURE)
        .gap(8.0)
        .padding(12.0)
        .radius(radius::ROW)
        .fill(c.well)
        .border(0.5, c.accent)
        .focusable(true)
        .no_focus_ring()
        .role("dialog")
        .label(if alternate { "Set alternate hotkey" } else { "Set hotkey" })
        .on_key(|s: &mut State, ev, tx| {
            let Some(e) = editor(s) else { return false };
            let Some((at, alternate)) = e.capture else { return false };
            if matches!(ev.key, Key::Modifier { .. }) {
                return true;
            }
            e.capture = None;
            if let Some(key) = keycode_of(ev) {
                e.edit_item(at, key, alternate);
            }
            tx.focus("hotkey-filter", false);
            true
        })
        .child(text("Press a new hotkey, or press Esc to cancel\u{2026}").font(ty::BODY).color(c.ink))
        .child(row().gap(24.0).child(pair("Command:", name)).child(pair("Current key:", current)))
        .child(row().child(button("hk-reset-key", "Clear assigned hotkey", false, &t.kit).on_press_tx(|s: &mut State, tx| {
            if let Some(e) = editor(s)
                && let Some((at, alternate)) = e.capture.take()
            {
                e.edit_item(at, 0, alternate);
            }
            tx.focus("hotkey-filter", false);
        })))
}

fn conflict(e: &Editor, t: &crate::theme::Theme) -> Option<El> {
    let c = &t.c;
    let conflict = e.conflict.as_ref()?;
    Some(
        row().key("hotkey-conflict")
            .gap(12.0)
            .padding(12.0)
            .items_center()
            .radius(radius::ROW)
            .fill(c.well)
            .border(0.5, c.warning)
            .role("alertdialog")
            .label("Hotkey conflict")
            .child(text(conflict.message.clone()).font(ty::LABEL).color(c.ink).wrap().grow(1.0).min_w(0.0))
            .child(button("hk-conflict-no", "No", false, &t.kit).on_press(|s: &mut State| {
                if let Some(e) = editor(s) {
                    e.reject_conflict();
                }
            }))
            .child(button("hk-conflict-yes", "Yes", true, &t.kit).on_press(|s: &mut State| {
                if let Some(e) = editor(s) {
                    e.accept_conflict();
                }
            })),
    )
}

fn footer(e: &Editor, t: &crate::theme::Theme) -> El {
    let c = &t.c;
    let notice = e.notice.clone().map(|n| text(n).font(ty::LABEL).color(c.warning).max_lines(2).grow(1.0).min_w(0.0));
    row().h(space::DIALOG_FOOTER_H)
        .px(space::DIALOG_PAD)
        .gap(space::BUTTON_GAP)
        .items_center()
        .border_sides([0.5, 0.0, 0.0, 0.0], c.rule)
        .child(button("hk-undo-all", "Undo All Changes", false, &t.kit).on_press(|s: &mut State| {
            if let Some(e) = editor(s) {
                e.reset_all(false);
            }
        }))
        .child(button("hk-reset-all", "Reset to Defaults", false, &t.kit).on_press(|s: &mut State| {
            if let Some(e) = editor(s) {
                e.reset_all(true);
            }
        }))
        .child(button("hk-import", "Import Hotkeys\u{2026}", false, &t.kit).on_press_tx(import))
        .child(button("hk-export", "Export Hotkeys\u{2026}", false, &t.kit).on_press_tx(export))
        .children(notice)
        .child(spacer())
        .child(button("hk-cancel", "Cancel", false, &t.kit).on_press(|s: &mut State| {
            s.palette.hotkeys = None;
            s.ui.palette_open = false;
        }))
        .child(button("hk-save", "Save", true, &t.kit).on_press(save))
}

fn escape(s: &mut State, ev: &rune::KeyEvent, tx: &mut Tx) -> bool {
    match ev.key {
        Key::Escape if current(s).is_some_and(|e| e.capture.is_some() || e.conflict.is_some()) => {
            if let Some(e) = editor(s) {
                e.capture = None;
                e.conflict = None;
            }
            tx.focus("hotkey-filter", false);
            true
        }
        _ => false,
    }
}

pub fn page(e: &Editor, t: &crate::theme::Theme) -> El {
    let c = &t.c;
    let middle = match (&e.capture, conflict(e, t)) {
        (Some(_), _) => prompt(e, t),
        (None, Some(conflict)) => conflict,
        (None, None) => row_actions(e, t),
    };
    let notice = e.notice.clone().map(|n| text(n).font(ty::LABEL).color(c.warning).max_lines(2).grow(1.0).min_w(0.0));
    let buttons = row().gap(crate::theme::step::S1H).items_center().flex_wrap()
        .child(button("hk-undo-all", "Undo All Changes", false, &t.kit).on_press(|s: &mut State| {
            if let Some(e) = editor(s) {
                e.reset_all(false);
            }
        }))
        .child(button("hk-reset-all", "Reset to Defaults", false, &t.kit).on_press(|s: &mut State| {
            if let Some(e) = editor(s) {
                e.reset_all(true);
            }
        }))
        .child(button("hk-import", "Import Hotkeys\u{2026}", false, &t.kit).on_press_tx(import))
        .child(button("hk-export", "Export Hotkeys\u{2026}", false, &t.kit).on_press_tx(export))
        .children(notice);
    col().key("hotkeys-page")
        .w_full()
        .gap(crate::theme::step::S1H)
        .on_key(escape)
        .child(filter(e, c))
        .child(columns_head(c))
        .child(list(e, PAGE_LIST_H))
        .child(el().px(space::DIALOG_PAD).child(middle))
        .child(el().px(space::DIALOG_PAD).child(buttons))
}

pub fn view(s: &State, e: &Editor, window_h: f32) -> El {
    let c = &s.theme.c;
    let preset_note = match s.keymap.preset {
        Preset::KiCad => "KiCad's hotkeys, kept in KiCad's user.hotkeys. The KiCad keys preset uses them.",
        Preset::Kelvin => "KiCad's hotkeys, kept in KiCad's user.hotkeys. They apply when the KiCad keys preset is on.",
    };
    let room = (window_h * 0.82 - 300.0).clamp(ROW_H * 6.0, 560.0);
    let middle = match (&e.capture, conflict(e, &s.theme)) {
        (Some(_), _) => prompt(e, &s.theme),
        (None, Some(conflict)) => conflict,
        (None, None) => row_actions(e, &s.theme),
    };
    col().key("hotkeys")
        .w_full()
        .on_key(escape)
        .child(header(s, c))
        .child(el().px(space::DIALOG_PAD).pb(8.0).child(text(preset_note).font(ty::LABEL).color(c.ink_muted)))
        .child(filter(e, c))
        .child(columns_head(c).mt(crate::theme::step::S1H))
        .child(list(e, room))
        .child(el().px(space::DIALOG_PAD).py(8.0).border_sides([0.5, 0.0, 0.0, 0.0], c.rule).child(middle))
        .child(footer(e, &s.theme))
}

pub fn scene(s: &mut State) {
    open(s);
    if let Some(e) = editor(s) {
        e.filter = TextEdit::new("zoom");
        e.update_shown_items();
        e.selected = e.shown.iter().find_map(|l| if let Line::Hotkey(i, j) = l { Some((*i, *j)) } else { None });
    }
}

pub fn scene_conflict(s: &mut State) {
    scene(s);
    if let Some(e) = editor(s)
        && let Some(at) = e.selected
    {
        e.edit_item(at, kelvin_engine::action::hotkeys_basic::key_code_from_key_name("Ctrl+S"), false);
    }
}

pub fn scene_capture(s: &mut State) {
    scene(s);
    if let Some(e) = editor(s) {
        e.capture = e.selected.map(|at| (at, false));
    }
}

pub fn scene_changed(s: &mut State) {
    scene(s);
    if let Some(e) = editor(s)
        && let Some(at) = e.selected
    {
        e.edit_item(at, kelvin_engine::action::hotkeys_basic::key_code_from_key_name("Shift+F9"), false);
    }
}
