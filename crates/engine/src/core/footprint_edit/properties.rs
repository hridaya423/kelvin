// Port of KiCad 10.0.8 pcbnew/dialogs/dialog_footprint_properties_fp_editor.cpp (Validate and
// TransferDataFromWindow, without the fields grid, which footprint_item.* edits)
// and LAYER_UTILS::GetUsedFootprintLayers and GetOrphanedFootprintLayers (pcbnew/layer_utils.cpp).

use std::collections::BTreeSet;

use serde_json::Value as Json;

use crate::pcb::footprint::{
    FP_BOARD_ONLY, FP_DNP, FP_EXCLUDE_FROM_BOM, FP_EXCLUDE_FROM_POS_FILES, FP_SMD, FP_THROUGH_HOLE, Footprint, Model3d, StackupMode,
};
use crate::pcb::footprint_editor::tech_and_user_layers;
use crate::pcb::layer::{
    B_ADHES, B_CRTYD, B_FAB, B_MASK, B_PASTE, B_SILKS, EDGE_CUTS, F_ADHES, F_CRTYD, F_FAB, F_MASK, F_PASTE, F_SILKS, Lset, MARGIN, PcbLayerId, RESCUE,
};

use super::super::args::{ArgDef, ArgKind, Args};
use super::super::commands::CommandDef;
use super::super::commit::Commit;
use super::super::CommandError;
use super::library::{check_name, make_room};
use super::{footprint_document, modify_footprint};

const TYPES: &[&str] = &["through_hole", "smd", "unspecified"];
const ZONE_CONNECTIONS: &[&str] = &["inherited", "none", "thermal", "full"];

pub(in super::super) const SET_PROPERTIES: CommandDef = CommandDef {
    name: "footprint.set_properties",
    effects: &[],
    title: "Footprint properties",
    description: "Changes the properties of a library footprint that the footprint editor's Footprint Properties \
                  dialog holds besides its fields and name: description, keywords, type and attributes, overrides, \
                  private layers, custom layers, net tie and jumper pad groups, and 3D models. An argument that is \
                  left out keeps its value. Lengths are in nanometres; null clears an override.",
    args: &[
        ArgDef::new("document", ArgKind::Text, "The footprint document, as Nickname:Name.").required(),
        ArgDef::new("name", ArgKind::Text, "The footprint name; a save writes the footprint under it. The value does not follow the name."),
        ArgDef::new("overwrite", ArgKind::Bool, "Replace a footprint of that name in the library.").default("false"),
        ArgDef::new("description", ArgKind::Text, "The library description."),
        ArgDef::new("keywords", ArgKind::Text, "The keywords."),
        ArgDef::new("type", ArgKind::Text, "The component type.").values(TYPES),
        ArgDef::new("board_only", ArgKind::Bool, "Not in schematic."),
        ArgDef::new("exclude_from_position_files", ArgKind::Bool, "Exclude from position files."),
        ArgDef::new("exclude_from_bom", ArgKind::Bool, "Exclude from bill of materials."),
        ArgDef::new("dnp", ArgKind::Bool, "Do not populate."),
        ArgDef::new("allow_missing_courtyard", ArgKind::Bool, "Exempt from the courtyard requirement."),
        ArgDef::new("allow_solder_mask_bridges", ArgKind::Bool, "Allow bridged solder mask apertures between pads."),
        ArgDef::new("clearance", ArgKind::Json, "The pad clearance override in nanometres, or null."),
        ArgDef::new("solder_mask_margin", ArgKind::Json, "The solder mask expansion override in nanometres, or null."),
        ArgDef::new("solder_paste_margin", ArgKind::Json, "The solder paste absolute clearance override in nanometres, or null."),
        ArgDef::new("solder_paste_margin_ratio", ArgKind::Json, "The solder paste relative clearance override in percent, or null."),
        ArgDef::new("zone_connection", ArgKind::Text, "The pad connection to zones.").values(ZONE_CONNECTIONS),
        ArgDef::new("private_layers", ArgKind::Json, "The private layers, as a list of layer names."),
        ArgDef::new(
            "custom_layers",
            ArgKind::Json,
            "null for the default stackup, or {\"copper_layers\": n, \"user_layers\": [names]} for custom layers.",
        ),
        ArgDef::new("net_tie_pad_groups", ArgKind::Json, "The net tie pad groups, as a list of texts such as \"1, 2\"."),
        ArgDef::new("duplicate_pad_numbers_are_jumpers", ArgKind::Bool, "Pads with the same number are connected."),
        ArgDef::new("jumper_pad_groups", ArgKind::Json, "The jumper pad groups, as a list of texts such as \"1, 2\"."),
        ArgDef::new(
            "models",
            ArgKind::Json,
            "The 3D models, as a list of {filename, show, opacity, offset, scale, rotation}; offset is in millimetres, \
             rotation in degrees.",
        ),
    ],
    kicad_actions: &["pcbnew.ModuleEditor.footprintProperties"],
    run: set_properties,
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

fn layers(json: &Json, name: &str) -> Result<Lset, CommandError> {
    let mut set = Lset::EMPTY;
    for layer in json.as_array().ok_or_else(|| bad(name, "expected a list of layer names"))? {
        let text = layer.as_str().ok_or_else(|| bad(name, "expected a list of layer names"))?;
        set.set(PcbLayerId::name_to_layer(text).ok_or_else(|| bad(name, &format!("{text:?} is not a layer")))?);
    }
    Ok(set)
}

fn forbidden_private_layers() -> Lset {
    Lset::all_cu().or(Lset::of(&[F_ADHES, B_ADHES, F_PASTE, B_PASTE, F_SILKS, B_SILKS, F_MASK, B_MASK, F_CRTYD, B_CRTYD, F_FAB, B_FAB, EDGE_CUTS, MARGIN]))
}

fn texts(json: &Json, name: &str) -> Result<Vec<String>, CommandError> {
    json.as_array()
        .and_then(|list| list.iter().map(|text| text.as_str().map(str::to_string)).collect())
        .ok_or_else(|| bad(name, "expected a list of texts"))
}

fn triple(model: &Json, key: &str, default: f64) -> Result<[f64; 3], CommandError> {
    let Some(value) = model.get(key) else { return Ok([default; 3]) };
    let list = value.as_array().filter(|list| list.len() == 3).ok_or_else(|| bad("models", &format!("{key} is a list of three numbers")))?;
    let number = |index: usize| list[index].as_f64().ok_or_else(|| bad("models", &format!("{key} is a list of three numbers")));
    Ok([number(0)?, number(1)?, number(2)?])
}

fn models(json: &Json) -> Result<Vec<Model3d>, CommandError> {
    let list = json.as_array().ok_or_else(|| bad("models", "expected a list of models"))?;
    list.iter()
        .map(|model| {
            let filename = model.get("filename").and_then(Json::as_str).ok_or_else(|| bad("models", "a model needs a filename"))?;
            Ok(Model3d {
                filename: filename.to_string(),
                offset: triple(model, "offset", 0.0)?,
                scale: triple(model, "scale", 1.0)?,
                rotation: triple(model, "rotation", 0.0)?,
                opacity: model.get("opacity").map_or(Some(1.0), Json::as_f64).ok_or_else(|| bad("models", "opacity is a number"))?,
                show: model.get("show").map_or(Some(true), Json::as_bool).ok_or_else(|| bad("models", "show is a boolean"))?,
            })
        })
        .collect()
}

pub(super) fn used_footprint_layers(footprint: &Footprint) -> Lset {
    let mut used = Lset::EMPTY;
    for field in &footprint.fields {
        used.set(field.text.layer);
    }
    for pad in &footprint.pads {
        let mut layers = pad.padstack.layer_set;
        let copper = layers.and(Lset::all_cu());
        if copper.count() > 1 && copper == Lset::all_cu_mask(copper.count() as i32) {
            for layer in copper.seq() {
                if !pad.padstack.copper_props.contains_key(&layer) {
                    layers.reset(layer);
                }
            }
        }
        used = used.or(layers);
    }
    for drawing in &footprint.drawings {
        used = used.or(drawing.layer_set());
    }
    for zone in &footprint.zones {
        used = used.or(zone.layers);
    }
    for point in &footprint.points {
        used.set(point.layer);
    }
    used
}

pub(super) fn orphaned_footprint_layers(footprint: &Footprint, custom: Lset) -> Lset {
    let mut used = used_footprint_layers(footprint).without(custom).without(tech_and_user_layers());
    used.reset(RESCUE);
    used
}

fn custom_layers(footprint: &mut Footprint, json: &Json) -> Result<(), CommandError> {
    if json.is_null() {
        footprint.stackup_mode = StackupMode::ExpandInnerLayers;
        return Ok(());
    }
    let count = json.get("copper_layers").and_then(Json::as_i64).ok_or_else(|| bad("custom_layers", "copper_layers is an integer"))?;
    if !(2..=32).contains(&count) || count % 2 != 0 {
        return Err(bad("custom_layers", "copper_layers is an even number from 2 to 32"));
    }
    let mut set = Lset::all_cu_mask(count as i32);
    if let Some(user) = json.get("user_layers") {
        let chosen = layers(user, "custom_layers")?;
        if let Some(layer) = chosen.without(Lset::user_defined_layers()).seq().first() {
            return Err(bad("custom_layers", &format!("{} is not a user layer", layer.name())));
        }
        set = set.or(chosen);
    }
    let orphans = orphaned_footprint_layers(footprint, set);
    if orphans.any() {
        let names: Vec<String> = orphans.seq().into_iter().map(|layer| layer.name()).collect();
        return Err(CommandError::Refused(format!(
            "You are trying to remove layers that are used by the footprint: {}.\nPlease remove the objects that use these layers first.",
            names.join(", ")
        )));
    }
    footprint.stackup_mode = StackupMode::CustomLayers;
    footprint.stackup_layers = set;
    Ok(())
}

fn jumper_pad_groups(footprint: &Footprint, rows: &[String]) -> Result<Vec<BTreeSet<String>>, CommandError> {
    let available: BTreeSet<&str> = footprint.pads.iter().map(|pad| pad.number.as_str()).collect();
    rows.iter()
        .enumerate()
        .map(|(row, text)| {
            let mut group = BTreeSet::new();
            for token in text.split([',', ' ', '\t', '\r', '\n']).filter(|token| !token.is_empty()) {
                if !available.contains(token) {
                    return Err(CommandError::Refused(format!(
                        "Pad '{token}' in jumper pad group {} does not exist in this footprint.",
                        row + 1
                    )));
                }
                group.insert(token.to_string());
            }
            Ok(group)
        })
        .collect()
}

fn set_flag(attributes: &mut i32, flag: i32, on: Option<bool>) {
    match on {
        Some(true) => *attributes |= flag,
        Some(false) => *attributes &= !flag,
        None => {}
    }
}

fn set_properties(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let doc = footprint_document(commit.design(), args.text("document"))?;
    let mut target = commit.design().library_footprint(doc).target.clone();
    let renamed = args.opt_text("name").filter(|name| *name != target.name).map(str::to_string);
    if let Some(name) = &renamed {
        check_name(name)?;
        make_room(commit, &target.nickname, &target.dir, name, args.bool("overwrite"), Some(doc))?;
        target.name.clone_from(name);
    }
    modify_footprint(commit, doc, |footprint| {
        if let Some(name) = &renamed {
            footprint.fpid.item.clone_from(name);
        }
        if let Some(text) = args.opt_text("description") {
            footprint.lib_description = text.to_string();
        }
        if let Some(text) = args.opt_text("keywords") {
            footprint.keywords = text.to_string();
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
        set_flag(&mut attributes, FP_EXCLUDE_FROM_POS_FILES, args.opt_bool("exclude_from_position_files"));
        set_flag(&mut attributes, FP_EXCLUDE_FROM_BOM, args.opt_bool("exclude_from_bom"));
        set_flag(&mut attributes, FP_DNP, args.opt_bool("dnp"));
        footprint.attributes = attributes;
        if let Some(allow) = args.opt_bool("allow_missing_courtyard") {
            footprint.allow_missing_courtyard = allow;
        }
        if let Some(allow) = args.opt_bool("allow_solder_mask_bridges") {
            footprint.allow_solder_mask_bridges = allow;
        }
        if let Some(json) = args.opt_json("clearance") {
            let clearance = length(json, "clearance")?;
            if clearance.is_some_and(|value| value < 0) {
                return Err(bad("clearance", "the clearance is not negative"));
            }
            footprint.clearance = clearance;
        }
        if let Some(json) = args.opt_json("solder_mask_margin") {
            footprint.solder_mask_margin = length(json, "solder_mask_margin")?;
        }
        if let Some(json) = args.opt_json("solder_paste_margin") {
            footprint.solder_paste_margin = length(json, "solder_paste_margin")?;
        }
        if let Some(json) = args.opt_json("solder_paste_margin_ratio") {
            footprint.solder_paste_margin_ratio = match json {
                Json::Null => None,
                value => Some(value.as_f64().ok_or_else(|| bad("solder_paste_margin_ratio", "expected null or a number"))? / 100.0),
            };
        }
        if let Some(connection) = args.opt_text("zone_connection") {
            footprint.zone_connection = match connection {
                "inherited" => -1,
                "none" => 0,
                "thermal" => 1,
                _ => 2,
            };
        }
        if let Some(json) = args.opt_json("private_layers") {
            let chosen = layers(json, "private_layers")?;
            if let Some(layer) = chosen.and(forbidden_private_layers()).seq().first() {
                return Err(bad("private_layers", &format!("{} cannot be a private layer", layer.name())));
            }
            footprint.private_layers = chosen;
        }
        if let Some(json) = args.opt_json("custom_layers") {
            custom_layers(footprint, json)?;
        }
        if let Some(json) = args.opt_json("net_tie_pad_groups") {
            footprint.net_tie_pad_groups = texts(json, "net_tie_pad_groups")?.into_iter().filter(|group| !group.is_empty()).collect();
        }
        if let Some(jumpers) = args.opt_bool("duplicate_pad_numbers_are_jumpers") {
            footprint.duplicate_pad_numbers_are_jumpers = jumpers;
        }
        if let Some(json) = args.opt_json("jumper_pad_groups") {
            footprint.jumper_pad_groups = jumper_pad_groups(footprint, &texts(json, "jumper_pad_groups")?)?;
        }
        if let Some(json) = args.opt_json("models") {
            footprint.models = models(json)?;
        }
        Ok(())
    })?;
    if renamed.is_some() {
        commit.set_library_target(doc, target);
    }
    Ok(())
}
