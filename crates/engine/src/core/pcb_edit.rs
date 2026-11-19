// Port of KiCad 10.0.8 pcbnew/tools/edit_tool.cpp: the edits of EDIT_TOOL::Rotate, EDIT_TOOL::Flip,
// EDIT_TOOL::Mirror with groupMirrorable, EDIT_TOOL::MoveExact with FilterCollectorForTableCells
// (pcbnew/tools/pcb_selection_tool.cpp) and SELECTION::GetCenter (common/tool/selection.cpp), and
// EDIT_TOOL::Duplicate with BOARD_ITEM::Duplicate (pcbnew/board_item.cpp), FOOTPRINT::Duplicate
// (pcbnew/footprint.cpp) and PCB_GROUP::DeepDuplicate (pcbnew/pcb_group.cpp), without the selection tool and the
// interactive loop.

use std::collections::HashMap;

use crate::geom::V2;
use crate::geom::box2::Box2I;
use crate::geom::shape::FlipDirection;
use crate::kiid::Kiid;
use crate::pcb::item::Drawing;
use crate::pcb::layer::PcbLayerId;
use crate::pcb::shape::ShapeType;
use crate::pcb::track::BoardTrack;
use crate::pcb::trigo::EdaAngle;

use super::CommandError;
use super::args::{ArgDef, ArgKind, Args};
use super::commands::CommandDef;
use super::commit::Commit;
use super::design::{DocId, Item};
use super::pcb_align::{Children, hierarchy, refuse_locked, top_items};
use super::pcb_item::{self, BoardItem};
use super::pcb_select::item_bbox;
use super::pcb_swap::position;
use super::pcb_transform::{self, FlipContext};

const DIRECTIONS: &[&str] = &["left_right", "top_bottom"];

pub(super) const ITEM_ROTATE: CommandDef = CommandDef {
    name: "board_item.rotate",
    title: "Rotate items",
    description: "Rotates board items about a point; a positive angle turns counterclockwise on screen. Rotating a group \
                  or a generator rotates its members. Without a center, one item turns about its position (a rectangle, \
                  a polygon or a text box about its center), as KiCad's rotate does; several items need a center. \
                  Locked items turn too.",
    args: &[
        ArgDef::new("ids", ArgKind::Ids, "The board items to rotate.").required(),
        ArgDef::new("angle", ArgKind::Number, "The angle in degrees.").default("90"),
        ArgDef::new("center", ArgKind::Point, "The center of the rotation, [x, y] in nanometres."),
    ],
    kicad_actions: &["pcbnew.InteractiveEdit.rotateCcw", "pcbnew.InteractiveEdit.rotateCw"],
    run: item_rotate,
};

pub(super) const ITEM_FLIP: CommandDef = CommandDef {
    name: "board_item.flip",
    title: "Change side",
    description: "Flips board items to the other side of the board: each layer becomes its pair, text is mirrored, and \
                  a footprint flips with all its children. Without a center, one item flips about its position (a \
                  rectangle about its center); several items need a center.",
    args: &[
        ArgDef::new("ids", ArgKind::Ids, "The board items to flip.").required(),
        ArgDef::new("direction", ArgKind::Text, "The flip: left_right mirrors x, top_bottom mirrors y.").default("\"top_bottom\"").values(DIRECTIONS),
        ArgDef::new("center", ArgKind::Point, "The point that stays, [x, y] in nanometres."),
    ],
    kicad_actions: &["pcbnew.InteractiveEdit.flip"],
    run: item_flip,
};

pub(super) const ITEM_MIRROR: CommandDef = CommandDef {
    name: "board_item.mirror",
    title: "Mirror items",
    description: "Mirrors board items on their own layers. Footprints, targets, barcodes and dimensions stay, as do \
                  groups that hold a footprint, a pad or a target, as in KiCad. left_right mirrors x about a vertical \
                  axis, top_bottom mirrors y. Without a center, one item mirrors about its position; several items \
                  need a center.",
    args: &[
        ArgDef::new("ids", ArgKind::Ids, "The board items to mirror.").required(),
        ArgDef::new("flip", ArgKind::Text, "left_right mirrors x, top_bottom mirrors y.").required().values(DIRECTIONS),
        ArgDef::new("center", ArgKind::Point, "A point on the mirror axis, [x, y] in nanometres."),
    ],
    kicad_actions: &["pcbnew.InteractiveEdit.mirrorHoriontally", "pcbnew.InteractiveEdit.mirrorVertically"],
    run: item_mirror,
};

pub(super) const ITEM_DUPLICATE: CommandDef = CommandDef {
    name: "board_item.duplicate",
    title: "Duplicate items",
    description: "Duplicates board items with new uuids and moves the copies by an offset, as KiCad's duplicate does \
                  before its move: a footprint keeps its reference and its children get new uuids, a group or a \
                  generator is copied with all its members, and a copy joins the group of its original. An item whose \
                  group is also named is copied with that group only. Tables are not copied, as in KiCad, and one \
                  generator alone is refused.",
    args: &[
        ArgDef::new("ids", ArgKind::Ids, "The board items to duplicate.").required(),
        ArgDef::new("dx", ArgKind::Integer, "The offset of the copies to the right, in nanometres.").default("0"),
        ArgDef::new("dy", ArgKind::Integer, "The offset of the copies down, in nanometres.").default("0"),
    ],
    kicad_actions: &["common.Interactive.duplicate"],
    run: item_duplicate,
};

pub(super) fn board_item(commit: &Commit, id: Kiid) -> Result<BoardItem, CommandError> {
    if commit.find(id)? != DocId::Board {
        return Err(CommandError::Refused(format!("{id} is not a board item")));
    }
    let slot = commit.design().locate(DocId::Board, id).ok_or(CommandError::UnknownItem(id))?;
    match commit.design().get(DocId::Board, slot) {
        Item::Board(item) => Ok(item),
        Item::Sch(_) => unreachable!("a board slot holds a board item"),
    }
}

pub(super) fn modify_board(commit: &mut Commit, id: Kiid, change: impl FnOnce(&mut BoardItem)) -> Result<(), CommandError> {
    commit.modify(DocId::Board, id, |item| match item {
        Item::Board(item) => change(item),
        Item::Sch(_) => unreachable!("a board slot holds a board item"),
    })
}

fn direction(args: &Args, name: &str) -> FlipDirection {
    if args.text(name) == "left_right" { FlipDirection::LeftRight } else { FlipDirection::TopBottom }
}

/// The `center` argument, or the point that KiCad's tool takes for a selection of one item: the item's position,
/// or the center of a rectangle or a polygon that `at_center` names.
fn centre(commit: &Commit, args: &Args, at_center: fn(&BoardItem) -> bool) -> Result<V2, CommandError> {
    if let Some([x, y]) = args.opt_point("center") {
        let coordinate = |value: i64| i32::try_from(value).map_err(|_| CommandError::argument("center", "the point is out of range".to_string()));
        return Ok(V2::new(coordinate(x)?, coordinate(y)?));
    }
    let needs = || CommandError::argument("center", "several items, a group or a generator need a center".to_string());
    let [id] = args.ids("ids") else { return Err(needs()) };
    let item = board_item(commit, *id)?;
    if matches!(item, BoardItem::Group(_) | BoardItem::Generator(_)) {
        return Err(needs());
    }
    let shape = match &item {
        BoardItem::Drawing(Drawing::Shape(shape)) => Some(&shape.base),
        BoardItem::Drawing(Drawing::TextBox(text_box)) => Some(&text_box.shape),
        _ => None,
    };
    match shape {
        Some(shape) if at_center(&item) => Ok(shape.shape_center(commit.design().pcb().design.max_error)),
        _ => pcb_item::position(item.as_ref()).ok_or_else(needs),
    }
}

/// The items of `ids` with the members of each group among them, and the subset that `EDIT_TOOL` normalizes: the
/// items named, not the members.
pub(super) fn expanded(commit: &Commit, ids: &[Kiid]) -> Result<Vec<Kiid>, CommandError> {
    let mut out = Vec::new();
    for (doc, id) in commit.expand_groups(ids)? {
        if doc != DocId::Board {
            return Err(CommandError::Refused(format!("{id} is not a board item")));
        }
        out.push(id);
    }
    Ok(out)
}

fn refuse(commit: &Commit, ids: &[Kiid], angle: Option<EdaAngle>) -> Result<(), CommandError> {
    for &id in ids {
        if let Some(reason) = pcb_transform::refusal(&board_item(commit, id)?, angle) {
            return Err(CommandError::Refused(format!("{id}: {reason}")));
        }
    }
    Ok(())
}

fn item_rotate(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let angle = EdaAngle(args.number("angle"));
    let named = args.ids("ids");
    let ids = expanded(commit, named)?;
    refuse(commit, &ids, Some(angle))?;
    let at_center = |item: &BoardItem| match item {
        BoardItem::Drawing(Drawing::Shape(shape)) => matches!(shape.base.shape, ShapeType::Rectangle | ShapeType::Poly),
        BoardItem::Drawing(Drawing::TextBox(_)) => true,
        _ => false,
    };
    let centre = centre(commit, args, at_center)?;
    let max_error = commit.design().pcb().design.max_error;
    for id in ids {
        let top = named.contains(&id);
        modify_board(commit, id, |item| {
            pcb_transform::rotate_item(item, centre, angle, max_error);
            if top {
                pcb_transform::normalize_item(item);
            }
        })?;
    }
    Ok(())
}

/// `PCB_TUNING_PATTERN::GetLayer`: the layer of the first member that is a track, else the generator's own.
fn generator_layer(commit: &Commit, members: &[Kiid], own: PcbLayerId) -> Result<PcbLayerId, CommandError> {
    for &member in members {
        if let BoardItem::Track(BoardTrack::Track(track)) = board_item(commit, member)? {
            return Ok(track.layer);
        }
    }
    Ok(own)
}

fn item_flip(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let direction = direction(args, "direction");
    let named = args.ids("ids");
    let ids = expanded(commit, named)?;
    refuse(commit, &ids, None)?;
    let at_center = |item: &BoardItem| match item {
        BoardItem::Drawing(Drawing::Shape(shape)) => shape.base.shape == ShapeType::Rectangle,
        BoardItem::Drawing(Drawing::TextBox(text_box)) => text_box.shape.shape == ShapeType::Rectangle,
        _ => false,
    };
    let centre = centre(commit, args, at_center)?;
    let context = FlipContext::new(commit.design().pcb());
    for id in ids {
        if let BoardItem::Generator(generator) = board_item(commit, id)? {
            let layer = generator_layer(commit, &generator.members, generator.layer)?;
            let mut members_layer = layer;
            modify_board(commit, id, |item| {
                if let BoardItem::Generator(generator) = item {
                    members_layer = pcb_transform::flip_generator(generator, layer, &context);
                }
            })?;
            for &member in &generator.members {
                if matches!(board_item(commit, member)?, BoardItem::Track(BoardTrack::Track(_))) {
                    modify_board(commit, member, |item| {
                        if let BoardItem::Track(BoardTrack::Track(track)) = item {
                            track.layer = members_layer;
                        }
                    })?;
                }
            }
            continue;
        }
        let top = named.contains(&id);
        modify_board(commit, id, |item| {
            pcb_transform::flip_item(item, centre, direction, &context);
            if top {
                pcb_transform::normalize_item(item);
            }
        })?;
    }
    Ok(())
}

/// `groupMirrorable`: no footprint, pad or target anywhere below the group. A board group holds pads only inside
/// footprints.
fn group_mirrorable(commit: &Commit, members: &[Kiid]) -> Result<bool, CommandError> {
    for &member in members {
        let mirrorable = match board_item(commit, member)? {
            BoardItem::Footprint(_) | BoardItem::Drawing(Drawing::Target(_)) => false,
            BoardItem::Group(group) => group_mirrorable(commit, &group.members)?,
            BoardItem::Generator(generator) => group_mirrorable(commit, &generator.members)?,
            _ => true,
        };
        if !mirrorable {
            return Ok(false);
        }
    }
    Ok(true)
}

/// `PCB_GROUP::Mirror`: a group that holds a footprint at any depth stays whole; otherwise each member mirrors.
fn has_footprint(commit: &Commit, members: &[Kiid]) -> Result<bool, CommandError> {
    for &member in members {
        let found = match board_item(commit, member)? {
            BoardItem::Footprint(_) => true,
            BoardItem::Group(group) => has_footprint(commit, &group.members)?,
            BoardItem::Generator(generator) => has_footprint(commit, &generator.members)?,
            _ => false,
        };
        if found {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Mirrors one item, or the members of a group, each item once.
fn mirror_one(commit: &mut Commit, id: Kiid, axis: (V2, FlipDirection), context: &FlipContext, done: &mut Vec<Kiid>) -> Result<(), CommandError> {
    if done.contains(&id) {
        return Ok(());
    }
    done.push(id);
    let item = board_item(commit, id)?;
    if let Some(members) = item.members() {
        if has_footprint(commit, members)? {
            return Ok(());
        }
        for &member in members {
            mirror_one(commit, member, axis, context, done)?;
        }
        return Ok(());
    }
    modify_board(commit, id, |item| pcb_transform::mirror_item(item, axis.0, axis.1, context))
}

fn item_mirror(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let direction = direction(args, "flip");
    let named = args.ids("ids");
    refuse(commit, &expanded(commit, named)?, None)?;
    let centre = centre(commit, args, |_| false)?;
    let context = FlipContext::new(commit.design().pcb());
    let mut done = Vec::new();
    for &id in named {
        let item = board_item(commit, id)?;
        let mirrorable = match &item {
            BoardItem::Footprint(_) => false,
            BoardItem::Drawing(drawing) => !matches!(drawing, Drawing::Target(_) | Drawing::Barcode(_) | Drawing::Dimension(_)),
            BoardItem::Group(group) => group_mirrorable(commit, &group.members)?,
            _ => true,
        };
        if mirrorable {
            mirror_one(commit, id, (centre, direction), &context, &mut done)?;
        }
    }
    Ok(())
}

pub(super) fn drawing_uuid(drawing: &mut Drawing) -> &mut Kiid {
    match drawing {
        Drawing::Shape(shape) => &mut shape.uuid,
        Drawing::Text(text) => &mut text.uuid,
        Drawing::Dimension(dimension) => &mut dimension.text.uuid,
        Drawing::Target(target) => &mut target.uuid,
        Drawing::TextBox(text_box) => &mut text_box.uuid,
        Drawing::ReferenceImage(image) => &mut image.uuid,
        Drawing::Table(table) => &mut table.uuid,
        Drawing::Barcode(barcode) => &mut barcode.uuid,
    }
}

/// `EDA_ITEM::ResetUuid` of the item, and of every child of a footprint or a table, as `FOOTPRINT::Duplicate` does.
/// A footprint's groups name their members by the new uuids.
pub(super) fn reset_uuids(item: &mut BoardItem) {
    let mut renamed: HashMap<Kiid, Kiid> = HashMap::new();
    let mut reset = |id: &mut Kiid| {
        let new = Kiid::random();
        renamed.insert(*id, new);
        *id = new;
    };
    let reset_drawing = |drawing: &mut Drawing, reset: &mut dyn FnMut(&mut Kiid)| {
        reset(drawing_uuid(drawing));
        if let Drawing::Table(table) = drawing {
            table.cells.iter_mut().for_each(|cell| reset(&mut cell.textbox.uuid));
        }
    };
    match item {
        BoardItem::Footprint(footprint) => {
            reset(&mut footprint.uuid);
            footprint.fields.iter_mut().for_each(|field| reset(&mut field.text.uuid));
            footprint.pads.iter_mut().for_each(|pad| reset(&mut pad.uuid));
            footprint.drawings.iter_mut().for_each(|drawing| reset_drawing(drawing, &mut reset));
            footprint.zones.iter_mut().for_each(|zone| reset(&mut zone.uuid));
            footprint.points.iter_mut().for_each(|point| reset(&mut point.uuid));
            footprint.groups.iter_mut().for_each(|group| reset(&mut group.uuid));
            for group in &mut footprint.groups {
                group.members.iter_mut().for_each(|member| *member = renamed.get(member).copied().unwrap_or(*member));
            }
        }
        BoardItem::Drawing(drawing) => reset_drawing(drawing, &mut reset),
        BoardItem::Track(BoardTrack::Track(track)) => reset(&mut track.uuid),
        BoardItem::Track(BoardTrack::Via(via)) => reset(&mut via.uuid),
        BoardItem::Zone(zone) => reset(&mut zone.uuid),
        BoardItem::Point(point) => reset(&mut point.uuid),
        BoardItem::Group(group) => reset(&mut group.uuid),
        BoardItem::Generator(generator) => reset(&mut generator.uuid),
    }
}

/// `BOARD_ITEM::Duplicate`, or `PCB_GROUP::DeepDuplicate` for a group or a generator, moved by `delta`: the copies in
/// `out`, members before their group, and the uuid of the copy of `id`.
pub(super) fn deep_duplicate(commit: &Commit, id: Kiid, delta: V2, out: &mut Vec<BoardItem>) -> Result<Kiid, CommandError> {
    let mut item = board_item(commit, id)?;
    if let Some(members) = item.members().cloned() {
        let copies = members.into_iter().map(|member| deep_duplicate(commit, member, delta, out)).collect::<Result<Vec<_>, _>>()?;
        *item.members_mut().expect("a group has members") = copies;
    }
    pcb_item::move_item(&mut item, delta);
    reset_uuids(&mut item);
    let copy = item.as_ref().uuid();
    out.push(item);
    Ok(copy)
}

fn item_duplicate(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let named = args.ids("ids");
    let delta = commit.design().offset(DocId::Board, args.int("dx"), args.int("dy"))?;
    if let [id] = named
        && matches!(board_item(commit, *id)?, BoardItem::Generator(_))
    {
        return Err(CommandError::Refused("a tuning pattern alone is not duplicated".to_string()));
    }
    for &id in named {
        let item = board_item(commit, id)?;
        let mut ancestor = commit.design().parent_group(DocId::Board, id);
        let mut inside_named = false;
        while let Some(group) = ancestor {
            inside_named |= named.contains(&group);
            ancestor = commit.design().parent_group(DocId::Board, group);
        }
        if inside_named || matches!(item, BoardItem::Drawing(Drawing::Table(_))) {
            continue;
        }
        let mut copies = Vec::new();
        let copy = deep_duplicate(commit, id, delta, &mut copies)?;
        for copy in copies {
            commit.add(DocId::Board, Item::Board(copy))?;
        }
        if let Some(group) = commit.design().parent_group(DocId::Board, id) {
            modify_board(commit, group, |item| item.members_mut().expect("a parent group has members").push(copy))?;
        }
    }
    Ok(())
}

pub(super) const MOVE_EXACT: CommandDef = CommandDef {
    name: "board_item.move_exact",
    title: "Move exactly",
    description: "Moves board items by an offset, then turns each, as KiCad's Move Exactly dialog does: about its own \
                  position, about the centre of the items' boxes after the move, or about the board's auxiliary \
                  origin. Without an anchor, one item turns about its position and several about their centre, as \
                  the dialog opens. A pad stands for its footprint, a table cell for its table, an item in a group \
                  for its top group. A locked item, or a group that holds one, makes KiCad move nothing, and the \
                  command is refused.",
    args: &[
        ArgDef::new("ids", ArgKind::Ids, "The board items.").required(),
        ArgDef::new("dx", ArgKind::Integer, "The offset to the right, in nanometres.").default("0"),
        ArgDef::new("dy", ArgKind::Integer, "The offset down, in nanometres.").default("0"),
        ArgDef::new("angle", ArgKind::Number, "The turn in degrees, counterclockwise on screen.").default("0"),
        ArgDef::new("anchor", ArgKind::Text, "What each item turns about: item, selection_center or aux_origin.")
            .values(&["item", "selection_center", "aux_origin"]),
    ],
    kicad_actions: &["pcbnew.InteractiveEdit.moveExact"],
    run: item_move_exact,
};

/// The selection of `MoveExact`: the hierarchy, free-pad and table-cell filters; a table cell gives way to its table,
/// which comes last.
fn move_exact_selection(commit: &Commit, ids: &[Kiid]) -> Result<Vec<Kiid>, CommandError> {
    let design = commit.design();
    let mut selection = Vec::new();
    let mut tables = Vec::new();
    for id in hierarchy(design, ids, Children::PromotePads)? {
        let table = design.pcb().drawings.iter().find_map(|drawing| match drawing {
            Drawing::Table(table) if table.cells.iter().any(|cell| cell.textbox.uuid == id) => Some(drawing.uuid()),
            _ => None,
        });
        match table {
            Some(table) => tables.push(table),
            None => selection.push(id),
        }
    }
    for table in tables {
        if !selection.contains(&table) {
            selection.push(table);
        }
    }
    Ok(selection)
}

/// `SELECTION::GetCenter` of board items: the centre of their merged boxes.
fn selection_center(commit: &Commit, ids: &[Kiid]) -> Result<V2, CommandError> {
    let design = commit.design();
    let items = top_items(design);
    let mut bbox = Box2I::default();
    for id in ids {
        let item = items.get(id).copied().ok_or(CommandError::UnknownItem(*id))?;
        let item_box = item_bbox(design.pcb(), &|id| items.get(&id).copied(), item)
            .ok_or_else(|| CommandError::Refused(format!("the box of {} {id} is not ported", item.kind())))?;
        bbox.merge(&item_box);
    }
    Ok(bbox.centre())
}

/// `EDIT_TOOL::MoveExact` after the dialog's OK. A turn by 0 still runs, as in KiCad (a text's angle is normalised);
/// an item whose turn is not ported is then left as it is.
fn item_move_exact(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let ids = move_exact_selection(commit, args.ids("ids"))?;
    refuse_locked(commit, &ids, "moves")?;
    let translation = commit.design().offset(DocId::Board, args.int("dx"), args.int("dy"))?;
    let angle = EdaAngle(args.number("angle"));
    let anchor = args.opt_text("anchor").unwrap_or(if ids.len() > 1 { "selection_center" } else { "item" });
    if angle.0 != 0.0 {
        refuse(commit, &expanded(commit, &ids)?, Some(angle))?;
    }
    let centre = match anchor {
        "selection_center" if !ids.is_empty() => selection_center(commit, &ids)? + translation,
        _ => commit.design().pcb().design.aux_origin,
    };
    let max_error = commit.design().pcb().design.max_error;
    for &id in &ids {
        let members = expanded(commit, &[id])?;
        for &member in &members {
            modify_board(commit, member, |item| pcb_item::move_item(item, translation))?;
        }
        let centre = if anchor == "item" { position(commit.design(), id)? } else { centre };
        for member in members {
            if pcb_transform::refusal(&board_item(commit, member)?, Some(angle)).is_none() {
                modify_board(commit, member, |item| pcb_transform::rotate_item(item, centre, angle, max_error))?;
            }
        }
    }
    Ok(())
}
