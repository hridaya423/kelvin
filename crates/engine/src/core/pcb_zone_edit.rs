// Port of KiCad 10.0.8 pcbnew/edit_zone_helpers.cpp (Edit_Zone_Params) and pcbnew/zone_settings.cpp (ExportSetting), with the checks of pcbnew/dialogs/panel_zone_properties.cpp (AcceptOptions) and pcbnew/dialogs/dialog_copper_zones.cpp.

use serde_json::Value;

use crate::geom::V2;
use crate::kiid::Kiid;
use crate::pcb::layer::{Lset, PcbLayerId};
use crate::pcb::trigo::EdaAngle;
use crate::pcb::units::mm_to_iu;
use crate::pcb::zone::{CornerSmoothing, HatchStyle, IslandRemovalMode, PlacementSource, ZoneConnection, ZoneFillMode};

use super::args::{ArgDef, ArgKind, Args};
use super::commands::CommandDef;
use super::commit::Commit;
use super::design::{DocId, Item};
use super::pcb_item::BoardItem;
use super::pcb_property::layer_by_name;
use super::pcb_zone_derived::unique_zone_name;
use super::CommandError;

const EMPTY: &str = "Without it the zone keeps its value.";
const ZONE_CLEARANCE_MAX_VALUE_MM: f64 = 25.0;
const ZONE_THICKNESS_MIN_VALUE_MM: f64 = 0.025;
const ZONE_BORDER_HATCH_MINDIST_MM: f64 = 0.1;
const ZONE_BORDER_HATCH_MAXDIST_MM: f64 = 2.0;

pub(super) const EDIT_ZONE: CommandDef = CommandDef {
    name: "board.edit_zone",
    effects: &[],
    title: "Edit zone properties",
    description: "Sets the properties of the selected zones in one step, as KiCad's Copper Zone Properties and Non Copper Zone \
                  Properties dialogs do: the layers, the name, the net, locked, the fill mode and its hatch values, the clearance \
                  and minimum width, the pad connection with the thermal relief values, the island removal, the corner smoothing \
                  and the outline display with its hatch pitch. For a rule area it also sets, as KiCad's Rule Area Properties dialog does, \n                  what the area keeps out (keepout_tracks, keepout_vias, keepout_pads, keepout_zone_fills, keepout_footprints) and its \n                  placement source (placement and placement_source); a changed name is made unique. An argument that is absent leaves the value of the zone as it is. \
                  The checks are those of the dialog: at least one layer, a clearance up to 25 mm, a minimum width of 0.025 mm or \
                  more, a thermal spoke width of at least the minimum width, hatch width and gap of at least the minimum width in \
                  a hatched zone, and an outline hatch pitch from 0.1 mm to 2 mm.",
    args: &[
        ArgDef::new("selection", ArgKind::Ids, "The zones to edit.").required(),
        ArgDef::new("layers", ArgKind::Texts, "The layers of the zone: layer names of the board."),
        ArgDef::new("name", ArgKind::Text, EMPTY),
        ArgDef::new("net", ArgKind::Text, "The net of a copper zone: a net name, or empty for no net."),
        ArgDef::new("locked", ArgKind::Bool, EMPTY),
        ArgDef::new("fill_mode", ArgKind::Text, EMPTY).values(&["solid", "hatched"]),
        ArgDef::new("hatch_orientation", ArgKind::Number, "The hatch angle in degrees, normalized to more than -180 and at most 180 as the dialog does."),
        ArgDef::new("hatch_width", ArgKind::Integer, "The hatch line width in nanometres."),
        ArgDef::new("hatch_gap", ArgKind::Integer, "The hatch gap in nanometres."),
        ArgDef::new("hatch_offsets", ArgKind::Json, "The hatch offsets of the copper layers: an object from layer name to [x, y] in nanometres. The layers of the zone that it does not name lose their offset, as the table of the dialog does."),
        ArgDef::new("smoothing_level", ArgKind::Integer, "The hatch smoothing level, 0 to 3."),
        ArgDef::new("smoothing_value", ArgKind::Number, "The hatch smoothing amount, 0 to 1."),
        ArgDef::new("clearance", ArgKind::Integer, "The zone clearance in nanometres."),
        ArgDef::new("min_width", ArgKind::Integer, "The minimum width in nanometres."),
        ArgDef::new("pad_connection", ArgKind::Text, EMPTY).values(&["full", "thermal", "tht_thermal", "none"]),
        ArgDef::new("thermal_gap", ArgKind::Integer, "The thermal relief gap in nanometres."),
        ArgDef::new("spoke_width", ArgKind::Integer, "The thermal spoke width in nanometres."),
        ArgDef::new("island_removal", ArgKind::Text, EMPTY).values(&["always", "never", "area"]),
        ArgDef::new("min_island_area", ArgKind::Number, "The island area limit in square millimetres."),
        ArgDef::new("corner_smoothing", ArgKind::Text, EMPTY).values(&["none", "chamfer", "fillet"]),
        ArgDef::new("corner_radius", ArgKind::Integer, "The chamfer distance or fillet radius in nanometres."),
        ArgDef::new("outline_style", ArgKind::Text, EMPTY).values(&["none", "edge", "full"]),
        ArgDef::new("outline_hatch_pitch", ArgKind::Integer, "The outline hatch pitch in nanometres."),
        ArgDef::new("keepout_tracks", ArgKind::Bool, "A rule area: no tracks."),
        ArgDef::new("keepout_vias", ArgKind::Bool, "A rule area: no vias."),
        ArgDef::new("keepout_pads", ArgKind::Bool, "A rule area: no pads."),
        ArgDef::new("keepout_zone_fills", ArgKind::Bool, "A rule area: no copper pour."),
        ArgDef::new("keepout_footprints", ArgKind::Bool, "A rule area: no footprints."),
        ArgDef::new("placement", ArgKind::Text, "A rule area: the kind of source that places footprints in it. None turns the placement area off and clears the source.")
            .values(&["none", "sheet", "component_class", "group"]),
        ArgDef::new("placement_source", ArgKind::Text, "A rule area: the sheet name, component class or group name of the placement."),
    ],
    kicad_actions: &["pcbnew.InteractiveEdit.properties"],
    run: edit_zone,
};

fn within(argument: &str, value: i64, least: i32, most: i32, what: &str) -> Result<i32, CommandError> {
    i32::try_from(value).ok().filter(|value| (least..=most).contains(value)).ok_or_else(|| CommandError::argument(argument, what.to_string()))
}

fn edit_zone(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let board = commit.design().pcb();
    let ids: Vec<Kiid> = args.opt_ids("selection").unwrap_or_default().iter().copied().filter(|id| board.zones.iter().any(|zone| zone.uuid == *id)).collect();
    if ids.is_empty() {
        return Err(CommandError::argument("selection", "no zone is selected".to_string()));
    }
    edit_zones(commit, args, ids)
}

pub(super) fn edit_zones(commit: &mut Commit, args: &Args, ids: Vec<Kiid>) -> Result<(), CommandError> {
    let board = commit.design().pcb();
    let layers = match args.opt_texts("layers") {
        None => None,
        Some(names) => {
            let mut set = Lset::EMPTY;
            for name in names {
                let layer: PcbLayerId = layer_by_name(board, name).filter(|&layer| board.enabled_layers.contains(layer)).ok_or_else(|| CommandError::argument("layers", format!("{name:?} is not an enabled layer of the board")))?;
                set = set.or(Lset::of(&[layer]));
            }
            if !set.any() {
                return Err(CommandError::argument("layers", "No layer selected.".to_string()));
            }
            Some(set)
        }
    };
    let offsets = match args.opt_json("hatch_offsets") {
        None => None,
        Some(Value::Object(rows)) => {
            let mut offsets = Vec::new();
            for (name, point) in rows {
                let layer = layer_by_name(board, name).filter(|&layer| board.enabled_layers.contains(layer) && Lset::all_cu().contains(layer)).ok_or_else(|| CommandError::argument("hatch_offsets", format!("{name:?} is not an enabled copper layer of the board")))?;
                let [x, y] = point.as_array().and_then(|pair| Some([pair.first()?.as_i64()?, pair.get(1)?.as_i64()?])).ok_or_else(|| CommandError::argument("hatch_offsets", format!("the offset of {name:?} is [x, y] in nanometres")))?;
                let at = V2::new(i32::try_from(x).map_err(|_| CommandError::argument("hatch_offsets", "an offset is out of range".to_string()))?, i32::try_from(y).map_err(|_| CommandError::argument("hatch_offsets", "an offset is out of range".to_string()))?);
                offsets.push((layer, at));
            }
            Some(offsets)
        }
        Some(_) => return Err(CommandError::argument("hatch_offsets", "an object from layer name to [x, y]".to_string())),
    };
    let net = match args.opt_text("net") {
        None => None,
        Some("") => Some(0),
        Some(name) => Some(board.find_net_by_name(name).ok_or_else(|| CommandError::argument("net", format!("the board has no net {name:?}")))?),
    };
    let clearance = args.opt_int("clearance").map(|value| within("clearance", value, 0, mm_to_iu(ZONE_CLEARANCE_MAX_VALUE_MM), "The clearance is from 0 to 25 mm.")).transpose()?;
    let min_width = args.opt_int("min_width").map(|value| within("min_width", value, mm_to_iu(ZONE_THICKNESS_MIN_VALUE_MM), i32::MAX, "The minimum width is at least 0.025 mm.")).transpose()?;
    let spoke_width = args.opt_int("spoke_width").map(|value| within("spoke_width", value, 0, i32::MAX, "The thermal spoke width is not negative.")).transpose()?;
    let corner_radius = args.opt_int("corner_radius").map(|value| within("corner_radius", value, 0, i32::MAX, "The corner radius is not negative.")).transpose()?;
    let pitch = args
        .opt_int("outline_hatch_pitch")
        .map(|value| within("outline_hatch_pitch", value, mm_to_iu(ZONE_BORDER_HATCH_MINDIST_MM), mm_to_iu(ZONE_BORDER_HATCH_MAXDIST_MM), "The outline hatch pitch is from 0.1 mm to 2 mm."))
        .transpose()?;
    for id in &ids {
        let current = board.zones.iter().find(|zone| zone.uuid == *id).expect("the zone was listed above");
        let minimum = min_width.unwrap_or(current.min_thickness);
        if spoke_width.unwrap_or(current.thermal_spoke_width) < minimum {
            return Err(CommandError::argument("spoke_width", "Thermal spoke width cannot be smaller than the minimum width.".to_string()));
        }
        let hatched = args.opt_text("fill_mode").map_or(current.fill_mode == ZoneFillMode::HatchPattern, |mode| mode == "hatched");
        if hatched {
            for (argument, held) in [("hatch_width", current.hatch_thickness), ("hatch_gap", current.hatch_gap)] {
                if args.opt_int(argument).map_or(held, |value| value.clamp(0, i64::from(i32::MAX)) as i32) < minimum {
                    return Err(CommandError::argument(argument, "The hatch width and gap are at least the minimum width.".to_string()));
                }
            }
        }
    }
    for id in ids {
        let name = args.opt_text("name").map(|name| {
            let board = commit.design().pcb();
            let zone = board.zones.iter().find(|zone| zone.uuid == id).expect("the zone was listed above");
            if zone.is_rule_area && zone.name != name { unique_zone_name(board, name) } else { name.to_string() }
        });
        commit.modify_changed(DocId::Board, id, |slot| {
            let Item::Board(BoardItem::Zone(zone)) = slot else { return };
            if let Some(layers) = layers {
                zone.set_layer_set(layers);
            }
            if let Some(name) = &name {
                zone.name.clone_from(name);
            }
            if let Some(offsets) = &offsets {
                for held in zone.layer_properties.values_mut() {
                    *held = None;
                }
                for &(layer, at) in offsets {
                    if zone.layers.contains(layer) {
                        zone.layer_properties.insert(layer, Some(at));
                    }
                }
            }
            if let Some(net) = net.filter(|_| !zone.is_rule_area) {
                zone.net = net;
            }
            if let Some(locked) = args.opt_bool("locked") {
                zone.locked = locked;
            }
            if let Some(mode) = args.opt_text("fill_mode") {
                zone.fill_mode = if mode == "hatched" { ZoneFillMode::HatchPattern } else { ZoneFillMode::Polygons };
            }
            if let Some(angle) = args.opt_number("hatch_orientation") {
                zone.hatch_orientation = EdaAngle(angle).normalize180().0;
            }
            if let Some(width) = args.opt_int("hatch_width") {
                zone.hatch_thickness = width as i32;
            }
            if let Some(gap) = args.opt_int("hatch_gap") {
                zone.hatch_gap = gap as i32;
            }
            if let Some(level) = args.opt_int("smoothing_level") {
                zone.hatch_smoothing_level = level as i32;
            }
            if let Some(value) = args.opt_number("smoothing_value") {
                zone.hatch_smoothing_value = value;
            }
            if let Some(clearance) = clearance {
                zone.clearance = clearance;
            }
            if let Some(width) = min_width {
                zone.min_thickness = width;
            }
            if let Some(connection) = args.opt_text("pad_connection") {
                zone.pad_connection = match connection {
                    "full" => ZoneConnection::Full,
                    "tht_thermal" => ZoneConnection::ThtThermal,
                    "none" => ZoneConnection::None,
                    _ => ZoneConnection::Thermal,
                };
            }
            if let Some(gap) = args.opt_int("thermal_gap") {
                zone.thermal_gap = gap as i32;
            }
            if let Some(width) = spoke_width {
                zone.thermal_spoke_width = width;
            }
            if let Some(mode) = args.opt_text("island_removal") {
                zone.island_removal_mode = match mode {
                    "never" => IslandRemovalMode::Never,
                    "area" => IslandRemovalMode::Area,
                    _ => IslandRemovalMode::Always,
                };
            }
            if let Some(area) = args.opt_number("min_island_area") {
                zone.min_island_area = (area * 1e12) as i64;
            }
            if let Some(smoothing) = args.opt_text("corner_smoothing") {
                zone.corner_smoothing = match smoothing {
                    "chamfer" => CornerSmoothing::Chamfer,
                    "fillet" => CornerSmoothing::Fillet,
                    _ => CornerSmoothing::None,
                };
            }
            if let Some(radius) = corner_radius {
                zone.corner_radius = radius;
            }
            if zone.is_rule_area {
                for (argument, held) in [
                    ("keepout_tracks", &mut zone.do_not_allow_tracks),
                    ("keepout_vias", &mut zone.do_not_allow_vias),
                    ("keepout_pads", &mut zone.do_not_allow_pads),
                    ("keepout_zone_fills", &mut zone.do_not_allow_zone_fills),
                    ("keepout_footprints", &mut zone.do_not_allow_footprints),
                ] {
                    if let Some(value) = args.opt_bool(argument) {
                        *held = value;
                    }
                }
                if let Some(placement) = args.opt_text("placement") {
                    zone.placement_enabled = placement != "none";
                    zone.placement_source = if zone.placement_enabled { args.opt_text("placement_source").unwrap_or_default().to_string() } else { String::new() };
                    match placement {
                        "sheet" => zone.placement_source_type = PlacementSource::Sheetname,
                        "component_class" => zone.placement_source_type = PlacementSource::ComponentClass,
                        "group" => zone.placement_source_type = PlacementSource::GroupPlacement,
                        _ => {}
                    }
                }
            }
            if zone.corner_smoothing == CornerSmoothing::None {
                zone.corner_radius = 0;
            }
            if let Some(style) = args.opt_text("outline_style") {
                zone.hatch_style = match style {
                    "edge" => HatchStyle::DiagonalEdge,
                    "full" => HatchStyle::DiagonalFull,
                    _ => HatchStyle::NoHatch,
                };
            }
            if let Some(pitch) = pitch {
                zone.hatch_pitch = pitch;
            }
        })?;
    }
    Ok(())
}
