// Port of KiCad 10.0.8 pcbnew/drc/drc_test_provider_library_parity.cpp (Run), with the footprint library adapter
// of common/libraries/library_manager.cpp as `JobExportDrc` leaves it after `AsyncLoad` and `BlockUntilLoaded`.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use crate::font::strings::unescape_string;
use crate::project::env_vars::Environment;
use crate::project::library_table::{LibraryTable, LibraryTableRow, LibraryTableType};
use crate::project::user_settings_dir;

use crate::library::footprint::read_footprint;

use super::super::expr::item::ItemId;
use super::super::footprint::Footprint;
use super::super::layer::UNDEFINED_LAYER;
use super::code::DrcCode;
use super::footprint_needs_update::footprint_needs_update;
use super::provider::DrcRun;

const FP_LIB_TABLE: &str = "fp-lib-table";

/// A table row with the folder of its table, which relative URIs resolve against.
#[derive(Debug, Clone)]
struct Row {
    row: LibraryTableRow,
    table_dir: PathBuf,
}

/// The footprint library adapter of the board's project: the project table, then the rows of the user's global table
/// that the project does not shadow (`LIBRARY_MANAGER::Rows`).
#[derive(Debug, Clone, Default)]
pub struct FootprintLibraries {
    rows: Vec<Row>,
    environment: Environment,
}

impl FootprintLibraries {
    /// The tables that `LoadBoard` makes the project read. The project folder holds the project table whether or
    /// not the `.kicad_pro` exists; the global table is the one in the user settings folder.
    pub fn load(project_dir: &Path) -> FootprintLibraries {
        let mut environment = Environment::from_process();
        let display = project_dir.to_string_lossy();
        environment.set("KIPRJMOD", &if cfg!(windows) { display.replace('/', "\\") } else { display.into_owned() });
        let mut rows: Vec<Row> = Vec::new();
        let global_dir = user_settings_dir();
        for dir in [Some(project_dir.to_path_buf()), global_dir].into_iter().flatten() {
            let Ok(table) = LibraryTable::read(&dir.join(FP_LIB_TABLE), LibraryTableType::Footprint) else { continue };
            for row in table.rows {
                if !rows.iter().any(|known| known.row.nickname == row.nickname) {
                    rows.push(Row { row, table_dir: dir.clone() });
                }
            }
        }
        FootprintLibraries { rows, environment }
    }

    /// `LIBRARY_MANAGER_ADAPTER::GetRow`.
    fn row(&self, nickname: &str) -> Option<&Row> {
        self.rows.iter().find(|row| row.row.nickname == nickname)
    }

    /// The folder of a row that `AsyncLoad` loaded: an enabled row of the KiCad plugin whose folder exists.
    /// `HasLibrary( aNickname, true )` and `IsLibraryLoaded` are true exactly for these rows.
    fn loaded_dir(&self, row: &Row) -> Option<PathBuf> {
        if row.row.disabled || row.row.library_type != "KiCad" {
            return None;
        }
        Some(row.row.resolved_uri(&self.environment, &row.table_dir)).filter(|dir| dir.is_dir())
    }

    pub fn lookup(&self, nickname: &str) -> Lookup {
        match self.row(nickname) {
            None => Lookup::NoRow,
            Some(row) => self.loaded_dir(row).map_or(Lookup::NotEnabled, Lookup::Loaded),
        }
    }
}

pub enum Lookup {
    NoRow,
    NotEnabled,
    Loaded(PathBuf),
}

/// `DRC_TEST_PROVIDER_LIBRARY_PARITY::Run`.
pub fn run(run: &mut DrcRun) -> bool {
    let libraries = &run.state.footprint_libraries;
    let board = run.board.board;
    let mut lookups: HashMap<String, Lookup> = HashMap::new();
    let mut cache: HashMap<(String, String), Option<Footprint>> = HashMap::new();
    for (index, footprint) in board.footprints.iter().enumerate() {
        if run.is_error_limit_exceeded(DrcCode::LibFootprintIssues) && run.is_error_limit_exceeded(DrcCode::LibFootprintMismatch) {
            return true;
        }
        let lib_name = &footprint.fpid.library;
        let fp_name = &footprint.fpid.item;
        if lib_name.is_empty() {
            continue;
        }
        let lookup = lookups.entry(lib_name.clone()).or_insert_with(|| libraries.lookup(lib_name));
        let (code, message) = match lookup {
            Lookup::NoRow => (
                DrcCode::LibFootprintIssues,
                format!("The current configuration does not include the footprint library '{}'", unescape_string(lib_name)),
            ),
            Lookup::NotEnabled => (
                DrcCode::LibFootprintIssues,
                format!("The footprint library '{}' is not enabled in the current configuration", unescape_string(lib_name)),
            ),
            Lookup::Loaded(dir) => {
                let library = cache.entry((lib_name.clone(), fp_name.clone())).or_insert_with(|| read_footprint(lib_name, fp_name, &dir.join(format!("{fp_name}.kicad_mod"))).ok());
                match library {
                    None => (DrcCode::LibFootprintIssues, format!("Footprint '{fp_name}' not found in library '{lib_name}'")),
                    Some(library) => {
                        if run.is_error_limit_exceeded(DrcCode::LibFootprintMismatch) || footprint_needs_update(board, footprint, library, run.board.design.max_error) != Some(true) {
                            continue;
                        }
                        (DrcCode::LibFootprintMismatch, format!("Footprint '{fp_name}' does not match copy in library '{lib_name}'"))
                    }
                }
            }
        };
        let item = ItemId::Footprint(index as u32);
        let mut violation = run.item(code, &[item], run.board.footprint_center(index), UNDEFINED_LAYER);
        violation.message = message;
        run.report_violation(violation);
    }
    true
}
