// Port of KiCad 10.0.8 eeschema/dialogs/panel_sym_lib_table_base.cpp and common/libraries/lib_table_grid_data_model.cpp (GetColLabelValue): the two tabs, the grid, the buttons and the path substitutions in Kelvin's look.

use std::borrow::Cow;

use rune::{Color, Cursor, El, FileDialogOptions, GrowthSpec, ScrollSpec, Tx, col, el, row, spacer, text};
use rune_kit::{Button, ButtonVariant, Checkbox, ControlSize, TextInput};

use super::{DESCRIPTION, FORMAT, LibraryTables, NICKNAME, OPTIONS, TableKind, URI, edit_of, filter_of};
use crate::shell::State;
use crate::shell::chrome::{caps, group_label};
use crate::theme::{Colors, motion, radius, space, text as ty};

const WIDTH: f32 = 1240.0;
const HEIGHT: f32 = 760.0;
const HEADER_H: f32 = space::DIALOG_HEADER_H;
const FOOTER_H: f32 = space::DIALOG_FOOTER_H;
const TABS_H: f32 = 52.0;
const GRID_HEAD_H: f32 = 30.0;
const ROW_H: f32 = 36.0;
const SUBS_H: f32 = 104.0;
const SELECT_W: f32 = 36.0;
const FLAG_W: f32 = 56.0;
const COLUMNS: [(usize, &str, f32); 4] = [(NICKNAME, "Nickname", 190.0), (FORMAT, "Library Format", 130.0), (OPTIONS, "Options", 150.0), (DESCRIPTION, "Description", 230.0)];

fn tab(p: &LibraryTables, c: &Colors, index: usize, title: &str) -> El {
    let on = index == p.tab;
    row().key(format!("library-tab-{index}"))
        .h(32.0)
        .px(14.0)
        .items_center()
        .radius(radius::ROW)
        .fill(if on { c.accent_wash } else { Color::TRANSPARENT })
        .hover(c.hover).press(c.pressed)
        .cursor(Cursor::Pointer)
        .focusable(true)
        .role("tab")
        .checked(on)
        .label(title)
        .motion(motion::FAST)
        .child(text(title).font(if on { ty::LABEL_STRONG } else { ty::LABEL }).color(if on { c.ink } else { c.ink_muted }))
        .on_press_tx(move |s: &mut State, tx| {
            tx.instant();
            s.library_tables_tab(index);
        })
}

fn tool(p: &LibraryTables, key: &'static str, title: &'static str, enabled: bool, press: fn(&mut State)) -> El {
    Button::new(title).variant(ButtonVariant::Neutral).control_size(ControlSize::Regular).disabled(!enabled).on_press(press).build(&p.kit).key(key)
}

fn toolbar(p: &LibraryTables, c: &Colors) -> El {
    let rows = p.side().map_or(0, |side| side.entries.len());
    let has_table = p.side().is_some();
    let row_ok = p.selected.is_some_and(|row| row < rows);
    let movable = row_ok && p.filter.text.trim().is_empty();
    let is_table = row_ok && p.selected.and_then(|row| p.side()?.entries.get(row)).is_some_and(|entry| entry.cells[FORMAT].text.trim() == kelvin_engine::library::TABLE_ROW_TYPE);
    row().h(TABS_H)
        .px(16.0)
        .gap(8.0)
        .items_center()
        .border_sides([0.0, 0.0, 0.5, 0.0], c.rule)
        .child(tab(p, c, 0, "Global Libraries"))
        .child(tab(p, c, 1, "Project Specific Libraries"))
        .children(p.nested.iter().enumerate().map(|(at, title)| tab(p, c, at + 2, title)))
        .child(spacer())
        .child(TextInput::new(&p.filter).width(Some(220.0)).label("Filter libraries").placeholder("Filter libraries").text_style(ty::LABEL).height(28.0).on_edit(filter_of).build(&p.kit).key("library-filter"))
        .child(Button::new("Add Existing").variant(ButtonVariant::Neutral).control_size(ControlSize::Regular).disabled(!has_table).on_press_tx(add_existing).build(&p.kit).key("library-add-existing"))
        .child(tool(p, "library-add", "Add Row", has_table, |s| s.library_tables_add()))
        .child(tool(p, "library-up", "Move Up", movable && p.selected != Some(0), |s| s.library_tables_move(true)))
        .child(tool(p, "library-down", "Move Down", movable && p.selected.is_some_and(|row| row + 1 < rows), |s| s.library_tables_move(false)))
        .child(tool(p, "library-open-table", "Open Table", is_table, |s| s.library_tables_open_table()))
        .child(tool(p, "library-options", "Edit Options", row_ok && !is_table, |s| s.library_tables_edit_options()))
        .child(tool(p, "library-remove", "Remove", row_ok, |s| s.library_tables_remove()))
}

fn add_existing(s: &mut State, tx: &mut Tx) {
    let Some(p) = s.library_tables.as_ref() else { return };
    let title = if p.kind == TableKind::DesignBlock { "Select KiCad Library" } else { "Add Existing Library" };
    let options = FileDialogOptions { title: title.into(), directory: None, ..Default::default() };
    if p.kind == TableKind::Symbol {
        tx.open_file(options.filter("KiCad symbol libraries", &["kicad_sym"]).filter("Legacy symbol libraries", &["lib"]), answer);
    } else {
        tx.open_folder(options, answer);
    }
}

fn answer(s: &mut State, result: rune::FileDialogResult, _: &mut Tx) {
    if let Ok(Some(path)) = result {
        s.library_tables_add_existing(&path);
    }
}

fn head_cell(c: &Colors, title: &'static str, width: Option<f32>) -> El {
    let cell = row().items_center().px(8.0).child(text(title).font(ty::MICRO).color(c.ink_muted));
    match width {
        Some(width) => cell.w(width).shrink(),
        None => cell.grow(1.0).min_w(0.0),
    }
}

fn grid_head(c: &Colors) -> El {
    let mut head = row().h(GRID_HEAD_H).px(12.0).items_center().border_sides([0.0, 0.0, 0.5, 0.0], c.rule).child(el().w(SELECT_W).shrink());
    head = head.child(head_cell(c, "Enable", Some(FLAG_W))).child(head_cell(c, "Show", Some(FLAG_W))).child(head_cell(c, "Nickname", Some(COLUMNS[0].2))).child(head_cell(c, "Library Path", None));
    for (_, title, width) in &COLUMNS[1..] {
        head = head.child(head_cell(c, title, Some(*width)));
    }
    head
}

fn cell(p: &LibraryTables, tab: usize, row_index: usize, column: usize, width: Option<f32>) -> El {
    let Some(entry) = p.sides[tab].as_ref().and_then(|side| side.entries.get(row_index)) else { return el() };
    let invalid = column == NICKNAME && p.invalid == Some((tab, row_index));
    let input = TextInput::new(&entry.cells[column])
        .invalid(invalid)
        .placeholder(if invalid { "Nickname required" } else { "" })
        .width(None)
        .label("Value")
        .text_style(ty::LABEL)
        .height(28.0)
        .on_edit(move |s: &mut State| edit_of(s, row_index, column))
        .on_change(move |s: &mut State, _| s.library_tables_select(row_index))
        .build(&p.kit)
        .key(format!("library-cell-{tab}-{row_index}-{column}"));
    match width {
        Some(width) => row().w(width).shrink().px(4.0).child(input.grow(1.0).min_w(0.0)),
        None => row().grow(1.0).min_w(0.0).px(4.0).child(input.grow(1.0).min_w(0.0)),
    }
}

fn flag(p: &LibraryTables, row_index: usize, visible: bool, on: bool) -> El {
    let name = if visible { "library-show" } else { "library-enable" };
    let check = Checkbox::new(on).on_toggle(move |s: &mut State| s.library_tables_toggle(row_index, visible)).build(&p.kit).key(format!("{name}-{row_index}")).label(if visible { "Show" } else { "Enable" });
    row().w(FLAG_W).shrink().px(8.0).items_center().child(check)
}

fn entry_at(p: &LibraryTables, position: usize) -> usize {
    if p.filter.text.trim().is_empty() { position } else { p.shown().get(position).copied().unwrap_or(usize::MAX) }
}

fn line_key(s: &State, position: usize) -> Cow<'_, str> {
    let Some(p) = s.library_tables.as_ref() else { return Cow::Borrowed("") };
    Cow::Owned(format!("library-row-{}-{}", p.tab, entry_at(p, position)))
}

fn line(s: &State, position: usize) -> El {
    let Some(p) = s.library_tables.as_ref() else { return el() };
    let index = entry_at(p, position);
    let c = &s.theme.c;
    let Some(entry) = p.side().and_then(|side| side.entries.get(index)) else { return el() };
    let on = p.selected == Some(index);
    let marker = row().key(format!("library-select-{index}")).w(SELECT_W).shrink().h(ROW_H).items_center().justify_center().cursor(Cursor::Pointer).focusable(true).role("row").checked(on).label("Select row").on_press(move |s: &mut State| s.library_tables_select(index)).child(text((index + 1).to_string()).font(ty::MONO).color(if on { c.ink } else { c.ink_muted }));
    let mut line = row().h(ROW_H).px(12.0).items_center().fill(crate::shell::chrome::stripe(s, position, if on { c.accent_wash } else { Color::TRANSPARENT })).child(marker).child(flag(p, index, false, entry.enabled)).child(flag(p, index, true, entry.visible)).child(cell(p, p.tab, index, NICKNAME, Some(COLUMNS[0].2))).child(cell(p, p.tab, index, URI, None));
    for (column, _, width) in &COLUMNS[1..] {
        line = line.child(cell(p, p.tab, index, *column, Some(*width)));
    }
    line
}

fn grid(p: &LibraryTables, c: &Colors) -> El {
    let Some(side) = p.side() else {
        let note = if p.tab == 1 { "Open a project to edit the libraries of the project." } else { "The global library table is not available." };
        return col().grow(1.0).min_h(0.0).items_center().justify_center().child(text(note).font(ty::LABEL).color(c.ink_muted));
    };
    let rows = col().key(format!("library-rows-{}", p.tab)).growth(GrowthSpec::default()).virtual_rows(if p.filter.text.trim().is_empty() { side.entries.len() } else { p.shown().len() }, ROW_H, line_key, line);
    col().grow(1.0).min_h(0.0).child(grid_head(c)).child(col().grow(1.0).min_h(0.0).scroll(ScrollSpec { stick_bottom: false }).child(rows))
}

fn substitutions(p: &LibraryTables, c: &Colors) -> El {
    let rows = p.substitutions.iter().enumerate().map(|(index, (name, value))| {
        row().key(format!("library-sub-{index}")).h(24.0).px(16.0).gap(16.0).items_center().child(text(name.clone()).font(ty::MONO).color(c.ink).w(260.0).shrink()).child(text(value.clone()).font(ty::MONO).color(c.ink_muted).truncate().grow(1.0).min_w(0.0))
    });
    col().h(SUBS_H).border_sides([0.5, 0.0, 0.0, 0.0], c.rule).child(group_label(c, "Available path substitutions")).child(col().grow(1.0).min_h(0.0).scroll(ScrollSpec { stick_bottom: false }).children(rows))
}

fn ok(s: &mut State, tx: &mut Tx) {
    s.library_tables_ok();
    if let Some((row, cell)) = s.library_tables_error_key() {
        tx.scroll_into_view(row);
        tx.focus_when_shown(cell, true);
    }
}

fn question(p: &LibraryTables, c: &Colors, words: &str) -> El {
    let button = |key: &'static str, title: &'static str, yes: bool| {
        Button::new(title).variant(ButtonVariant::Neutral).control_size(ControlSize::Regular).on_press(move |s: &mut State| s.library_tables_answer(yes)).build(&p.kit).key(key)
    };
    row().gap(8.0).items_center().min_w(0.0).shrink().child(text(words.to_owned()).font(ty::LABEL).color(c.ink).truncate().min_w(0.0).shrink()).child(button("library-answer-yes", "Yes", true)).child(button("library-answer-no", "No", false))
}

fn footer(p: &LibraryTables, c: &Colors) -> El {
    let message = p.status.clone().unwrap_or_default();
    let migrate = Button::new("Migrate Libraries").variant(ButtonVariant::Neutral).on_press(|s: &mut State| s.library_tables_migrate()).build(&p.kit).key("library-migrate");
    let reset = Button::new("Reset Libraries").variant(ButtonVariant::Neutral).disabled(p.tab != 0).on_press(|s: &mut State| s.library_tables_reset()).build(&p.kit).key("library-reset");
    row().h(FOOTER_H)
        .px(16.0)
        .gap(12.0)
        .items_center()
        .border_sides([0.5, 0.0, 0.0, 0.0], c.rule)
        .child(reset)
        .child(migrate)
        .child(match &p.migration {
            Some(migration) => question(p, c, &migration.question),
            None => text(message).font(ty::LABEL).color(c.error).truncate().min_w(0.0).shrink(),
        })
        .child(spacer())
        .child(Button::new("Cancel").variant(ButtonVariant::Neutral).on_press(|s: &mut State| s.close_library_tables()).build(&p.kit).key("library-cancel"))
        .child(Button::new("OK").variant(ButtonVariant::Submit).on_press_tx(ok).build(&p.kit).key("library-ok").default_button())
}

pub fn view(s: &State, p: &LibraryTables, window: [f32; 2]) -> El {
    let c = &s.theme.c;
    let w = WIDTH.min(window[0] - 2.0 * space::EDGE);
    let h = HEIGHT.min(window[1] - 2.0 * space::EDGE);
    let title = row().h(HEADER_H).px(16.0).gap(16.0).items_center().child(text(p.title()).font(ty::BODY_STRONG).color(c.ink)).child(spacer()).child(caps(c, &["Esc".into()]));
    let key = match p.kind {
        TableKind::Symbol => "symbol-libraries",
        TableKind::Footprint => "footprint-libraries",
        TableKind::DesignBlock => "design-block-libraries",
    };
    let sheet = col()
        .key(key)
        .w(w)
        .h(h)
        .fill(c.raised)
        .radius(radius::SHEET)
        .border(0.5, c.edge)
        .shadow(24.0, 64.0, c.shadow)
        .clip_rounded(radius::SHEET)
        .role("dialog")
        .label(p.title())
        .child(title)
        .child(toolbar(p, c))
        .child(grid(p, c))
        .child(substitutions(p, c))
        .child(footer(p, c));
    el().key("library-tables-scrim")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .fill(c.scrim)
        .modal_tx(false, |s: &mut State, tx| {
            tx.instant();
            s.close_library_tables();
        })
        .center()
        .child(sheet)
        .children(super::options::view(p, c, window))
}
