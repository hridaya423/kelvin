use std::collections::BTreeMap;

use crate::kiid::Kiid;
use crate::pcb::track::BoardTrack;
use crate::sch::LibSymbol;
use crate::sch::screen::SchItem;

use super::args::{ArgDef, ArgKind, Args};
use super::commit::Commit;
use super::design::{DocId, Item};
use super::pcb_item::BoardItem;
use super::pcb_transform::FlipContext;
use super::{
    CommandError, item_properties, pcb_align, pcb_array, pcb_corner, pcb_create, pcb_delete, pcb_dimension, pcb_draw,
    pcb_edit, pcb_edit_attributes, pcb_fillet_tracks, pcb_group, pcb_item, pcb_modify_lines, pcb_outset, pcb_pack,
    pcb_polygon_boolean, pcb_property, pcb_route, pcb_shape_edit, pcb_swap, pcb_text, pcb_track, pcb_via,
    pcb_zone_create, sch_align, sch_annotate, sch_create, sch_delete, sch_draw, sch_edit, sch_fields, sch_find,
    sch_item, sch_label, sch_properties, sch_repeat, sch_sheet, sch_swap, sch_symbol, sync,
};

pub struct CommandDef {
    pub name: &'static str,
    pub title: &'static str,
    pub description: &'static str,
    pub args: &'static [ArgDef],
    pub kicad_actions: &'static [&'static str],
    pub run: fn(&mut Commit, &Args) -> Result<(), CommandError>,
}

pub static COMMANDS: &[CommandDef] = &[
    CommandDef {
        name: "item.add",
        title: "Add items",
        description: "Adds items written as KiCad file text to a document, as a paste does: a group keeps only members \
                      from the same text, and a symbol needs its library symbol in the document or in a (lib_symbols ...) \
                      list in the text. A sheet gives each symbol below it an instance on its new sheet paths, as \
                      KiCad's sheet dialog does for a file that the schematic already uses. On a board, a net name that \
                      the board lacks is added. Every uuid must be new to the document.",
        args: &[
            ArgDef::new("document", ArgKind::Text, "The document, as summary names it.").required(),
            ArgDef::new("text", ArgKind::Text, "One or more items in KiCad file syntax, such as (wire (pts (xy 0 0) (xy 10 0)) (uuid \"…\")).")
                .required(),
        ],
        kicad_actions: &["common.Interactive.paste"],
        run: item_add,
    },
    CommandDef {
        name: "item.delete",
        title: "Delete items",
        description: "Deletes items. Deleting a group or a generator deletes its members; an item in a group leaves \
                      the group. On a schematic, as KiCad's delete does: a sheet pin leaves its sheet, a table cell \
                      loses its text, and at each connection point of a deleted item a junction that is deleted or no \
                      longer needed goes, and the wires that end there merge. Board tracks are not merged.",
        args: &[ArgDef::new("ids", ArgKind::Ids, "The items to delete; on a schematic also sheet pins and table cells.").required()],
        kicad_actions: &["common.Interactive.delete"],
        run: item_delete,
    },
    CommandDef {
        name: "item.move",
        title: "Move items",
        description: "Moves items by an offset in nanometres; moving a group or a generator moves its members. \
                      Connected wires and tracks do not follow. A schematic offset is a multiple of 100 nm.",
        args: &[
            ArgDef::new("ids", ArgKind::Ids, "The items to move.").required(),
            ArgDef::new("dx", ArgKind::Integer, "The offset to the right, in nanometres.").default("0"),
            ArgDef::new("dy", ArgKind::Integer, "The offset down, in nanometres.").default("0"),
        ],
        kicad_actions: &["eeschema.InteractiveMove.move", "pcbnew.InteractiveMove.move"],
        run: item_move,
    },
    CommandDef {
        name: "item.replace",
        title: "Replace item",
        description: "Replaces one item with new KiCad file text of the same kind and uuid, as the item query writes it. \
                      A group or a generator keeps its members.",
        args: &[
            ArgDef::new("id", ArgKind::Id, "The item to replace.").required(),
            ArgDef::new("text", ArgKind::Text, "The new item in KiCad file syntax.").required(),
        ],
        kicad_actions: &[],
        run: item_replace,
    },
    sch_create::SYMBOL_PLACE,
    sch_create::WIRE_ADD,
    sch_create::BUS_ADD,
    sch_create::LINE_ADD,
    sch_create::WIRE_CONNECT,
    sch_create::LABEL_ADD,
    sch_create::JUNCTION_ADD,
    sch_create::NO_CONNECT_ADD,
    sch_create::SHEET_ADD,
    sch_create::SHEET_PIN_ADD,
    sch_draw::BUS_ENTRY_ADD,
    sch_draw::TEXT_ADD,
    sch_draw::TEXT_BOX_ADD,
    sch_draw::SHAPE_ADD,
    sch_annotate::ANNOTATE,
    sch_annotate::ANNOTATION_CLEAR,
    sch_edit::ITEM_ROTATE,
    sch_edit::ITEM_MIRROR,
    sch_properties::ITEM_SET_ATTRIBUTE,
    sch_properties::FIELD_SET,
    sch_sheet::SHEET_SET_PAGE_NUMBER,
    sch_sheet::SHEET_CLEANUP_PINS,
    sch_label::LABEL_CONVERT,
    sch_align::ITEM_ALIGN,
    sch_swap::ITEM_SWAP,
    sch_repeat::ITEM_REPEAT,
    sch_symbol::SYMBOL_SET_UNIT,
    sch_symbol::SYMBOL_SET_BODY_STYLE,
    sch_fields::SYMBOL_SET_FIELDS,
    sch_find::SCHEMATIC_REPLACE_ALL,
    CommandDef {
        name: "item.set",
        title: "Set property",
        description: "Sets one property of an item as the properties panel does, with the side effects of KiCad's setter.                       The item.properties query lists the properties with type, unit, choices, and whether they are writable.                       A length is in nanometres (a multiple of 100 in a schematic), an angle in degrees, a choice by name or                       number, a colour as {r, g, b, a} between 0 and 1, an optional value as null or a number.",
        args: &[
            ArgDef::new("id", ArgKind::Id, "The item.").required(),
            ArgDef::new("property", ArgKind::Text, "The property name, as item.properties lists it.").required(),
            ArgDef::new("value", ArgKind::Json, "The new value.").required(),
        ],
        kicad_actions: &["eeschema.InteractiveEdit.properties", "pcbnew.InteractiveEdit.properties"],
        run: item_set,
    },
    pcb_route::ROUTE,
    pcb_edit::ITEM_ROTATE,
    pcb_edit::ITEM_FLIP,
    pcb_edit::ITEM_MIRROR,
    pcb_edit::ITEM_DUPLICATE,
    pcb_edit::MOVE_EXACT,
    pcb_property::LOCK,
    pcb_group::GROUP,
    pcb_group::UNGROUP,
    pcb_align::ALIGN,
    pcb_align::DISTRIBUTE,
    pcb_swap::SWAP,
    pcb_edit_attributes::JUSTIFY_TEXT,
    pcb_edit_attributes::CHANGE_TRACK_WIDTH,
    pcb_edit_attributes::TOGGLE_FOOTPRINT_ATTRIBUTE,
    pcb_shape_edit::HEAL_SHAPES,
    pcb_shape_edit::SIMPLIFY_POLYGONS,
    pcb_corner::ADD_CORNER,
    pcb_corner::REMOVE_CORNER,
    pcb_corner::CHAMFER_CORNER,
    pcb_modify_lines::FILLET_LINES,
    pcb_modify_lines::CHAMFER_LINES,
    pcb_modify_lines::DOGBONE_CORNERS,
    pcb_modify_lines::EXTEND_LINES,
    pcb_polygon_boolean::MERGE_POLYGONS,
    pcb_polygon_boolean::SUBTRACT_POLYGONS,
    pcb_polygon_boolean::INTERSECT_POLYGONS,
    pcb_delete::DELETE,
    pcb_fillet_tracks::FILLET_TRACKS,
    pcb_outset::OUTSET,
    pcb_array::CREATE_ARRAY,
    pcb_pack::PACK_FOOTPRINTS,
    pcb_create::PLACE_FOOTPRINT,
    pcb_via::ADD_VIA,
    pcb_draw::ADD_LINE,
    pcb_draw::ADD_RECTANGLE,
    pcb_draw::ADD_CIRCLE,
    pcb_draw::ADD_ARC,
    pcb_draw::ADD_BEZIER,
    pcb_text::ADD_TEXT,
    pcb_track::ADD_TRACK,
    pcb_track::ADD_TRACK_ARC,
    pcb_zone_create::ADD_POLYGON,
    pcb_zone_create::ADD_ZONE,
    pcb_zone_create::ADD_RULE_AREA,
    pcb_dimension::ADD_DIMENSION_ALIGNED,
    pcb_dimension::ADD_DIMENSION_ORTHOGONAL,
    pcb_dimension::ADD_DIMENSION_CENTER,
    pcb_dimension::ADD_DIMENSION_RADIAL,
    CommandDef {
        name: "zone.fill",
        title: "Fill all zones",
        description: "Fills every zone of the board as KiCad's Fill All Zones does, with the rules of the project: \
                      clearances, thermal reliefs, minimum width, island removal and the flashing of pads and vias \
                      on layers that remove unconnected copper. Footprint zones keep their fills.",
        args: &[],
        kicad_actions: &["pcbnew.ZoneFiller.zoneFillAll"],
        run: zone_fill,
    },
    sync::UPDATE_FROM_SCHEMATIC,
    super::footprint_edit::NEW,
    super::footprint_edit::EDIT,
    super::footprint_edit::CLOSE,
    super::footprint_edit::SAVE_AS,
    super::footprint_edit::RENAME,
    super::footprint_edit::DUPLICATE,
    super::footprint_edit::DELETE,
    super::footprint_edit::PASTE,
    super::footprint_edit::IMPORT,
    super::footprint_edit::REVERT,
    super::footprint_edit::SET_PROPERTIES,
    super::footprint_edit::ITEM_ADD,
    super::footprint_edit::ITEM_REPLACE,
    super::footprint_edit::ITEM_DELETE,
    super::footprint_edit::ITEM_MOVE,
    super::footprint_edit::ITEM_ROTATE,
    super::footprint_edit::ITEM_FLIP,
    super::footprint_edit::ITEM_MIRROR,
    super::footprint_edit::ITEM_DUPLICATE,
    super::footprint_edit::PLACE_PAD,
    super::footprint_edit::RENUMBER_PADS,
    super::footprint_edit::COPY_PAD_SETTINGS,
    super::footprint_edit::APPLY_PAD_SETTINGS,
    super::footprint_edit::PUSH_PAD_SETTINGS,
];

pub fn find_command(name: &str) -> Option<&'static CommandDef> {
    COMMANDS.iter().find(|def| def.name == name)
}

struct ParsedText {
    items: Vec<Item>,
    lib_symbols: BTreeMap<String, LibSymbol>,
    nets: Option<Vec<String>>,
}

fn parse_text(commit: &Commit, doc: DocId, text: &str) -> Result<ParsedText, CommandError> {
    match doc {
        DocId::Screen(_) => {
            let (items, lib_symbols) = sch_item::parse_text(text).map_err(CommandError::Text)?;
            Ok(ParsedText { items: items.into_iter().map(Item::Sch).collect(), lib_symbols, nets: None })
        }
        DocId::Board => {
            let (items, nets) = pcb_item::parse_text(commit.design().pcb(), text).map_err(CommandError::Text)?;
            Ok(ParsedText { items: items.into_iter().map(Item::Board).collect(), lib_symbols: BTreeMap::new(), nets: Some(nets) })
        }
        DocId::Footprint(_) => {
            let footprint = super::footprint_edit::parse_footprint_text(text)?;
            Ok(ParsedText { items: vec![Item::Board(pcb_item::BoardItem::Footprint(footprint))], lib_symbols: BTreeMap::new(), nets: None })
        }
    }
}

/// Stages what the items need besides themselves: the library symbol of each symbol that the document's cache lacks,
/// and the board's net list with the new nets of the text.
fn stage(commit: &mut Commit, doc: DocId, parsed: &ParsedText) -> Result<(), CommandError> {
    if let Some(nets) = &parsed.nets {
        commit.set_nets(nets.clone());
    }
    stage_lib_symbols(commit, doc, &parsed.items, &parsed.lib_symbols)
}

/// Puts the library symbol of each symbol into the document's cache when the cache lacks it.
fn stage_lib_symbols(commit: &mut Commit, doc: DocId, items: &[Item], lib_symbols: &BTreeMap<String, LibSymbol>) -> Result<(), CommandError> {
    for item in items {
        let Item::Sch(SchItem::Symbol(symbol)) = item else { continue };
        let name = symbol.sch_symbol_library_name();
        if commit.design().lib_symbol(doc, &name).is_none()
            && let Some(lib_symbol) = lib_symbols.get(&name)
        {
            commit.insert_lib_symbol(doc, &name, lib_symbol.clone())?;
        }
    }
    Ok(())
}

fn item_add(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let doc = commit.design().document(args.text("document"))?;
    let parsed = parse_text(commit, doc, args.text("text"))?;
    if parsed.items.is_empty() {
        return Err(CommandError::argument("text", "the text holds no item".to_string()));
    }
    stage(commit, doc, &parsed)?;
    for item in parsed.items {
        let sheet = match &item {
            Item::Sch(SchItem::Sheet(sheet)) => Some(sheet.uuid),
            _ => None,
        };
        commit.add(doc, item)?;
        if let Some(sheet) = sheet {
            sch_create::add_new_symbol_instances(commit, sheet)?;
        }
    }
    Ok(())
}

fn item_delete(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let board_ids = sch_delete::delete_schematic_items(commit, args.ids("ids"))?;
    for (doc, id) in commit.expand_groups(&board_ids)? {
        if commit.design().locate(doc, id).is_some() {
            commit.remove(doc, id)?;
        }
    }
    Ok(())
}

fn item_move(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    for (doc, id) in commit.expand_groups(args.ids("ids"))? {
        let delta = commit.design().offset(doc, args.int("dx"), args.int("dy"))?;
        commit.modify(doc, id, |item| item.move_by(delta))?;
    }
    Ok(())
}

fn item_replace(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let id = args.id("id");
    let doc = commit.find(id)?;
    let mut parsed = parse_text(commit, doc, args.text("text"))?;
    if parsed.items.len() != 1 {
        return Err(CommandError::argument("text", format!("the text holds {} items, not one", parsed.items.len())));
    }
    let mut item = parsed.items.remove(0);
    if item.uuid() != id {
        return Err(CommandError::argument("text", format!("the item's uuid is {}, not {id}", item.uuid())));
    }
    let slot = commit.design().locate(doc, id).ok_or(CommandError::UnknownItem(id))?;
    let current = commit.design().get(doc, slot);
    if item.kind() != current.kind() {
        return Err(CommandError::argument("text", format!("the item is a {}, and {id} is a {}", item.kind(), current.kind())));
    }
    if let (Some(new), Some(old)) = (item.members_mut(), current.members()) {
        new.clone_from(old);
    }
    parsed.items = vec![item];
    stage(commit, doc, &parsed)?;
    let item = parsed.items.remove(0);
    commit.modify(doc, id, |slot| *slot = item)
}

fn item_set(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let id = args.id("id");
    if pcb_property::is_board_child(commit.design(), id) {
        let context = FlipContext::new(commit.design().pcb());
        return pcb_property::set_property(commit, &context, id, args.text("property"), args.json("value"));
    }
    let doc = commit.find(id)?;
    if doc == DocId::Board && pcb_property::completes(commit.design(), id, args.text("property")) {
        let context = FlipContext::new(commit.design().pcb());
        return pcb_property::set_property(commit, &context, id, args.text("property"), args.json("value"));
    }
    let slot = commit.design().locate(doc, id).ok_or(CommandError::UnknownItem(id))?;
    let mut item = commit.design().get(doc, slot);
    item_properties::set_property(commit.design(), doc, &mut item, args.text("property"), args.json("value"))?;
    commit.modify(doc, id, |slot| *slot = item)
}

/// Fills a copy of the board and stages each zone, via and footprint whose fill or pad flashing changed.
fn zone_fill(commit: &mut Commit, _args: &Args) -> Result<(), CommandError> {
    let Some((path, board)) = &commit.design().board else {
        return Err(CommandError::Refused("the project has no board".to_string()));
    };
    let mut filled = board.clone();
    crate::pcb::zone_fill::fill_board_zones(&mut filled, path);
    let mut changes: Vec<(Kiid, BoardItem)> = Vec::new();
    let old_pours = board.zones.iter().filter(|zone| !zone.is_teardrop_area());
    let new_pours = filled.zones.iter().filter(|zone| !zone.is_teardrop_area());
    for (old, new) in old_pours.zip(new_pours) {
        if old != new {
            changes.push((new.uuid, BoardItem::Zone(new.clone())));
        }
    }
    let stale_teardrops: Vec<Kiid> = board.zones.iter().filter(|zone| zone.is_teardrop_area()).map(|zone| zone.uuid).collect();
    let new_teardrops: Vec<BoardItem> =
        filled.zones.iter().filter(|zone| zone.is_teardrop_area()).map(|zone| BoardItem::Zone(zone.clone())).collect();
    for (old, new) in board.tracks.iter().zip(&filled.tracks) {
        if let (BoardTrack::Via(_), BoardTrack::Via(via)) = (old, new)
            && old != new
        {
            changes.push((via.uuid, BoardItem::Track(new.clone())));
        }
    }
    for (old, new) in board.footprints.iter().zip(&filled.footprints) {
        if old != new {
            changes.push((new.uuid, BoardItem::Footprint(new.clone())));
        }
    }
    for (id, item) in changes {
        commit.modify(DocId::Board, id, |slot| *slot = Item::Board(item))?;
    }
    for id in stale_teardrops {
        commit.remove(DocId::Board, id)?;
    }
    for item in new_teardrops {
        commit.add(DocId::Board, Item::Board(item))?;
    }
    Ok(())
}
