// Port of KiCad 10.0.8 eeschema/tools/sch_editor_control.cpp (doCopy, Copy, Duplicate, Paste, updatePastedSymbol,
// updatePastedSheet, prunePastedSymbolInstances, ChoosePasteLibSymbol), SCH_SELECTION::GetTopLeftItem
// (eeschema/tools/sch_selection.cpp), FlattenGroups (eeschema/tools/sch_tool_utils.cpp),
// SCH_SHEET_LIST::TestForRecursion and SCH_SHEET_PATH::TestForRecursion (eeschema/sch_sheet_path.cpp), and
// SCH_SCREEN::PruneOrphanedSymbolInstances and PruneOrphanedSheetInstances (eeschema/sch_screen.cpp).

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use crate::geom::V2;
use crate::kiid::Kiid;
use crate::sch::annotate::{self, AnnotateOrder, Reference, SymbolFilter};
use crate::sch::common::{KiidPath, unescape_string};
use crate::sch::field::FieldId;
use crate::sch::hierarchy::{SheetPath, normalize, sort_by_page_numbers};
use crate::sch::lib_symbol::{LibSymbol, str_num_cmp};
use crate::sch::screen::SchItem;
use crate::sch::shape::ShapeKind;
use crate::sch::sheet::SheetInstance;
use crate::sch::symbol::{Symbol, SymbolInstance};
use crate::sch::text::Text;
use crate::sch::{std_sort, wires, write_selection};

use super::args::{ArgDef, ArgKind, Args};
use super::commands::CommandDef;
use super::commit::Commit;
use super::design::{Design, DocId, Item};
use super::queries::QueryDef;
use super::sch_edit::Work;
use super::{CommandError, Engine, design_block, sch_annotate, sch_change_symbols, sch_create, sch_item};

const PAGE: ArgDef = ArgDef::new(
    "page",
    ArgKind::Text,
    "The page number of the current sheet when several sheets use the document's file; left out, the first such sheet.",
);
const AUTO_ANNOTATE: ArgDef = ArgDef::new(
    "auto_annotate",
    ArgKind::Bool,
    "The automatic annotation setting: a plain paste makes references unique when it is set and removes them when not.",
)
.default("true");

pub(super) const CLIPBOARD_COPY: QueryDef = QueryDef {
    name: "clipboard.copy",
    title: "Copy",
    description: "Returns the text that KiCad's Copy puts on the clipboard for schematic items: the cached library \
                  symbols of the selected symbols, then the items with every member of a selected group. A symbol \
                  keeps all its instances, with paths relative to the current sheet, and shows the reference and \
                  the unit of the current sheet. Cut is this copy followed by item.delete.",
    args: &[ArgDef::new("ids", ArgKind::Ids, "The items, all on one schematic document.").required(), PAGE],
    run: clipboard_copy,
};

pub(super) const CLIPBOARD_PASTE: CommandDef = CommandDef {
    name: "clipboard.paste",
    title: "Paste",
    description: "Pastes clipboard text onto a schematic document as KiCad's Paste and Paste Special do. Text that does \
                  not read as schematic items becomes one text item at the origin. Each symbol gets an instance on \
                  every sheet that shows the document: `unique` annotates the new symbols so that no reference is \
                  used twice, `keep` keeps their references, and `remove` leaves them unannotated, while power \
                  symbols are always annotated. A pasted sheet gets an unused name and the next free page number, \
                  and uses the schematic's screen of its file or a new empty one; a sheet that would contain itself \
                  is left out. With `at`, the items move so that the top-left connectable item, else the top-left \
                  item, lands there.",
    args: &[
        ArgDef::new("document", ArgKind::Text, "The schematic document, as summary names it.").required(),
        ArgDef::new("text", ArgKind::Text, "The clipboard text.").required(),
        PAGE,
        ArgDef::new("mode", ArgKind::Text, "The choice of the Paste Special dialog; left out, a plain paste.").values(&["unique", "keep", "remove"]),
        AUTO_ANNOTATE,
        ArgDef::new("at", ArgKind::Point, "Where the anchor lands, in nanometres; left out, the items keep their coordinates."),
    ],
    kicad_actions: &["common.Interactive.paste", "common.Interactive.pasteSpecial"],
    run: clipboard_paste,
};

pub(super) const ITEM_DUPLICATE: CommandDef = CommandDef {
    name: "item.duplicate",
    title: "Duplicate",
    description: "Copies schematic items and pastes the copy onto their document, as KiCad's Duplicate does. With `at`, \
                  the anchor is the connection point nearest to `at`, a symbol's position included (without \
                  connection points, the nearest corner, end, or position), and the copy moves so that the anchor \
                  lands on `at`; left out, the copy lies on the items.",
    args: &[
        ArgDef::new("ids", ArgKind::Ids, "The items, all on one schematic document.").required(),
        PAGE,
        AUTO_ANNOTATE,
        ArgDef::new("at", ArgKind::Point, "The pointer position, where the anchor lands, in nanometres."),
    ],
    kicad_actions: &["common.Interactive.duplicate"],
    run: item_duplicate,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PasteMode {
    Unique,
    Keep,
    Remove,
}

/// How the selection's reference point is found before the move tool takes the pasted items.
#[derive(Clone, Copy)]
enum Anchor {
    TopLeft,
    Nearest(V2),
}

/// A pasted sheet path of `pastedSheets`: the path, the screen that holds the sheet item, and the sheet.
struct PastedSheet {
    path: KiidPath,
    holder: usize,
    sheet: Kiid,
    virtual_page: usize,
}

/// The current sheet: the page that `page` names among the sheets of the document, else the first of them.
fn current_sheet(design: &Design, doc: DocId, page: Option<&str>) -> Result<SheetPath, CommandError> {
    let DocId::Screen(screen) = doc else { unreachable!("a schematic document") };
    let mut paths = design.schematic().hierarchy.iter().filter(|path| path.screen == screen);
    let found = match page {
        Some(page) => paths.find(|path| path.page_number == page),
        None => paths.next(),
    };
    found.cloned().ok_or_else(|| CommandError::argument("page", "no sheet of the document has that page number".to_string()))
}

/// The selection of `doCopy`: the items in file order, with every member of a selected group.
fn copy_selection(design: &Design, ids: &[Kiid]) -> Result<(DocId, Vec<SchItem>), CommandError> {
    let Some(&first) = ids.first() else {
        return Err(CommandError::argument("ids", "the selection is empty".to_string()));
    };
    let (doc, _) = design.find_one(first)?;
    if !matches!(doc, DocId::Screen(_)) {
        return Err(CommandError::argument("ids", "the items are not on a schematic".to_string()));
    }
    let screen = design.screen(doc);
    let mut selected: BTreeSet<Kiid> = BTreeSet::new();
    let mut pending: Vec<Kiid> = Vec::new();
    for &id in ids {
        if design.find_one(id)?.0 != doc {
            return Err(CommandError::argument("ids", format!("{id} is on another document")));
        }
        pending.push(id);
    }
    while let Some(id) = pending.pop() {
        if !selected.insert(id) {
            continue;
        }
        if let Some(SchItem::Group(group)) = screen.items.iter().find(|item| item.uuid() == id) {
            pending.extend(group.members.iter().copied());
        }
    }
    let mut items: Vec<SchItem> = screen.items.iter().filter(|item| selected.contains(&item.uuid())).cloned().collect();
    items.sort_by_key(|item| (item.type_rank(), item.uuid()));
    Ok((doc, items))
}

/// `doCopy`: `SCH_IO_KICAD_SEXPR::Format` of the selection for the clipboard, from the current sheet.
fn copy_text(design: &Design, ids: &[Kiid], page: Option<&str>) -> Result<(DocId, SheetPath, String), CommandError> {
    let (doc, items) = copy_selection(design, ids)?;
    let current = current_sheet(design, doc, page)?;
    let mut ctx = design.schematic().save_context(current.screen);
    ctx.clipboard = Some(current.path.clone());
    let items: Vec<&SchItem> = items.iter().collect();
    let text = write_selection(&items, &design.screen(doc).lib_symbols, &ctx);
    Ok((doc, current, text))
}

fn clipboard_copy(engine: &Engine, args: &Args) -> Result<Value, CommandError> {
    let (_, _, text) = copy_text(engine.design(), args.ids("ids"), args.opt_text("page"))?;
    Ok(json!({ "text": text }))
}

fn clipboard_paste(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let doc = sch_create::screen_document(commit.design(), args.text("document"))?;
    let current = current_sheet(commit.design(), doc, args.opt_text("page"))?;
    let special = args.opt_text("mode").map(|mode| match mode {
        "keep" => PasteMode::Keep,
        "remove" => PasteMode::Remove,
        _ => PasteMode::Unique,
    });
    let at = args.opt_point("at").map(|at| sch_create::point_iu("at", at)).transpose()?;
    paste(commit, doc, &current, args.text("text"), special, args.bool("auto_annotate"), at.map(|at| (at, Anchor::TopLeft)))
}

/// `Duplicate`: `doCopy` into the local clipboard, then `Paste` with the reference point nearest the pointer.
fn item_duplicate(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let (doc, current, text) = copy_text(commit.design(), args.ids("ids"), args.opt_text("page"))?;
    let at = args.opt_point("at").map(|at| sch_create::point_iu("at", at)).transpose()?;
    paste(commit, doc, &current, &text, None, args.bool("auto_annotate"), at.map(|at| (at, Anchor::Nearest(at))))
}

/// `updatePastedSymbol`: the instance of the clipboard path, or one from the fields, moves to the paste path.
fn update_pasted_symbol(symbol: &mut Symbol, paste_path: &KiidPath, clip_path: &KiidPath, force_keep: bool, project_name: &str) {
    let found = symbol
        .instances
        .iter()
        .find(|instance| (instance.path.0.is_empty() && clip_path.0.is_empty()) || (!clip_path.0.is_empty() && instance.path.0.ends_with(&clip_path.0)))
        .cloned();
    let mut instance = match found {
        Some(found) => found,
        None => {
            let value = symbol.field_mut(FieldId::Value);
            let text = unescape_string(&value.text.text);
            value.set_text(&text);
            let mut instance = SymbolInstance::new(KiidPath::default());
            instance.reference = symbol.field_mut(FieldId::Reference).text.text.clone();
            instance.unit = symbol.unit;
            instance
        }
    };
    instance.path = paste_path.clone();
    instance.project_name = project_name.to_string();
    let unit = instance.unit;
    symbol.add_hierarchical_reference(instance);
    if !force_keep {
        annotate::clear_annotation(symbol, Some(paste_path), false);
    }
    symbol.unit = unit;
}

/// What `updatePastedSheet` reads and collects: the project name, `m_pastedSymbols` of the other screens, and the
/// references of the pasted symbols by paste path.
struct Paste<'p> {
    project_name: String,
    touched: BTreeSet<(usize, Kiid)>,
    pasted_symbols: &'p mut BTreeMap<KiidPath, Vec<Reference>>,
}

/// `updatePastedSheet` for the sheet `sheet`, held by screen `holder`, whose screen is `screen`.
#[allow(clippy::too_many_arguments)]
fn update_pasted_sheet(
    commit: &mut Commit,
    state: &mut Paste<'_>,
    force_keep: bool,
    sheet: Kiid,
    holder: usize,
    screen: usize,
    page_number: String,
    paste_path: &SheetPath,
    clip_path: &KiidPath,
    pasted: &mut Vec<PastedSheet>,
) -> Result<(), CommandError> {
    let mut sheet_path = paste_path.clone();
    sheet_path.path.0.push(sheet);
    sheet_path.screen = screen;
    sheet_path.page_number = page_number;
    pasted.push(PastedSheet { path: sheet_path.path.clone(), holder, sheet, virtual_page: sheet_path.virtual_page_number });
    let doc = DocId::Screen(screen);
    let items: Vec<SchItem> = commit.design().screen(doc).items.clone();
    let sub_screens = commit.design().schematic().sheet_screens[screen].clone();
    let mut sheet_index = 0;
    for item in &items {
        match item {
            SchItem::Symbol(symbol) => {
                let first = state.touched.insert((screen, symbol.uuid));
                let project_name = state.project_name.clone();
                commit.modify(doc, symbol.uuid, |item| {
                    if let Item::Sch(SchItem::Symbol(symbol)) = item {
                        if first {
                            for pin in &mut symbol.pins {
                                pin.uuid = Kiid::random();
                            }
                        }
                        update_pasted_symbol(symbol, &sheet_path.path, clip_path, force_keep, &project_name);
                    }
                })?;
            }
            SchItem::Sheet(subsheet) => {
                let sub_screen = sub_screens[sheet_index];
                sheet_index += 1;
                if sub_screen == screen {
                    continue;
                }
                if !pasted.iter().any(|path| path.path.0.contains(&subsheet.uuid)) {
                    commit.modify(doc, subsheet.uuid, |item| {
                        if let Item::Sch(SchItem::Sheet(subsheet)) = item {
                            for pin in &mut subsheet.pins {
                                pin.uuid = Kiid::random();
                            }
                        }
                    })?;
                }
                let mut sub_clip = clip_path.clone();
                sub_clip.0.push(subsheet.uuid);
                let page = subsheet.page_number(&sheet_path.path).to_string();
                update_pasted_sheet(commit, state, force_keep, subsheet.uuid, screen, sub_screen, page, &sheet_path, &sub_clip, pasted)?;
            }
            _ => {}
        }
    }
    let mut references = Vec::new();
    annotate::sheet_symbols(&mut references, commit.design().schematic(), &sheet_path, SymbolFilter::All, false);
    state.pasted_symbols.entry(paste_path.path.clone()).or_default().extend(references);
    Ok(())
}

/// The files along a sheet path, from its top-level sheet down.
fn path_files<'a>(design: &'a Design, path: &KiidPath) -> Vec<&'a Path> {
    let schematic = design.schematic();
    (1..=path.0.len())
        .filter_map(|len| schematic.hierarchy.iter().find(|candidate| candidate.path.0 == path.0[..len]))
        .map(|found| schematic.screens[found.screen].file.as_path())
        .collect()
}

/// `SCH_SHEET_LIST::TestForRecursion` for a sheet without a screen, whose only file is `source`.
fn test_for_recursion(design: &Design, source: &Path, destination: &Path) -> bool {
    let hierarchy = &design.schematic().hierarchy;
    hierarchy.iter().any(|path| {
        if source == destination {
            return true;
        }
        let files = path_files(design, &path.path);
        match files.iter().position(|&file| file == destination) {
            None | Some(0) => false,
            Some(index) => files[..index].iter().any(|&file| file == source),
        }
    })
}

/// The name that a pasted sheet takes: its own, else its name without the trailing number and the next number free.
fn unique_sheet_name(name: &str, existing: &BTreeSet<String>) -> String {
    let base = name.trim_end_matches(|c: char| c.is_ascii_digit());
    let number = &name[base.len()..];
    let mut uniquifier = annotate::atoi(number.as_bytes()).max(0) + 1;
    let mut candidate = name.to_string();
    while existing.contains(&candidate) {
        candidate = format!("{base}{uniquifier}");
        uniquifier += 1;
    }
    candidate
}

fn set_uuid(item: &mut SchItem, id: Kiid) {
    match item {
        SchItem::Symbol(item) => item.uuid = id,
        SchItem::Bitmap(item) => item.uuid = id,
        SchItem::Sheet(item) => item.uuid = id,
        SchItem::Junction(item) => item.uuid = id,
        SchItem::NoConnect(item) => item.uuid = id,
        SchItem::BusEntry(item) => item.uuid = id,
        SchItem::Line(item) => item.uuid = id,
        SchItem::Shape(item) => item.uuid = id,
        SchItem::RuleArea(item) => item.polyline.uuid = id,
        SchItem::Text(item) => item.uuid = id,
        SchItem::Label(item) => item.uuid = id,
        SchItem::TextBox(item) => item.uuid = id,
        SchItem::Table(item) => item.uuid = id,
        SchItem::Group(item) => item.uuid = id,
    }
}

/// `Paste` onto the screen of `doc` with `current` as the current sheet, followed by the move tool's first step when
/// `placement` gives the pointer.
fn paste(
    commit: &mut Commit,
    doc: DocId,
    current: &SheetPath,
    text: &str,
    special: Option<PasteMode>,
    annotate_automatic: bool,
    placement: Option<(V2, Anchor)>,
) -> Result<(), CommandError> {
    let DocId::Screen(screen) = doc else { unreachable!("a schematic document") };
    let (items, clip_libs) = sch_item::parse_text(text).unwrap_or_else(|_| {
        let mut item = Text::new(Kiid::random());
        item.text.text = text.to_string();
        (vec![SchItem::Text(item)], BTreeMap::new())
    });
    let default_mode = if annotate_automatic { PasteMode::Unique } else { PasteMode::Remove };
    let mode = special.unwrap_or(default_mode);
    let force_remove = special.is_some() && mode == PasteMode::Remove && mode != default_mode;

    let design = commit.design();
    let schematic = design.schematic();
    let destination = schematic.screens[screen].file.clone();
    let destination_dir = destination.parent().map(Path::to_path_buf).unwrap_or_default();
    let hierarchy: Vec<SheetPath> = schematic.hierarchy.clone();
    let mut paths_for_screen: Vec<SheetPath> = hierarchy.iter().filter(|path| path.screen == screen).cloned().collect();
    sort_by_page_numbers(&mut paths_for_screen);
    let mut existing_sheet_names: BTreeSet<String> = design.screen(doc).sheets().map(|sheet| sheet.name().to_string()).collect();
    let mut existing_refs = sch_annotate::all_references(schematic);
    annotate::sort_by_reference_only(&mut existing_refs);
    let existing_refs_set: BTreeSet<String> = existing_refs.iter().map(|reference| reference.reference.clone()).collect();
    let mut group_names = design_block::sch::group_names(design, doc);

    let (sheets, mut loaded): (Vec<SchItem>, Vec<SchItem>) = items.into_iter().partition(|item| matches!(item, SchItem::Sheet(_)));
    let mut sheets = sheets;
    let sheet_name = |item: &SchItem| match item {
        SchItem::Sheet(sheet) => sheet.name().to_string(),
        _ => unreachable!("the list holds sheets"),
    };
    std_sort::sort_by(&mut sheets, |a, b| str_num_cmp(&sheet_name(a), &sheet_name(b)).is_lt());
    for sheet in sheets {
        let SchItem::Sheet(found) = &sheet else { unreachable!("the list holds sheets") };
        let source = normalize(&destination_dir.join(found.file_name()));
        if !test_for_recursion(design, &source, &destination) {
            loaded.push(sheet);
        }
    }

    let project_name = schematic.project_name.clone();
    let mut pasted_symbols: BTreeMap<KiidPath, Vec<Reference>> = BTreeMap::new();
    let mut pasted_sheets: BTreeMap<KiidPath, Vec<PastedSheet>> = BTreeMap::new();
    let mut sources: Vec<Option<LibSymbol>> = vec![None; loaded.len()];
    let mut renamed: BTreeMap<Kiid, Kiid> = BTreeMap::new();
    let mut force_keep = mode != PasteMode::Remove;
    let mut state = Paste { project_name: project_name.clone(), touched: BTreeSet::new(), pasted_symbols: &mut pasted_symbols };
    let mut sheets_pasted = false;
    let clip_path = KiidPath::default();
    for index in 0..loaded.len() {
        let old_id = loaded[index].uuid();
        match &mut loaded[index] {
            SchItem::Symbol(symbol) => {
                let name = symbol.sch_symbol_library_name();
                let source = clip_libs.get(&name).or_else(|| commit.design().screen(doc).lib_symbols.get(&name)).cloned();
                if let Some(source) = &source {
                    symbol.update_pins(Some(source));
                }
                if symbol.instances.iter().any(|instance| !existing_refs_set.contains(&instance.reference)) {
                    force_keep = !force_remove;
                }
                for path in &paths_for_screen {
                    update_pasted_symbol(symbol, &path.path, &clip_path, force_keep, &project_name);
                }
                let needs_new_kiid =
                    mode == PasteMode::Unique || symbol.instances.iter().any(|instance| existing_refs_set.contains(&instance.reference));
                if needs_new_kiid || !commit.design().find(symbol.uuid).is_empty() {
                    symbol.uuid = Kiid::random();
                    for pin in &mut symbol.pins {
                        pin.uuid = Kiid::random();
                    }
                }
                if needs_new_kiid && let Some(lib) = &source {
                    for path in &paths_for_screen {
                        let reference = Reference::new(screen, symbol, Some(lib), &path.path, annotate::page_number_as_int(path));
                        state.pasted_symbols.entry(path.path.clone()).or_default().push(reference);
                    }
                }
                sources[index] = source;
            }
            SchItem::Sheet(sheet) => {
                let candidate = unique_sheet_name(sheet.name(), &existing_sheet_names);
                if let Some(field) = sheet.fields.iter_mut().find(|field| field.id == FieldId::SheetName) {
                    field.set_text(&candidate);
                }
                existing_sheet_names.insert(candidate);
                let absolute = normalize(&destination_dir.join(sheet.file_name()));
                let sheet_screen = sch_create::sheet_file_screen(commit, absolute)?;
                sheets_pasted = true;
                let mut sheet_clip_path = clip_path.clone();
                sheet_clip_path.0.push(sheet.uuid);
                sheet.uuid = Kiid::random();
                for pin in &mut sheet.pins {
                    pin.uuid = Kiid::random();
                }
                for path in &paths_for_screen {
                    let page = sheet.page_number(&path.path).to_string();
                    let list = pasted_sheets.entry(path.path.clone()).or_default();
                    let keep = force_keep && annotate_automatic;
                    update_pasted_sheet(commit, &mut state, keep, sheet.uuid, screen, sheet_screen, page, path, &sheet_clip_path, list)?;
                }
            }
            item => {
                set_uuid(item, Kiid::random());
                if let SchItem::Group(group) = item
                    && !group.name.is_empty()
                {
                    group.name = design_block::sch::unique_group_name(&group_names, &group.name);
                    group_names.insert(group.name.clone());
                }
            }
        }
        if loaded[index].uuid() != old_id {
            renamed.insert(old_id, loaded[index].uuid());
        }
    }
    let touched = std::mem::take(&mut state.touched);
    drop(state);

    for item in &mut loaded {
        if let SchItem::Group(group) = item {
            for member in &mut group.members {
                if let Some(&fresh) = renamed.get(member) {
                    *member = fresh;
                }
            }
        }
    }
    let grouped: BTreeSet<Kiid> = loaded
        .iter()
        .filter_map(|item| match item {
            SchItem::Group(group) => Some(group.members.iter().copied()),
            _ => None,
        })
        .flatten()
        .collect();
    let selection: Vec<Kiid> = loaded.iter().map(SchItem::uuid).filter(|id| !grouped.contains(id)).collect();
    let moved: Vec<Kiid> = loaded.iter().filter(|item| !matches!(item, SchItem::Group(_))).map(SchItem::uuid).collect();
    let pasted_on_screen: Vec<Kiid> = loaded.iter().filter(|item| matches!(item, SchItem::Symbol(_))).map(SchItem::uuid).collect();
    let (groups, others): (Vec<(SchItem, Option<LibSymbol>)>, Vec<_>) =
        loaded.into_iter().zip(sources).partition(|(item, _)| matches!(item, SchItem::Group(_)));
    for (item, source) in others.into_iter().chain(groups) {
        let item = match (item, source) {
            (SchItem::Symbol(mut symbol), Some(source)) => {
                sch_change_symbols::append_lib_symbol(commit, doc, &mut symbol, source)?;
                SchItem::Symbol(symbol)
            }
            (item, _) => item,
        };
        commit.add(doc, Item::Sch(item))?;
    }

    if sheets_pasted {
        assign_pasted_pages(commit, &hierarchy, &paths_for_screen, &mut pasted_sheets, &mut pasted_symbols, &project_name)?;
    }
    annotate_pasted(commit, current, &paths_for_screen, &pasted_sheets, &pasted_symbols, mode, existing_refs)?;
    sch_annotate::update_all_screen_references(commit, current)?;

    let pasted: Vec<(usize, Kiid)> = pasted_on_screen.into_iter().map(|id| (screen, id)).chain(touched).collect();
    for (holder, id) in pasted {
        commit.modify(DocId::Screen(holder), id, |item| {
            if let Item::Sch(SchItem::Symbol(symbol)) = item {
                symbol.instances.retain(|instance| instance.project_name == project_name && !instance.path.0.is_empty());
            }
        })?;
    }
    if !project_name.is_empty() {
        prune_orphaned_instances(commit, &project_name)?;
    }

    let Some((at, anchor)) = placement else { return Ok(()) };
    let Some(reference_point) = reference_point(commit.design(), doc, &selection, anchor) else { return Ok(()) };
    let delta = at - reference_point;
    if delta != V2::ZERO {
        for id in moved {
            commit.modify(doc, id, |item| item.move_by(delta))?;
        }
    }
    Ok(())
}

/// The page numbers of `Paste` for the pasted sheets: the first free number, a virtual page past the last one when
/// they meet, the instance of the current project only, and the sheet number of the references on the sheet.
fn assign_pasted_pages(
    commit: &mut Commit,
    hierarchy: &[SheetPath],
    paths_for_screen: &[SheetPath],
    pasted_sheets: &mut BTreeMap<KiidPath, Vec<PastedSheet>>,
    pasted_symbols: &mut BTreeMap<KiidPath, Vec<Reference>>,
    project_name: &str,
) -> Result<(), CommandError> {
    let mut pages: Vec<(KiidPath, String, usize)> =
        hierarchy.iter().map(|path| (path.path.clone(), path.page_number.clone(), path.virtual_page_number)).collect();
    for sheet_path in paths_for_screen {
        let Some(list) = pasted_sheets.get_mut(&sheet_path.path) else { continue };
        for pasted in list.iter_mut() {
            let mut page = 1;
            while pages.iter().any(|(_, number, _)| *number == page.to_string()) {
                page += 1;
            }
            let last_virtual = pages.iter().map(|(_, _, number)| *number).max().unwrap_or(1).max(1);
            let virtual_page = if page == last_virtual { last_virtual + 1 } else { page };
            pasted.virtual_page = virtual_page;
            let parent = KiidPath(pasted.path.0[..pasted.path.0.len() - 1].to_vec());
            pages.push((pasted.path.clone(), page.to_string(), virtual_page));
            let instance = SheetInstance { path: parent, page_number: page.to_string(), project_name: project_name.to_string(), variants: Default::default() };
            commit.modify(DocId::Screen(pasted.holder), pasted.sheet, |item| {
                if let Item::Sch(SchItem::Sheet(sheet)) = item {
                    sheet.instances.retain(|existing| existing.path != instance.path);
                    sheet.instances.push(instance);
                    sheet.instances.retain(|existing| pages.iter().any(|(path, _, _)| *path == existing.path));
                }
            })?;
            for reference in pasted_symbols.values_mut().flatten().filter(|reference| reference.sheet_path == pasted.path) {
                reference.sheet_num = virtual_page as i32;
            }
        }
    }
    Ok(())
}

/// The annotation step of `Paste`: per sheet path of the screen and per pasted sheet, the symbols that need it are
/// annotated after the references that exist and those annotated before them.
fn annotate_pasted(
    commit: &mut Commit,
    current: &SheetPath,
    paths_for_screen: &[SheetPath],
    pasted_sheets: &BTreeMap<KiidPath, Vec<PastedSheet>>,
    pasted_symbols: &BTreeMap<KiidPath, Vec<Reference>>,
    mode: PasteMode,
    mut existing: Vec<Reference>,
) -> Result<(), CommandError> {
    let mut annotated: BTreeMap<KiidPath, Vec<Reference>> = BTreeMap::new();
    let mut collect = |path: &KiidPath| {
        for reference in pasted_symbols.get(path).into_iter().flatten() {
            if mode == PasteMode::Unique || reference.always_annotate() {
                annotated.entry(path.clone()).or_default().push(reference.clone());
            }
        }
    };
    let mut order: Vec<KiidPath> = Vec::new();
    for sheet_path in paths_for_screen {
        collect(&sheet_path.path);
        order.push(sheet_path.path.clone());
        for pasted in pasted_sheets.get(&sheet_path.path).into_iter().flatten() {
            collect(&pasted.path);
            order.push(pasted.path.clone());
        }
    }
    if annotated.is_empty() {
        return Ok(());
    }
    let settings = commit.design().annotation.clone();
    let mut tracker = commit.design().refdes_tracker.clone();
    for path in order {
        let mut list = annotated.remove(&path).unwrap_or_default();
        annotate::sort_by_reference_only(&mut list);
        {
            let design = commit.design();
            let symbol_refs = |reference: &Reference| {
                design
                    .screen(DocId::Screen(reference.screen))
                    .items
                    .iter()
                    .find_map(|item| match item {
                        SchItem::Symbol(symbol) if symbol.uuid == reference.symbol => Some(annotate::symbol_ref(symbol, &reference.sheet_path)),
                        _ => None,
                    })
                    .unwrap_or_default()
            };
            let hierarchy = &design.schematic().hierarchy;
            let sheet_numbers = |path: &KiidPath| hierarchy.iter().find(|candidate| candidate.path == *path).map(annotate::page_number_as_int);
            if mode == PasteMode::Unique {
                annotate::reannotate_by_options(&mut list, AnnotateOrder::Unsorted, settings.method, 0, &existing, true, &symbol_refs, None, &mut tracker);
            } else {
                annotate::reannotate_by_options(
                    &mut list,
                    settings.sort_order,
                    settings.method,
                    settings.start_number,
                    &existing,
                    false,
                    &symbol_refs,
                    Some(&sheet_numbers),
                    &mut tracker,
                );
            }
        }
        annotate::update_annotation(&mut list);
        for reference in &list {
            let is_current = reference.sheet_path == current.path;
            commit.modify(DocId::Screen(reference.screen), reference.symbol, |item| {
                if let Item::Sch(SchItem::Symbol(symbol)) = item {
                    reference.apply(symbol, is_current);
                }
            })?;
        }
        existing.extend(list);
    }
    commit.set_refdes_tracker(tracker);
    Ok(())
}

/// `SCH_SCREENS::PruneOrphanedSymbolInstances` and `PruneOrphanedSheetInstances`: an instance of the project whose
/// path is not a sheet path of its screen goes.
fn prune_orphaned_instances(commit: &mut Commit, project_name: &str) -> Result<(), CommandError> {
    let hierarchy = commit.design().schematic().hierarchy.clone();
    let valid = |screen: usize, path: &KiidPath| hierarchy.iter().any(|candidate| candidate.path == *path && candidate.screen == screen);
    let orphaned = |screen: usize, project: &str, path: &KiidPath| project == project_name && !valid(screen, path);
    let mut targets: Vec<(usize, Kiid)> = Vec::new();
    for (screen, loaded) in commit.design().schematic().screens.iter().enumerate() {
        if !hierarchy.iter().any(|path| path.screen == screen) {
            continue;
        }
        for item in &loaded.screen.items {
            let prune = match item {
                SchItem::Symbol(symbol) => symbol.instances.iter().any(|instance| orphaned(screen, &instance.project_name, &instance.path)),
                SchItem::Sheet(sheet) => sheet.instances.iter().any(|instance| orphaned(screen, &instance.project_name, &instance.path)),
                _ => false,
            };
            if prune {
                targets.push((screen, item.uuid()));
            }
        }
    }
    for (screen, id) in targets {
        commit.modify(DocId::Screen(screen), id, |item| match item {
            Item::Sch(SchItem::Symbol(symbol)) => symbol.instances.retain(|instance| !orphaned(screen, &instance.project_name, &instance.path)),
            Item::Sch(SchItem::Sheet(sheet)) => sheet.instances.retain(|instance| !orphaned(screen, &instance.project_name, &instance.path)),
            _ => {}
        })?;
    }
    Ok(())
}

/// `FlattenGroups`: the items with the members of each group after it, depth first.
fn flatten_groups(design: &Design, doc: DocId, ids: &[Kiid]) -> Vec<SchItem> {
    let screen = design.screen(doc);
    let mut flattened = Vec::new();
    let mut to_visit: Vec<Kiid> = ids.iter().rev().copied().collect();
    while let Some(id) = to_visit.pop() {
        let Some(item) = screen.items.iter().find(|item| item.uuid() == id) else { continue };
        if let SchItem::Group(group) = item {
            to_visit.extend(group.members.iter().rev().copied());
        }
        flattened.push(item.clone());
    }
    flattened
}

/// `processItem` of `GetTopLeftItem`: the leftmost item, the highest of those.
fn keep_top_left<'a>(best: &mut Option<(V2, &'a SchItem)>, item: &'a SchItem, at: V2) {
    if best.is_none_or(|(current, _)| at.x < current.x || (at.x == current.x && at.y < current.y)) {
        *best = Some((at, item));
    }
}

/// The selection's reference point after a paste: `GetTopLeftItem`, or the point nearest the pointer for Duplicate.
fn reference_point(design: &Design, doc: DocId, selection: &[Kiid], anchor: Anchor) -> Option<V2> {
    let screen = design.screen(doc);
    let work = Work::new(design, doc);
    let position = |item: &SchItem| sch_item::position(item).unwrap_or_else(|| work.bbox(item).centre());
    match anchor {
        Anchor::Nearest(pointer) => {
            let candidates = flatten_groups(design, doc, selection);
            let mut closest: Option<(i32, V2)> = None;
            let mut process = |point: V2| {
                let distance = (pointer - point).euclidean_norm();
                if closest.is_none_or(|(best, _)| distance < best) {
                    closest = Some((distance, point));
                }
            };
            for item in &candidates {
                if wires::is_connectable(item) {
                    for point in wires::connection_points(item, &screen.lib_symbols) {
                        process(point);
                    }
                }
                if let SchItem::Symbol(symbol) = item {
                    process(symbol.position);
                }
            }
            if closest.is_none() {
                for item in &candidates {
                    match item {
                        SchItem::Group(_) => {}
                        SchItem::Line(line) => {
                            process(line.start);
                            process(line.end);
                        }
                        SchItem::Shape(shape) => match shape.kind {
                            ShapeKind::Rectangle => {
                                for corner in [shape.start, V2::new(shape.end.x, shape.start.y), shape.end, V2::new(shape.start.x, shape.end.y)] {
                                    process(corner);
                                }
                            }
                            ShapeKind::Circle => process(shape.start),
                            ShapeKind::Poly => shape.points.iter().for_each(|&point| process(point)),
                            ShapeKind::Arc | ShapeKind::Bezier => {
                                process(shape.start);
                                process(shape.end);
                            }
                        },
                        other => process(position(other)),
                    }
                }
            }
            closest.map(|(_, point)| point)
        }
        Anchor::TopLeft => {
            let mut top_left: Option<(V2, &SchItem)> = None;
            let mut top_left_connected: Option<(V2, &SchItem)> = None;
            for item in selection.iter().filter_map(|&id| screen.items.iter().find(|item| item.uuid() == id)) {
                let at = position(item);
                if wires::is_connectable(item) {
                    keep_top_left(&mut top_left_connected, item, at);
                }
                keep_top_left(&mut top_left, item, at);
            }
            let (at, item) = top_left_connected.or(top_left)?;
            match item {
                SchItem::Group(group) => {
                    let first = flatten_groups(design, doc, &group.members).into_iter().find(|member| !matches!(member, SchItem::Group(_)));
                    Some(first.map_or(at, |member| position(&member)))
                }
                _ => Some(at),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;
    use crate::core::Call;

    fn open(name: &str, project: &str) -> Engine {
        let source = PathBuf::from(std::env::var("KELVIN_REF").expect("KELVIN_REF is set in .cargo/config.toml")).join("kicad/qa/data/eeschema").join(project);
        let dir = std::env::temp_dir().join(format!("kelvin-clipboard-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        for entry in std::fs::read_dir(&source).unwrap().flatten() {
            std::fs::copy(entry.path(), dir.join(entry.file_name())).unwrap();
        }
        Engine::open(&dir.join(format!("{project}.kicad_pro"))).unwrap()
    }

    fn apply(engine: &mut Engine, command: &str, args: Value) {
        engine.apply_batch(&[Call { command: command.to_string(), args }]).unwrap_or_else(|error| panic!("{command}: {error:?}"));
    }

    fn references(engine: &Engine, path: &KiidPath) -> BTreeMap<Kiid, String> {
        let schematic = engine.design().schematic();
        let found = schematic.hierarchy.iter().find(|candidate| candidate.path == *path).expect("the path is in the hierarchy");
        schematic.screens[found.screen]
            .screen
            .items
            .iter()
            .filter_map(|item| match item {
                SchItem::Symbol(symbol) => Some((symbol.uuid, annotate::symbol_ref(symbol, path))),
                _ => None,
            })
            .filter(|(_, reference)| !reference.starts_with('#'))
            .collect()
    }

    #[test]
    fn duplicating_a_shared_sheet_keeps_the_first_sheet_and_annotates_the_copy() {
        let mut engine = open("issue20173", "issue20173");
        let schematic = engine.design().schematic();
        let ch1 = schematic.hierarchy.iter().find(|path| path.path.0.len() > 1).expect("a sub-sheet").clone();
        let before = references(&engine, &ch1.path);
        let sheet = *ch1.path.0.last().unwrap();
        apply(&mut engine, "item.duplicate", json!({ "ids": [sheet.to_string()], "at": [254_000_000, 0] }));
        let schematic = engine.design().schematic();
        let ch2 = schematic
            .hierarchy
            .iter()
            .find(|path| path.path.0.len() > 1 && path.screen == ch1.screen && path.path != ch1.path)
            .expect("the copy shares the screen")
            .clone();
        assert_eq!(references(&engine, &ch1.path), before);
        let copy = references(&engine, &ch2.path);
        assert_eq!(copy.len(), before.len());
        for (id, reference) in &copy {
            assert!(!reference.ends_with('?'), "{reference}");
            assert!(!before.values().any(|first| first == reference), "{reference} is used on both sheets");
            assert!(before.contains_key(id));
        }
        assert!(ch2.page_number.parse::<i32>().is_ok());
        assert_ne!(ch2.page_number, ch1.page_number);
    }
}
