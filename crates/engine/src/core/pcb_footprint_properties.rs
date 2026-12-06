// Port of KiCad 10.0.8 pcbnew/dialogs/dialog_footprint_properties.cpp (Validate and TransferDataFromWindow, without the fields grid, the 3D models and the embedded files), for the footprints of the board.

use serde_json::{Value as Json, json};

use crate::kiid::Kiid;
use crate::pcb::layer::B_CU;
use crate::pcb::footprint::{FP_BOARD_ONLY, FP_DNP, FP_EXCLUDE_FROM_BOM, FP_EXCLUDE_FROM_POS_FILES, FP_SMD, FP_THROUGH_HOLE};

use super::args::{ArgDef, ArgKind, Args};
use super::commands::{CommandDef, set_item_property};
use super::commit::Commit;
use super::design::{DocId, Item};
use super::pcb_item::BoardItem;
use super::CommandError;

const EMPTY: &str = "Without it the footprint keeps its value.";

pub(super) const SET_FOOTPRINT_PROPERTIES: CommandDef = CommandDef {
    name: "board.set_footprint_properties",
    effects: &[],
    title: "Set footprint properties",
    description: "Sets the properties of the selected footprints of the board in one step, as KiCad's Footprint Properties dialog \
                  does: the position, the orientation, the board side, locked, the component type with the four fabrication \
                  attributes, the pad clearance, solder mask and solder paste overrides (null clears an override), the bridged \
                  solder mask apertures and the pad connection to zones. An argument that is absent leaves the value as it is. \
                  With a current variant on the board, dnp and the two exclusions are written to that variant and the base flags stay. The fields grid is `board.edit_footprint_fields`. Not ported here: the 3D models and the embedded files pages.",
    args: &[
        ArgDef::new("selection", ArgKind::Ids, "The footprints to edit.").required(),
        ArgDef::new("x", ArgKind::Integer, "The X position in nanometres."),
        ArgDef::new("y", ArgKind::Integer, "The Y position in nanometres."),
        ArgDef::new("orientation", ArgKind::Number, "The orientation in degrees."),
        ArgDef::new("side", ArgKind::Text, EMPTY).values(&["front", "back"]),
        ArgDef::new("locked", ArgKind::Bool, EMPTY),
        ArgDef::new("type", ArgKind::Text, EMPTY).values(&["through_hole", "smd", "unspecified"]),
        ArgDef::new("board_only", ArgKind::Bool, "Not in schematic."),
        ArgDef::new("exclude_from_position_files", ArgKind::Bool, "Exclude from position files."),
        ArgDef::new("exclude_from_bom", ArgKind::Bool, "Exclude from the bill of materials."),
        ArgDef::new("dnp", ArgKind::Bool, "Do not populate."),
        ArgDef::new("clearance", ArgKind::Json, "The pad clearance override in nanometres, or null."),
        ArgDef::new("solder_mask_margin", ArgKind::Json, "The solder mask expansion override in nanometres, or null."),
        ArgDef::new("solder_paste_margin", ArgKind::Json, "The solder paste absolute clearance override in nanometres, or null."),
        ArgDef::new("solder_paste_margin_ratio", ArgKind::Json, "The solder paste relative clearance override in percent, or null."),
        ArgDef::new("allow_solder_mask_bridges", ArgKind::Bool, "Allow bridged solder mask apertures between pads."),
        ArgDef::new("zone_connection", ArgKind::Text, EMPTY).values(&["inherited", "full", "thermal", "none"]),
    ],
    kicad_actions: &["pcbnew.InteractiveEdit.properties"],
    run: set_footprint_properties,
};

fn bad(name: &str, reason: &str) -> CommandError {
    CommandError::argument(name, reason.to_string())
}

fn length(json: &Json, name: &str) -> Result<Option<i32>, CommandError> {
    if json.is_null() {
        return Ok(None);
    }
    json.as_i64().and_then(|value| i32::try_from(value).ok()).map(Some).ok_or_else(|| bad(name, "expected null or an integer"))
}

fn set_flag(attributes: &mut i32, flag: i32, on: Option<bool>) {
    match on {
        Some(true) => *attributes |= flag,
        Some(false) => *attributes &= !flag,
        None => {}
    }
}

fn set_footprint_properties(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let board = commit.design().pcb();
    let ids: Vec<Kiid> = args.opt_ids("selection").unwrap_or_default().iter().copied().filter(|id| board.footprints.iter().any(|footprint| footprint.uuid == *id)).collect();
    if ids.is_empty() {
        return Err(bad("selection", "no footprint is selected"));
    }
    let clearance = args.opt_json("clearance").map(|json| length(json, "clearance")).transpose()?;
    if clearance.flatten().is_some_and(|value| value < 0) {
        return Err(bad("clearance", "the clearance is not negative"));
    }
    let solder_mask_margin = args.opt_json("solder_mask_margin").map(|json| length(json, "solder_mask_margin")).transpose()?;
    let solder_paste_margin = args.opt_json("solder_paste_margin").map(|json| length(json, "solder_paste_margin")).transpose()?;
    let ratio = match args.opt_json("solder_paste_margin_ratio") {
        None => None,
        Some(Json::Null) => Some(None),
        Some(value) => Some(Some(super::pcb_pad_properties::fraction(value.as_f64().ok_or_else(|| bad("solder_paste_margin_ratio", "expected null or a number"))?))),
    };
    let variant = commit.design().pcb().current_variant.clone();
    for id in ids {
        commit.modify_changed(DocId::Board, id, |slot| {
            let Item::Board(BoardItem::Footprint(footprint)) = slot else { return };
            if let Some(value) = clearance {
                footprint.clearance = value;
            }
            if let Some(value) = solder_mask_margin {
                footprint.solder_mask_margin = value;
            }
            if let Some(value) = solder_paste_margin {
                footprint.solder_paste_margin = value;
            }
            if let Some(value) = ratio {
                footprint.solder_paste_margin_ratio = value;
            }
            if let Some(connection) = args.opt_text("zone_connection") {
                footprint.zone_connection = match connection {
                    "inherited" => -1,
                    "none" => 0,
                    "thermal" => 1,
                    _ => 2,
                };
            }
            let mut attributes = footprint.attributes;
            if let Some(kind) = args.opt_text("type") {
                attributes &= !(FP_THROUGH_HOLE | FP_SMD);
                attributes |= match kind {
                    "through_hole" => FP_THROUGH_HOLE,
                    "smd" => FP_SMD,
                    _ => 0,
                };
            }
            set_flag(&mut attributes, FP_BOARD_ONLY, args.opt_bool("board_only"));
            if variant.is_empty() {
                set_flag(&mut attributes, FP_EXCLUDE_FROM_POS_FILES, args.opt_bool("exclude_from_position_files"));
                set_flag(&mut attributes, FP_EXCLUDE_FROM_BOM, args.opt_bool("exclude_from_bom"));
                set_flag(&mut attributes, FP_DNP, args.opt_bool("dnp"));
                footprint.attributes = attributes;
            } else {
                footprint.attributes = attributes;
                if let Some(held) = footprint.add_variant(&variant) {
                    if let Some(on) = args.opt_bool("exclude_from_position_files") {
                        held.excluded_from_pos_files = on;
                    }
                    if let Some(on) = args.opt_bool("exclude_from_bom") {
                        held.excluded_from_bom = on;
                    }
                    if let Some(on) = args.opt_bool("dnp") {
                        held.dnp = on;
                    }
                }
            }
            if let Some(allow) = args.opt_bool("allow_solder_mask_bridges") {
                footprint.allow_solder_mask_bridges = allow;
            }
            if let Some(locked) = args.opt_bool("locked") {
                footprint.locked = locked;
            }
        })?;
        let current = commit.design().pcb().footprints.iter().find(|footprint| footprint.uuid == id).map(|footprint| (footprint.pos, footprint.orient, footprint.layer)).ok_or(CommandError::UnknownItem(id))?;
        for (name, property, held) in [("x", "Position X", i64::from(current.0.x)), ("y", "Position Y", i64::from(current.0.y))] {
            if let Some(value) = args.opt_int(name).filter(|value| *value != held) {
                set_item_property(commit, id, None, property, &json!(value))?;
            }
        }
        if let Some(angle) = args.opt_number("orientation").filter(|angle| (angle - current.1.degrees()).rem_euclid(360.0).min(360.0 - (angle - current.1.degrees()).rem_euclid(360.0)) > 1e-9) {
            set_item_property(commit, id, None, "Orientation", &json!(angle))?;
        }
        if let Some(side) = args.opt_text("side").filter(|side| (*side == "back") != (current.2 == B_CU)) {
            set_item_property(commit, id, None, "Layer", &json!(if side == "back" { "B.Cu" } else { "F.Cu" }))?;
        }
    }
    Ok(())
}
