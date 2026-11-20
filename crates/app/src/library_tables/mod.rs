// Port of KiCad 10.0.8 eeschema/dialogs/panel_sym_lib_table.cpp and pcbnew/dialogs/panel_fp_lib_table.cpp (the global and the project table in a grid; OK checks the nicknames and writes the tables) with common/lib_table_grid_tricks.cpp (VerifyTable).

pub mod scenes;
mod view;

use std::collections::BTreeSet;
use std::path::PathBuf;

use kelvin_engine::library::LibraryKind;
use kelvin_engine::project::env_vars::Environment;
use kelvin_engine::project::env_vars::{stock_data_dir, versioned_env_var_name};
use kelvin_engine::project::library_table::{LibraryTable, LibraryTableRow, LibraryTableType};
use kelvin_engine::project::user_settings_dir;
use kelvin_engine::library::tables::add_common_settings;
use rune::TextEdit;
use rune_kit::Kit;

pub use view::view;

use crate::dialogs::session_only;
use crate::shell::State;
use crate::theme::kit;

pub const NICKNAME: usize = 0;
pub const URI: usize = 1;
pub const FORMAT: usize = 2;
pub const OPTIONS: usize = 3;
pub const DESCRIPTION: usize = 4;

pub struct Entry {
    pub cells: [TextEdit; 5],
    pub enabled: bool,
    pub visible: bool,
}

pub struct Side {
    pub path: Option<PathBuf>,
    pub entries: Vec<Entry>,
    pub before: Vec<LibraryTableRow>,
}

pub struct LibraryTables {
    pub kind: LibraryKind,
    pub tab: usize,
    pub sides: [Option<Side>; 2],
    pub selected: Option<usize>,
    pub status: Option<String>,
    pub substitutions: Vec<(String, String)>,
    pub kit: Kit,
}

impl LibraryTables {
    pub fn title(&self) -> &'static str {
        match self.kind {
            LibraryKind::Symbol => "Manage Symbol Libraries",
            LibraryKind::Footprint => "Manage Footprint Libraries",
        }
    }

    pub fn side(&self) -> Option<&Side> {
        self.sides[self.tab].as_ref()
    }
}

fn file_name(kind: LibraryKind) -> &'static str {
    match kind {
        LibraryKind::Symbol => "sym-lib-table",
        LibraryKind::Footprint => "fp-lib-table",
    }
}

fn table_type(kind: LibraryKind) -> LibraryTableType {
    match kind {
        LibraryKind::Symbol => LibraryTableType::Symbol,
        LibraryKind::Footprint => LibraryTableType::Footprint,
    }
}

fn entry_of(row: &LibraryTableRow) -> Entry {
    Entry {
        cells: [TextEdit::new(row.nickname.clone()), TextEdit::new(row.uri.clone()), TextEdit::new(row.library_type.clone()), TextEdit::new(row.options.clone()), TextEdit::new(row.description.clone())],
        enabled: !row.disabled,
        visible: !row.hidden,
    }
}

fn row_of(entry: &Entry) -> LibraryTableRow {
    let cell = |index: usize| entry.cells[index].text.trim().to_owned();
    LibraryTableRow { nickname: cell(NICKNAME), library_type: cell(FORMAT), uri: cell(URI), options: cell(OPTIONS), description: cell(DESCRIPTION), disabled: !entry.enabled, hidden: !entry.visible }
}

fn stock_rows(kind: LibraryKind) -> Vec<LibraryTableRow> {
    let path = stock_data_dir().map(|stock| stock.join("template").join(file_name(kind)));
    path.and_then(|path| LibraryTable::read(&path, table_type(kind)).ok()).map(|table| table.rows).unwrap_or_default()
}

fn global_side(kind: LibraryKind) -> Side {
    let path = user_settings_dir().map(|dir| dir.join(file_name(kind)));
    let user = path.as_ref().filter(|path| !session_only() && path.is_file()).and_then(|path| LibraryTable::read(path, table_type(kind)).ok());
    let rows = user.map(|table| table.rows).unwrap_or_else(|| stock_rows(kind));
    Side { path, entries: rows.iter().map(entry_of).collect(), before: rows }
}

fn project_side(s: &State, kind: LibraryKind) -> Option<Side> {
    let project = s.engine.as_ref()?.project.as_ref()?;
    let path = project.path.parent()?.join(file_name(kind));
    let rows = LibraryTable::read(&path, table_type(kind)).map(|table| table.rows).unwrap_or_default();
    Some(Side { path: Some(path), entries: rows.iter().map(entry_of).collect(), before: rows })
}

fn environment(s: &State) -> Environment {
    let mut environment = Environment::from_process();
    add_common_settings(&mut environment, user_settings_dir().as_deref().filter(|_| !session_only()));
    if let Some(dir) = s.engine.as_ref().and_then(|engine| engine.project.as_ref()).and_then(|project| project.path.parent()) {
        environment.set("KIPRJMOD", &dir.to_string_lossy());
    }
    environment
}

fn variables_of(text: &str, names: &mut BTreeSet<String>) {
    let mut rest = text;
    while let Some(open) = rest.find('$') {
        let tail = &rest[open + 1..];
        let (close, skip) = match tail.chars().next() {
            Some('{') => ('}', 1),
            Some('(') => (')', 1),
            _ => {
                rest = tail;
                continue;
            }
        };
        match tail[skip..].find(close) {
            Some(end) => {
                names.insert(tail[skip..skip + end].to_owned());
                rest = &tail[skip + end + 1..];
            }
            None => break,
        }
    }
}

fn substitutions(s: &State, tables: &LibraryTables) -> Vec<(String, String)> {
    let mut names = BTreeSet::from(["KIPRJMOD".to_owned(), versioned_env_var_name(if tables.kind == LibraryKind::Symbol { "SYMBOL_DIR" } else { "FOOTPRINT_DIR" })]);
    for side in tables.sides.iter().flatten() {
        for entry in &side.entries {
            variables_of(&entry.cells[URI].text, &mut names);
        }
    }
    let environment = environment(s);
    names.into_iter().map(|name| (format!("${{{name}}}"), environment.get(&name).unwrap_or_default().to_owned())).collect()
}

fn panel(s: &mut State) -> &mut LibraryTables {
    s.library_tables.as_mut().expect("the library tables are open")
}

pub fn edit_of(s: &mut State, row: usize, column: usize) -> &mut TextEdit {
    let tables = panel(s);
    let tab = tables.tab;
    &mut tables.sides[tab].as_mut().expect("the tab has a table").entries[row].cells[column]
}

fn illegal_character(nickname: &str) -> Option<char> {
    nickname.chars().find(|&c| c < ' ' || c == '\\' || c == ':')
}

impl State {
    pub fn open_library_tables(&mut self, kind: LibraryKind) {
        let mut tables = LibraryTables {
            kind,
            tab: 0,
            sides: [Some(global_side(kind)), project_side(self, kind)],
            selected: None,
            status: None,
            substitutions: Vec::new(),
            kit: kit(&self.theme.c),
        };
        tables.substitutions = substitutions(self, &tables);
        self.library_tables = Some(Box::new(tables));
        self.ui.palette_open = false;
    }

    pub fn close_library_tables(&mut self) {
        self.library_tables = None;
    }

    pub fn library_tables_tab(&mut self, tab: usize) {
        let tables = panel(self);
        tables.tab = tab;
        tables.selected = None;
        tables.status = None;
    }

    pub fn library_tables_select(&mut self, row: usize) {
        panel(self).selected = Some(row);
    }

    pub fn library_tables_toggle(&mut self, row: usize, visible: bool) {
        let tables = panel(self);
        let tab = tables.tab;
        let Some(entry) = tables.sides[tab].as_mut().and_then(|side| side.entries.get_mut(row)) else { return };
        if visible {
            entry.visible = !entry.visible;
        } else {
            entry.enabled = !entry.enabled;
        }
        tables.selected = Some(row);
    }

    pub fn library_tables_add(&mut self) {
        let tables = panel(self);
        let tab = tables.tab;
        let Some(side) = tables.sides[tab].as_mut() else { return };
        let blank = LibraryTableRow { library_type: "KiCad".to_owned(), ..LibraryTableRow::default() };
        side.entries.push(entry_of(&blank));
        tables.selected = Some(side.entries.len() - 1);
    }

    pub fn library_tables_remove(&mut self) {
        let tables = panel(self);
        let tab = tables.tab;
        let (Some(row), Some(side)) = (tables.selected, tables.sides[tab].as_mut()) else { return };
        if row >= side.entries.len() {
            return;
        }
        side.entries.remove(row);
        tables.selected = (!side.entries.is_empty()).then(|| row.min(side.entries.len() - 1));
    }

    pub fn library_tables_move(&mut self, up: bool) {
        let tables = panel(self);
        let tab = tables.tab;
        let (Some(row), Some(side)) = (tables.selected, tables.sides[tab].as_mut()) else { return };
        let other = if up { row.checked_sub(1) } else { Some(row + 1).filter(|next| *next < side.entries.len()) };
        if let Some(other) = other {
            side.entries.swap(row, other);
            tables.selected = Some(other);
        }
    }

    pub fn library_tables_reset(&mut self) {
        let tables = panel(self);
        let rows = stock_rows(tables.kind);
        let Some(side) = tables.sides[0].as_mut() else { return };
        side.entries = rows.iter().map(entry_of).collect();
        tables.selected = None;
        tables.status = Some("The global table holds the libraries of the stock list. OK saves it.".to_owned());
    }

    fn library_tables_verify(&mut self) -> bool {
        let tables = panel(self);
        for tab in 0..2 {
            let Some(side) = tables.sides[tab].as_mut() else { continue };
            side.entries.retain(|entry| !entry.cells[URI].text.trim().is_empty());
            let mut seen = BTreeSet::new();
            for (row, entry) in side.entries.iter().enumerate() {
                let nickname = entry.cells[NICKNAME].text.trim();
                let message = if nickname.is_empty() {
                    Some("Library must have a nickname.".to_owned())
                } else if let Some(bad) = illegal_character(nickname) {
                    Some(format!("Illegal character '{bad}' in nickname '{nickname}'."))
                } else if !seen.insert(nickname.to_owned()) {
                    Some(format!("Multiple libraries cannot share the same nickname ('{nickname}')."))
                } else {
                    None
                };
                if let Some(message) = message {
                    tables.tab = tab;
                    tables.selected = Some(row);
                    tables.status = Some(message);
                    return false;
                }
            }
        }
        true
    }

    pub fn library_tables_ok(&mut self) {
        if !self.library_tables_verify() {
            return;
        }
        let Some(tables) = self.library_tables.take() else { return };
        let mut failed = Vec::new();
        for (tab, side) in tables.sides.iter().enumerate().filter_map(|(tab, side)| Some((tab, side.as_ref()?))) {
            let rows: Vec<LibraryTableRow> = side.entries.iter().map(row_of).collect();
            if rows == side.before || (tab == 0 && session_only()) {
                continue;
            }
            let Some(path) = &side.path else { continue };
            let table = LibraryTable { table_type: table_type(tables.kind), version: Some(7), rows };
            if let Some(parent) = path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            if let Err(error) = std::fs::write(path, table.write()) {
                failed.push(format!("{}: {error}", path.display()));
            }
        }
        if !failed.is_empty() {
            self.library_tables = Some(tables);
            panel(self).status = Some(format!("Error saving library table: {}", failed.join("; ")));
        }
    }
}
