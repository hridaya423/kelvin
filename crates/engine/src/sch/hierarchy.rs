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

/// A top-level sheet: the screen of its file and its identifier, which the project file can set.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TopLevel {
    pub screen: usize,
    pub uuid: Kiid,
}

/// An entry of the project file's `schematic.top_level_sheets`. A nil identifier keeps the file's own.
#[derive(Debug, Clone, PartialEq)]
pub struct TopLevelSheetInfo {
    pub file_name: String,
    pub name: String,
    pub uuid: Kiid,
}

/// A schematic loaded from its top-level sheet files.
#[derive(Debug, Clone)]
pub struct Schematic {
    /// A file used by several sheets has one screen.
    pub screens: Vec<LoadedScreen>,
    pub top_levels: Vec<TopLevel>,
    /// For each screen, the screen of each sheet item in item order: `sheet_screens[s][k]` serves the `k`-th sheet
    /// of screen `s`.
    pub sheet_screens: Vec<Vec<usize>>,
    pub hierarchy: Vec<SheetPath>,
    pub project_name: String,
    pub embedded_fonts: bool,
    pub embedded_files: EmbeddedFiles,
    /// Messages for sub-sheets that did not load, as `m_error` collects them.
    pub errors: Vec<String>,
    pub variants: super::variants::SchematicVariants,
}

impl Schematic {
    /// The context for saving one screen as the editor saves it.
    pub fn save_context(&self, screen: usize) -> SaveContext {
        let top_level_sheet = self.top_levels.iter().any(|top| top.screen == screen);
        SaveContext {
            ordinal_path: self.hierarchy.iter().find(|path| path.screen == screen).map(|path| path.path.clone()),
            current_project_keys: self.top_levels.iter().map(|top| top.uuid).collect(),
            project_name: self.project_name.clone(),
            sheet_paths: self.hierarchy.iter().map(|path| path.path.clone()).collect(),
            root_page: if top_level_sheet { self.screens[screen].screen.root_page.clone() } else { None },
            embedded: (self.top_levels[0].screen == screen).then(|| (self.embedded_fonts, self.embedded_files.clone())),
            clipboard: None,
        }
    }

    /// The number of sheet paths, which is the sheet count a project reports.
    pub fn sheet_count(&self) -> usize {
        self.hierarchy.len()
    }

    /// `SCHEMATIC::RefreshHierarchy`, after a change to the sheets or to `sheet_screens`.
    pub fn refresh_hierarchy(&mut self) {
        self.hierarchy = build_sheet_list(self);
    }

    /// The absolute file of a sheet that `parent` holds, as `loadHierarchy` resolves it.
    pub fn sheet_file(&self, parent: usize, sheet: &Sheet) -> PathBuf {
        let directory = self.screens[parent].file.parent().map(Path::to_path_buf).unwrap_or_default();
        let file_name = PathBuf::from(sheet.file_name());
        normalize(&if file_name.is_absolute() { file_name } else { directory.join(file_name) })
    }
}

/// `PROJECT_FILE::LoadFromFile` for `schematic.top_level_sheets`: a project without the list has its `<name>.kicad_sch`,
/// and an entry whose file is missing takes that file when it exists. A project without a numeric `meta.version` fails
/// `JSON_SETTINGS::LoadFromFile` and keeps its list as read.
pub fn project_top_level_sheets(project_json: &str, project_dir: &Path, project_name: &str) -> Vec<TopLevelSheetInfo> {
    let json: serde_json::Value = serde_json::from_str(project_json).unwrap_or_default();
    let text = |entry: &serde_json::Value, key: &str| entry.get(key).and_then(|v| v.as_str()).unwrap_or_default().to_string();
    let mut sheets: Vec<TopLevelSheetInfo> = json
        .pointer("/schematic/top_level_sheets")
        .and_then(|list| list.as_array())
        .map(|list| {
            list.iter()
                .filter(|entry| entry.is_object())
                .map(|entry| TopLevelSheetInfo {
                    file_name: text(entry, "filename"),
                    name: text(entry, "name"),
                    uuid: entry.get("uuid").and_then(|v| v.as_str()).map_or(Kiid::NIL, super::common::kiid_from_string),
                })
                .collect()
        })
        .unwrap_or_default();
    if !json.pointer("/meta/version").is_some_and(|version| version.is_i64() || version.is_u64()) {
        return sheets;
    }
    let default_file = format!("{project_name}.kicad_sch");
    if sheets.is_empty() {
        sheets.push(TopLevelSheetInfo { file_name: default_file.clone(), name: project_name.to_string(), uuid: Kiid::NIL });
    }
    for sheet in &mut sheets {
        if !project_dir.join(&sheet.file_name).exists() && project_dir.join(&default_file).exists() {
            sheet.file_name = default_file.clone();
            sheet.name = project_name.to_string();
        }
    }
    sheets
}

/// `LoadSchematicFile` for one root file. The project name is the stem of the project file, or empty without one.
pub fn load_schematic(root_file: &Path, project_name: &str) -> Result<Schematic, LoadError> {
    load_top_level_sheets(&[(root_file.to_path_buf(), Kiid::NIL)], project_name)
}

/// `LoadSchematicFile` for each top-level sheet file, as the editor opens a project. A sheet takes the identifier
/// given with its file unless that is nil. Sub-sheet screens are shared between the top-level sheets.
pub fn load_top_level_sheets(files: &[(PathBuf, Kiid)], project_name: &str) -> Result<Schematic, LoadError> {
    let mut schematic = Schematic {
        screens: Vec::new(),
        top_levels: Vec::new(),
        sheet_screens: Vec::new(),
        hierarchy: Vec::new(),
        project_name: project_name.to_string(),
        embedded_fonts: false,
        embedded_files: EmbeddedFiles::default(),
        errors: Vec::new(),
        variants: Default::default(),
    };
    for (file, uuid) in files {
        let file = normalize(&std::path::absolute(file).map_err(|error| LoadError::Io { file: file.clone(), error })?);
        let index = match schematic.screens.iter().position(|loaded| loaded.file == file) {
            Some(existing) => existing,
            None => {
                let legacy = is_legacy_file(&file);
                let reader = if legacy { Reader::Legacy { root_uuid: None } } else { Reader::SExpr { root: true } };
                let mut screen = read_screen(&file, reader)?;
                take_embedded(&mut schematic, &screen);
                fixup_embedded_data(&mut screen, &schematic.embedded_files);
                let legacy_root = legacy.then_some(screen.uuid);
                let index = push_screen(&mut schematic, file, screen);
                load_children(&mut schematic, index, &mut vec![index], legacy_root);
                index
            }
        };
        let uuid = if *uuid == Kiid::NIL { schematic.screens[index].screen.uuid } else { *uuid };
        schematic.top_levels.push(TopLevel { screen: index, uuid });
    }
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
/// `legacy_root` is the root screen's identifier when the legacy reader loads the hierarchy; it gives each sub-sheet
/// file the extension `.sch`.
fn load_children(schematic: &mut Schematic, parent: usize, ancestors: &mut Vec<usize>, legacy_root: Option<Kiid>) {
    let directory = schematic.screens[parent].file.parent().map(Path::to_path_buf).unwrap_or_default();
    let sheets: Vec<Sheet> = schematic.screens[parent].screen.sheets().cloned().collect();
    for sheet in sheets {
        let file_name = PathBuf::from(sheet.file_name());
        let mut file = normalize(&if file_name.is_absolute() { file_name } else { directory.join(file_name) });
        if legacy_root.is_some() {
            file.set_extension("sch");
        }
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
        let reader = match legacy_root {
            Some(root_uuid) => Reader::Legacy { root_uuid: Some(root_uuid) },
            None => Reader::SExpr { root: false },
        };
        let screen = match read_screen(&file, reader) {
            Ok(mut screen) => {
                take_embedded(schematic, &screen);
                fixup_embedded_data(&mut screen, &schematic.embedded_files);
                screen
            }
            Err(error) => {
                schematic.errors.push(error.to_string());
                Screen::new()
            }
        };
        let index = push_screen(schematic, file, screen);
        schematic.sheet_screens[parent].push(index);
        ancestors.push(index);
        load_children(schematic, index, ancestors, legacy_root);
        ancestors.pop();
    }
}

/// The reader that `EESCHEMA_HELPERS::LoadSchematic` picks: the legacy reader for a root file that is not
/// `.kicad_sch`. A file of another extension that does not start as a legacy file stays with the S-expression reader.
fn is_legacy_file(file: &Path) -> bool {
    if file.to_string_lossy().ends_with("kicad_sch") {
        return false;
    }
    let Ok(bytes) = std::fs::read(file) else { return false };
    let head = String::from_utf8_lossy(&bytes[..bytes.len().min(256)]).into_owned();
    head.lines().map(str::trim_start).find(|line| !line.is_empty()).is_some_and(|line| line.starts_with("EESchema"))
}

enum Reader {
    SExpr { root: bool },
    /// `root_uuid` is the root screen's identifier, `None` for the root file itself.
    Legacy { root_uuid: Option<Kiid> },
}

fn read_screen(file: &Path, reader: Reader) -> Result<Screen, LoadError> {
    let io = |error| LoadError::Io { file: file.to_path_buf(), error };
    match reader {
        Reader::SExpr { root } => {
            let source = std::fs::read_to_string(file).map_err(io)?;
            parse_screen(&source, root).map_err(|error| LoadError::Parse { file: file.to_path_buf(), error })
        }
        Reader::Legacy { root_uuid } => {
            let bytes = std::fs::read(file).map_err(io)?;
            crate::import::kicad_legacy::schematic::load_screen(&bytes, root_uuid).map_err(|error| LoadError::Parse {
                file: file.to_path_buf(),
                error: SchError::Parse { offset: error.offset, message: error.to_string() },
            })
        }
    }
}

fn push_screen(schematic: &mut Schematic, file: PathBuf, screen: Screen) -> usize {
    schematic.screens.push(LoadedScreen { file, screen });
    schematic.sheet_screens.push(Vec::new());
    schematic.screens.len() - 1
}

/// `wxFileName::Normalize` of the dots, which `MakeAbsolute` applies.
pub(crate) fn normalize(path: &Path) -> PathBuf {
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

/// `BuildSheetListSortedByPageNumbers`: one `BuildSheetList` per top-level sheet, each numbering its own virtual
/// pages, then one sort.
fn build_sheet_list(schematic: &Schematic) -> Vec<SheetPath> {
    let mut hierarchy = Vec::new();
    for top in &schematic.top_levels {
        let loaded = &schematic.screens[top.screen];
        let root_page = loaded.screen.root_page.clone().unwrap_or_default();
        let root_file = loaded.file.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
        let root_path = KiidPath(vec![top.uuid]);
        let mut list =
            vec![SheetPath { path: root_path.clone(), screen: top.screen, page_number: root_page, virtual_page_number: 1 }];
        add_children(schematic, top.screen, &root_file, &root_path, &mut list);
        hierarchy.extend(list);
    }
    sort_by_page_numbers(&mut hierarchy);
    hierarchy
}

/// The recursion of `BuildSheetList`, with sheets in `GetSheets` order.
fn add_children(schematic: &Schematic, screen: usize, parent_file: &str, parent_path: &KiidPath, list: &mut Vec<SheetPath>) {
    let mut sheets: Vec<(&Sheet, usize)> =
        schematic.screens[screen].screen.sheets().zip(schematic.sheet_screens[screen].iter().copied()).collect();
    sheets.sort_by_key(|(sheet, _)| (sheet.position.x, sheet.position.y, sheet.uuid));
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

/// `SCH_SHEET_LIST::SortByPageNumbers`, which numbers the virtual pages again.
pub fn sort_by_page_numbers(list: &mut [SheetPath]) {
    list.sort_by(|a, b| {
        compare_page_num(&a.page_number, &b.page_number).then(a.virtual_page_number.cmp(&b.virtual_page_number))
    });
    for (index, path) in list.iter_mut().enumerate() {
        path.virtual_page_number = index + 1;
    }
}

/// `wxString::ToLong` in base 10, with a 32-bit `long` as on Windows.
pub fn to_long(text: &str) -> Option<i32> {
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
