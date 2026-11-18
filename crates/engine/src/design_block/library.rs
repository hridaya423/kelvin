// Port of KiCad 10.0.8 common/design_block_library_adapter.cpp, the design block rows of
// common/libraries/library_manager.cpp, DESIGN_BLOCK_PANE::AddDesignBlockLibrary (common/widgets/design_block_pane.cpp)
// and NormalizePath (common/env_paths.cpp).

use std::path::{Path, PathBuf};

use super::{DesignBlock, DesignBlockError, FileOp, LIBRARY_EXTENSION};
use crate::project::env_vars::{Environment, stock_data_dir, versioned_env_var_name};
use crate::project::library_table::{LibraryTable, LibraryTableRow, LibraryTableType};
use crate::project::{LibraryScope, Project, user_settings_dir};

pub const TABLE_FILE_NAME: &str = "design-block-lib-table";

/// One enabled design block library of the tables, with its URI expanded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Library {
    pub nickname: String,
    pub path: PathBuf,
    pub description: String,
    pub scope: LibraryScope,
}

/// The libraries and the table errors, read from disk at each call so that a table that a command changed counts at once.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Libraries {
    pub libraries: Vec<Library>,
    pub errors: Vec<String>,
}

impl Libraries {
    /// `LIBRARY_MANAGER_ADAPTER::fetchIfLoaded`: the library with this nickname.
    pub fn find(&self, nickname: &str) -> Result<&Library, DesignBlockError> {
        self.libraries
            .iter()
            .find(|library| library.nickname == nickname)
            .ok_or_else(|| DesignBlockError(format!("Design block library '{nickname}' not found.")))
    }

    /// `DESIGN_BLOCK_LIBRARY_ADAPTER::LoadDesignBlock`: the block with the library's nickname in its identifier.
    pub fn load(&self, nickname: &str, name: &str) -> Result<DesignBlock, DesignBlockError> {
        let library = self.find(nickname)?;
        let mut block = super::load(&library.path, name)?;
        block.lib_id.lib_nickname = nickname.to_string();
        Ok(block)
    }
}

/// The table files: the project's, then the user's global table or, when the user has none, the stock one.
pub fn table_paths(project_dir: Option<&Path>) -> Vec<(PathBuf, LibraryScope)> {
    let mut paths = Vec::new();
    if let Some(dir) = project_dir {
        paths.push((dir.join(TABLE_FILE_NAME), LibraryScope::Project));
    }
    let user = user_settings_dir().map(|dir| dir.join(TABLE_FILE_NAME));
    let stock = stock_data_dir().map(|dir| dir.join("template").join(TABLE_FILE_NAME));
    if let Some(global) = [user, stock].into_iter().flatten().find(|path| path.is_file()) {
        paths.push((global, LibraryScope::Global));
    }
    paths
}

/// The enabled libraries of the project's design block table and of the global one. A project row hides a global row
/// with the same nickname. A row whose type is not `KiCad` is an error, as `createPlugin` reports it; a nested table is
/// not read.
pub fn libraries(project: Option<&Project>) -> Libraries {
    let environment = project.map_or_else(design_block_environment, |project| {
        let mut environment = project.environment.clone();
        add_design_block_dir(&mut environment);
        environment
    });
    let project_dir = project.and_then(|project| project.path.parent());
    let mut found = Libraries::default();
    for (path, scope) in table_paths(project_dir) {
        if !path.is_file() {
            continue;
        }
        let table = match LibraryTable::read(&path, LibraryTableType::DesignBlock) {
            Ok(table) => table,
            Err(error) => {
                found.errors.push(format!("{}: {error}", path.display()));
                continue;
            }
        };
        let base_dir = path.parent().unwrap_or(Path::new(""));
        for row in table.rows.iter().filter(|row| !row.disabled) {
            if row.library_type == "Table" {
                continue;
            }
            if !row.library_type.eq_ignore_ascii_case("KiCad") {
                found.errors.push(format!("{}: Unknown library type {} ", row.nickname, row.library_type));
                continue;
            }
            if found.libraries.iter().any(|library| library.nickname == row.nickname) {
                continue;
            }
            found.libraries.push(Library {
                nickname: row.nickname.clone(),
                path: row.resolved_uri(&environment, base_dir),
                description: row.description.clone(),
                scope,
            });
        }
    }
    found
}

fn design_block_environment() -> Environment {
    let mut environment = Environment::from_process();
    add_design_block_dir(&mut environment);
    environment
}

/// `KICAD10_DESIGN_BLOCK_DIR`, which `ENV_VAR::GetPredefinedEnvVars` sets beside the other stock folders.
fn add_design_block_dir(environment: &mut Environment) {
    let name = versioned_env_var_name("DESIGN_BLOCK_DIR");
    if environment.get(&name).is_none()
        && let Some(stock) = stock_data_dir()
    {
        environment.set(&name, &stock.join("blocks").to_string_lossy());
    }
}

/// `DESIGN_BLOCK_PANE::createNewDesignBlockLibrary` and `AddDesignBlockLibrary`: the library folder, and a row in the
/// table of the scope. An existing writable folder is replaced only when `overwrite` is set.
pub fn create_library(
    project: Option<&Project>,
    path: &Path,
    scope: LibraryScope,
    description: &str,
    overwrite: bool,
) -> Result<Vec<FileOp>, DesignBlockError> {
    let mut ops = Vec::new();
    if path.exists() {
        if !super::is_library_writable(path) {
            return Err(DesignBlockError(format!("Library {} is read only.", path.display())));
        }
        if !overwrite {
            return Err(DesignBlockError(format!("Library {} already exists.", path.display())));
        }
        check_deletable(path)?;
        ops.push(FileOp::RemoveDir(path.to_path_buf()));
    }
    ops.push(FileOp::CreateLibrary(path.to_path_buf()));

    let mut nickname = path.file_stem().map(|stem| stem.to_string_lossy().into_owned()).unwrap_or_default();
    if path.extension().and_then(|extension| extension.to_str()) != Some(LIBRARY_EXTENSION) {
        nickname = path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
    }
    if nickname.is_empty() {
        return Err(DesignBlockError(format!("{}: the library path has no name", path.display())));
    }
    let project_dir = project.and_then(|project| project.path.parent());
    let table_path = match scope {
        LibraryScope::Project => {
            project_dir.ok_or_else(|| DesignBlockError("A project library needs an open project.".to_string()))?.join(TABLE_FILE_NAME)
        }
        LibraryScope::Global => user_settings_dir()
            .ok_or_else(|| DesignBlockError("The user settings folder is unknown.".to_string()))?
            .join(TABLE_FILE_NAME),
    };
    let mut table = if table_path.is_file() {
        LibraryTable::read(&table_path, LibraryTableType::DesignBlock).map_err(|error| DesignBlockError(format!("{}: {error}", table_path.display())))?
    } else {
        LibraryTable { table_type: LibraryTableType::DesignBlock, version: None, rows: Vec::new() }
    };
    let environment = project.map_or_else(design_block_environment, |project| project.environment.clone());
    table.rows.push(LibraryTableRow {
        nickname,
        library_type: "KiCad".to_string(),
        uri: normalize_path(path, &environment, project_dir),
        description: description.to_string(),
        ..LibraryTableRow::default()
    });
    ops.push(FileOp::Write { path: table_path, text: table.write() });
    Ok(ops)
}

/// The checks of `DESIGN_BLOCK_IO::DeleteLibrary`: the folder holds only `.kicad_block` folders.
fn check_deletable(path: &Path) -> Result<(), DesignBlockError> {
    let entries = std::fs::read_dir(path).map_err(|_| DesignBlockError(format!("Insufficient permissions to delete folder '{}'.", path.display())))?;
    for entry in entries.filter_map(Result::ok) {
        let entry_path = entry.path();
        if !entry_path.is_dir() {
            return Err(DesignBlockError(format!("Library folder '{}' has unexpected files.", path.display())));
        }
    }
    Ok(())
}

/// `NormalizePath` with KiCad's path variables and the project folder: the variable that removes the most folders wins,
/// then `${KIPRJMOD}`, else the full path.
pub fn normalize_path(path: &Path, environment: &Environment, project_dir: Option<&Path>) -> String {
    let file_dirs = dirs_of(path.parent().unwrap_or(Path::new("")));
    let mut best: Option<(usize, String, Vec<String>)> = None;
    for (name, value) in &environment.variables {
        if name == "KIPRJMOD" || !is_path_variable(name) || !Path::new(value).is_dir() {
            continue;
        }
        let env_dirs = dirs_of(Path::new(value));
        if let Some(rest) = remaining(&env_dirs, &file_dirs)
            && best.as_ref().is_none_or(|(depth, _, _)| env_dirs.len() > *depth)
        {
            best = Some((env_dirs.len(), name.clone(), rest));
        }
    }
    if best.is_none()
        && let Some(project_dir) = project_dir
        && let Some(rest) = remaining(&dirs_of(project_dir), &file_dirs)
    {
        best = Some((0, "KIPRJMOD".to_string(), rest));
    }
    let file_name = path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
    match best {
        None => path.to_string_lossy().into_owned(),
        Some((_, name, rest)) => {
            let mut out = format!("${{{name}}}/");
            for dir in rest {
                out.push_str(&dir);
                out.push('/');
            }
            out.push_str(&file_name);
            out
        }
    }
}

/// The variables of `PGM_BASE::GetLocalEnvVariables`: KiCad's own path variables.
fn is_path_variable(name: &str) -> bool {
    name == "KICAD_USER_TEMPLATE_DIR"
        || ["3DMODEL_DIR", "DESIGN_BLOCK_DIR", "FOOTPRINT_DIR", "SYMBOL_DIR", "TEMPLATE_DIR", "3RD_PARTY"]
            .iter()
            .any(|base| name == versioned_env_var_name(base))
}

fn dirs_of(path: &Path) -> Vec<String> {
    path.components().map(|component| component.as_os_str().to_string_lossy().trim_end_matches(['/', '\\']).to_string()).collect()
}

/// `normalizeAbsolutePaths`: the folders of `file` below `base`, when `base` is one of its folders.
fn remaining(base: &[String], file: &[String]) -> Option<Vec<String>> {
    if base.len() > file.len() {
        return None;
    }
    let same_volume = |a: &String, b: &String| if cfg!(windows) { a.eq_ignore_ascii_case(b) } else { a == b };
    if !base.iter().zip(file).enumerate().all(|(at, (a, b))| if at == 0 { same_volume(a, b) } else { a == b }) {
        return None;
    }
    Some(file[base.len()..].to_vec())
}
