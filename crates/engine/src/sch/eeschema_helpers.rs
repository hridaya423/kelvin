// Port of KiCad 10.0.8 eeschema/eeschema_helpers.cpp (LoadSchematic), with the load fix-ups it calls from
// eeschema/sch_sheet_path.cpp (UpdateSymbolInstanceData, UpdateSheetInstanceData, CheckForMissingSymbolInstances,
// SetInitialPageNumbers, RepairPageNumbers) and eeschema/sch_screen.cpp (FixLegacyPowerSymbolMismatches).

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use crate::kiid::Kiid;
use crate::sch::common::KiidPath;
use crate::project::project_file::ProjectFile;

use super::field::FieldId;
use super::hierarchy::{
    LoadError, Schematic, SheetPath, TopLevelSheetInfo, compare_page_num, load_top_level_sheets, project_top_level_sheets,
};
use super::lib_symbol::{LibItem, PinType, PowerKind};
use super::screen::{LegacySymbolInstance, SchItem};
use super::sheet::SheetInstance;
use super::symbol::SymbolInstance;

/// A schematic as `LoadSchematic` leaves it, with the project it was opened in.
pub struct LoadedSchematic {
    pub schematic: Schematic,
    /// The name of each top-level sheet.
    pub top_names: Vec<String>,
    /// `SCHEMATIC::Hierarchy()` after the page numbers are repaired, as indices into `schematic.hierarchy`, which keeps
    /// the order the connection graph runs in.
    pub hierarchy: Vec<usize>,
    pub project: Option<ProjectFile>,
    pub project_dir: PathBuf,
}

/// `EESCHEMA_HELPERS::LoadSchematic` as `kicad-cli` calls it.
pub fn load_schematic(file: &Path) -> Result<LoadedSchematic, LoadError> {
    load_schematic_with(file, load_top_level_sheets)
}

/// `LoadSchematic` with the files of the top-level sheets read by `read`: an editor passes the schematic it holds.
pub fn load_schematic_with(
    file: &Path,
    read: impl FnOnce(&[(PathBuf, Kiid)], &str) -> Result<Schematic, LoadError>,
) -> Result<LoadedSchematic, LoadError> {
    let sch_file = std::path::absolute(file).map_err(|error| LoadError::Io { file: file.to_path_buf(), error })?;
    let pro = sch_file.with_extension("kicad_pro");
    let project_text = std::fs::read_to_string(&pro).ok();
    let project = project_text.as_deref().and_then(|text| ProjectFile::parse(text).ok());
    let project_dir = sch_file.parent().map(Path::to_path_buf).unwrap_or_default();
    let project_name = if project.is_some() { stem(&pro) } else { String::new() };
    let project_sheets: Vec<TopLevelSheetInfo> = match &project_text {
        Some(text) if project.is_some() => project_top_level_sheets(text, &project_dir, &project_name),
        _ => Vec::new(),
    };
    let named = project_sheets.iter().find(|info| same_file(&project_dir.join(&info.file_name), &sch_file));
    let (schematic, top_names) = if project_sheets.len() > 1 && named.is_some() && sch_file.exists() {
        let present: Vec<&TopLevelSheetInfo> = project_sheets.iter().filter(|info| project_dir.join(&info.file_name).exists()).collect();
        let files: Vec<(PathBuf, Kiid)> = present.iter().map(|info| (project_dir.join(&info.file_name), info.uuid)).collect();
        let names = present.iter().map(|info| info.name.clone()).collect();
        (read(&files, &project_name)?, names)
    } else {
        let name = named.map(|info| info.name.clone()).filter(|name| !name.is_empty()).unwrap_or_else(|| "Root".to_string());
        (read(&[(sch_file.clone(), Kiid::NIL)], &project_name)?, vec![name])
    };
    let instance_project = if project_name.is_empty() { stem(&sch_file) } else { project_name };
    Ok(loaded_from(schematic, top_names, &instance_project, project, project_dir))
}

/// The fix-ups that `LoadSchematic` runs on the sheets it read, applied to a schematic in memory. `instance_project`
/// names the project of the symbol instances that `CheckForMissingSymbolInstances` adds.
pub fn loaded_from(
    mut schematic: Schematic,
    top_names: Vec<String>,
    instance_project: &str,
    project: Option<ProjectFile>,
    project_dir: PathBuf,
) -> LoadedSchematic {
    let root = schematic.top_levels[0].screen;
    let version = schematic.screens[root].screen.version;
    if version < 20221002 {
        let instances = schematic.screens[root].screen.legacy_symbol_instances.clone();
        update_symbol_instance_data(&mut schematic, &instances);
    }
    let sheet_instances = schematic.screens[root].screen.legacy_sheet_instances.clone();
    update_sheet_instance_data(&mut schematic, &sheet_instances);
    if version < 20230221 {
        fix_legacy_power_symbol_mismatches(&mut schematic);
    }
    let sim_project_dir = project.as_ref().map(|_| project_dir.as_path());
    let text_variables = project.as_ref().map(|p| p.text_variables()).unwrap_or_default();
    let environment = crate::sim::lib_mgr::sim_environment(&text_variables, sim_project_dir);
    crate::sim::migrate::migrate_sim_models(&mut schematic, sim_project_dir, &environment);
    schematic.load_variants(super::variants::descriptions_from_json(project.as_ref().and_then(|p| p.get("schematic.variants"))));
    check_for_missing_symbol_instances(&mut schematic, instance_project);
    if schematic.hierarchy.iter().all(|path| path.page_number.is_empty()) {
        for index in 0..schematic.hierarchy.len() {
            set_page_number(&mut schematic, index, &(index + 1).to_string());
        }
    } else {
        repair_page_numbers(&mut schematic);
    }
    let mut hierarchy: Vec<usize> = (0..schematic.hierarchy.len()).collect();
    hierarchy.sort_by(|&a, &b| compare_page_num(&schematic.hierarchy[a].page_number, &schematic.hierarchy[b].page_number));
    LoadedSchematic { schematic, top_names, hierarchy, project, project_dir }
}

/// `SCH_SHEET_LIST::UpdateSheetInstanceData` with the root screen's `(sheet_instances)` pages.
fn update_sheet_instance_data(schematic: &mut Schematic, instances: &[(KiidPath, String)]) {
    for index in 0..schematic.hierarchy.len() {
        if let Some((_, page)) = instances.iter().find(|(instance_path, _)| *instance_path == schematic.hierarchy[index].path) {
            set_page_number(schematic, index, page);
        }
    }
}

/// `SCH_SHEET_PATH::SetPageNumber`: the last sheet of the path gets an instance for its parent path if it lacks one
/// (`addInstance`), and the instance gets the page. A top-level sheet's instance is its root instance.
fn set_page_number(schematic: &mut Schematic, index: usize, page: &str) {
    let SheetPath { path, screen, .. } = schematic.hierarchy[index].clone();
    schematic.hierarchy[index].page_number = page.to_string();
    let (&last, parent) = path.0.split_last().expect("a sheet path holds at least one sheet");
    if parent.is_empty() {
        schematic.screens[screen].screen.root_page = Some(page.to_string());
        return;
    }
    let parent = KiidPath(parent.to_vec());
    let Some(parent_screen) = schematic.hierarchy.iter().find(|candidate| candidate.path == parent).map(|candidate| candidate.screen) else {
        return;
    };
    for item in &mut schematic.screens[parent_screen].screen.items {
        let SchItem::Sheet(sheet) = item else { continue };
        if sheet.uuid != last {
            continue;
        }
        if !sheet.instances.iter().any(|instance| instance.path == parent) {
            sheet.instances.push(SheetInstance { path: parent.clone(), page_number: String::new(), project_name: String::new(), variants: Default::default() });
        }
        if let Some(instance) = sheet.instances.iter_mut().find(|instance| instance.path == parent) {
            instance.page_number = page.to_string();
        }
    }
}

/// `SCH_SHEET_LIST::RepairPageNumbers`.
fn repair_page_numbers(schematic: &mut Schematic) {
    let reserved: BTreeSet<String> =
        schematic.hierarchy.iter().map(|path| path.page_number.clone()).filter(|page| !page.is_empty()).collect();
    let mut assigned: BTreeSet<String> = BTreeSet::new();
    let mut next_page = 1;
    for index in 0..schematic.hierarchy.len() {
        let current = &schematic.hierarchy[index].page_number;
        if !current.is_empty() && assigned.insert(current.clone()) {
            continue;
        }
        let mut page = next_page.to_string();
        while reserved.contains(&page) || assigned.contains(&page) {
            next_page += 1;
            page = next_page.to_string();
        }
        assigned.insert(page.clone());
        set_page_number(schematic, index, &page);
        next_page += 1;
    }
}

fn stem(path: &Path) -> String {
    path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default()
}

/// `wxFileName::SameAs` on Windows: the absolute names compare without case.
pub fn same_file(a: &Path, b: &Path) -> bool {
    let key = |path: &Path| {
        std::path::absolute(path).map(|p| p.components().map(|c| c.as_os_str().to_string_lossy().to_lowercase()).collect::<Vec<_>>())
    };
    matches!((key(a), key(b)), (Ok(a), Ok(b)) if a == b)
}

/// `SCH_SHEET_LIST::UpdateSymbolInstanceData`.
pub(crate) fn update_symbol_instance_data(schematic: &mut Schematic, instances: &[LegacySymbolInstance]) {
    for sheet in schematic.hierarchy.clone() {
        for item in &mut schematic.screens[sheet.screen].screen.items {
            let SchItem::Symbol(symbol) = item else { continue };
            let mut path = sheet.path.clone();
            path.0.push(symbol.uuid);
            let Some(found) = instances.iter().find(|r| r.path == path) else { continue };
            let mut instance = SymbolInstance::new(sheet.path.clone());
            instance.reference = found.reference.clone();
            instance.unit = found.unit;
            symbol.add_hierarchical_reference(instance);
            symbol.field_mut(FieldId::Reference).set_text(&found.reference);
            if !found.value.is_empty() {
                symbol.field_mut(FieldId::Value).set_text(&found.value);
            }
            if !found.footprint.is_empty() {
                symbol.field_mut(FieldId::Footprint).set_text(&found.footprint);
            }
            symbol.update_prefix();
        }
    }
}

/// `SCH_SCREEN::FixLegacyPowerSymbolMismatches` for every screen.
fn fix_legacy_power_symbol_mismatches(schematic: &mut Schematic) {
    for loaded in &mut schematic.screens {
        let screen = &mut loaded.screen;
        for index in 0..screen.items.len() {
            let SchItem::Symbol(symbol) = &screen.items[index] else { continue };
            let Some(lib) = screen.lib_symbols.get(&symbol.sch_symbol_library_name()) else { continue };
            if lib.power != PowerKind::Global {
                continue;
            }
            let first_pin = lib.items.iter().find_map(|item| match item {
                LibItem::Pin(pin) => Some(pin),
                _ => None,
            });
            let Some(pin) = first_pin.filter(|pin| pin.kind == PinType::PowerIn && !pin.visible) else { continue };
            let name = pin.name.clone();
            if let SchItem::Symbol(symbol) = &mut screen.items[index] {
                symbol.field_mut(FieldId::Value).set_text(&name);
            }
        }
    }
}

/// `SCH_SHEET_LIST::CheckForMissingSymbolInstances`.
fn check_for_missing_symbol_instances(schematic: &mut Schematic, project_name: &str) {
    if project_name.is_empty() {
        return;
    }
    for sheet in schematic.hierarchy.clone() {
        let ref_count = schematic.hierarchy.iter().filter(|other| other.screen == sheet.screen).count();
        let screen = &mut schematic.screens[sheet.screen].screen;
        let legacy = ref_count <= 1 && screen.version <= 20200310;
        for item in &mut screen.items {
            let SchItem::Symbol(symbol) = item else { continue };
            if symbol.instance(&sheet.path).is_some() {
                continue;
            }
            let reference = symbol.fields.iter().find(|f| f.id == FieldId::Reference).map(|f| f.text.text.clone()).unwrap_or_default();
            let mut instance = if legacy || symbol.instances.is_empty() {
                let mut instance = SymbolInstance::new(sheet.path.clone());
                instance.reference = reference;
                instance.unit = symbol.unit;
                instance
            } else {
                symbol.instances.iter().find(|i| i.project_name == project_name).unwrap_or(&symbol.instances[0]).clone()
            };
            instance.project_name = project_name.to_string();
            instance.path = sheet.path.clone();
            symbol.add_hierarchical_reference(instance);
        }
    }
}
