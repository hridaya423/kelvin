// Port of KiCad 10.0.8 pcbnew/dialogs/dialog_track_via_properties.cpp (TransferDataFromWindow), for selected tracks and vias with the normal padstack.

use serde_json::{Value, json};

use crate::kiid::Kiid;
use crate::geom::V2;
use crate::pcb::layer::{F_CU, PcbLayerId};
use crate::pcb::padstack::{Padstack, PadstackMode, UnconnectedLayerMode};
use crate::pcb::track::BoardTrack;
use crate::pcb::via_protection;

use super::args::{ArgDef, ArgKind, Args};
use super::commands::{CommandDef, set_item_property};
use super::commit::Commit;
use super::design::{DocId, Item};
use super::pcb_item::BoardItem;
use super::pcb_track_via_net;
use super::CommandError;

const KEEP: &str = "Absent: leave unchanged.";

const TRACK_LENGTHS: [(&str, &str); 5] = [("start_x", "Start X"), ("start_y", "Start Y"), ("end_x", "End X"), ("end_y", "End Y"), ("width", "Width")];

const VIA_LENGTHS: [(&str, &str); 2] = [("x", "Position X"), ("y", "Position Y")];

const PADSTACK_MODES: [(&str, PadstackMode); 3] = [("normal", PadstackMode::Normal), ("front_inner_back", PadstackMode::FrontInnerBack), ("custom", PadstackMode::Custom)];

const VIA_TYPES: [(&str, i32); 4] = [("through", 4), ("micro", 1), ("blind", 2), ("buried", 3)];

const BACKDRILL: [&str; 4] = ["none", "bottom", "top", "both"];

const POST_MACHINING: [(&str, i32); 3] = [("none", 1), ("counterbore", 2), ("countersink", 3)];

const RINGS: [&str; 4] = ["keep_all", "remove_unused_except_start_and_end", "remove_all_unused", "start_and_end_only"];

pub(super) const SET_TRACK_VIA_PROPERTIES: CommandDef = CommandDef {
    name: "board_item.set_track_via_properties",
    effects: &[],
    title: "Set track and via properties",
    description: "Sets the properties of selected tracks and vias in one step, as KiCad's Track & Via Properties dialog does on OK. \
                  An absent argument leaves the property unchanged. The track arguments apply to the tracks of the selection, the via \
                  arguments to the vias. The via arguments are applied in the order of the dialog: position, automatic net update, \
                  diameter, backdrill, post-machining, type, start and end layer, annular rings, hole, teardrops, lock, protection. The net is \
                  set on the selected items and on the tracks that connect to them, with the checks of the dialog. With padstack_mode, the padstack of every via becomes a copy of the padstack of the first \
                  via, with that mode and the layer_diameters, as the dialog does when the mode or a layer diameter changed; the diameter \
                  then applies to edit_layer.",
    args: &[
        ArgDef::new("selection", ArgKind::Ids, "The tracks and vias to edit.").required(),
        ArgDef::new("net", ArgKind::Text, "The net name of the items and of the tracks that touch them. An empty name leaves them unconnected."),
        ArgDef::new("shorting_nets", ArgKind::Text, "What to do when the net change shorts the tracks with another net: ask refuses and names the net, apply applies anyway.").values(&["ask", "apply"]),
        ArgDef::new("connected_pads", ArgKind::Text, "What to do with the pads that touch the changed tracks on their old net: ask refuses and names them, change gives them the net, leave leaves every net unchanged.").values(&["ask", "change", "leave"]),
        ArgDef::new("locked", ArgKind::Bool, KEEP),
        ArgDef::new("start_x", ArgKind::Integer, "Track start X in nanometres."),
        ArgDef::new("start_y", ArgKind::Integer, "Track start Y in nanometres."),
        ArgDef::new("end_x", ArgKind::Integer, "Track end X in nanometres."),
        ArgDef::new("end_y", ArgKind::Integer, "Track end Y in nanometres."),
        ArgDef::new("width", ArgKind::Integer, "Track width in nanometres."),
        ArgDef::new("layer", ArgKind::Text, "Track layer: a copper layer name of the board."),
        ArgDef::new("solder_mask", ArgKind::Bool, "Track has a solder mask opening."),
        ArgDef::new("solder_mask_margin", ArgKind::Json, "Track solder mask margin in nanometres, or null for the board value."),
        ArgDef::new("x", ArgKind::Integer, "Via position X in nanometres."),
        ArgDef::new("y", ArgKind::Integer, "Via position Y in nanometres."),
        ArgDef::new("not_free", ArgKind::Bool, "Automatically update the via net."),
        ArgDef::new("diameter", ArgKind::Integer, "Via diameter in nanometres, on edit_layer."),
        ArgDef::new("padstack_mode", ArgKind::Text, KEEP).values(&["normal", "front_inner_back", "custom"]),
        ArgDef::new("layer_diameters", ArgKind::Text, "Comma-separated layer=diameter pairs (layer name, nanometres), the diameters of the first via padstack; with padstack_mode."),
        ArgDef::new("edit_layer", ArgKind::Text, "The copper layer that diameter applies to; F.Cu when absent. In1.Cu stands for the inner layers of the front-inner-back mode."),
        ArgDef::new("drill", ArgKind::Integer, "Via hole in nanometres."),
        ArgDef::new("via_type", ArgKind::Text, KEEP).values(&["through", "micro", "blind", "buried"]),
        ArgDef::new("start_layer", ArgKind::Text, "Via start layer name."),
        ArgDef::new("end_layer", ArgKind::Text, "Via end layer name."),
        ArgDef::new("annular_rings", ArgKind::Text, KEEP).values(&RINGS),
        ArgDef::new("backdrill", ArgKind::Text, KEEP).values(&BACKDRILL),
        ArgDef::new("top_backdrill_size", ArgKind::Integer, "Top backdrill size in nanometres."),
        ArgDef::new("top_backdrill_layer", ArgKind::Text, "Top backdrill must-cut layer name."),
        ArgDef::new("bottom_backdrill_size", ArgKind::Integer, "Bottom backdrill size in nanometres."),
        ArgDef::new("bottom_backdrill_layer", ArgKind::Text, "Bottom backdrill must-cut layer name."),
        ArgDef::new("top_post_machining", ArgKind::Text, KEEP).values(&["none", "countersink", "counterbore"]),
        ArgDef::new("top_post_machining_size", ArgKind::Integer, "Top post-machining size in nanometres."),
        ArgDef::new("top_post_machining_depth", ArgKind::Integer, "Top counterbore depth in nanometres."),
        ArgDef::new("top_post_machining_angle", ArgKind::Number, "Top countersink angle in degrees."),
        ArgDef::new("bottom_post_machining", ArgKind::Text, KEEP).values(&["none", "countersink", "counterbore"]),
        ArgDef::new("bottom_post_machining_size", ArgKind::Integer, "Bottom post-machining size in nanometres."),
        ArgDef::new("bottom_post_machining_depth", ArgKind::Integer, "Bottom counterbore depth in nanometres."),
        ArgDef::new("bottom_post_machining_angle", ArgKind::Number, "Bottom countersink angle in degrees."),
        ArgDef::new("protection", ArgKind::Text, "The IPC-4761 via protection preset.").values(&via_protection::KEYS),
        ArgDef::new("teardrops", ArgKind::Bool, "Via teardrops are on."),
        ArgDef::new("teardrop_allow_two_tracks", ArgKind::Bool, "Teardrops may span two track segments."),
        ArgDef::new("teardrop_max_length", ArgKind::Integer, "Teardrop maximum length in nanometres."),
        ArgDef::new("teardrop_max_width", ArgKind::Integer, "Teardrop maximum width in nanometres."),
        ArgDef::new("teardrop_length_percent", ArgKind::Number, "Teardrop best length, in percent of the via size."),
        ArgDef::new("teardrop_width_percent", ArgKind::Number, "Teardrop best width, in percent of the via size."),
        ArgDef::new("teardrop_width_to_size_filter_percent", ArgKind::Number, "Teardrop maximum track width, in percent of the via size."),
        ArgDef::new("teardrop_curved_edges", ArgKind::Bool, "Teardrops have curved edges."),
    ],
    kicad_actions: &["pcbnew.InteractiveEdit.properties"],
    run: set_track_via_properties,
};

fn named(args: &Args, name: &str, table: &[(&str, i32)]) -> Option<i32> {
    args.opt_text(name).and_then(|choice| table.iter().find(|(key, _)| *key == choice).map(|(_, value)| *value))
}

fn layer_of(args: &Args, name: &str) -> Result<Option<PcbLayerId>, CommandError> {
    args.opt_text(name)
        .map(|layer| PcbLayerId::name_to_layer(layer).ok_or_else(|| CommandError::argument(name, format!("{layer} is not a layer name"))))
        .transpose()
}

fn dialog_padstack(first: &Padstack, args: &Args) -> Result<Option<Padstack>, CommandError> {
    let Some(mode) = args.opt_text("padstack_mode") else { return Ok(None) };
    let mut stack = first.clone();
    stack.mode = PADSTACK_MODES.iter().find(|(key, _)| *key == mode).map(|(_, mode)| *mode).ok_or_else(|| CommandError::argument("padstack_mode", format!("{mode} is not a padstack mode")))?;
    for pair in args.opt_text("layer_diameters").unwrap_or_default().split(',').filter(|pair| !pair.is_empty()) {
        let invalid = || CommandError::argument("layer_diameters", format!("{pair} is not layer=diameter"));
        let (layer, diameter) = pair.split_once('=').ok_or_else(invalid)?;
        let layer = PcbLayerId::name_to_layer(layer).ok_or_else(invalid)?;
        let diameter = diameter.parse::<i32>().map_err(|_| invalid())?.max(0);
        stack.copper_props.entry(layer).or_default().shape.size = V2 { x: diameter, y: diameter };
    }
    Ok(Some(stack))
}

fn set_via(commit: &mut Commit, id: Kiid, args: &Args, first: Option<&Padstack>) -> Result<(), CommandError> {
    let edit_layer = layer_of(args, "edit_layer")?.unwrap_or(F_CU);
    let original_size = commit.design().pcb().tracks.iter().find_map(|track| match track {
        BoardTrack::Via(via) if via.uuid == id => Some(via.padstack.copper_layer(edit_layer).shape.size),
        _ => None,
    });
    let replaced = first.map(|first| dialog_padstack(first, args)).transpose()?.flatten();
    if let Some(stack) = replaced {
        commit.modify(DocId::Board, id, |slot| {
            if let Item::Board(BoardItem::Track(BoardTrack::Via(via))) = slot {
                via.padstack = stack.into();
            }
        })?;
    }
    for (name, property) in &VIA_LENGTHS {
        if let Some(value) = args.opt_int(name) {
            set_item_property(commit, id, None, property, &json!(value))?;
        }
    }
    if let Some(not_free) = args.opt_bool("not_free") {
        set_item_property(commit, id, None, "Automatically Update Net", &json!(not_free))?;
    }
    if let Some(diameter) = args.opt_int("diameter").map(|nm| nm as i32)
        && original_size.is_some_and(|size| size.x != diameter || size.y != diameter)
    {
        commit.modify(DocId::Board, id, |slot| {
            if let Item::Board(BoardItem::Track(BoardTrack::Via(via))) = slot {
                via.padstack.set_size(V2 { x: diameter, y: diameter }, edit_layer);
            }
        })?;
    }
    let mut set = |property: &str, value: Value| set_item_property(commit, id, None, property, &value);
    if let Some(mode) = named(args, "backdrill", &[("none", 0), ("bottom", 1), ("top", 2), ("both", 3)]) {
        set("Backdrill Mode", json!(mode))?;
    }
    for (side, label) in [("top", "Top"), ("bottom", "Bottom")] {
        if let Some(size) = args.opt_int(&format!("{side}_backdrill_size")) {
            set(&format!("{label} Backdrill Size"), json!(size))?;
        }
        if let Some(layer) = args.opt_text(&format!("{side}_backdrill_layer")) {
            set(&format!("{label} Backdrill Must-Cut"), json!(layer))?;
        }
    }
    for (side, label) in [("top", "Front"), ("bottom", "Back")] {
        if let Some(mode) = named(args, &format!("{side}_post_machining"), &POST_MACHINING) {
            set(&format!("{label} Post-machining"), json!(mode))?;
        }
        if let Some(size) = args.opt_int(&format!("{side}_post_machining_size")) {
            set(&format!("{label} Post-machining Size"), json!(size))?;
        }
        if let Some(depth) = args.opt_int(&format!("{side}_post_machining_depth")) {
            set(&format!("{label} Post-machining Depth"), json!(depth))?;
        }
        if let Some(angle) = args.opt_number(&format!("{side}_post_machining_angle")) {
            set(&format!("{label} Post-machining Angle"), json!((angle * 10.0).round() as i32))?;
        }
    }
    if let Some(via_type) = named(args, "via_type", &VIA_TYPES) {
        set("Via Type", json!(via_type))?;
    }
    for (name, property) in [("start_layer", "Layer Top"), ("end_layer", "Layer Bottom")] {
        if let Some(layer) = args.opt_text(name) {
            set(property, json!(layer))?;
        }
    }
    if let Some(mode) = args.opt_text("annular_rings").and_then(|choice| RINGS.iter().position(|key| *key == choice)) {
        let mode = [UnconnectedLayerMode::KeepAll, UnconnectedLayerMode::RemoveExceptStartAndEnd, UnconnectedLayerMode::RemoveAll, UnconnectedLayerMode::StartEndOnly][mode];
        commit.modify(DocId::Board, id, |slot| {
            if let Item::Board(BoardItem::Track(BoardTrack::Via(via))) = slot {
                via.padstack.unconnected_layer_mode = mode;
            }
        })?;
    }
    let mut set = |property: &str, value: Value| set_item_property(commit, id, None, property, &value);
    if let Some(drill) = args.opt_int("drill") {
        set("Hole", json!(drill))?;
    }
    if let Some(on) = args.opt_bool("teardrops") {
        set("Enable Teardrops", json!(on))?;
    }
    if let Some(on) = args.opt_bool("teardrop_allow_two_tracks") {
        set("Allow Teardrops To Span Two Tracks", json!(on))?;
    }
    for (name, property) in [("teardrop_max_length", "Max Length"), ("teardrop_max_width", "Max Width")] {
        if let Some(value) = args.opt_int(name) {
            set(property, json!(value))?;
        }
    }
    for (name, property) in [("teardrop_length_percent", "Best Length Ratio"), ("teardrop_width_percent", "Best Width Ratio"), ("teardrop_width_to_size_filter_percent", "Max Width Ratio")] {
        if let Some(value) = args.opt_number(name) {
            set(property, json!(value / 100.0))?;
        }
    }
    if let Some(on) = args.opt_bool("teardrop_curved_edges") {
        set("Curved Teardrops", json!(on))?;
    }
    if let Some(preset) = args.opt_text("protection") {
        commit.modify(DocId::Board, id, |slot| {
            if let Item::Board(BoardItem::Track(BoardTrack::Via(via))) = slot {
                via_protection::set_via_configuration(via, preset);
            }
        })?;
    }
    Ok(())
}

fn set_track(commit: &mut Commit, id: Kiid, args: &Args) -> Result<(), CommandError> {
    for (name, property) in TRACK_LENGTHS {
        if let Some(value) = args.opt_int(name) {
            set_item_property(commit, id, None, property, &json!(value))?;
        }
    }
    if let Some(layer) = args.opt_text("layer") {
        set_item_property(commit, id, None, "Layer", &json!(layer))?;
    }
    if let Some(on) = args.opt_bool("solder_mask") {
        set_item_property(commit, id, None, "Soldermask", &json!(on))?;
    }
    if let Some(margin) = args.opt_json("solder_mask_margin") {
        set_item_property(commit, id, None, "Soldermask Margin Override", margin)?;
    }
    Ok(())
}

fn set_track_via_properties(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    commit.record_changes_only();
    let selection = args.opt_ids("selection").unwrap_or_default().to_vec();
    let kinds: Vec<(Kiid, bool)> = selection
        .iter()
        .map(|&id| {
            commit
                .design()
                .pcb()
                .tracks
                .iter()
                .find(|track| track.uuid() == id)
                .map(|track| (id, matches!(track, BoardTrack::Via(_))))
                .ok_or_else(|| CommandError::argument("selection", format!("{id} is not a track or a via of the board")))
        })
        .collect::<Result<_, _>>()?;
    let connected = args.opt_text("net").map(|_| pcb_track_via_net::connected_tracks(commit, &selection));
    let first_via = kinds.iter().find(|(_, is_via)| *is_via).and_then(|(first, _)| {
        commit.design().pcb().tracks.iter().find_map(|track| match track {
            BoardTrack::Via(via) if via.uuid == *first => Some(via.padstack.clone()),
            _ => None,
        })
    });
    for (id, is_via) in kinds {
        if is_via {
            set_via(commit, id, args, first_via.as_deref())?;
        } else {
            set_track(commit, id, args)?;
        }
        if let Some(lock) = args.opt_bool("locked") {
            set_item_property(commit, id, None, "Locked", &json!(lock))?;
        }
    }
    if let (Some(connected), Some(net)) = (connected, args.opt_text("net")) {
        pcb_track_via_net::apply(commit, args, &connected, net)?;
    }
    Ok(())
}
