// Port of KiCad 10.0.8 common/dialogs/dialog_plugin_options.cpp (the grid of option names and values, the list of option choices and Append Selected Option) with PCB_IO::GetLibraryOptions and SCH_IO_CADSTAR_ARCHIVE::GetLibraryOptions (the choices).

use std::collections::BTreeMap;

use kelvin_engine::library::TABLE_ROW_TYPE;
use kelvin_engine::project::library_table::{format_options, parse_options};
use rune::{Cursor, El, Tx, col, el, row, spacer, text};
use rune_kit::{Button, ButtonVariant, ControlSize, TextInput};

use super::{FORMAT, LibraryTables, NICKNAME, OPTIONS, TableKind, URI, panel};
use crate::shell::State;
use crate::shell::chrome::{caps, group_label};
use crate::theme::{Colors, motion, radius, text as ty};

type Choice = (&'static str, &'static str);

const FOOTPRINT_CHOICES: [Choice; 6] = [
    ("debug_level", "Enable debug logging for Footprint*() functions in this PCB_IO."),
    ("enable_transaction_logging", "Enable transaction logging. The mere presence of this option turns on the logging, no need to set a Value."),
    ("password", "Password for login to some special library server."),
    ("python_footprint_plugin", "Enter the python module which implements the PCB_IO::Footprint*() functions."),
    ("read_filter_regex", "Regular expression footprint name filter."),
    ("username", "User name for login to some special library server."),
];

const CADSTAR_CHOICES: [Choice; 2] = [
    ("csa", "Path to the CADSTAR schematic archive (*.csa) file related to this CADSTAR parts library. If none specified it is assumed to be 'symbol.csa' in the same folder."),
    ("fplib", "Name of the footprint library related to the symbols in this library. You should create a separate entry for the CADSTAR PCB Archive (*.cpa) file in the footprint library tables. If none specified, 'cadstarpcblib' is assumed."),
];

const INITIAL_HELP: &str = "Select an Option Choice in the list above, and then click the Append Selected Option button.";
const WIDTH: f32 = 760.0;
const HEIGHT: f32 = 500.0;
const ROW_H: f32 = 36.0;

pub struct Options {
    pub row: usize,
    pub nickname: String,
    pub rows: Vec<[rune::TextEdit; 2]>,
    pub selected: Option<usize>,
    pub choices: &'static [Choice],
    pub choice: Option<usize>,
}

fn choices_of(kind: TableKind, format: &str) -> &'static [Choice] {
    match kind {
        TableKind::Footprint => &FOOTPRINT_CHOICES,
        TableKind::Symbol if format == "CADSTAR Schematic Archive" => &CADSTAR_CHOICES,
        TableKind::Symbol | TableKind::DesignBlock => &[],
    }
}

pub fn option_edit(s: &mut State, row: usize, column: usize) -> &mut rune::TextEdit {
    &mut panel(s).options.as_mut().expect("the options are open").rows[row][column]
}

impl State {
    pub fn library_tables_edit_options(&mut self) {
        let database = {
            let tables = panel(self);
            let selected = tables.selected.and_then(|row| tables.side()?.entries.get(row));
            selected.filter(|entry| tables.kind == TableKind::Symbol && entry.cells[FORMAT].text.trim() == "Database").map(|entry| entry.cells[URI].text.trim().to_owned())
        };
        if let Some(uri) = database {
            let path = std::path::PathBuf::from(super::environment(self).expand(&uri, false));
            self.open_database_settings(&path);
            return;
        }
        let tables = panel(self);
        let row = tables.selected.filter(|row| tables.side().is_some_and(|side| *row < side.entries.len()));
        let Some((row, entry)) = row.and_then(|row| Some((row, tables.side()?.entries.get(row)?))) else { return };
        let format = entry.cells[FORMAT].text.trim().to_owned();
        if format == TABLE_ROW_TYPE {
            return;
        }
        let rows = parse_options(&entry.cells[OPTIONS].text).into_iter().map(|(name, value)| [rune::TextEdit::new(name), rune::TextEdit::new(value)]).collect();
        let choices = choices_of(tables.kind, &format);
        tables.options = Some(Options { row, nickname: entry.cells[NICKNAME].text.trim().to_owned(), rows, selected: None, choices, choice: None });
    }

    pub fn options_choose(&mut self, choice: usize) {
        if let Some(options) = panel(self).options.as_mut() {
            options.choice = Some(choice);
        }
    }

    pub fn options_select(&mut self, row: usize) {
        if let Some(options) = panel(self).options.as_mut() {
            options.selected = Some(row);
        }
    }

    pub fn options_add_row(&mut self) {
        if let Some(options) = panel(self).options.as_mut() {
            options.rows.push([rune::TextEdit::new(""), rune::TextEdit::new("")]);
            options.selected = Some(options.rows.len() - 1);
        }
    }

    pub fn options_append(&mut self) {
        let Some(options) = panel(self).options.as_mut() else { return };
        let Some(&(name, _)) = options.choice.and_then(|choice| options.choices.get(choice)) else { return };
        let empty = options.rows.iter().position(|cells| cells[0].text.is_empty());
        let at = empty.unwrap_or_else(|| {
            options.rows.push([rune::TextEdit::new(""), rune::TextEdit::new("")]);
            options.rows.len() - 1
        });
        options.rows[at][0] = rune::TextEdit::new(name);
        options.selected = Some(at);
    }

    pub fn options_delete(&mut self) {
        let Some(options) = panel(self).options.as_mut() else { return };
        let Some(row) = options.selected.filter(|row| *row < options.rows.len()) else { return };
        options.rows.remove(row);
        options.selected = (!options.rows.is_empty()).then(|| row.min(options.rows.len() - 1));
    }

    pub fn options_cancel(&mut self) {
        panel(self).options = None;
    }

    pub fn options_ok(&mut self) {
        let tables = panel(self);
        let Some(options) = tables.options.take() else { return };
        let mut properties = BTreeMap::new();
        for cells in &options.rows {
            let name = cells[0].text.trim();
            if !name.is_empty() {
                properties.insert(name.to_owned(), cells[1].text.trim().to_owned());
            }
        }
        let tab = tables.tab;
        if let Some(entry) = tables.sides[tab].as_mut().and_then(|side| side.entries.get_mut(options.row)) {
            let result = format_options(&properties);
            if entry.cells[OPTIONS].text != result {
                entry.cells[OPTIONS] = rune::TextEdit::new(result);
            }
        }
    }
}

fn tool(p: &LibraryTables, key: &'static str, title: &'static str, enabled: bool, press: fn(&mut State)) -> El {
    Button::new(title).variant(ButtonVariant::Neutral).control_size(ControlSize::Regular).disabled(!enabled).on_press(press).build(&p.kit).key(key)
}

fn choice_row(c: &Colors, options: &Options, index: usize) -> El {
    let on = options.choice == Some(index);
    row().key(format!("options-choice-{index}"))
        .h(28.0)
        .px(10.0)
        .items_center()
        .radius(radius::ROW)
        .fill(if on { c.accent_wash } else { rune::Color::TRANSPARENT })
        .hover(c.hover).press(c.pressed)
        .cursor(Cursor::Pointer)
        .focusable(true)
        .role("option")
        .checked(on)
        .label(options.choices[index].0)
        .motion(motion::FAST)
        .child(text(options.choices[index].0).font(ty::MONO).color(if on { c.ink } else { c.ink_muted }))
        .on_press(move |s: &mut State| s.options_choose(index))
}

fn choices_pane(p: &LibraryTables, c: &Colors, options: &Options) -> El {
    let help = options.choice.and_then(|choice| options.choices.get(choice)).map_or(INITIAL_HELP, |choice| choice.1);
    let list = col().gap(2.0).children((0..options.choices.len()).map(|index| choice_row(c, options, index)));
    col().w(260.0)
        .shrink()
        .gap(8.0)
        .child(group_label(c, "Option Choices"))
        .child(list)
        .child(tool(p, "options-append", "Append Selected Option", options.choice.is_some(), |s| s.options_append()))
        .child(text(help).font(ty::LABEL).color(c.ink_muted))
}

fn cell(p: &LibraryTables, options: &Options, row_index: usize, column: usize) -> El {
    TextInput::new(&options.rows[row_index][column])
        .width(None)
        .label(if column == 0 { "Option" } else { "Value" })
        .text_style(ty::LABEL)
        .height(28.0)
        .on_edit(move |s: &mut State| option_edit(s, row_index, column))
        .on_change(move |s: &mut State, _| s.options_select(row_index))
        .build(&p.kit)
        .key(format!("options-cell-{row_index}-{column}"))
        .grow(1.0)
        .min_w(0.0)
}

fn grid_pane(p: &LibraryTables, c: &Colors, options: &Options) -> El {
    let head = row().h(24.0).px(4.0).gap(8.0).items_center().child(text("Option").font(ty::MICRO).color(c.ink_muted).w(200.0).shrink()).child(text("Value").font(ty::MICRO).color(c.ink_muted).grow(1.0));
    let lines = (0..options.rows.len()).map(|index| {
        let on = options.selected == Some(index);
        row().key(format!("options-row-{index}")).h(ROW_H).px(4.0).gap(8.0).items_center().fill(if on { c.accent_wash } else { rune::Color::TRANSPARENT }).child(el().w(200.0).shrink().child(cell(p, options, index, 0))).child(cell(p, options, index, 1))
    });
    let buttons = row().gap(8.0).child(tool(p, "options-add", "Add Row", true, |s| s.options_add_row())).child(tool(p, "options-delete", "Delete Row", options.selected.is_some(), |s| s.options_delete()));
    col().grow(1.0).min_w(0.0).gap(6.0).child(head).child(col().grow(1.0).min_h(0.0).children(lines)).child(buttons)
}

fn ok(s: &mut State, _: &mut Tx) {
    s.options_ok();
}

pub fn view(p: &LibraryTables, c: &Colors, window: [f32; 2]) -> Option<El> {
    let options = p.options.as_ref()?;
    let w = WIDTH.min(window[0] - 48.0);
    let h = HEIGHT.min(window[1] - 48.0);
    let title = row().h(48.0).px(16.0).gap(16.0).items_center().child(text(format!("Options for Library '{}'", options.nickname)).font(ty::BODY_STRONG).color(c.ink)).child(spacer()).child(caps(c, &["Esc".into()]));
    let body = row().grow(1.0).min_h(0.0).px(16.0).py(8.0).gap(16.0).child(choices_pane(p, c, options)).child(grid_pane(p, c, options));
    let footer = row()
        .h(56.0)
        .px(16.0)
        .gap(12.0)
        .items_center()
        .border_sides([0.5, 0.0, 0.0, 0.0], c.rule)
        .child(spacer())
        .child(Button::new("Cancel").variant(ButtonVariant::Neutral).on_press(|s: &mut State| s.options_cancel()).build(&p.kit).key("options-cancel"))
        .child(Button::new("OK").variant(ButtonVariant::Submit).on_press_tx(ok).build(&p.kit).key("options-ok"));
    let card = col().key("library-options").w(w).h(h).fill(c.raised).radius(radius::SHEET).border(0.5, c.edge).shadow(24.0, 64.0, c.shadow).clip_rounded(radius::SHEET).role("dialog").label("Library options").child(title).child(body).child(footer);
    Some(el().key("library-options-scrim").pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).fill(c.scrim).modal_tx(false, |s: &mut State, tx| {
        tx.instant();
        s.options_cancel();
    }).center().child(card))
}
