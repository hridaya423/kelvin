// Port of KiCad 10.0.8 eeschema/sch_design_block_utils.cpp, UniqueGroupName and UniqueSheetName
// (eeschema/tools/sch_tool_utils.cpp), and the design block cases of SCH_DRAWING_TOOLS::ImportSheet and
// SCH_DRAWING_TOOLS::DrawSheet (eeschema/tools/sch_drawing_tools.cpp), which load through core/sch_import.rs.

use std::collections::BTreeSet;

use crate::design_block::DesignBlock;
use crate::kiid::Kiid;
use crate::sch::common::{KiidPath, LibId};
use crate::sch::field::{FieldId, FieldParent};
use crate::sch::items::Group;
use crate::sch::screen::{SchItem, Screen};
use crate::sch::sheet::Sheet;
use crate::sch::{SaveContext, write_screen};

use super::super::args::{ArgDef, ArgKind, Args};
use super::super::commands::CommandDef;
use super::super::commit::Commit;
use super::super::design::{Design, DocId, Item};
use super::super::sch_import::{self, FileSheet, NESTED_BLOCK as NESTED, Source, file_stem};
use super::super::CommandError;
use super::{
    BLOCK, DESCRIPTION, FIELDS, KEYWORDS, LIBRARY, NAME, OVERWRITE, Placement, apply_details, apply_properties, libraries_of, parse_block_id, refused,
    stage_block_update, stage_new_block,
};

const SHEET: ArgDef = ArgDef::new("sheet", ArgKind::Text, "The sheet path, as summary lists it.").required();

pub(super) const SAVE_SHEET: CommandDef = CommandDef {
    name: "design_block.save_sheet",
    title: "Save sheet as design block",
    description: "Saves a schematic sheet as a new design block, as Save Current Sheet as Design Block does: the \
                  sheet's file under the block's name, and the sheet's own fields as the block's default fields. A \
                  sheet with sub-sheets is refused.",
    args: &[SHEET, LIBRARY, NAME, DESCRIPTION, KEYWORDS, FIELDS, OVERWRITE],
    kicad_actions: &["eeschema.SchDesignBlockControl.saveSheetAsDesignBlock"],
    run: save_sheet_command,
};

pub(super) const UPDATE_FROM_SHEET: CommandDef = CommandDef {
    name: "design_block.update_from_sheet",
    title: "Update design block from sheet",
    description: "Replaces the schematic of a design block with a sheet, as Update Design Block from Current Sheet \
                  does; the sheet's fields replace the block's fields of the same name.",
    args: &[BLOCK, SHEET, DESCRIPTION, KEYWORDS, FIELDS, OVERWRITE],
    kicad_actions: &["eeschema.SchDesignBlockControl.updateDesignBlockFromSheet"],
    run: update_from_sheet_command,
};

pub(super) const PLACE_AS_SHEET: CommandDef = CommandDef {
    name: "design_block.place_as_sheet",
    title: "Draw sheet from design block",
    description: "Draws a hierarchical sheet whose file is a copy of a design block's schematic, as Draw Sheet from \
                  Design Block does. The sheet takes the block name, made unique among the sheets of the page, and the \
                  block's default fields as hidden fields; its file is the block's schematic file name next to the \
                  document. A file that the schematic uses or that exists is refused, where KiCad asks to link to it.",
    args: &[
        BLOCK,
        ArgDef::new("document", ArgKind::Text, "The schematic document, as summary names it.").required(),
        ArgDef::new("page", ArgKind::Text, "The page number of the sheet when several sheets use the document's file."),
        ArgDef::new("at", ArgKind::Point, "The top left corner in nanometres.").required(),
        ArgDef::new("size", ArgKind::Point, "The width and height in nanometres.").required(),
        ArgDef::new("name", ArgKind::Text, "The sheet name; left out, the block name made unique on the page."),
        ArgDef::new("file", ArgKind::Text, "The sheet file relative to the document's directory; left out, the block's file name."),
        ArgDef::new("place_as_group", ArgKind::Bool, "Put the sheet in a group linked to the block.").default("true"),
        ArgDef::new("keep_annotations", ArgKind::Bool, "Keep the references that the block's symbols have.").default("false"),
        ArgDef::new("auto_annotate", ArgKind::Bool, "Annotate the symbols of the sheet, as the automatic annotation setting does.").default("true"),
    ],
    kicad_actions: &["eeschema.InteractiveDrawing.drawSheetFromDesignBlock"],
    run: place_as_sheet,
};

/// A sheet path of the hierarchy: its screen, and the sheet item that ends it when the path is below a top-level sheet.
struct SheetTarget {
    screen: usize,
    sheet: Option<Sheet>,
}

fn sheet_target(design: &Design, path: &str) -> Result<SheetTarget, CommandError> {
    let schematic = design.schematic();
    let found = schematic
        .hierarchy
        .iter()
        .find(|candidate| candidate.path.as_string() == path)
        .ok_or_else(|| CommandError::argument("sheet", format!("no sheet path {path:?}; summary lists them")))?;
    let ids = &found.path.0;
    let sheet = match ids.split_last() {
        Some((last, parent)) if !parent.is_empty() => {
            let parent_path = KiidPath(parent.to_vec());
            let parent_screen = schematic.hierarchy.iter().find(|candidate| candidate.path == parent_path).map(|candidate| candidate.screen);
            parent_screen.and_then(|screen| schematic.screens[screen].screen.sheets().find(|sheet| sheet.uuid == *last).cloned())
        }
        _ => None,
    };
    Ok(SheetTarget { screen: found.screen, sheet })
}

fn screen_file_stem(design: &Design, screen: usize) -> String {
    file_stem(&design.schematic().screens[screen].file.to_string_lossy())
}

/// The fields of the sheet that a block keeps: all but the sheet name and file.
fn sheet_fields(sheet: Option<&Sheet>) -> Vec<(String, String)> {
    let Some(sheet) = sheet else { return Vec::new() };
    sheet
        .fields
        .iter()
        .filter(|field| !matches!(field.id, FieldId::SheetName | FieldId::SheetFilename))
        .map(|field| (field.canonical_name(FieldParent::Sheet), field.text.text.clone()))
        .collect()
}

fn refuse_nested(design: &Design, screen: usize) -> Result<(), CommandError> {
    if design.schematic().screens[screen].screen.sheets().next().is_some() {
        return Err(CommandError::Refused(NESTED.to_string()));
    }
    Ok(())
}

/// `saveSchematicFile` of a sheet of the hierarchy.
fn sheet_text(design: &Design, screen: usize) -> String {
    let schematic = design.schematic();
    write_screen(&schematic.screens[screen].screen, &schematic.save_context(screen))
}

fn save_sheet_command(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let target = sheet_target(commit.design(), args.text("sheet"))?;
    save_sheet(commit, args, &target)
}

/// `SCH_EDIT_FRAME::SaveSheetAsDesignBlock`.
fn save_sheet(commit: &mut Commit, args: &Args, target: &SheetTarget) -> Result<(), CommandError> {
    let library = args.text("library");
    if library.is_empty() {
        return Err(CommandError::Refused("Please select a library to save the design block to.".to_string()));
    }
    let design = commit.design();
    refuse_nested(design, target.screen)?;
    let name = match &target.sheet {
        Some(sheet) => file_stem(sheet.name()),
        None => screen_file_stem(design, target.screen),
    };
    let mut block = DesignBlock { lib_id: LibId { lib_nickname: library.to_string(), item_name: name }, ..DesignBlock::default() };
    for (field, value) in sheet_fields(target.sheet.as_ref()) {
        block.set_field(&field, &value);
    }
    apply_properties(&mut block, args)?;
    let text = sheet_text(design, target.screen);
    stage_new_block(commit, &block, Some(text), None, args.bool("overwrite"))
}

fn update_from_sheet_command(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let id = parse_block_id(args, "block")?;
    let target = sheet_target(commit.design(), args.text("sheet"))?;
    update_from_sheet(commit, &id, &target, Some(args), args.bool("overwrite"))
}

/// The block of `aLibId`, which must exist, for an update.
fn existing_block(commit: &Commit, id: &LibId) -> Result<DesignBlock, CommandError> {
    let libraries = libraries_of(commit);
    let library = libraries.find(&id.lib_nickname).map_err(refused)?;
    if !crate::design_block::exists(&library.path, &id.item_name) {
        return Err(CommandError::Refused("Please select a design block to save the schematic to.".to_string()));
    }
    libraries.load(&id.lib_nickname, &id.item_name).map_err(|_| CommandError::Refused(format!("Design block '{}' does not exist.", id.item_name)))
}

fn check_schematic_overwrite(block: &DesignBlock, overwrite: bool) -> Result<(), CommandError> {
    if block.schematic_file.is_some() && !overwrite {
        return Err(CommandError::Refused(format!("Design block '{}' already has a schematic.", block.name())));
    }
    Ok(())
}

/// `SCH_EDIT_FRAME::UpdateDesignBlockFromSheet`. The dialog keeps the name.
fn update_from_sheet(commit: &mut Commit, id: &LibId, target: &SheetTarget, args: Option<&Args>, overwrite: bool) -> Result<(), CommandError> {
    let mut block = existing_block(commit, id)?;
    refuse_nested(commit.design(), target.screen)?;
    check_schematic_overwrite(&block, overwrite)?;
    for (field, value) in sheet_fields(target.sheet.as_ref()) {
        block.set_field(&field, &value);
    }
    if let Some(args) = args {
        apply_details(&mut block, args)?;
    }
    let text = sheet_text(commit.design(), target.screen);
    stage_block_update(commit, &block, Some(text), None)
}

fn item_on(design: &Design, doc: DocId, id: Kiid) -> Result<SchItem, CommandError> {
    let slot = design.locate(doc, id).ok_or_else(|| CommandError::argument("ids", format!("{id} is not a top-level item of the document")))?;
    match design.get(doc, slot) {
        Item::Sch(item) => Ok(item),
        Item::Board(_) => Err(CommandError::argument("ids", format!("{id} is not a schematic item"))),
    }
}

fn group_of(design: &Design, doc: DocId, id: Kiid) -> Option<Group> {
    match item_on(design, doc, id) {
        Ok(SchItem::Group(group)) => Some(group),
        _ => None,
    }
}

/// The path that shows the document first: the current sheet of the commands.
fn ordinal_path(design: &Design, doc: DocId) -> Result<KiidPath, CommandError> {
    let DocId::Screen(screen) = doc else { unreachable!("a schematic document") };
    design
        .schematic()
        .hierarchy
        .iter()
        .find(|path| path.screen == screen)
        .map(|path| path.path.clone())
        .ok_or_else(|| CommandError::Refused("the document is not in the sheet hierarchy".to_string()))
}

/// The sheet case of the selection commands: one sheet is saved as a sheet, more items with a sheet are refused.
fn selected_sheet(design: &Design, doc: DocId, ids: &[Kiid]) -> Result<Option<SheetTarget>, CommandError> {
    let mut sheets = Vec::new();
    for &id in ids {
        if let SchItem::Sheet(sheet) = item_on(design, doc, id)? {
            sheets.push(sheet);
        }
    }
    if sheets.is_empty() {
        return Ok(None);
    }
    if ids.len() > 1 {
        return Err(CommandError::Refused(NESTED.to_string()));
    }
    let mut path = ordinal_path(design, doc)?;
    path.0.push(sheets[0].uuid);
    sheet_target(design, &path.as_string()).map(Some)
}

/// A screen of copies of the items, as the selection commands fill `tempScreen`: a group brings every item below it,
/// each item once, and each symbol its cached library symbol.
fn block_screen(design: &Design, doc: DocId, ids: &[Kiid]) -> Result<Screen, CommandError> {
    let mut screen = Screen::new();
    let mut seen = BTreeSet::new();
    let mut pending: Vec<Kiid> = ids.iter().rev().copied().collect();
    while let Some(id) = pending.pop() {
        if !seen.insert(id) {
            continue;
        }
        let item = item_on(design, doc, id)?;
        if let SchItem::Group(group) = &item {
            pending.extend(group.members.iter().rev().copied());
        }
        if let SchItem::Symbol(symbol) = &item {
            let name = symbol.sch_symbol_library_name();
            if let Some(lib_symbol) = design.lib_symbol(doc, &name) {
                screen.lib_symbols.insert(name, lib_symbol.clone());
            }
        }
        screen.items.push(item);
    }
    Ok(screen)
}

/// `saveSchematicFile` of the temporary sheet: no ordinal path, no root instance, no embedded files.
fn block_screen_text(design: &Design, screen: &Screen) -> String {
    let schematic = design.schematic();
    let ctx = SaveContext {
        ordinal_path: None,
        current_project_keys: schematic.top_levels.iter().map(|top| top.uuid).collect(),
        project_name: schematic.project_name.clone(),
        sheet_paths: schematic.hierarchy.iter().map(|path| path.path.clone()).collect(),
        root_page: None,
        embedded: None,
        clipboard: None,
    };
    write_screen(screen, &ctx)
}

/// Takes the item out of its group, as `EDA_GROUP::AddItem` does before it adds the item to another group.
fn leave_group(commit: &mut Commit, doc: DocId, id: Kiid) -> Result<(), CommandError> {
    if let Some(existing) = commit.design().parent_group(doc, id) {
        commit.modify(doc, existing, |item| {
            if let Some(members) = item.members_mut() {
                members.retain(|member| *member != id);
            }
        })?;
    }
    Ok(())
}

/// The "Group Items" step after a save: the items in a new group named after the block and linked to it.
fn group_items(commit: &mut Commit, doc: DocId, ids: &[Kiid], id: &LibId) -> Result<(), CommandError> {
    let mut members = Vec::new();
    for &member in ids {
        if !members.contains(&member) {
            leave_group(commit, doc, member)?;
            members.push(member);
        }
    }
    if members.is_empty() {
        return Ok(());
    }
    let group = Group { name: id.item_name.clone(), uuid: Kiid::random(), design_block: Some(id.clone()), members };
    commit.add(doc, Item::Sch(SchItem::Group(group)))
}

fn set_link(commit: &mut Commit, doc: DocId, group: Kiid, id: &LibId) -> Result<(), CommandError> {
    commit.modify(doc, group, |item| {
        if let Item::Sch(SchItem::Group(group)) = item {
            group.design_block = Some(id.clone());
        }
    })
}

/// `SCH_EDIT_FRAME::SaveSelectionAsDesignBlock`.
pub(super) fn save_selection(commit: &mut Commit, args: &Args, doc: DocId) -> Result<(), CommandError> {
    let ids = args.ids("ids").to_vec();
    let design = commit.design();
    if let Some(target) = selected_sheet(design, doc, &ids)? {
        return save_sheet(commit, args, &target);
    }
    let group = if ids.len() == 1 { group_of(design, doc, ids[0]) } else { None };
    let DocId::Screen(screen_index) = doc else { unreachable!("a schematic document") };
    let name = match &group {
        Some(group) if !group.name.is_empty() => group.name.clone(),
        _ => screen_file_stem(design, screen_index),
    };
    let mut block = DesignBlock { lib_id: LibId { lib_nickname: args.text("library").to_string(), item_name: name }, ..DesignBlock::default() };
    apply_properties(&mut block, args)?;
    let selection = match &group {
        Some(group) => group.members.clone(),
        None => ids,
    };
    let screen = block_screen(design, doc, &selection)?;
    let text = block_screen_text(design, &screen);
    stage_new_block(commit, &block, Some(text), None, args.bool("overwrite"))?;
    match group {
        None => group_items(commit, doc, &selection, &block.lib_id),
        Some(group) if group.design_block.is_none() => set_link(commit, doc, group.uuid, &block.lib_id),
        Some(_) => Ok(()),
    }
}

/// `SCH_EDIT_FRAME::UpdateDesignBlockFromSelection`.
pub(super) fn update_from_selection(commit: &mut Commit, id: &LibId, doc: DocId, ids: &[Kiid], overwrite: bool) -> Result<(), CommandError> {
    if ids.is_empty() {
        return Err(CommandError::Refused("Please select some items to save as a design block.".to_string()));
    }
    let design = commit.design();
    existing_block(commit, id)?;
    if let Some(target) = selected_sheet(design, doc, ids)? {
        return update_from_sheet(commit, id, &target, None, overwrite);
    }
    let mut group: Option<Group> = None;
    if ids.len() == 1 {
        group = group_of(design, doc, ids[0]);
    } else {
        for &member in ids {
            if let Some(candidate) = group_of(design, doc, member).filter(|candidate| candidate.design_block.as_ref() == Some(id)) {
                if group.is_some() {
                    return Err(CommandError::Refused("The selection contains more than one group linked to this design block.".to_string()));
                }
                group = Some(candidate);
            }
        }
    }
    let (selection, extra): (Vec<Kiid>, Vec<Kiid>) = match &group {
        Some(group) => {
            let extra: Vec<Kiid> = ids.iter().copied().filter(|member| *member != group.uuid).collect();
            (extra.iter().chain(&group.members).copied().collect(), extra)
        }
        None => (ids.to_vec(), Vec::new()),
    };
    let block = existing_block(commit, id)?;
    check_schematic_overwrite(&block, overwrite)?;
    let screen = block_screen(design, doc, &selection)?;
    let text = block_screen_text(design, &screen);
    stage_block_update(commit, &block, Some(text), None)?;
    let Some(group) = group else {
        return group_items(commit, doc, &selection, id);
    };
    for member in extra {
        if commit.design().parent_group(doc, member) == Some(group.uuid) || group.members.contains(&member) {
            continue;
        }
        leave_group(commit, doc, member)?;
        commit.modify(doc, group.uuid, |item| {
            if let Some(members) = item.members_mut() {
                members.push(member);
            }
        })?;
    }
    if group.design_block.is_none() {
        set_link(commit, doc, group.uuid, id)?;
    }
    Ok(())
}

/// The names of the groups on a screen.
pub(in crate::core) fn group_names(design: &Design, doc: DocId) -> BTreeSet<String> {
    design
        .screen(doc)
        .items
        .iter()
        .filter_map(|item| match item {
            SchItem::Group(group) => Some(group.name.clone()),
            _ => None,
        })
        .collect()
}

/// `UniqueGroupName` against the group names of the screen.
pub(in crate::core) fn unique_group_name(existing: &BTreeSet<String>, base: &str) -> String {
    if !existing.contains(base) {
        return base.to_string();
    }
    (1..).map(|n| format!("{base}{n}")).find(|candidate| !existing.contains(candidate)).expect("an unused name")
}

/// `SCH_DRAWING_TOOLS::ImportSheet` for a design block placed as its contents.
pub(super) fn place(commit: &mut Commit, block: &DesignBlock, placement: &Placement) -> Result<(), CommandError> {
    let Some(file) = block.schematic_file.clone().filter(|file| file.is_file()) else {
        return Err(CommandError::Refused("Design block has no schematic to place.".to_string()));
    };
    sch_import::place_contents(commit, &file, placement, Source::Block(&block.lib_id))
}

/// `UniqueSheetName`: the base name, else the base name with the first number that no sheet of the screen uses, in
/// any case.
fn unique_sheet_name(design: &Design, doc: DocId, base: &str) -> String {
    let existing: BTreeSet<String> = design.screen(doc).sheets().map(|sheet| sheet.name().to_lowercase()).collect();
    if !existing.contains(&base.to_lowercase()) {
        return base.to_string();
    }
    (1..).map(|n| format!("{base}{n}")).find(|candidate| !existing.contains(&candidate.to_lowercase())).expect("an unused name")
}

/// `SCH_DRAWING_TOOLS::DrawSheet` for `drawSheetFromDesignBlock`: `ChangeSheetFile` copies the block's schematic to
/// the sheet's file and `LoadSheetFromFile` loads it as the sheet's screen.
fn place_as_sheet(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let id = parse_block_id(args, "block")?;
    let block = super::linked_block(commit, &id)?;
    let doc = commit.design().document(args.text("document"))?;
    if !matches!(doc, DocId::Screen(_)) {
        return Err(CommandError::argument("document", "a sheet from a design block goes on a schematic document".to_string()));
    }
    let source = block.schematic_file.clone().unwrap_or_default();
    let placement = super::placement(args, doc);
    let sheet = FileSheet {
        doc,
        page: placement.page.as_deref(),
        source_file: &source,
        name: args.opt_text("name").map_or_else(|| unique_sheet_name(commit.design(), doc, &id.item_name), str::to_string),
        file_name: args.opt_text("file").map_or_else(|| format!("{}.kicad_sch", file_stem(&source.to_string_lossy())), str::to_string),
        at: args.point("at"),
        size: args.point("size"),
        fields: &block.fields,
    };
    let (sheet_id, current) = sch_import::draw_sheet_from_file(commit, &sheet, Source::Block(&id))?;
    sch_import::annotate_placed(commit, doc, &current, &[sheet_id], placement.auto_annotate && !placement.keep_annotations, true)?;
    if placement.place_as_group {
        let name = unique_group_name(&group_names(commit.design(), doc), &id.item_name);
        let group = Group { name, uuid: Kiid::random(), design_block: Some(id.clone()), members: vec![sheet_id] };
        commit.add(doc, Item::Sch(SchItem::Group(group)))?;
    }
    Ok(())
}
