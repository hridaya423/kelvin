// Port of KiCad 10.0.8 eeschema/dialogs/dialog_symbol_fields_table.cpp: the Edit tab of the symbol fields table, with its view controls (Show, Group by), the filter, the scope, Group symbols, the column sort, and the edit of a cell.

pub mod scenes;
mod view;

use kelvin_engine::core::Call;
use rune::{TextEdit, Tx};
use rune_kit::Kit;
use serde_json::{Map, Value, json};

pub use view::view;

use crate::shell::State;
use crate::shell::palette::form;
use crate::theme::kit;

pub const TITLE: &str = "Symbol Fields Table";
const INDETERMINATE: &str = "-- mixed values --";
const ATTRIBUTES: [&str; 5] = ["${DNP}", "${EXCLUDE_FROM_BOARD}", "${EXCLUDE_FROM_BOM}", "${EXCLUDE_FROM_POS_FILES}", "${EXCLUDE_FROM_SIM}"];

/// `FIELDS_EDITOR_GRID_DATA_MODEL::SCOPE`, in the order of the dialog's choice.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope {
    All,
    Sheet,
    SheetDown,
}

impl Scope {
    pub const ALL: [Scope; 3] = [Scope::All, Scope::Sheet, Scope::SheetDown];

    pub fn label(self) -> &'static str {
        match self {
            Scope::All => "Entire Project",
            Scope::Sheet => "Current Sheet Only",
            Scope::SheetDown => "Current Sheet and Down",
        }
    }

    fn name(self) -> &'static str {
        match self {
            Scope::All => "all",
            Scope::Sheet => "sheet",
            Scope::SheetDown => "sheet_down",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Column {
    pub name: String,
    pub label: String,
    pub show: bool,
    pub group_by: bool,
}

impl Column {
    /// `ColIsReference`, `ColIsQuantity`, `ColIsItemNumber`: the columns that the table computes.
    pub fn derived(&self) -> bool {
        self.name == "Reference" || self.name == "${QUANTITY}" || self.name == "${ITEM_NUMBER}"
    }

    pub fn attribute(&self) -> bool {
        ATTRIBUTES.contains(&self.name.as_str())
    }
}

/// One symbol of a row: its identifier, and the reference that `symbol.set_fields` takes.
#[derive(Clone, Debug, PartialEq)]
pub struct Member {
    pub id: String,
    pub reference: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub cells: Vec<String>,
    pub members: Vec<Member>,
}

pub struct FieldsTable {
    pub columns: Vec<Column>,
    pub rows: Vec<Row>,
    /// The preset's settings other than the fields: sort, filter, grouping, DNP and exclusion.
    pub settings: Map<String, Value>,
    pub scope: Scope,
    pub document: Option<String>,
    pub page: Option<String>,
    pub filter: TextEdit,
    pub cell: Option<(usize, usize)>,
    pub edit: TextEdit,
    pub menu: bool,
    pub kit: Kit,
}

pub fn table(s: &mut State) -> &mut FieldsTable {
    s.fields_table.as_mut().expect("the fields table is open")
}

impl FieldsTable {
    fn sort_field(&self) -> &str {
        self.settings.get("sort_field").and_then(Value::as_str).filter(|name| !name.is_empty()).unwrap_or("Reference")
    }

    pub fn sorted_by(&self) -> Option<(usize, bool)> {
        let ascending = self.settings.get("sort_asc").and_then(Value::as_bool).unwrap_or(true);
        self.columns.iter().position(|c| c.name == self.sort_field()).map(|at| (at, ascending))
    }

    pub fn grouping(&self) -> bool {
        self.settings.get("group_symbols").and_then(Value::as_bool).unwrap_or(false)
    }

    fn preset(&self) -> Value {
        let mut preset = self.settings.clone();
        let fields: Vec<Value> = self.columns.iter().map(|c| json!({ "name": c.name, "label": c.label, "show": c.show, "group_by": c.group_by })).collect();
        preset.insert("fields_ordered".into(), Value::Array(fields));
        Value::Object(preset)
    }

    /// The columns that the grid shows, with their index in `columns`.
    pub fn shown(&self) -> Vec<(usize, &Column)> {
        self.columns.iter().enumerate().filter(|(_, c)| c.show).collect()
    }
}

impl State {
    /// `DIALOG_SYMBOL_FIELDS_TABLE`: the table of the symbols of the open schematic.
    pub fn open_fields_table(&mut self) {
        if self.engine.as_ref().is_none_or(|engine| engine.design().schematic.is_none()) {
            self.toast(TITLE, "Open a project with a schematic first.", false);
            return;
        }
        let (document, page) = form::sheet_of(self);
        self.fields_table = Some(FieldsTable {
            columns: Vec::new(),
            rows: Vec::new(),
            settings: Map::new(),
            scope: Scope::All,
            document,
            page,
            filter: TextEdit::new(""),
            cell: None,
            edit: TextEdit::new(""),
            menu: false,
            kit: kit(&self.theme.c),
        });
        self.ui.palette_open = false;
        self.fields_table_load();
    }

    /// The grid again from the engine, for the scope, the filter and the columns that the table holds. Before the first
    /// answer the table holds no column, and the engine takes the project's own preset.
    pub fn fields_table_load(&mut self) {
        let Some(t) = self.fields_table.as_ref() else { return };
        let mut args = json!({ "scope": t.scope.name() });
        if !t.columns.is_empty() {
            args["preset"] = t.preset();
        }
        if t.scope != Scope::All
            && let Some(document) = &t.document
        {
            args["document"] = json!(document);
            if let Some(page) = &t.page {
                args["page"] = json!(page);
            }
        }
        let result = self.engine.as_ref().map(|engine| engine.query("symbol.fields_table", &args));
        match result {
            Some(Ok(result)) => self.fields_table_fill(&result),
            Some(Err(error)) => self.toast(TITLE, error.to_string(), false),
            None => {}
        }
    }

    fn fields_table_fill(&mut self, result: &Value) {
        let Some(t) = self.fields_table.as_mut() else { return };
        let text = |v: &Value, key: &str| v[key].as_str().unwrap_or_default().to_owned();
        t.columns = result["columns"]
            .as_array()
            .map(|columns| {
                columns
                    .iter()
                    .map(|c| Column { name: text(c, "name"), label: text(c, "label"), show: c["show"].as_bool().unwrap_or(false), group_by: c["group_by"].as_bool().unwrap_or(false) })
                    .collect()
            })
            .unwrap_or_default();
        t.rows = result["rows"]
            .as_array()
            .map(|rows| {
                rows.iter()
                    .map(|row| Row {
                        cells: row["cells"].as_array().map(|cells| cells.iter().map(|c| c.as_str().unwrap_or_default().to_owned()).collect()).unwrap_or_default(),
                        members: row["symbols"]
                            .as_array()
                            .map(|symbols| symbols.iter().map(|m| Member { id: text(m, "id"), reference: text(m, "reference") }).collect())
                            .unwrap_or_default(),
                    })
                    .collect()
            })
            .unwrap_or_default();
        if t.settings.is_empty() {
            let mut settings = result["preset"].as_object().cloned().unwrap_or_default();
            settings.remove("fields_ordered");
            t.filter = TextEdit::new(settings.get("filter_string").and_then(Value::as_str).unwrap_or_default());
            t.settings = settings;
        }
        t.cell = None;
    }

    pub fn close_fields_table(&mut self) {
        self.fields_table = None;
    }

    /// `OnColSort`: the same column inverts the order, another column starts ascending. The item number is a product of
    /// the sort and is not sorted by.
    pub fn fields_table_sort(&mut self, column: usize) {
        let t = table(self);
        let Some(name) = t.columns.get(column).map(|c| c.name.clone()).filter(|name| name != "${ITEM_NUMBER}") else { return };
        let ascending = match t.sorted_by() {
            Some((current, ascending)) if current == column => !ascending,
            _ => true,
        };
        t.settings.insert("sort_field".into(), json!(name));
        t.settings.insert("sort_asc".into(), json!(ascending));
        self.fields_table_load();
    }

    /// `OnViewControlsCellChanged`: Show and Group by of a field. The quantity and the item number are not grouped by.
    pub fn fields_table_toggle(&mut self, column: usize, group: bool) {
        let t = table(self);
        let Some(c) = t.columns.get_mut(column) else { return };
        if group {
            if c.group_by {
                c.group_by = false;
            } else if c.name == "${QUANTITY}" {
                self.toast(TITLE, "The Quantity column cannot be grouped by.", false);
                return;
            } else if c.name == "${ITEM_NUMBER}" {
                self.toast(TITLE, "The Item Number column cannot be grouped by.", false);
                return;
            } else {
                c.group_by = true;
            }
        } else {
            c.show = !c.show;
        }
        self.fields_table_load();
    }

    /// `OnGroupSymbolsToggled`.
    pub fn fields_table_group_symbols(&mut self) {
        let t = table(self);
        let on = !t.grouping();
        t.settings.insert("group_symbols".into(), json!(on));
        self.fields_table_load();
    }

    /// `OnScope`.
    pub fn fields_table_scope(&mut self, scope: Scope) {
        let t = table(self);
        t.scope = scope;
        t.menu = false;
        self.fields_table_load();
    }

    /// `OnFilterText`.
    pub fn fields_table_filter(&mut self) {
        let t = table(self);
        let text = t.filter.text.clone();
        t.settings.insert("filter_string".into(), json!(text));
        self.fields_table_load();
    }

    /// A cell opens its editor with the text it shows, or empty when the symbols of the row differ. An attribute flips
    /// at once.
    pub fn fields_table_begin(&mut self, row: usize, column: usize, tx: &mut Tx) {
        let t = table(self);
        let (Some(c), Some(r)) = (t.columns.get(column), t.rows.get(row)) else { return };
        if c.derived() {
            return;
        }
        let shown = r.cells.get(column).cloned().unwrap_or_default();
        if c.attribute() {
            let value = if shown == "1" { "0" } else { "1" };
            self.fields_table_set(row, column, value);
            return;
        }
        t.edit = TextEdit::new(if shown == INDETERMINATE { "" } else { &shown });
        t.edit.focused = true;
        t.cell = Some((row, column));
        tx.focus_when_shown("fields-cell-edit", true);
    }

    /// `SetValue`: the text goes to every symbol of the row, as one edit that history can undo.
    pub fn fields_table_commit(&mut self) {
        let t = table(self);
        let Some((row, column)) = t.cell.take() else { return };
        let value = t.edit.text.clone();
        let unchanged = t.rows.get(row).and_then(|r| r.cells.get(column)).is_some_and(|shown| *shown == value);
        if !unchanged && value != INDETERMINATE {
            self.fields_table_set(row, column, &value);
        }
    }

    pub fn fields_table_cancel(&mut self) {
        table(self).cell = None;
    }

    fn fields_table_set(&mut self, row: usize, column: usize, value: &str) {
        let t = table(self);
        let (Some(c), Some(r)) = (t.columns.get(column), t.rows.get(row)) else { return };
        let mut references: Vec<&str> = r.members.iter().map(|m| m.reference.as_str()).collect();
        references.dedup();
        let edits: Vec<Value> = references.iter().map(|reference| json!({ "reference": reference, "field": c.name, "value": value })).collect();
        self.engine_call(Call { command: "symbol.set_fields".into(), args: json!({ "edits": edits }) });
        self.fields_table_load();
    }
}
