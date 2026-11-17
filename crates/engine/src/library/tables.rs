// Port of KiCad 10.0.8 common/libraries/library_manager.cpp (loadTables, loadNestedTables, Rows) and common/libraries/library_table.cpp.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::project::env_vars::Environment;
use crate::project::library_table::{LibraryTable, LibraryTableRow, LibraryTableType};
use crate::project::LibraryScope;

use super::LibraryKind;

/// The row type that names another table instead of a library (`LIBRARY_TABLE_ROW::TABLE_TYPE_NAME`).
pub const TABLE_ROW_TYPE: &str = "Table";

/// One library of the merged tables: the row, its URI expanded, and the table that holds it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LibraryRow {
    pub nickname: String,
    pub library_type: String,
    pub uri: String,
    pub path: PathBuf,
    pub options: String,
    pub description: String,
    pub disabled: bool,
    pub hidden: bool,
    pub scope: LibraryScopeName,
    pub table: PathBuf,
}

/// `LibraryScope` with a stable name for output.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum LibraryScopeName {
    Global,
    Project,
}

impl From<LibraryScope> for LibraryScopeName {
    fn from(scope: LibraryScope) -> LibraryScopeName {
        match scope {
            LibraryScope::Global => LibraryScopeName::Global,
            LibraryScope::Project => LibraryScopeName::Project,
        }
    }
}

/// A table that was named but could not be used, with the reason.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TableProblem {
    pub table: PathBuf,
    pub message: String,
}

/// Where the tables of a kind are: the user's table, else the stock table, and the project's table.
pub struct TableFiles {
    pub global: Option<PathBuf>,
    pub project: Option<PathBuf>,
}

impl TableFiles {
    /// The global table is the user's file in the settings directory. KiCad creates it on first run with a row that
    /// names the stock table, so a user without a file sees the stock libraries.
    pub fn find(kind: LibraryKind, settings_dir: Option<&Path>, stock_dir: Option<&Path>, project_dir: Option<&Path>) -> TableFiles {
        let file = kind.table_file();
        let user = settings_dir.map(|dir| dir.join(file));
        let stock = stock_dir.map(|dir| dir.join("template").join(file));
        TableFiles {
            global: [user, stock].into_iter().flatten().find(|path| path.is_file()),
            project: project_dir.map(|dir| dir.join(file)).filter(|path| path.is_file()),
        }
    }
}

fn table_type(kind: LibraryKind) -> LibraryTableType {
    match kind {
        LibraryKind::Symbol => LibraryTableType::Symbol,
        LibraryKind::Footprint => LibraryTableType::Footprint,
    }
}

/// `LIBRARY_MANAGER::Rows( type, BOTH )`: the rows of the global table, then of the project table, nested tables
/// expanded in place. A later row with a nickname that an earlier row has replaces it and keeps its place, so a
/// project library hides the global library of the same name. A disabled table row drops its libraries, and a hidden
/// table row hides them.
pub fn merged_rows(kind: LibraryKind, files: &TableFiles, environment: &Environment) -> (Vec<LibraryRow>, Vec<TableProblem>) {
    let mut order: Vec<String> = Vec::new();
    let mut rows: BTreeMap<String, LibraryRow> = BTreeMap::new();
    let mut problems = Vec::new();
    for (path, scope) in [(&files.global, LibraryScope::Global), (&files.project, LibraryScope::Project)] {
        let Some(path) = path else { continue };
        let mut seen = vec![path.clone()];
        match LibraryTable::read(path, table_type(kind)) {
            Ok(table) => collect(&table, path, scope, false, environment, &mut seen, &mut order, &mut rows, &mut problems),
            Err(error) => problems.push(TableProblem { table: path.clone(), message: error.to_string() }),
        }
    }
    (order.into_iter().filter_map(|nickname| rows.remove(&nickname)).collect(), problems)
}

#[allow(clippy::too_many_arguments)]
fn collect(
    table: &LibraryTable,
    path: &Path,
    scope: LibraryScope,
    parent_hidden: bool,
    environment: &Environment,
    seen: &mut Vec<PathBuf>,
    order: &mut Vec<String>,
    rows: &mut BTreeMap<String, LibraryRow>,
    problems: &mut Vec<TableProblem>,
) {
    let base_dir = path.parent().unwrap_or(Path::new(""));
    for row in &table.rows {
        let hidden = row.hidden || parent_hidden;
        let resolved = row.resolved_uri(environment, base_dir);
        if row.library_type == TABLE_ROW_TYPE {
            if row.disabled {
                continue;
            }
            if seen.contains(&resolved) {
                problems.push(TableProblem { table: resolved, message: "A reference to this library table already exists".to_string() });
                continue;
            }
            seen.push(resolved.clone());
            match LibraryTable::read(&resolved, table.table_type) {
                Ok(child) => collect(&child, &resolved, scope, hidden, environment, seen, order, rows, problems),
                Err(error) => problems.push(TableProblem { table: resolved, message: error.to_string() }),
            }
            continue;
        }
        if !rows.contains_key(&row.nickname) {
            order.push(row.nickname.clone());
        }
        rows.insert(row.nickname.clone(), library_row(row, resolved, hidden, scope, path));
    }
}

fn library_row(row: &LibraryTableRow, path: PathBuf, hidden: bool, scope: LibraryScope, table: &Path) -> LibraryRow {
    LibraryRow {
        nickname: row.nickname.clone(),
        library_type: row.library_type.clone(),
        uri: row.uri.clone(),
        path,
        options: row.options.clone(),
        description: row.description.clone(),
        disabled: row.disabled,
        hidden,
        scope: scope.into(),
        table: table.to_path_buf(),
    }
}

/// The variables of `kicad_common.json` (`environment.vars`) that the process environment does not set. KiCad sets
/// them at start (`PGM_BASE::SetLocalEnvVariables`) but keeps a value that the process defines, so the process wins.
pub fn add_common_settings(environment: &mut Environment, settings_dir: Option<&Path>) {
    let Some(text) = settings_dir.and_then(|dir| std::fs::read_to_string(dir.join("kicad_common.json")).ok()) else { return };
    let Ok(serde_json::Value::Object(root)) = serde_json::from_str::<serde_json::Value>(&text) else { return };
    let Some(serde_json::Value::Object(vars)) = root.get("environment").and_then(|env| env.get("vars")) else { return };
    for (name, value) in vars {
        let defined_externally = std::env::var_os(name).is_some_and(|value| !value.is_empty());
        if let (false, Some(value)) = (defined_externally, value.as_str()) {
            environment.set(name, value);
        }
    }
}
