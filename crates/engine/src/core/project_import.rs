// Port of KICAD_MANAGER_FRAME::ImportNonKiCadProject (kicad/import_project.cpp) and IMPORT_PROJ_HELPER::ImportFiles and
// ImportIndividualFile (kicad/import_proj.cpp) for an Eagle project, with the importFile of the schematic editor
// (eeschema/files-io.cpp), SCH_FOOTPRINT_FIELD_RECONCILER (eeschema/sch_footprint_field_reconciler.cpp), the importFile
// of the board editor (pcbnew/files.cpp) and FOOTPRINT_IMPORT_RECONCILER (pcbnew/footprint_import_reconciler.cpp).

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use crate::import::common::pcbnew_jobs_handler::saved_footprint;
use crate::import::common::render_cache::fill_footprint_render_caches;
use crate::import::common::string_utils::{fix_illegal_library_name_chars, replace_illegal_file_name_chars};
use crate::import::common::wx_log::WxLog;
use crate::import::eagle::{pcb_io_eagle, sch_io_eagle};
use crate::library::LibraryManager;
use crate::pcb::board::Board;
use crate::pcb::footprint::{Footprint, LibId};
use crate::pcb::{write_board, write_footprint};
use crate::project::create::{create_new_project, new_project_file};
use crate::project::env_vars::Environment;
use crate::project::library_table::{LibraryTable, LibraryTableRow, LibraryTableType};
use crate::project::project_file::ProjectFile;
use crate::sch::field::FieldId;
use crate::sch::hierarchy::Schematic;
use crate::sch::screen::SchItem;
use crate::sch::{write_screen, write_symbol_lib};

use super::commit::Commit;
use super::design::{Design, DocId};
use super::{CommandError, sch_wire};

const IMPORT_CACHE_OPTION: &str = "kicad_import_cache=1";

fn refused(error: impl std::fmt::Display) -> CommandError {
    CommandError::Refused(error.to_string())
}

fn write(path: &Path, text: &str) -> Result<(), CommandError> {
    fs::write(path, text).map_err(|_| CommandError::Refused(format!("Cannot write file '{}'.", path.display())))
}

/// `IMPORT_PROJ_PROPS::MakeCacheNickname`: the footprint cache of the project.
fn cache_nickname(project_name: &str) -> String {
    fix_illegal_library_name_chars(&format!("{project_name}-import-fps"))
}

/// The project table of a kind, or a new one: `ProjectTable()` of an adapter whose project has no table file.
fn project_table(dir: &Path, kind: LibraryTableType) -> Result<(PathBuf, LibraryTable), CommandError> {
    let file = dir.join(if kind == LibraryTableType::Symbol { "sym-lib-table" } else { "fp-lib-table" });
    let table = if file.is_file() {
        LibraryTable::read(&file, kind).map_err(refused)?
    } else {
        LibraryTable { table_type: kind, version: None, rows: Vec::new() }
    };
    Ok((file, table))
}

fn kicad_row(nickname: &str, file_name: &str, options: &str) -> LibraryTableRow {
    LibraryTableRow {
        nickname: nickname.to_string(),
        library_type: "KiCad".to_string(),
        uri: format!("${{KIPRJMOD}}/{file_name}"),
        options: options.to_string(),
        ..LibraryTableRow::default()
    }
}

/// `SCH_FOOTPRINT_FIELD_RECONCILER::Reconcile` with no source libraries: a footprint assignment with a name moves to the
/// cache library. Returns the number of assignments that moved.
fn relink_footprint_fields(schematic: &mut Schematic, cache: &str) -> usize {
    let mut relinked = 0;
    for loaded in &mut schematic.screens {
        for item in &mut loaded.screen.items {
            let SchItem::Symbol(symbol) = item else { continue };
            let field = symbol.field_mut(FieldId::Footprint);
            if field.text.text.is_empty() {
                continue;
            }
            let Ok(mut id) = crate::sch::common::LibId::parse(&field.text.text) else { continue };
            if id.item_name.is_empty() {
                continue;
            }
            id.lib_nickname = cache.to_string();
            let text = id.format();
            field.set_text(&text);
            relinked += 1;
        }
    }
    relinked
}

/// `RecalculateConnections( nullptr, GLOBAL_CLEANUP )`: the cleanup of every screen of the hierarchy.
fn clean_up_hierarchy(schematic: Schematic, dir: &Path) -> Result<Schematic, CommandError> {
    let screens: BTreeSet<usize> = schematic.hierarchy.iter().map(|path| path.screen).collect();
    let mut design = Design::new(dir.to_path_buf(), Some(schematic), None, LibraryManager::for_directory(Some(dir)));
    let mut commit = Commit::new(&mut design, None);
    for screen in screens {
        if let Err(error) = sch_wire::clean_up(&mut commit, DocId::Screen(screen)) {
            commit.revert();
            return Err(error);
        }
    }
    commit.finish();
    Ok(design.schematic.take().expect("the design holds the schematic that it was made with"))
}

struct SchematicResult {
    files: Vec<PathBuf>,
    library_file: PathBuf,
    relinked: usize,
    log: Vec<String>,
}

/// The schematic editor's `importFile` and the plugin's project library, written as a save leaves them: the pages, the
/// symbol library and its table row, and the project's top-level sheet list.
fn import_schematic(input: &Path, project_file: &Path, project_name: &str, cache: &str) -> Result<SchematicResult, CommandError> {
    let dir = project_file.parent().unwrap_or(Path::new(""));
    let mut log = WxLog::default();
    let imported = sch_io_eagle::load_schematic_file(input, dir, project_name, &mut log).map_err(|error| CommandError::Refused(format!("Error loading schematic '{}'.\n{error}", input.display())))?;
    let mut schematic = imported.schematic;
    let relinked = relink_footprint_fields(&mut schematic, cache);
    let top = schematic.top_levels[0].screen;
    schematic.screens[top].file = dir.join(format!("{project_name}.kicad_sch"));
    let schematic = clean_up_hierarchy(schematic, dir)?;

    let library_file = dir.join(format!("{}.kicad_sym", imported.library_name));
    write(&library_file, &write_symbol_lib(&imported.library))?;
    let (table_file, mut table) = project_table(dir, LibraryTableType::Symbol)?;
    if table.row(&imported.library_name).is_none() {
        table.rows.push(kicad_row(&imported.library_name, &format!("{}.kicad_sym", imported.library_name), ""));
    }
    write(&table_file, &table.write())?;

    let mut files = Vec::new();
    for (index, loaded) in schematic.screens.iter().enumerate() {
        write(&loaded.file, &write_screen(&loaded.screen, &schematic.save_context(index)))?;
        files.push(loaded.file.clone());
    }
    let top_levels: Vec<Value> = schematic
        .top_levels
        .iter()
        .zip(&imported.sheet_names)
        .map(|(top, name)| {
            let file = schematic.screens[top.screen].file.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            json!({ "filename": file, "name": name, "uuid": top.uuid.to_string() })
        })
        .collect();
    let mut project = ProjectFile::parse(&fs::read_to_string(project_file).map_err(refused)?).map_err(refused)?;
    project.set("schematic.top_level_sheets", Value::Array(top_levels));
    write(project_file, &project.write())?;
    Ok(SchematicResult { files, library_file, relinked, log: log.lines })
}

struct BoardResult {
    file: PathBuf,
    library_dir: Option<PathBuf>,
    saved_to_cache: usize,
    linked_to_cache: usize,
    unresolved: usize,
    reports: Vec<Value>,
    log: Vec<String>,
}

fn report(reports: &mut Vec<Value>, severity: &str, message: String) {
    reports.push(json!({ "severity": severity, "message": message }));
}

/// `FOOTPRINT_IMPORT_RECONCILER::writeAndRegisterCache`: the definitions go to a temporary `.pretty` folder that
/// replaces the final one, and the project footprint table gets the row. Returns whether the cache is registered.
fn write_and_register_cache(dir: &Path, cache: &str, definitions: &BTreeMap<String, Footprint>, reports: &mut Vec<Value>) -> Result<Option<PathBuf>, CommandError> {
    let final_dir = dir.join(format!("{cache}.pretty"));
    let temporary = dir.join(format!("{cache}.pretty.tmp"));
    let (table_file, mut table) = project_table(dir, LibraryTableType::Footprint)?;
    let _ = fs::remove_dir_all(&temporary);
    let written = fs::create_dir(&temporary).is_ok()
        && definitions.values().all(|definition| {
            let mut copy = definition.clone();
            copy.fpid = LibId { library: cache.to_string(), item: definition.fpid.item.clone() };
            if let Some(reference) = copy.fields.iter_mut().find(|field| field.id == crate::pcb::text::FieldId::Reference) {
                reference.text.base.text = "REF**".to_string();
            }
            let mut copy = saved_footprint(copy);
            fill_footprint_render_caches(&Board::default(), &mut copy);
            let file = format!("{}.kicad_mod", replace_illegal_file_name_chars(&copy.fpid.item, '_'));
            fs::write(temporary.join(file), write_footprint(&copy)).is_ok()
        });
    if !written {
        report(reports, "error", format!("Error writing imported footprint cache '{cache}'."));
        let _ = fs::remove_dir_all(&temporary);
        return Ok(None);
    }
    if final_dir.is_dir() {
        if table.row(cache).is_some_and(|row| row.options_map().contains_key("kicad_import_cache")) {
            let _ = fs::remove_dir_all(&final_dir);
        } else {
            report(reports, "error", format!("A library already exists at '{}'; leaving imported footprints unresolved.", final_dir.display()));
            let _ = fs::remove_dir_all(&temporary);
            return Ok(None);
        }
    }
    if fs::rename(&temporary, &final_dir).is_err() {
        report(reports, "error", format!("Could not publish imported footprint cache to '{}'.", final_dir.display()));
        let _ = fs::remove_dir_all(&temporary);
        return Ok(None);
    }
    let row = kicad_row(cache, &format!("{cache}.pretty"), IMPORT_CACHE_OPTION);
    match table.rows.iter_mut().find(|known| known.nickname == cache) {
        Some(known) => *known = row,
        None => table.rows.push(row),
    }
    write(&table_file, &table.write())?;
    Ok(Some(final_dir))
}

/// The board editor's `importFile` and `FOOTPRINT_IMPORT_RECONCILER::Reconcile`. An Eagle footprint has no library
/// nickname, and the Eagle project has no source libraries, so every footprint with a name is bound to the cache. The
/// definitions are the package templates; a footprint without a template (an Eagle hole) keeps its first placed copy.
fn import_board(input: &Path, project_file: &Path, project_name: &str, cache: &str) -> Result<BoardResult, CommandError> {
    let dir = project_file.parent().unwrap_or(Path::new(""));
    let source = dir.join(format!("{project_name}.brd"));
    let copied = !source.exists() && fs::copy(input, &source).is_ok();
    let mut log = WxLog::default();
    let loaded = pcb_io_eagle::load_board_with_templates(if copied { &source } else { input }, &mut log);
    if copied {
        let _ = fs::remove_file(&source);
    }
    let (mut board, templates) = loaded.map_err(|error| CommandError::Refused(format!("Error loading PCB '{}'.\n{error}", input.display())))?;

    let mut by_name: BTreeMap<String, Footprint> = BTreeMap::new();
    for template in templates {
        by_name.entry(template.fpid.item.clone()).or_insert(template);
    }
    let mut definitions: BTreeMap<String, Footprint> = BTreeMap::new();
    for footprint in &board.footprints {
        let name = &footprint.fpid.item;
        if name.is_empty() || definitions.contains_key(name) {
            continue;
        }
        definitions.insert(name.clone(), by_name.get(name).unwrap_or(footprint).clone());
    }
    let mut reports = Vec::new();
    let library_dir = if definitions.is_empty() { None } else { write_and_register_cache(dir, cache, &definitions, &mut reports)? };
    let (mut linked_to_cache, mut unresolved) = (0, 0);
    for footprint in &mut board.footprints {
        if footprint.fpid.item.is_empty() {
            continue;
        }
        if library_dir.is_some() {
            footprint.fpid.library = cache.to_string();
            linked_to_cache += 1;
        } else {
            unresolved += 1;
        }
    }
    let saved_to_cache = if library_dir.is_some() { definitions.len() } else { 0 };
    let file = dir.join(format!("{project_name}.kicad_pcb"));
    write(&file, &write_board(&board))?;
    Ok(BoardResult { file, library_dir, saved_to_cache, linked_to_cache, unresolved, reports, log: log.lines })
}

/// `ImportNonKiCadProject` for Eagle: a new project, then the schematic and the board of the input's name.
pub fn import_eagle(input: &Path, path: &Path, create_folder: bool) -> Result<Value, CommandError> {
    let schematic_input = input.with_extension("sch");
    let board_input = input.with_extension("brd");
    if !schematic_input.is_file() && !board_input.is_file() {
        return Err(CommandError::Refused(format!("'{}' has no .sch or .brd file of its name.", input.display())));
    }
    let project_file = new_project_file(path, create_folder);
    let project_name = project_file.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    create_new_project(&project_file, false, &Environment::from_process()).map_err(refused)?;
    let cache = cache_nickname(&project_name);

    let schematic = schematic_input.is_file().then(|| import_schematic(&schematic_input, &project_file, &project_name, &cache)).transpose()?;
    let board = board_input.is_file().then(|| import_board(&board_input, &project_file, &project_name, &cache)).transpose()?;

    let mut log: Vec<String> = Vec::new();
    log.extend(schematic.iter().flat_map(|result| result.log.clone()));
    log.extend(board.iter().flat_map(|result| result.log.clone()));
    Ok(json!({
        "project": project_file,
        "footprint_cache": cache,
        "schematics": schematic.as_ref().map(|result| result.files.clone()),
        "symbol_library": schematic.as_ref().map(|result| result.library_file.clone()),
        "footprint_assignments_relinked": schematic.as_ref().map(|result| result.relinked),
        "board": board.as_ref().map(|result| result.file.clone()),
        "footprint_library": board.as_ref().and_then(|result| result.library_dir.clone()),
        "footprints_saved_to_cache": board.as_ref().map(|result| result.saved_to_cache),
        "footprints_linked_to_cache": board.as_ref().map(|result| result.linked_to_cache),
        "footprints_unresolved": board.as_ref().map(|result| result.unresolved),
        "reports": board.as_ref().map(|result| result.reports.clone()).unwrap_or_default(),
        "log": log,
    }))
}
