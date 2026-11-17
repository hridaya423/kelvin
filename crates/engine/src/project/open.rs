// Port of the file lookups of KiCad 10.0.8 common/project.cpp, common/paths.cpp and common/libraries/library_manager.cpp.

use std::collections::BTreeMap;
use std::fmt;
use std::path::{Path, PathBuf};

use super::drawing_sheet::DrawingSheet;
use super::env_vars::{Environment, KICAD_MAJOR_VERSION, stock_data_dir};
use super::library_table::{LibraryTable, LibraryTableError, LibraryTableType};
use super::local_settings::LocalSettings;
use super::project_file::{ProjectFile, ProjectFileError};

#[derive(Debug)]
pub enum ProjectError {
    Io { path: PathBuf, message: String },
    ProjectFile { path: PathBuf, error: ProjectFileError },
    LocalSettings { path: PathBuf, error: ProjectFileError },
    LibraryTable { path: PathBuf, error: LibraryTableError },
}

impl fmt::Display for ProjectError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ProjectError::Io { path, message } => write!(f, "{}: {message}", path.display()),
            ProjectError::ProjectFile { path, error } | ProjectError::LocalSettings { path, error } => {
                write!(f, "{}: {error}", path.display())
            }
            ProjectError::LibraryTable { path, error } => write!(f, "{}: {error}", path.display()),
        }
    }
}

impl std::error::Error for ProjectError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LibraryScope {
    Project,
    Global,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LoadedTable {
    pub path: PathBuf,
    pub scope: LibraryScope,
    pub table: LibraryTable,
}

/// A library row with its URI expanded. `exists` says whether the path is on disk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedLibrary {
    pub nickname: String,
    pub library_type: String,
    pub scope: LibraryScope,
    pub path: PathBuf,
    pub exists: bool,
    pub disabled: bool,
}

impl LoadedTable {
    pub fn resolve(&self, environment: &Environment) -> Vec<ResolvedLibrary> {
        let base_dir = self.path.parent().unwrap_or(Path::new(""));
        self.table
            .rows
            .iter()
            .map(|row| {
                let path = row.resolved_uri(environment, base_dir);
                ResolvedLibrary {
                    nickname: row.nickname.clone(),
                    library_type: row.library_type.clone(),
                    scope: self.scope,
                    exists: path.exists(),
                    path,
                    disabled: row.disabled,
                }
            })
            .collect()
    }
}

/// An opened project: its `.kicad_pro`, the files that belong to it, and its library tables.
#[derive(Debug)]
pub struct Project {
    pub path: PathBuf,
    pub name: String,
    pub file: ProjectFile,
    pub local_settings: Option<LocalSettings>,
    pub board_file: Option<PathBuf>,
    pub root_schematics: Vec<PathBuf>,
    pub board_drawing_sheet_file: Option<PathBuf>,
    pub schematic_drawing_sheet_file: Option<PathBuf>,
    pub symbol_tables: Vec<LoadedTable>,
    pub footprint_tables: Vec<LoadedTable>,
    pub environment: Environment,
}

pub fn user_settings_dir() -> Option<PathBuf> {
    let version = format!("{KICAD_MAJOR_VERSION}.0");
    if let Some(home) = std::env::var_os("KICAD_CONFIG_HOME").filter(|home| !home.is_empty()) {
        return Some(PathBuf::from(home).join(version));
    }
    let config_root = if cfg!(windows) {
        PathBuf::from(std::env::var_os("APPDATA")?)
    } else if cfg!(target_os = "macos") {
        PathBuf::from(std::env::var_os("HOME")?).join("Library/Preferences")
    } else {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(".config")))?
    };
    Some(config_root.join("kicad").join(version))
}

fn read_text(path: &Path) -> Result<String, ProjectError> {
    std::fs::read_to_string(path).map_err(|error| ProjectError::Io { path: path.to_path_buf(), message: error.to_string() })
}

fn existing(path: PathBuf) -> Option<PathBuf> {
    path.is_file().then_some(path)
}

fn load_table(path: &Path, scope: LibraryScope, expected: LibraryTableType) -> Result<Option<LoadedTable>, ProjectError> {
    if !path.is_file() {
        return Ok(None);
    }
    let table = LibraryTable::read(path, expected).map_err(|error| ProjectError::LibraryTable { path: path.to_path_buf(), error })?;
    Ok(Some(LoadedTable { path: path.to_path_buf(), scope, table }))
}

impl Project {
    /// Opens a project with the process environment.
    pub fn open(project_file: &Path) -> Result<Project, ProjectError> {
        Project::open_with(project_file, Environment::from_process(), user_settings_dir(), stock_data_dir())
    }

    /// Opens a project. `settings_dir` holds the user's global library tables. When it has none, KiCad copies the stock tables
    /// from `stock_dir`, so those are the global tables here.
    pub fn open_with(
        project_file: &Path,
        mut environment: Environment,
        settings_dir: Option<PathBuf>,
        stock_dir: Option<PathBuf>,
    ) -> Result<Project, ProjectError> {
        let text = read_text(project_file)?;
        let file = ProjectFile::parse(&text).map_err(|error| ProjectError::ProjectFile { path: project_file.to_path_buf(), error })?;
        let dir = project_file.parent().unwrap_or(Path::new("")).to_path_buf();
        let name = project_file.file_stem().map(|stem| stem.to_string_lossy().into_owned()).unwrap_or_default();

        environment.set("KIPRJMOD", &dir.to_string_lossy());
        environment.set("PROJECTNAME", &name);
        for (variable, value) in file.text_variables() {
            environment.variables.insert(variable, value);
        }

        let local_path = dir.join(format!("{name}.kicad_prl"));
        let local_settings = match existing(local_path.clone()) {
            Some(path) => {
                let local = LocalSettings::parse(&read_text(&path)?).map_err(|error| ProjectError::LocalSettings { path, error })?;
                Some(local)
            }
            None => None,
        };

        let top_level: Vec<PathBuf> = file.top_level_sheets().into_iter().map(|sheet| dir.join(sheet.filename)).collect();
        let root_schematics = if top_level.is_empty() { existing(dir.join(format!("{name}.kicad_sch"))).into_iter().collect() } else { top_level };

        let drawing_sheet_path = |name: String| (!name.is_empty()).then(|| dir.join(environment.expand(&name, true)));

        let tables = |file_name: &str, expected: LibraryTableType| -> Result<Vec<LoadedTable>, ProjectError> {
            let mut loaded = Vec::new();
            loaded.extend(load_table(&dir.join(file_name), LibraryScope::Project, expected)?);
            let user = settings_dir.as_ref().map(|settings| settings.join(file_name));
            let stock = stock_dir.as_ref().map(|stock| stock.join("template").join(file_name));
            let global = [user, stock].into_iter().flatten().find(|path| path.is_file());
            if let Some(global) = global {
                loaded.extend(load_table(&global, LibraryScope::Global, expected)?);
            }
            Ok(loaded)
        };

        Ok(Project {
            board_file: existing(dir.join(format!("{name}.kicad_pcb"))),
            root_schematics,
            board_drawing_sheet_file: drawing_sheet_path(file.board_drawing_sheet_file()),
            schematic_drawing_sheet_file: drawing_sheet_path(file.schematic_drawing_sheet_file()),
            symbol_tables: tables("sym-lib-table", LibraryTableType::Symbol)?,
            footprint_tables: tables("fp-lib-table", LibraryTableType::Footprint)?,
            local_settings,
            path: project_file.to_path_buf(),
            name,
            file,
            environment,
        })
    }

    pub fn text_variables(&self) -> BTreeMap<String, String> {
        self.file.text_variables()
    }

    pub fn symbol_libraries(&self) -> Vec<ResolvedLibrary> {
        self.symbol_tables.iter().flat_map(|table| table.resolve(&self.environment)).collect()
    }

    pub fn footprint_libraries(&self) -> Vec<ResolvedLibrary> {
        self.footprint_tables.iter().flat_map(|table| table.resolve(&self.environment)).collect()
    }
}

/// Reads the drawing sheet at `path`, or KiCad's built-in one when the project names none.
pub fn read_drawing_sheet(path: Option<&Path>) -> Result<DrawingSheet, ProjectError> {
    match path {
        Some(path) => DrawingSheet::parse(&read_text(path)?).map_err(|error| ProjectError::Io { path: path.to_path_buf(), message: error.to_string() }),
        None => Ok(DrawingSheet::default_sheet()),
    }
}
