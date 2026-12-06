// Port of KiCad 10.0.8 pcbnew/tools/position_relative_tool.cpp (PositionRelative: the anchor of the selection; RelativeItemSelectionMove; moveSelectionBy) with the reference of pcbnew/dialogs/dialog_position_relative.cpp (getAnchorPos).

use crate::geom::V2;
use crate::kiid::Kiid;

use super::args::{ArgDef, ArgKind, Args};
use super::commands::CommandDef;
use super::commit::Commit;
use super::design::Design;
use super::pcb_align::refuse_locked;
use super::pcb_edit::{expanded, modify_board};
use super::pcb_item;
use super::pcb_swap::position;
use super::CommandError;

pub(super) const POSITION_RELATIVE: CommandDef = CommandDef {
    name: "board_item.position_relative",
    effects: &[],
    title: "Position relative to a reference",
    description: "Moves board items so that the anchor of the selection lies at the reference position plus an offset, as KiCad's \
                  Position Relative To dialog does. The anchor is the top-left footprint of the items (the smallest x, then the \
                  smallest y), else the top-left pad, else the top-left item. The reference is the grid origin of the board \
                  (grid_origin), the position of another item (item with reference_item) or a point (point with reference_x and \
                  reference_y). A pad moves its footprint. A locked item makes KiCad move nothing, and the command is refused. \
                  Not ported: the local coordinates origin of the screen as a reference; use point with its coordinates.",
    args: &[
        ArgDef::new("ids", ArgKind::Ids, "The board items to move.").required(),
        ArgDef::new("reference", ArgKind::Text, "What the offset counts from: grid_origin, item or point.").values(&["grid_origin", "item", "point"]).default("\"grid_origin\""),
        ArgDef::new("reference_item", ArgKind::Id, "The reference item, for reference item."),
        ArgDef::new("reference_x", ArgKind::Integer, "The x of the reference point in nanometres, for reference point."),
        ArgDef::new("reference_y", ArgKind::Integer, "The y of the reference point in nanometres, for reference point."),
        ArgDef::new("dx", ArgKind::Integer, "The offset to the right of the reference, in nanometres.").default("0"),
        ArgDef::new("dy", ArgKind::Integer, "The offset down from the reference, in nanometres.").default("0"),
    ],
    kicad_actions: &["pcbnew.PositionRelative.positionRelative"],
    run: position_relative,
};

pub(super) const OFFSET: CommandDef = CommandDef {
    name: "board_item.offset",
    effects: &[],
    title: "Set relative position interactively",
    description: "Moves board items by an offset, as the Interactive Offset Tool of KiCad does when its dialog is accepted \
                  (moveSelectionBy). A pad moves its footprint. A locked item makes KiCad move nothing, and the command is \
                  refused.",
    args: &[
        ArgDef::new("ids", ArgKind::Ids, "The board items to move.").required(),
        ArgDef::new("dx", ArgKind::Integer, "The move to the right, in nanometres.").default("0"),
        ArgDef::new("dy", ArgKind::Integer, "The move down, in nanometres.").default("0"),
    ],
    kicad_actions: &["pcbnew.PositionRelative.interactiveOffsetTool"],
    run: offset,
};

enum Kind {
    Footprint,
    Pad,
    Other,
}

fn entry(design: &Design, id: Kiid) -> Result<(Kind, V2), CommandError> {
    let board = design.pcb();
    if let Some(footprint) = board.footprints.iter().find(|footprint| footprint.uuid == id) {
        return Ok((Kind::Footprint, footprint.pos));
    }
    if let Some(pad) = board.footprints.iter().flat_map(|footprint| footprint.pads.iter()).find(|pad| pad.uuid == id) {
        return Ok((Kind::Pad, pad.pos));
    }
    Ok((Kind::Other, position(design, id)?))
}

pub fn selection_anchor(design: &Design, ids: &[Kiid]) -> Result<V2, CommandError> {
    let entries = ids.iter().map(|id| entry(design, *id)).collect::<Result<Vec<_>, _>>()?;
    let top_left = |wanted: Option<Kind>| {
        entries
            .iter()
            .filter(|(kind, _)| match (&wanted, kind) {
                (Some(Kind::Footprint), Kind::Footprint) | (Some(Kind::Pad), Kind::Pad) | (None, _) => true,
                _ => false,
            })
            .map(|(_, at)| *at)
            .reduce(|best, at| if at.x < best.x || (at.x == best.x && at.y < best.y) { at } else { best })
    };
    top_left(Some(Kind::Footprint))
        .or_else(|| top_left(Some(Kind::Pad)))
        .or_else(|| top_left(None))
        .ok_or_else(|| CommandError::Refused("no item to position".to_string()))
}

fn position_relative(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let ids = args.ids("ids").to_vec();
    if ids.is_empty() {
        return Err(CommandError::Refused("no item to position".to_string()));
    }
    let design = commit.design();
    let reference = match args.opt_text("reference").unwrap_or("grid_origin") {
        "item" => {
            let id = args.opt_id("reference_item").ok_or_else(|| CommandError::argument("reference_item", "Give the reference item.".to_string()))?;
            entry(design, id)?.1
        }
        "point" => match (args.opt_int("reference_x"), args.opt_int("reference_y")) {
            (Some(x), Some(y)) => design.offset(super::design::DocId::Board, x, y)?,
            _ => return Err(CommandError::argument("reference_x", "Give the x and y of the reference point.".to_string())),
        },
        _ => design.pcb().design.grid_origin,
    };
    let offset = design.offset(super::design::DocId::Board, args.int("dx"), args.int("dy"))?;
    let translation = reference + offset - selection_anchor(design, &ids)?;
    translate(commit, &ids, translation)
}

fn offset(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let ids = args.ids("ids").to_vec();
    if ids.is_empty() {
        return Err(CommandError::Refused("no item to move".to_string()));
    }
    let translation = commit.design().offset(super::design::DocId::Board, args.int("dx"), args.int("dy"))?;
    translate(commit, &ids, translation)
}

fn translate(commit: &mut Commit, ids: &[Kiid], translation: V2) -> Result<(), CommandError> {
    let design = commit.design();
    let mut moved: Vec<Kiid> = Vec::new();
    for id in ids {
        let promoted = design.pcb().footprints.iter().find(|footprint| footprint.pads.iter().any(|pad| pad.uuid == *id)).map_or(*id, |footprint| footprint.uuid);
        if !moved.contains(&promoted) {
            moved.push(promoted);
        }
    }
    refuse_locked(commit, &moved)?;
    if translation == V2::default() {
        return Ok(());
    }
    for id in moved {
        for member in expanded(commit, &[id])? {
            modify_board(commit, member, |item| pcb_item::move_item(item, translation))?;
        }
    }
    Ok(())
}
