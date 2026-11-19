// Port of KiCad 10.0.8 eeschema/sheet.cpp (SCH_EDIT_FRAME::LoadSheetFromFile and checkForNoFullyDefinedLibIds),
// SCH_SCREENS::GetLibNicknames, HasNoFullyDefinedLibIds and ReplaceDuplicateTimeStamps (eeschema/sch_screen.cpp), and
// the file and design block cases of SCH_DRAWING_TOOLS::ImportSheet (with designBlockAnchor) and of
// SCH_DRAWING_TOOLS::DrawSheet with SCH_EDIT_FRAME::ChangeSheetFile (eeschema/tools/sch_drawing_tools.cpp,
// eeschema/sheet.cpp).

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde_json::json;

use crate::design_block::FileOp;
use crate::geom::V2;
use crate::kiid::Kiid;
use crate::library::LibraryKind;
use crate::project::library_table::{LibraryTable, LibraryTableRow, LibraryTableType};
use crate::sch::annotate::{SymbolFilter, clear_annotation};
use crate::sch::common::{KiidPath, LibId};
use crate::sch::hierarchy::{LoadedScreen, Schematic, SheetPath, TopLevel, normalize};
use crate::sch::items::Group;
use crate::sch::screen::{SchItem, Screen};

use super::args::{ArgDef, ArgKind, Args};
use super::commands::CommandDef;
use super::commit::Commit;
use super::design::{Design, DocId, Item};
use super::design_block::Placement;
use super::design_block::sch::{group_names, unique_group_name};
use super::{CommandError, sch_annotate, sch_create, sch_item};

const DOCUMENT: ArgDef = ArgDef::new("document", ArgKind::Text, "The schematic document, as summary names it.").required();
const PAGE: ArgDef = ArgDef::new("page", ArgKind::Text, "The page number of the sheet when several sheets use the document's file.");
const KEEP_ANNOTATIONS: ArgDef =
    ArgDef::new("keep_annotations", ArgKind::Bool, "Keep the references that the file's symbols have.").default("false");
const AUTO_ANNOTATE: ArgDef =
    ArgDef::new("auto_annotate", ArgKind::Bool, "Annotate the new symbols, as the automatic annotation setting does.").default("true");
const CONTINUE_LOAD: ArgDef = ArgDef::new(
    "continue_load",
    ArgKind::Bool,
    "Answer Continue Load to the questions that KiCad asks before it loads the file: a file older than KiCad 7 without \
     symbol instances, and symbol libraries that the project's library table may not hold.",
)
.default("false");

pub(super) const SHEET_IMPORT: CommandDef = CommandDef {
    name: "sheet.import",
    title: "Import sheet contents",
    description: "Adds the items of a schematic file to a schematic document, as Import Sheet does without Place as \
                  sheet (with it, use sheet.add_from_file). The items move so that their top-left connection point, \
                  else their top-left position, lands on `at`; they get new uuids where the design already uses them, \
                  and go into a group named after the file unless place_as_group is false. Unless keep_annotations is \
                  set, the symbols lose their references and are annotated when auto_annotate is set. Symbol libraries \
                  that the project's table lacks but the file's own project table holds are added to the project's \
                  table. A file with sheets is refused.",
    args: &[
        DOCUMENT,
        PAGE,
        ArgDef::new("file", ArgKind::Text, "The schematic file, absolute or relative to the project directory.").required(),
        ArgDef::new("at", ArgKind::Point, "Where the anchor goes, in nanometres; left out, the items stay where the file has them."),
        ArgDef::new("place_as_group", ArgKind::Bool, "Put the new items in a group named after the file.").default("true"),
        KEEP_ANNOTATIONS,
        AUTO_ANNOTATE,
        CONTINUE_LOAD,
    ],
    kicad_actions: &["eeschema.InteractiveDrawing.importSheet"],
    run: sheet_import,
};

pub(super) const SHEET_ADD_FROM_FILE: CommandDef = CommandDef {
    name: "sheet.add_from_file",
    title: "Draw sheet from file",
    description: "Draws a hierarchical sheet whose file is a copy of a schematic file, as Draw Sheet from File does, \
                  and Import Sheet with Place as sheet. The sheet is named after the source file, and its file is the \
                  source's name next to the document. The copy is written when the batch applies, and undo leaves it. \
                  A file that the schematic uses or that exists is refused, where KiCad asks to link to it, and so is \
                  a source with sheets. Unless keep_annotations is set, the sheet's symbols are annotated when \
                  auto_annotate is set.",
    args: &[
        DOCUMENT,
        PAGE,
        ArgDef::new("source", ArgKind::Text, "The schematic file to copy, absolute or relative to the project directory.").required(),
        ArgDef::new("at", ArgKind::Point, "The top left corner in nanometres.").required(),
        ArgDef::new("size", ArgKind::Point, "The width and height in nanometres.").required(),
        ArgDef::new("name", ArgKind::Text, "The sheet name; left out, the source file's name without its extension."),
        ArgDef::new("file", ArgKind::Text, "The sheet file relative to the document's directory; left out, the source's name."),
        KEEP_ANNOTATIONS,
        AUTO_ANNOTATE,
        CONTINUE_LOAD,
    ],
    kicad_actions: &["eeschema.InteractiveDrawing.drawSheetFromFile"],
    run: sheet_add_from_file,
};

pub(super) const NESTED_BLOCK: &str = "Design blocks with nested sheets are not supported.";
const NESTED_FILE: &str = "The file has hierarchical sheets; importing a schematic with sheets is not supported.";

/// What `LoadSheetFromFile` loads: a file that Import Sheet or Draw Sheet from File names, or a design block's
/// schematic, which skips the library checks.
#[derive(Clone, Copy)]
pub(super) enum Source<'a> {
    File { continue_load: bool },
    Block(&'a LibId),
}

impl Source<'_> {
    fn nested(self) -> &'static str {
        match self {
            Source::File { .. } => NESTED_FILE,
            Source::Block(_) => NESTED_BLOCK,
        }
    }
}

/// `wxFileName( name ).GetName()`: the last path part without its extension.
pub(super) fn file_stem(name: &str) -> String {
    let base = name.rsplit(['/', '\\']).next().unwrap_or(name);
    match base.rfind('.') {
        Some(at) if at > 0 => base[..at].to_string(),
        _ => base.to_string(),
    }
}

fn project_file(design: &Design, name: &str) -> PathBuf {
    let given = Path::new(name);
    normalize(&if given.is_absolute() { given.to_path_buf() } else { design.dir.join(given) })
}

fn question(message: &str) -> CommandError {
    CommandError::Refused(format!("{message}\n\nDo you wish to continue? (continue_load true)"))
}

/// The sheet path that the placement works on: the page that `page` names, else the first sheet of the document.
pub(super) fn current_path(design: &Design, doc: DocId, page: Option<&str>) -> Result<KiidPath, CommandError> {
    let DocId::Screen(screen) = doc else { unreachable!("a schematic document") };
    let mut paths = design.schematic().hierarchy.iter().filter(|path| path.screen == screen);
    let found = match page {
        Some(page) => paths.find(|path| path.page_number == page),
        None => paths.next(),
    };
    found.map(|path| path.path.clone()).ok_or_else(|| CommandError::argument("page", "no sheet of the document has that page number".to_string()))
}

fn read_schematic(file: &Path) -> Result<String, CommandError> {
    std::fs::read_to_string(file).map_err(|error| CommandError::Refused(format!("Error loading schematic '{}'.\n{error}", file.display())))
}

/// `LoadSheetFromFile` of a file without sheets: the screen as `LoadSchematicFile` reads `text` from `file`, after the
/// checks, the questions and the library table updates, with `UpdateSymbolInstanceData` and `MigrateSimModels`
/// applied. `current` is the sheet path that the frame shows. `contents` is true when the file is loaded on its own to
/// be appended (Import Sheet), so that its root sheet takes the file's uuid and the legacy symbol instances apply; a
/// sheet drawn from a file loads into the new sheet, whose uuid no legacy instance path holds, and skips the library
/// checks.
fn load_sheet_from_file(commit: &mut Commit, file: &Path, text: &str, current: &KiidPath, source: Source, contents: bool) -> Result<Screen, CommandError> {
    let mut screen =
        crate::sch::parse_schematic(text).map_err(|error| CommandError::Refused(format!("Error loading schematic '{}'.\n{error}", file.display())))?;
    let symbols = || {
        screen.items.iter().filter_map(|item| match item {
            SchItem::Symbol(symbol) => Some(symbol),
            _ => None,
        })
    };
    if symbols().next().is_some() && symbols().all(|symbol| symbol.lib_id.lib_nickname.is_empty()) {
        return Err(CommandError::Refused(format!(
            "The schematic '{}' has not had its symbol library links remapped to the symbol library table.  The project this \
             schematic belongs to must first be remapped before it can be imported into the current project.",
            file.display()
        )));
    }
    if screen.items.iter().any(|item| matches!(item, SchItem::Sheet(_))) {
        return Err(CommandError::Refused(source.nested().to_string()));
    }
    let continue_load = match source {
        Source::File { continue_load } => continue_load,
        Source::Block(_) => false,
    };
    if screen.version < 20221002 && screen.legacy_symbol_instances.is_empty() && !continue_load {
        return Err(question(
            "There are hierarchical sheets in the loaded schematic file from an older file version resulting in  missing \
             symbol instance data.  This will result in all of the symbols in the loaded schematic to use either the \
             default instance setting or fall back to the library symbol settings.  Loading the project that uses this \
             schematic file and saving to the latest file version will resolve this issue.",
        ));
    }
    let mut names: Vec<String> = Vec::new();
    for symbol in symbols() {
        let nickname = &symbol.lib_id.lib_nickname;
        if !nickname.is_empty() && !names.contains(nickname) {
            names.push(nickname.clone());
        }
    }
    let in_project = commit.design().schematic().screens.iter().any(|loaded| loaded.file == file);
    if contents && matches!(source, Source::File { .. }) && !in_project {
        check_libraries(commit, file, &names, continue_load)?;
    }
    let mut loaded = Schematic {
        top_levels: vec![TopLevel { screen: 0, uuid: screen.uuid }],
        screens: vec![LoadedScreen { file: file.to_path_buf(), screen }],
        sheet_screens: vec![Vec::new()],
        hierarchy: Vec::new(),
        project_name: commit.design().schematic().project_name.clone(),
        embedded_fonts: false,
        embedded_files: Default::default(),
        errors: Vec::new(),
        variants: Default::default(),
    };
    loaded.refresh_hierarchy();
    let root = &loaded.screens[0].screen;
    if contents && root.version < 20221002 && !root.legacy_symbol_instances.is_empty() {
        let instances = root.legacy_symbol_instances.clone();
        crate::sch::eeschema_helpers::update_symbol_instance_data(&mut loaded, &instances);
    }
    loaded.hierarchy = vec![SheetPath { path: current.clone(), screen: 0, page_number: String::new(), virtual_page_number: 1 }];
    let design = commit.design();
    let project_dir = commit.project().map(|_| design.dir.as_path());
    let environment = crate::sim::lib_mgr::sim_environment(&design.text_vars, project_dir);
    crate::sim::migrate::migrate_sim_models(&mut loaded, project_dir, &environment);
    Ok(loaded.screens.swap_remove(0).screen)
}

/// The library checks of `LoadSheetFromFile` for a file that the project does not hold: the questions about
/// libraries that may be missing, and the rows of the file's own project table that the project's table gets.
fn check_libraries(commit: &mut Commit, file: &Path, names: &[String], continue_load: bool) -> Result<(), CommandError> {
    let design = commit.design();
    let has_library = |name: &str| design.library_manager.row(LibraryKind::Symbol, name).is_ok();
    let source_dir = file.parent().map(Path::to_path_buf).unwrap_or_default();
    if source_dir == design.dir {
        if names.iter().any(|name| !has_library(name)) && !continue_load {
            return Err(question(
                "There are library names in the selected schematic that are missing from the current project library \
                 table.  This may result in broken symbol library references for the loaded schematic.",
            ));
        }
        return Ok(());
    }
    if commit.project().is_none() {
        return Ok(());
    }
    let (new_names, duplicate_names): (Vec<&String>, Vec<&String>) = names.iter().partition(|name| !has_library(name));
    let table_file = source_dir.join("sym-lib-table");
    let mut table = LibraryTable { table_type: LibraryTableType::Symbol, version: None, rows: Vec::new() };
    if !new_names.is_empty() || !duplicate_names.is_empty() {
        if !table_file.is_file() {
            if !continue_load {
                return Err(question(
                    "The selected file was created as part of a different project.  Linking the file to this project may \
                     result in missing or incorrect symbol library references.",
                ));
            }
        } else {
            table = LibraryTable::read(&table_file, LibraryTableType::Symbol).map_err(|error| {
                CommandError::Refused(format!("Error loading the symbol library table '{}'.\n{error}", table_file.display()))
            })?;
        }
    }
    if !new_names.is_empty() {
        let missing = table.rows.is_empty() || new_names.iter().any(|name| table.row(name).is_none());
        if missing && !continue_load {
            return Err(question(
                "There are symbol library names in the selected schematic that are missing from the selected schematic \
                 project library table.  This may result in broken symbol library references.",
            ));
        }
    }
    let environment = &design.library_manager.environment;
    let other_uri = |row: &LibraryTableRow| {
        if row.uri.contains("${KIPRJMOD}") || row.uri.contains("$(KIPRJMOD)") {
            let after = row.uri.rsplit('}').next().unwrap_or_default();
            let name = after.rsplit(['/', '\\']).next().unwrap_or_default();
            source_dir.join(name).to_string_lossy().into_owned()
        } else {
            row.uri.clone()
        }
    };
    if !duplicate_names.is_empty() && !table.rows.is_empty() {
        let conflict = duplicate_names.iter().any(|name| {
            let (Ok(this_row), Some(other_row)) = (design.library_manager.row(LibraryKind::Symbol, name), table.row(name)) else {
                return false;
            };
            this_row.uri != other_uri(other_row)
        });
        if conflict && !continue_load {
            return Err(question(
                "A duplicate library name that references a different library exists in the current library table.  \
                 This conflict cannot be resolved and may result in broken symbol library references.",
            ));
        }
    }
    if new_names.is_empty() || table.rows.is_empty() {
        return Ok(());
    }
    let mut added = Vec::new();
    for name in new_names {
        let Some(row) = table.row(name) else { continue };
        if has_library(name) {
            continue;
        }
        let uri = if row.uri.contains("${KIPRJMOD}") || row.uri.contains("$(KIPRJMOD)") {
            other_uri(row)
        } else {
            environment.expand(&row.uri, true)
        };
        added.push(LibraryTableRow { nickname: name.clone(), uri, ..row.clone() });
    }
    if added.is_empty() {
        return Ok(());
    }
    let project_table = design.dir.join("sym-lib-table");
    let mut project = if project_table.is_file() {
        LibraryTable::read(&project_table, LibraryTableType::Symbol).map_err(|error| CommandError::Refused(format!("Error saving library table.\n{error}")))?
    } else {
        LibraryTable { table_type: LibraryTableType::Symbol, version: None, rows: Vec::new() }
    };
    project.rows.extend(added);
    commit.stage_files(vec![FileOp::Write { path: project_table, text: project.write() }]);
    Ok(())
}

/// `designBlockAnchor`: the top-left connection point of the items, else the top-left item position.
fn design_block_anchor(items: &[SchItem], screen: &Screen) -> Option<V2> {
    let keep_top_left = |best: &mut Option<V2>, candidate: V2| {
        if best.is_none_or(|best| candidate.y < best.y || (candidate.y == best.y && candidate.x < best.x)) {
            *best = Some(candidate);
        }
    };
    let mut connection = None;
    let mut position = None;
    for item in items.iter().filter(|item| !matches!(item, SchItem::Group(_))) {
        for point in crate::sch::wires::connection_points(item, &screen.lib_symbols) {
            keep_top_left(&mut connection, point);
        }
        if let Some(at) = sch_item::position(item) {
            keep_top_left(&mut position, at);
        }
    }
    connection.or(position)
}

/// `ReplaceDuplicateTimeStamps` for the appended items: an item whose uuid the document or an earlier appended item
/// holds gets a random one. The groups of the file follow the new uuids, and a pin or sheet pin that collides gets a
/// new uuid too, which the engine's one-owner rule for identifiers needs.
fn replace_duplicate_ids(items: &mut [SchItem], taken: &BTreeSet<Kiid>) {
    let mut used = taken.clone();
    let mut renamed: BTreeMap<Kiid, Kiid> = BTreeMap::new();
    for item in items.iter_mut() {
        let id = item.uuid();
        if !used.insert(id) {
            let fresh = Kiid::random();
            sch_item::set_uuid(item, fresh);
            used.insert(fresh);
            renamed.insert(id, fresh);
        }
        let pins: Vec<&mut Kiid> = match item {
            SchItem::Symbol(symbol) => symbol.pins.iter_mut().map(|pin| &mut pin.uuid).collect(),
            SchItem::Sheet(sheet) => sheet.pins.iter_mut().map(|pin| &mut pin.uuid).collect(),
            SchItem::Table(table) => table.cells.iter_mut().map(|cell| &mut cell.uuid).collect(),
            _ => Vec::new(),
        };
        for uuid in pins {
            if !used.insert(*uuid) {
                *uuid = Kiid::random();
                used.insert(*uuid);
            }
        }
    }
    for item in items.iter_mut() {
        if let SchItem::Group(group) = item {
            for member in &mut group.members {
                if let Some(fresh) = renamed.get(member) {
                    *member = *fresh;
                }
            }
        }
    }
}

/// The annotation after a placement: the new symbols numbered with reset, the non-power ones when `non_power`, the
/// power ones when `power`.
pub(super) fn annotate_placed(commit: &mut Commit, doc: DocId, current: &KiidPath, selected: &[Kiid], non_power: bool, power: bool) -> Result<(), CommandError> {
    let document = commit.design().name(doc);
    let page = commit.design().schematic().hierarchy.iter().find(|path| path.path == *current).map(|path| path.page_number.clone());
    let ids: Vec<String> = selected.iter().map(Kiid::to_string).collect();
    let call = json!({ "scope": "selection", "document": document, "page": page, "ids": ids, "reset": true });
    let args = Args::parse(sch_annotate::ANNOTATE.args, &call)?;
    if non_power {
        sch_annotate::annotate_filtered(commit, &args, SymbolFilter::NonPower)?;
    }
    if power {
        sch_annotate::annotate_filtered(commit, &args, SymbolFilter::Power)?;
    }
    Ok(())
}

/// `placeSheetContents` of `SCH_DRAWING_TOOLS::ImportSheet`: the file's items appended to the placement's screen,
/// moved to `at`, grouped, and annotated.
pub(super) fn place_contents(commit: &mut Commit, file: &Path, placement: &Placement, source: Source) -> Result<(), CommandError> {
    let doc = placement.doc;
    let current = current_path(commit.design(), doc, placement.page.as_deref())?;
    let text = read_schematic(file)?;
    let mut loaded = load_sheet_from_file(commit, file, &text, &current, source, true)?;
    let design = commit.design();
    let taken: BTreeSet<Kiid> = design.documents().into_iter().flat_map(|other| design.reader_ids(other)).collect();
    replace_duplicate_ids(&mut loaded.items, &taken);

    let grouped: BTreeSet<Kiid> = loaded
        .items
        .iter()
        .filter_map(|item| match item {
            SchItem::Group(group) => Some(group.members.clone()),
            _ => None,
        })
        .flatten()
        .collect();
    let top: Vec<Kiid> = loaded.items.iter().map(SchItem::uuid).filter(|id| !grouped.contains(id)).collect();
    if let Some(at) = placement.at {
        let target = sch_create::point_iu("at", at)?;
        if let Some(anchor) = design_block_anchor(&loaded.items, &loaded) {
            let delta = V2::new(target.x - anchor.x, target.y - anchor.y);
            for item in loaded.items.iter_mut().filter(|item| !matches!(item, SchItem::Group(_))) {
                sch_item::move_item(item, delta);
            }
        }
    }
    let auto_annotate = !placement.keep_annotations && placement.auto_annotate;
    if !placement.keep_annotations && !auto_annotate {
        for item in &mut loaded.items {
            if let SchItem::Symbol(symbol) = item {
                clear_annotation(symbol, Some(&current), false);
            }
        }
    }
    for item in &loaded.items {
        if let SchItem::Symbol(symbol) = item {
            let name = symbol.sch_symbol_library_name();
            if let Some(lib_symbol) = loaded.lib_symbols.get(&name) {
                commit.insert_lib_symbol(doc, &name, lib_symbol.clone())?;
            }
        }
    }
    for item in std::mem::take(&mut loaded.items) {
        commit.add(doc, Item::Sch(item))?;
    }
    let mut selected = top.clone();
    if placement.place_as_group && !top.is_empty() {
        let (base, link) = match source {
            Source::File { .. } => (file_stem(&file.to_string_lossy()), None),
            Source::Block(id) => (id.item_name.clone(), Some(id.clone())),
        };
        let name = unique_group_name(&group_names(commit.design(), doc), &base);
        let group = Group { name, uuid: Kiid::random(), design_block: link, members: top };
        selected = vec![group.uuid];
        commit.add(doc, Item::Sch(SchItem::Group(group)))?;
    }
    if selected.is_empty() {
        return Ok(());
    }
    match source {
        Source::File { .. } if placement.keep_annotations => Ok(()),
        Source::File { .. } => annotate_placed(commit, doc, &current, &selected, auto_annotate, false),
        Source::Block(_) => annotate_placed(commit, doc, &current, &selected, auto_annotate, true),
    }
}

/// A sheet that `DrawSheet` draws for Draw Sheet from File or from Design Block.
pub(super) struct FileSheet<'a> {
    pub doc: DocId,
    pub page: Option<&'a str>,
    pub source_file: &'a Path,
    pub name: String,
    pub file_name: String,
    pub at: [i64; 2],
    pub size: [i64; 2],
    pub fields: &'a [(String, String)],
}

/// `DrawSheet` for a sheet copied from a file: `ChangeSheetFile` copies the file next to the document and
/// `LoadSheetFromFile` loads the copy as the sheet's screen. Returns the sheet and the current sheet path.
pub(super) fn draw_sheet_from_file(commit: &mut Commit, sheet: &FileSheet, source: Source) -> Result<(Kiid, KiidPath), CommandError> {
    let doc = sheet.doc;
    let DocId::Screen(parent) = doc else {
        return Err(CommandError::argument("document", "a sheet goes on a schematic document".to_string()));
    };
    if !sheet.source_file.is_file() {
        return Err(CommandError::Refused(format!("File '{}' does not exist.", sheet.source_file.display())));
    }
    let design = commit.design();
    let current = current_path(design, doc, sheet.page)?;
    let file_name = sheet.file_name.replace('\\', "/");
    if !file_name.ends_with(".kicad_sch") || file_name.trim().len() <= ".kicad_sch".len() {
        return Err(CommandError::argument("file", format!("{file_name:?} does not end in .kicad_sch")));
    }
    let position = sch_create::point_iu("at", sheet.at)?;
    let size = sch_create::point_iu("size", sheet.size)?;
    if size.x <= 0 || size.y <= 0 {
        return Err(CommandError::argument("size", "the width and the height are positive".to_string()));
    }
    let parent_dir = design.schematic().screens[parent].file.parent().map(Path::to_path_buf).unwrap_or_default();
    let absolute = normalize(&parent_dir.join(&file_name));
    if design.schematic().screens.iter().any(|screen| screen.file == absolute) || absolute.exists() {
        return Err(CommandError::Refused(format!("'{}' already exists.", file_name.rsplit('/').next().unwrap_or(&file_name))));
    }
    let text = read_schematic(sheet.source_file)?;
    let mut loaded = load_sheet_from_file(commit, &absolute, &text, &current, source, false)?;
    let design = commit.design();
    let taken: BTreeSet<Kiid> = design.documents().into_iter().flat_map(|other| design.reader_ids(other)).collect();
    replace_duplicate_ids(&mut loaded.items, &taken);
    let new_sheet = sch_create::new_sheet(design, doc, &sheet.name, &file_name, position, size, sheet.fields);
    let sheet_id = new_sheet.uuid;
    commit.stage_files(vec![FileOp::Write { path: absolute.clone(), text }]);
    commit.new_screen(absolute, loaded);
    commit.add(doc, Item::Sch(SchItem::Sheet(new_sheet)))?;
    sch_create::add_new_symbol_instances(commit, sheet_id)?;
    Ok((sheet_id, current))
}

fn sheet_import(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let doc = sch_create::screen_document(commit.design(), args.text("document"))?;
    let file = project_file(commit.design(), args.text("file"));
    let placement = Placement {
        doc,
        page: args.opt_text("page").map(str::to_string),
        at: args.opt_point("at"),
        place_as_group: args.bool("place_as_group"),
        keep_annotations: args.bool("keep_annotations"),
        auto_annotate: args.bool("auto_annotate"),
    };
    place_contents(commit, &file, &placement, Source::File { continue_load: args.bool("continue_load") })
}

fn sheet_add_from_file(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let design = commit.design();
    let doc = sch_create::screen_document(design, args.text("document"))?;
    let source_file = project_file(design, args.text("source"));
    let stem = file_stem(&source_file.to_string_lossy());
    let sheet = FileSheet {
        doc,
        page: args.opt_text("page"),
        source_file: &source_file,
        name: args.opt_text("name").map_or_else(|| stem.clone(), str::to_string),
        file_name: args.opt_text("file").map_or_else(|| format!("{stem}.kicad_sch"), str::to_string),
        at: args.point("at"),
        size: args.point("size"),
        fields: &[],
    };
    let (sheet_id, current) = draw_sheet_from_file(commit, &sheet, Source::File { continue_load: args.bool("continue_load") })?;
    if args.bool("auto_annotate") && !args.bool("keep_annotations") {
        annotate_placed(commit, doc, &current, &[sheet_id], true, false)?;
    }
    Ok(())
}
