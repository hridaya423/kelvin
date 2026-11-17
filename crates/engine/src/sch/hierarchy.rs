// Port of KiCad 10.0.8 eeschema/sch_io/kicad_sexpr/sch_io_kicad_sexpr.cpp (LoadSchematicFile, loadHierarchy) and
// eeschema/sch_sheet_path.cpp (BuildSheetList, SortByPageNumbers, ComparePageNum, GetOrdinalPath).

use std::cmp::Ordering;
use std::fmt;
use std::path::{Component, Path, PathBuf};

use crate::kiid::Kiid;

use super::common::KiidPath;
use super::embedded::EmbeddedFiles;
use super::lib_symbol::str_num_cmp;
use super::sch_read::{fixup_embedded_data, parse_screen};
use super::sch_write::SaveContext;
use super::screen::Screen;
use super::sheet::Sheet;
use super::SchError;

#[derive(Debug)]
pub enum LoadError {
    Io { file: PathBuf, error: std::io::Error },
    Parse { file: PathBuf, error: SchError },
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LoadError::Io { file, error } => write!(f, "{}: {error}", file.display()),
            LoadError::Parse { file, error } => write!(f, "{}: {error}", file.display()),
        }
    }
}

impl std::error::Error for LoadError {}

#[derive(Debug, Clone)]
pub struct LoadedScreen {
    /// The absolute, normalised file name, as `SCH_SCREEN::GetFileName` holds it. Empty for a sheet that names an
    /// ancestor's file.
    pub file: PathBuf,
    pub screen: Screen,
}

/// One entry of `SCHEMATIC::Hierarchy()`.
#[derive(Debug, Clone, PartialEq)]
pub struct SheetPath {
    /// `SCH_SHEET_PATH::Path()`.
    pub path: KiidPath,
    /// The index in `Schematic::screens` of the last sheet's screen.
    pub screen: usize,
    pub page_number: String,
    pub virtual_page_number: usize,
}

/// A schematic loaded from its root file, with one top-level sheet.
#[derive(Debug, Clone)]
pub struct Schematic {
    /// `screens[0]` belongs to the root sheet. A file used by several sheets has one screen.
    pub screens: Vec<LoadedScreen>,
    /// For each screen, the screen of each sheet item in item order: `sheet_screens[s][k]` serves the `k`-th sheet
    /// of screen `s`.
    pub sheet_screens: Vec<Vec<usize>>,
    pub hierarchy: Vec<SheetPath>,
    pub project_name: String,
    pub embedded_fonts: bool,
    pub embedded_files: EmbeddedFiles,
    /// Messages for sub-sheets that did not load, as `m_error` collects them.
    pub errors: Vec<String>,
}

impl Schematic {
    pub fn root_uuid(&self) -> Kiid {
        self.screens[0].screen.uuid
    }

    /// The context for saving one screen as the editor saves it.
    pub fn save_context(&self, screen: usize) -> SaveContext {
        SaveContext {
            ordinal_path: self.hierarchy.iter().find(|path| path.screen == screen).map(|path| path.path.clone()),
            current_project_keys: vec![self.root_uuid()],
            project_name: self.project_name.clone(),
            sheet_paths: self.hierarchy.iter().map(|path| path.path.clone()).collect(),
            root_page: if screen == 0 { self.screens[0].screen.root_page.clone() } else { None },
            embedded: (screen == 0).then(|| (self.embedded_fonts, self.embedded_files.clone())),
        }
    }
}

/// `LoadSchematicFile` for a root file. The project name is the stem of the project file, or empty without one.
pub fn load_schematic(root_file: &Path, project_name: &str) -> Result<Schematic, LoadError> {
    let root_file = normalize(&std::path::absolute(root_file).map_err(|error| LoadError::Io { file: root_file.into(), error })?);
    let source = std::fs::read_to_string(&root_file).map_err(|error| LoadError::Io { file: root_file.clone(), error })?;
    let screen = parse_screen(&source, true).map_err(|error| LoadError::Parse { file: root_file.clone(), error })?;
    let mut schematic = Schematic {
        screens: Vec::new(),
        sheet_screens: Vec::new(),
        hierarchy: Vec::new(),
        project_name: project_name.to_string(),
        embedded_fonts: false,
        embedded_files: EmbeddedFiles::default(),
        errors: Vec::new(),
    };
    take_embedded(&mut schematic, &screen);
    schematic.screens.push(LoadedScreen { file: root_file, screen });
    schematic.sheet_screens.push(Vec::new());
    load_children(&mut schematic, 0, &mut vec![0]);
    schematic.hierarchy = build_sheet_list(&schematic);
    Ok(schematic)
}

/// The schematic's embedded data: each file adds its embedded files, and the last `embedded_fonts` token wins.
fn take_embedded(schematic: &mut Schematic, screen: &Screen) {
    if let Some(fonts) = screen.embedded_fonts {
        schematic.embedded_fonts = fonts;
    }
    for (name, file) in &screen.embedded_files.0 {
        schematic.embedded_files.0.insert(name.clone(), file.clone());
    }
}

/// The `loadHierarchy` recursion below one screen. `ancestors` holds the screens of the current sheet path.
fn load_children(schematic: &mut Schematic, parent: usize, ancestors: &mut Vec<usize>) {
    let directory = schematic.screens[parent].file.parent().map(Path::to_path_buf).unwrap_or_default();
    let sheets: Vec<Sheet> = schematic.screens[parent].screen.sheets().cloned().collect();
    for sheet in sheets {
        let file_name = PathBuf::from(sheet.file_name());
        let file = normalize(&if file_name.is_absolute() { file_name } else { directory.join(file_name) });
        if ancestors.iter().any(|&a| schematic.screens[a].file == file) {
            schematic.errors.push(format!(
                "Could not load sheet '{}' because it already appears as a direct ancestor in the schematic hierarchy.",
                file.display()
            ));
            let index = push_screen(schematic, PathBuf::new(), Screen::new());
            schematic.sheet_screens[parent].push(index);
            continue;
        }
        if let Some(existing) = schematic.screens.iter().position(|loaded| loaded.file == file) {
            schematic.sheet_screens[parent].push(existing);
            continue;
        }
        let screen = match std::fs::read_to_string(&file) {
            Ok(source) => match parse_screen(&source, false) {
                Ok(mut screen) => {
                    take_embedded(schematic, &screen);
                    fixup_embedded_data(&mut screen, &schematic.embedded_files);
                    screen
                }
                Err(error) => {
                    schematic.errors.push(format!("{}: {error}", file.display()));
                    Screen::new()
                }
            },
            Err(error) => {
                schematic.errors.push(format!("{}: {error}", file.display()));
                Screen::new()
            }
        };
        let index = push_screen(schematic, file, screen);
        schematic.sheet_screens[parent].push(index);
        ancestors.push(index);
        load_children(schematic, index, ancestors);
        ancestors.pop();
    }
}

fn push_screen(schematic: &mut Schematic, file: PathBuf, screen: Screen) -> usize {
    schematic.screens.push(LoadedScreen { file, screen });
    schematic.sheet_screens.push(Vec::new());
    schematic.screens.len() - 1
}

/// `wxFileName::Normalize` of the dots, which `MakeAbsolute` applies.
fn normalize(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other),
        }
    }
    out
}

/// `BuildSheetListSortedByPageNumbers` for the one top-level sheet.
fn build_sheet_list(schematic: &Schematic) -> Vec<SheetPath> {
    let mut list = Vec::new();
    let root = &schematic.screens[0].screen;
    let root_page = root.root_page.clone().unwrap_or_default();
    let root_file = schematic.screens[0].file.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
    list.push(SheetPath { path: KiidPath(vec![root.uuid]), screen: 0, page_number: root_page, virtual_page_number: 1 });
    add_children(schematic, 0, &root_file, &KiidPath(vec![root.uuid]), &mut list);
    sort_by_page_numbers(&mut list);
    list
}

/// The recursion of `BuildSheetList`, with sheets in `GetSheets` order.
fn add_children(schematic: &Schematic, screen: usize, parent_file: &str, parent_path: &KiidPath, list: &mut Vec<SheetPath>) {
    let mut sheets: Vec<(&Sheet, usize)> =
        schematic.screens[screen].screen.sheets().zip(schematic.sheet_screens[screen].iter().copied()).collect();
    sheets.sort_by(|(a, _), (b, _)| (a.position.x, a.position.y, a.uuid).cmp(&(b.position.x, b.position.y, b.uuid)));
    for (sheet, child_screen) in sheets {
        if sheet.file_name() == parent_file {
            continue;
        }
        let mut path = parent_path.clone();
        path.0.push(sheet.uuid);
        list.push(SheetPath {
            path: path.clone(),
            screen: child_screen,
            page_number: sheet.page_number(parent_path).to_string(),
            virtual_page_number: list.len() + 1,
        });
        add_children(schematic, child_screen, sheet.file_name(), &path, list);
    }
}

fn sort_by_page_numbers(list: &mut [SheetPath]) {
    list.sort_by(|a, b| {
        compare_page_num(&a.page_number, &b.page_number).then(a.virtual_page_number.cmp(&b.virtual_page_number))
    });
    for (index, path) in list.iter_mut().enumerate() {
        path.virtual_page_number = index + 1;
    }
}

/// `wxString::ToLong` in base 10, with a 32-bit `long` as on Windows.
fn to_long(text: &str) -> Option<i32> {
    let trimmed = text.trim_start_matches([' ', '\t', '\n', '\r', '\x0b', '\x0c']);
    let digits = trimmed.strip_prefix(['+', '-']).unwrap_or(trimmed);
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    trimmed.parse().ok()
}

/// `SCH_SHEET::ComparePageNum`.
pub fn compare_page_num(a: &str, b: &str) -> Ordering {
    if a == b {
        return Ordering::Equal;
    }
    match (to_long(a), to_long(b)) {
        (Some(a), Some(b)) => {
            if a < b {
                Ordering::Less
            } else {
                Ordering::Greater
            }
        }
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => str_num_cmp(a, b),
    }
}

impl Schematic {
    /// The number of sheet paths, which is the sheet count a project reports.
    pub fn sheet_count(&self) -> usize {
        self.hierarchy.len()
    }
}
