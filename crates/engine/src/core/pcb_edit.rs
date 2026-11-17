// Port of KiCad 10.0.8 pcbnew/tools/edit_tool.cpp: the edits of EDIT_TOOL::Rotate, EDIT_TOOL::Flip and
// EDIT_TOOL::Mirror, with groupMirrorable, without the selection tool and the interactive loop.

use crate::geom::V2;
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
use super::pcb_item::{self, BoardItem};
use super::pcb_transform::{self, FlipContext};

const DIRECTIONS: &[&str] = &["left_right", "top_bottom"];

pub(super) const ITEM_ROTATE: CommandDef = CommandDef {
    name: "item.rotate",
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
    name: "item.flip",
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
    name: "item.mirror",
    title: "Mirror items",
    description: "Mirrors board items on their own layers. Footprints, targets, barcodes and dimensions stay, as do \
                  groups that hold a footprint, a pad or a target, as in KiCad. left_right mirrors x about a vertical \
                  axis, top_bottom mirrors y. Without a center, one item mirrors about its position; several items \
                  need a center.",
    args: &[
        ArgDef::new("ids", ArgKind::Ids, "The board items to mirror.").required(),
        ArgDef::new("direction", ArgKind::Text, "The mirror: left_right mirrors x, top_bottom mirrors y.").required().values(DIRECTIONS),
        ArgDef::new("center", ArgKind::Point, "A point on the mirror axis, [x, y] in nanometres."),
    ],
    kicad_actions: &["pcbnew.InteractiveEdit.mirrorHoriontally", "pcbnew.InteractiveEdit.mirrorVertically"],
    run: item_mirror,
};

fn board_item(commit: &Commit, id: Kiid) -> Result<BoardItem, CommandError> {
    if commit.find(id)? != DocId::Board {
        return Err(CommandError::Refused(format!("{id} is not a board item")));
    }
    let slot = commit.design().locate(DocId::Board, id).ok_or(CommandError::UnknownItem(id))?;
    match commit.design().get(DocId::Board, slot) {
        Item::Board(item) => Ok(item),
        Item::Sch(_) => unreachable!("a board slot holds a board item"),
    }
}

fn modify_board(commit: &mut Commit, id: Kiid, change: impl FnOnce(&mut BoardItem)) -> Result<(), CommandError> {
    commit.modify(DocId::Board, id, |item| match item {
        Item::Board(item) => change(item),
        Item::Sch(_) => unreachable!("a board slot holds a board item"),
    })
}

fn direction(args: &Args) -> FlipDirection {
    if args.text("direction") == "left_right" { FlipDirection::LeftRight } else { FlipDirection::TopBottom }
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
fn expanded(commit: &Commit, ids: &[Kiid]) -> Result<Vec<Kiid>, CommandError> {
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
    for id in ids {
        let top = named.contains(&id);
        modify_board(commit, id, |item| {
            pcb_transform::rotate_item(item, centre, angle);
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
    let direction = direction(args);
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
    let direction = direction(args);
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
