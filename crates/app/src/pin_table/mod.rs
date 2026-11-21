// Port of KiCad 10.0.8 eeschema/dialogs/dialog_lib_edit_pin_table.cpp (DIALOG_LIB_EDIT_PIN_TABLE: the grid of pins, the filters, the summary, Add and Delete, OK and Cancel) for the symbol editor.

pub mod scenes;
mod view;

use std::collections::HashSet;

use kelvin_engine::core::Call;
use kelvin_engine::sch::pin_numbers::{PinNumbers, compare};
use rune::{TextEdit, Tx};
use rune_kit::Kit;
use serde_json::{Value, json};

pub use view::view;

use crate::shell::model::Units;
use crate::shell::palette::form::{exact_length, length_nm};
use crate::shell::{State, View};
use crate::theme::kit;

pub const TITLE: &str = "Pin Table";

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Text,
    Length,
    Choice(&'static [&'static str]),
    Flag,
    Unit,
    Body,
}

pub struct Column {
    pub label: &'static str,
    pub arg: &'static str,
    pub kind: Kind,
}

pub const TYPES: [&str; 12] = ["input", "output", "bidirectional", "tri_state", "passive", "free", "unspecified", "power_in", "power_out", "open_collector", "open_emitter", "no_connect"];
pub const SHAPES: [&str; 9] = ["line", "inverted", "clock", "inverted_clock", "input_low", "clock_low", "output_low", "edge_clock_high", "non_logic"];
pub const ORIENTATIONS: [&str; 4] = ["right", "left", "up", "down"];

pub const COLUMNS: [Column; 13] = [
    Column { label: "Number", arg: "number", kind: Kind::Text },
    Column { label: "Name", arg: "name", kind: Kind::Text },
    Column { label: "Electrical Type", arg: "type", kind: Kind::Choice(&TYPES) },
    Column { label: "Graphic Style", arg: "shape", kind: Kind::Choice(&SHAPES) },
    Column { label: "Orientation", arg: "orientation", kind: Kind::Choice(&ORIENTATIONS) },
    Column { label: "Number Size", arg: "number_size", kind: Kind::Length },
    Column { label: "Name Size", arg: "name_size", kind: Kind::Length },
    Column { label: "Length", arg: "length", kind: Kind::Length },
    Column { label: "X", arg: "x", kind: Kind::Length },
    Column { label: "Y", arg: "y", kind: Kind::Length },
    Column { label: "Visible", arg: "visible", kind: Kind::Flag },
    Column { label: "Unit", arg: "unit", kind: Kind::Unit },
    Column { label: "Body Style", arg: "body_style", kind: Kind::Body },
];

const NUMBER: usize = 0;
const X: usize = 8;
const Y: usize = 9;
const UNIT: usize = 11;
const BODY: usize = 12;

#[derive(Clone, Debug, PartialEq)]
pub struct Draft {
    pub id: Option<String>,
    pub cells: Vec<String>,
    pub original: Vec<String>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Filter {
    Unit,
    Body,
    Selection,
}

pub struct PinTable {
    pub library: String,
    pub symbol: String,
    pub rows: Vec<Draft>,
    pub removed: Vec<String>,
    pub units: usize,
    pub body_styles: usize,
    pub unit_names: Vec<String>,
    pub current_unit: i32,
    pub selection: HashSet<String>,
    pub by_unit: bool,
    pub by_body: bool,
    pub by_selection: bool,
    pub active: (usize, usize),
    pub cell: Option<(usize, usize)>,
    pub edit: TextEdit,
    pub status: Option<(String, bool)>,
    pub display: Units,
    pub kit: Kit,
}

fn table(s: &mut State) -> &mut PinTable {
    s.pin_table.as_mut().expect("the pin table is open")
}

pub fn cell_key(row: usize, column: usize) -> String {
    format!("pins-cell-{row}-{column}")
}

pub fn row_key(t: &PinTable, at: usize) -> String {
    format!("pins-row-{}", t.shown().get(at).copied().unwrap_or(usize::MAX))
}

impl PinTable {
    pub fn shown(&self) -> Vec<usize> {
        let ids = |wanted: &HashSet<String>, draft: &Draft| draft.id.as_ref().is_some_and(|id| wanted.contains(id));
        self.rows
            .iter()
            .enumerate()
            .filter(|(_, draft)| {
                let number = |at: usize| draft.cells[at].parse::<i32>().unwrap_or(0);
                draft.id.is_none()
                    || ((!self.by_unit || [0, self.current_unit].contains(&number(UNIT)))
                        && (!self.by_body || [0, 1].contains(&number(BODY)))
                        && (!self.by_selection || ids(&self.selection, draft)))
            })
            .map(|(at, _)| at)
            .collect()
    }

    pub fn numbers(&self) -> PinNumbers {
        let mut numbers = PinNumbers::default();
        for draft in &self.rows {
            if !draft.cells[NUMBER].is_empty() {
                numbers.insert(&draft.cells[NUMBER]);
            }
        }
        numbers
    }

    pub fn is_duplicate(&self, at: usize) -> bool {
        let number = &self.rows[at].cells[NUMBER];
        !number.is_empty() && self.rows.iter().enumerate().any(|(other, draft)| other != at && compare(&draft.cells[NUMBER], number) == 0)
    }

    pub fn length_unit(&self) -> &'static str {
        match self.display {
            Units::Mm => "mm",
            Units::Mil => "mil",
        }
    }

    pub fn changed(&self) -> bool {
        !self.removed.is_empty() || self.rows.iter().any(|draft| draft.original != draft.cells)
    }

    pub fn shown_text(&self, column: usize, raw: &str) -> String {
        match COLUMNS[column].kind {
            Kind::Text => raw.to_owned(),
            Kind::Length => raw.parse::<i64>().map_or_else(|_| raw.to_owned(), |nm| exact_length(nm, self.display)),
            Kind::Choice(_) => choice_label(column, raw),
            Kind::Flag => (if raw == "true" { "Yes" } else { "No" }).to_owned(),
            Kind::Unit => match raw.parse::<usize>() {
                Ok(0) | Err(_) => "ALL".to_owned(),
                Ok(unit) => self.unit_names.get(unit - 1).cloned().unwrap_or_else(|| unit.to_string()),
            },
            Kind::Body => match raw {
                "0" => "ALL".to_owned(),
                "1" => "Standard".to_owned(),
                _ => "Alternate".to_owned(),
            },
        }
    }
}

pub fn choice_label(column: usize, token: &str) -> String {
    let named = match (column, token) {
        (2, "tri_state") => Some("Tri-state"),
        (2, "power_in") => Some("Power input"),
        (2, "power_out") => Some("Power output"),
        (2, "open_collector") => Some("Open collector"),
        (2, "open_emitter") => Some("Open emitter"),
        (2, "no_connect") => Some("Unconnected"),
        (3, "edge_clock_high") => Some("Falling edge clock"),
        (3, "non_logic") => Some("Non logic"),
        _ => None,
    };
    named.map(str::to_owned).unwrap_or_else(|| {
        let mut words = token.replace('_', " ");
        if let Some(first) = words.get_mut(0..1) {
            first.make_ascii_uppercase();
        }
        words
    })
}

fn load(s: &State, library: &str, symbol: &str) -> Result<Vec<Draft>, String> {
    let engine = s.engine.as_ref().ok_or_else(|| "No project is open.".to_owned())?;
    let answer = engine.query("lib_symbol.pin_table", &json!({ "library": library, "symbol": symbol })).map_err(|error| error.to_string())?;
    let text = |pin: &Value, key: &str| pin[key].as_str().unwrap_or_default().to_owned();
    let number = |pin: &Value, key: &str| pin[key].as_i64().unwrap_or_default().to_string();
    Ok(answer["pins"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|pin| {
            let cells = vec![
                text(pin, "number"),
                text(pin, "name"),
                text(pin, "type"),
                text(pin, "shape"),
                text(pin, "orientation"),
                number(pin, "number_size"),
                number(pin, "name_size"),
                number(pin, "length"),
                pin["at"][0].as_i64().unwrap_or_default().to_string(),
                pin["at"][1].as_i64().unwrap_or_default().to_string(),
                pin["visible"].as_bool().unwrap_or(true).to_string(),
                number(pin, "unit"),
                number(pin, "body_style"),
            ];
            Draft { id: pin["id"].as_str().map(str::to_owned), original: cells.clone(), cells }
        })
        .collect())
}

impl State {
    pub fn open_pin_table(&mut self) {
        let Some((library, symbol)) = self.symbol_editor.open.as_deref().and_then(|lib_id| lib_id.split_once(':')).map(|(a, b)| (a.to_owned(), b.to_owned())) else {
            self.toast(TITLE, "Open a symbol first.", false);
            return;
        };
        if self.ui.view != View::Symbol {
            return;
        }
        let rows = match load(self, &library, &symbol) {
            Ok(rows) => rows,
            Err(reason) => {
                self.toast(TITLE, reason, false);
                return;
            }
        };
        let editor = &self.symbol_editor;
        let selection = self.selected.iter().map(ToString::to_string).collect();
        let view = &editor.view;
        let unit_names = (1..=editor.units).map(|unit| view.unit_display_names.get(&unit).cloned().unwrap_or_else(|| format!("Unit {}", view.unit_display_name(unit)))).collect();
        self.pin_table = Some(Box::new(PinTable {
            library,
            symbol,
            rows,
            removed: Vec::new(),
            units: editor.units as usize,
            body_styles: editor.body_styles as usize,
            unit_names,
            current_unit: editor.unit,
            selection,
            by_unit: false,
            by_body: false,
            by_selection: false,
            active: (0, 0),
            cell: None,
            edit: TextEdit::new(""),
            status: None,
            display: self.doc.cursor.units,
            kit: kit(&self.theme.c),
        }));
        self.ui.palette_open = false;
    }

    pub fn close_pin_table(&mut self) {
        self.pin_table = None;
    }

    pub fn pin_table_filter(&mut self, filter: Filter) {
        let t = table(self);
        match filter {
            Filter::Unit => t.by_unit = !t.by_unit,
            Filter::Body => t.by_body = !t.by_body,
            Filter::Selection => t.by_selection = !t.by_selection,
        }
        t.active = (0, t.active.1);
    }

    pub fn pin_table_activate(&mut self, row: usize, column: usize, tx: &mut Tx) {
        let t = table(self);
        t.active = (row, column);
        tx.focus_when_shown(cell_key(row, column), false);
    }

    pub fn pin_table_step(&mut self, rows: isize, columns: isize, tx: &mut Tx) {
        let t = table(self);
        let count = t.shown().len();
        if count == 0 {
            return;
        }
        let column = (t.active.1 as isize + columns).clamp(0, COLUMNS.len() as isize - 1) as usize;
        let row = (t.active.0 as isize + rows).clamp(0, count as isize - 1) as usize;
        t.active = (row, column);
        tx.scroll_into_view(row_key(t, row));
        tx.focus_when_shown(cell_key(row, column), true);
    }

    pub fn pin_table_begin(&mut self, row: usize, column: usize, typed: Option<&str>, tx: &mut Tx) {
        let t = table(self);
        let Some(&at) = t.shown().get(row) else { return };
        t.active = (row, column);
        match COLUMNS[column].kind {
            Kind::Choice(tokens) => {
                let next = tokens.iter().position(|token| *token == t.rows[at].cells[column]).map_or(0, |i| (i + 1) % tokens.len());
                self.pin_table_set(at, column, tokens[next]);
            }
            Kind::Flag => {
                let value = if t.rows[at].cells[column] == "true" { "false" } else { "true" };
                self.pin_table_set(at, column, value);
            }
            Kind::Unit | Kind::Body => {
                let limit = if COLUMNS[column].kind == Kind::Unit { t.units } else { t.body_styles };
                let next = (t.rows[at].cells[column].parse::<usize>().unwrap_or(0) + 1) % (limit + 1);
                self.pin_table_set(at, column, &next.to_string());
            }
            Kind::Text | Kind::Length => {
                let shown = t.shown_text(column, &t.rows[at].cells[column]);
                let mut edit = TextEdit::new(typed.unwrap_or(&shown));
                if typed.is_none() {
                    edit.set_selection(0, edit.text.len());
                }
                edit.focused = true;
                t.edit = edit;
                t.cell = Some((row, column));
                t.status = None;
                tx.focus_when_shown(view::EDIT, true);
            }
        }
    }

    pub fn pin_table_commit(&mut self, rows: isize, columns: isize, tx: &mut Tx) {
        let t = table(self);
        let Some((row, column)) = t.cell.take() else { return };
        let value = t.edit.text.trim().to_owned();
        if let Some(&at) = t.shown().get(row) {
            let raw = match COLUMNS[column].kind {
                Kind::Length => match length_nm(&value, t.display) {
                    Some(nm) => Some(nm.to_string()),
                    None => {
                        t.status = Some(("The text is not a length.".to_owned(), true));
                        None
                    }
                },
                _ => Some(value),
            };
            if let Some(raw) = raw.filter(|raw| *raw != t.rows[at].cells[column] && t.shown_text(column, raw) != t.shown_text(column, &t.rows[at].cells[column])) {
                self.pin_table_set(at, column, &raw);
            }
        }
        self.pin_table_step(rows, columns, tx);
    }

    pub fn pin_table_cancel(&mut self, tx: &mut Tx) {
        let t = table(self);
        if let Some((row, column)) = t.cell.take() {
            tx.focus_when_shown(cell_key(row, column), true);
        }
    }

    fn pin_table_set(&mut self, at: usize, column: usize, value: &str) {
        let t = table(self);
        t.rows[at].cells[column] = value.to_owned();
        t.status = None;
    }

    pub fn pin_table_add(&mut self) {
        let t = table(self);
        let next = t.rows.iter().filter_map(|draft| draft.cells[NUMBER].parse::<u32>().ok()).max().map_or(1, |largest| largest + 1);
        let unit = if t.units > 1 { t.current_unit.to_string() } else { "1".to_owned() };
        let cells = vec![
            next.to_string(),
            String::new(),
            "input".to_owned(),
            "line".to_owned(),
            "right".to_owned(),
            "1270000".to_owned(),
            "1270000".to_owned(),
            "2540000".to_owned(),
            "0".to_owned(),
            "0".to_owned(),
            "true".to_owned(),
            unit,
            "1".to_owned(),
        ];
        t.rows.push(Draft { id: None, cells, original: Vec::new() });
        let shown = t.shown().len();
        t.active = (shown.saturating_sub(1), 0);
    }

    pub fn pin_table_delete(&mut self) {
        let t = table(self);
        let Some(&at) = t.shown().get(t.active.0) else { return };
        if let Some(id) = t.rows.remove(at).id {
            t.removed.push(id);
        }
        t.active.0 = t.active.0.min(t.shown().len().saturating_sub(1));
    }

    fn pin_table_calls(&self) -> Vec<(&'static str, Value)> {
        let Some(t) = self.pin_table.as_ref() else { return Vec::new() };
        let value = |draft: &Draft, at: usize| -> Value {
            let raw = &draft.cells[at];
            match COLUMNS[at].kind {
                Kind::Length | Kind::Unit | Kind::Body => json!(raw.parse::<i64>().unwrap_or_default()),
                Kind::Flag => json!(raw == "true"),
                _ => json!(raw),
            }
        };
        let mut calls = Vec::new();
        if !t.removed.is_empty() {
            calls.push(("lib_item.delete", json!({ "ids": t.removed, "synchronized": false })));
        }
        for draft in &t.rows {
            let mut args = serde_json::Map::new();
            match &draft.id {
                None => {
                    for (at, column) in COLUMNS.iter().enumerate().filter(|(at, _)| *at != X && *at != Y) {
                        args.insert(column.arg.to_owned(), value(draft, at));
                    }
                    args.insert("at".to_owned(), json!([value(draft, X), value(draft, Y)]));
                    args.insert("synchronized".to_owned(), json!(false));
                    calls.push(("lib_pin.add", Value::Object(args)));
                }
                Some(id) if draft.original != draft.cells => {
                    args.insert("id".to_owned(), json!(id));
                    for (at, column) in COLUMNS.iter().enumerate().filter(|(at, _)| *at != X && *at != Y) {
                        if draft.cells[at] != draft.original[at] {
                            args.insert(column.arg.to_owned(), value(draft, at));
                        }
                    }
                    if draft.cells[X] != draft.original[X] || draft.cells[Y] != draft.original[Y] {
                        args.insert("at".to_owned(), json!([value(draft, X), value(draft, Y)]));
                    }
                    args.insert("synchronized".to_owned(), json!(false));
                    calls.push(("lib_pin.set", Value::Object(args)));
                }
                Some(_) => {}
            }
        }
        calls
    }

    pub fn pin_table_apply(&mut self) -> bool {
        let calls = self.pin_table_calls();
        if calls.is_empty() {
            return true;
        }
        let Some((library, symbol)) = self.pin_table.as_ref().map(|t| (t.library.clone(), t.symbol.clone())) else { return false };
        let calls = calls
            .into_iter()
            .map(|(command, mut args)| {
                args["library"] = json!(library);
                args["symbol"] = json!(symbol);
                Call { command: command.to_owned(), args }
            })
            .collect();
        match self.apply_symbol_batch(calls) {
            Ok(()) => true,
            Err(reason) => {
                table(self).status = Some((reason, true));
                false
            }
        }
    }

    pub fn pin_table_ok(&mut self) {
        if self.pin_table_apply() {
            self.close_pin_table();
        }
    }

    pub fn pin_table_transfer(&mut self, command: &'static str, tx: &mut Tx) {
        if self.pin_table_apply() {
            self.close_pin_table();
            self.open_symbol_form(command, tx);
        }
    }
}
