// Port of KiCad 10.0.8 pcbnew/dialogs/panel_setup_teardrops.cpp, pcbnew/dialogs/panel_setup_tuning_patterns.cpp and
// pcbnew/dialogs/panel_setup_mask_and_paste.cpp (TransferDataFromWindow), with the teardrop_options,
// teardrop_parameters and tuning_pattern_settings parameters of pcbnew/board_design_settings.cpp.

use serde_json::{Map, Value, json};

use crate::pcb::board::Board;
use crate::pcb::design_settings::BoardDesignSettings;
use crate::pcb::units::mm_to_iu;
use crate::project::project_file::ProjectFile;

use super::super::args::{ArgDef, ArgKind, Args};
use super::super::commands::CommandDef;
use super::super::commit::Commit;
use super::super::CommandError;
use super::{DESIGN_SETTINGS, mm};

pub const TEARDROP_TARGETS: [(&str, &str); 3] = [("round", "td_round_shape"), ("rect", "td_rect_shape"), ("track", "td_track_end")];

#[derive(Debug, Clone, Copy, PartialEq)]
struct Teardrop {
    enabled: bool,
    max_length: i64,
    max_width: i64,
    length_ratio: f64,
    width_ratio: f64,
    filter_ratio: f64,
    curved_edges: bool,
    allow_two_tracks: bool,
    on_pads_in_zones: bool,
}

impl Default for Teardrop {
    fn default() -> Teardrop {
        Teardrop {
            enabled: false,
            max_length: 1_000_000,
            max_width: 2_000_000,
            length_ratio: 0.5,
            width_ratio: 1.0,
            filter_ratio: 0.9,
            curved_edges: false,
            allow_two_tracks: true,
            on_pads_in_zones: false,
        }
    }
}

struct Teardrops {
    options: [(&'static str, bool); 5],
    targets: [Teardrop; 3],
}

fn iu_of(value: &Value) -> Option<i64> {
    value.as_f64().map(|mm| i64::from(mm_to_iu(mm)))
}

fn load_teardrops(file: &ProjectFile) -> Teardrops {
    let mut list = Teardrops {
        options: [("td_onvia", true), ("td_onpthpad", true), ("td_onsmdpad", true), ("td_ontrackend", false), ("td_onroundshapesonly", false)],
        targets: [Teardrop::default(); 3],
    };
    let entries = |key: &str| match file.get(&format!("{DESIGN_SETTINGS}.{key}")) {
        Some(Value::Array(entries)) => entries.iter().filter_map(Value::as_object).filter(|entry| !entry.is_empty()).cloned().collect(),
        _ => Vec::new(),
    };
    for entry in entries("teardrop_options") {
        for (key, on) in &mut list.options {
            if let Some(value) = entry.get(*key).and_then(Value::as_bool) {
                *on = value;
            }
        }
        for target in &mut list.targets {
            if let Some(value) = entry.get("td_allow_use_two_tracks").and_then(Value::as_bool) {
                target.allow_two_tracks = value;
            }
            if entry.get("td_curve_segcount").and_then(Value::as_i64).is_some_and(|count| count > 0) {
                target.curved_edges = true;
            }
            if let Some(value) = entry.get("td_on_pad_in_zone").and_then(Value::as_bool) {
                target.on_pads_in_zones = value;
            }
        }
    }
    for entry in entries("teardrop_parameters") {
        let Some(name) = entry.get("td_target_name").and_then(Value::as_str) else { continue };
        let Some(index) = TEARDROP_TARGETS.iter().position(|(_, canonical)| *canonical == name) else { continue };
        let target = &mut list.targets[index];
        if let Some(value) = entry.get("td_enabled").and_then(Value::as_bool) {
            target.enabled = value;
        }
        if let Some(value) = entry.get("td_maxlen").and_then(iu_of) {
            target.max_length = value;
        }
        if let Some(value) = entry.get("td_maxheight").and_then(iu_of) {
            target.max_width = value;
        }
        if let Some(value) = entry.get("td_length_ratio").and_then(Value::as_f64) {
            target.length_ratio = value;
        }
        if let Some(value) = entry.get("td_height_ratio").and_then(Value::as_f64) {
            target.width_ratio = value;
        }
        if entry.get("td_curve_segcount").and_then(Value::as_i64).is_some_and(|count| count > 0) {
            target.curved_edges = true;
        }
        if let Some(value) = entry.get("td_width_to_size_filter_ratio").and_then(Value::as_f64) {
            target.filter_ratio = value;
        }
        if let Some(value) = entry.get("td_allow_use_two_tracks").and_then(Value::as_bool) {
            target.allow_two_tracks = value;
        }
        if let Some(value) = entry.get("td_on_pad_in_zone").and_then(Value::as_bool) {
            target.on_pads_in_zones = value;
        }
    }
    list
}

pub fn read_teardrops(file: &ProjectFile) -> Value {
    let list = load_teardrops(file);
    let mut out = Map::new();
    for ((name, _), target) in TEARDROP_TARGETS.iter().zip(&list.targets) {
        let mut entry = json!({
            "max_length": target.max_length,
            "max_width": target.max_width,
            "length_ratio": target.length_ratio,
            "width_ratio": target.width_ratio,
            "width_to_size_filter_ratio": target.filter_ratio,
            "curved_edges": target.curved_edges,
            "allow_two_tracks": target.allow_two_tracks,
        });
        if *name != "track" {
            entry["prefer_zone_connection"] = json!(!target.on_pads_in_zones);
        }
        out.insert((*name).to_string(), entry);
    }
    Value::Object(out)
}

pub const TEARDROPS: CommandDef = CommandDef {
    name: "teardrops.set",
    effects: &[],
    title: "Set teardrop defaults",
    description: "Sets the default teardrop properties for round pads and vias, rectangular pads, and track-to-track \
                  joints, as the Teardrops page of Board Setup does. Lengths are in nanometres; ratios are fractions \
                  (0.5 is 50%). An absent field keeps its value. The setup query with page teardrops returns them.",
    args: &[
        ArgDef::new("round", ArgKind::Json, "Round shapes: max_length, max_width, length_ratio, width_ratio, width_to_size_filter_ratio, curved_edges, allow_two_tracks, prefer_zone_connection."),
        ArgDef::new("rect", ArgKind::Json, "Rectangular shapes: the fields of round."),
        ArgDef::new("track", ArgKind::Json, "Track-to-track: the fields of round without prefer_zone_connection."),
    ],
    kicad_actions: &[],
    run: teardrops_set,
};

fn field<'a>(given: &'a Map<String, Value>, key: &str) -> Option<&'a Value> {
    given.get(key).filter(|value| !value.is_null())
}

fn number(given: &Map<String, Value>, arg: &str, key: &str) -> Result<Option<f64>, CommandError> {
    field(given, key).map(|value| value.as_f64().ok_or_else(|| CommandError::argument(arg, format!("{key} is a number")))).transpose()
}

fn length(given: &Map<String, Value>, arg: &str, key: &str) -> Result<Option<i64>, CommandError> {
    field(given, key).map(|value| value.as_i64().ok_or_else(|| CommandError::argument(arg, format!("{key} is an integer in nanometres")))).transpose()
}

fn flag(given: &Map<String, Value>, arg: &str, key: &str) -> Result<Option<bool>, CommandError> {
    field(given, key).map(|value| value.as_bool().ok_or_else(|| CommandError::argument(arg, format!("{key} is true or false")))).transpose()
}

fn object<'a>(args: &'a Args, name: &str) -> Result<Option<&'a Map<String, Value>>, CommandError> {
    match args.opt_json(name) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Object(given)) => Ok(Some(given)),
        Some(_) => Err(CommandError::argument(name, "the value is an object".to_string())),
    }
}

fn teardrops_set(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let mut list = load_teardrops(commit.project_file()?);
    for ((name, _), target) in TEARDROP_TARGETS.iter().zip(&mut list.targets) {
        let Some(given) = object(args, name)? else { continue };
        if let Some(value) = length(given, name, "max_length")? {
            target.max_length = value;
        }
        if let Some(value) = length(given, name, "max_width")? {
            target.max_width = value;
        }
        if let Some(value) = number(given, name, "length_ratio")? {
            target.length_ratio = value;
        }
        if let Some(value) = number(given, name, "width_ratio")? {
            target.width_ratio = value;
        }
        if let Some(value) = number(given, name, "width_to_size_filter_ratio")? {
            target.filter_ratio = value;
        }
        if let Some(value) = flag(given, name, "curved_edges")? {
            target.curved_edges = value;
        }
        if let Some(value) = flag(given, name, "allow_two_tracks")? {
            target.allow_two_tracks = value;
        }
        if *name != "track"
            && let Some(value) = flag(given, name, "prefer_zone_connection")?
        {
            target.on_pads_in_zones = !value;
        }
    }
    commit.edit_project(|file| {
        store_teardrops(file, &list);
        Ok(())
    })
}

fn store_teardrops(file: &mut ProjectFile, list: &Teardrops) {
    let options: Map<String, Value> = list.options.iter().map(|(key, value)| ((*key).to_string(), json!(value))).collect();
    let parameters: Vec<Value> = TEARDROP_TARGETS
        .iter()
        .zip(&list.targets)
        .map(|((_, canonical), target)| {
            json!({
                "td_target_name": canonical,
                "td_enabled": target.enabled,
                "td_maxlen": mm(target.max_length),
                "td_maxheight": mm(target.max_width),
                "td_length_ratio": target.length_ratio,
                "td_height_ratio": target.width_ratio,
                "td_curve_segcount": if target.curved_edges { 1 } else { 0 },
                "td_width_to_size_filter_ratio": target.filter_ratio,
                "td_allow_use_two_tracks": target.allow_two_tracks,
                "td_on_pad_in_zone": target.on_pads_in_zones,
            })
        })
        .collect();
    file.set(&format!("{DESIGN_SETTINGS}.teardrop_options"), json!([options]));
    file.set(&format!("{DESIGN_SETTINGS}.teardrop_parameters"), Value::Array(parameters));
}

pub struct GlobalTargets {
    pub vias: bool,
    pub pth_pads: bool,
    pub smd_pads: bool,
    pub track_to_track: bool,
    pub round_shapes_only: bool,
}

pub fn global_targets(file: &ProjectFile) -> GlobalTargets {
    let [vias, pth_pads, smd_pads, track_to_track, round_shapes_only] = load_teardrops(file).options.map(|(_, on)| on);
    GlobalTargets { vias, pth_pads, smd_pads, track_to_track, round_shapes_only }
}

pub fn set_global_targets(file: &mut ProjectFile, targets: &GlobalTargets, track_enabled: Option<bool>) {
    let mut list = load_teardrops(file);
    list.options = [("td_onvia", targets.vias), ("td_onpthpad", targets.pth_pads), ("td_onsmdpad", targets.smd_pads), ("td_ontrackend", targets.track_to_track), ("td_onroundshapesonly", targets.round_shapes_only)];
    if let Some(enabled) = track_enabled {
        list.targets[2].enabled = enabled;
    }
    store_teardrops(file, &list);
}

pub fn pad_defaults(file: &ProjectFile, round: bool) -> crate::pcb::padstack::Teardrop {
    let target = load_teardrops(file).targets[usize::from(!round)];
    crate::pcb::padstack::Teardrop {
        max_len: target.max_length as i32,
        max_width: target.max_width as i32,
        best_length_ratio: target.length_ratio,
        best_width_ratio: target.width_ratio,
        filter_ratio: target.filter_ratio,
        curved_edges: target.curved_edges,
        enabled: target.enabled,
        allow_two_tracks: target.allow_two_tracks,
        on_pads_in_zones: target.on_pads_in_zones,
    }
}

pub const TUNING_KINDS: [(&str, &str, i64); 3] =
    [("single_track", "single_track_defaults", 600_000), ("diff_pair", "diff_pair_defaults", 1_000_000), ("diff_pair_skew", "diff_pair_skew_defaults", 600_000)];

#[derive(Debug, Clone, Copy, PartialEq)]
struct Meander {
    min_amplitude: i64,
    max_amplitude: i64,
    spacing: i64,
    fillet: bool,
    corner_radius_percentage: i64,
    single_sided: bool,
}

impl Default for Meander {
    fn default() -> Meander {
        Meander { min_amplitude: 200_000, max_amplitude: 1_000_000, spacing: 600_000, fillet: true, corner_radius_percentage: 80, single_sided: false }
    }
}

fn load_tuning(file: &ProjectFile) -> [Meander; 3] {
    let settings = file.get(&format!("{DESIGN_SETTINGS}.tuning_pattern_settings"));
    TUNING_KINDS.map(|(_, key, spacing)| match settings.and_then(|settings| settings.get(key)) {
        None => Meander { spacing, ..Meander::default() },
        Some(entry) => {
            let mut meander = Meander::default();
            if let Some(value) = entry.get("min_amplitude").and_then(iu_of) {
                meander.min_amplitude = value;
            }
            if let Some(value) = entry.get("max_amplitude").and_then(iu_of) {
                meander.max_amplitude = value;
            }
            if let Some(value) = entry.get("spacing").and_then(iu_of) {
                meander.spacing = value;
            }
            if let Some(style) = entry.get("corner_style") {
                meander.fillet = style != &json!(0);
            }
            if let Some(value) = entry.get("corner_radius_percentage").and_then(Value::as_i64) {
                meander.corner_radius_percentage = value;
            }
            if let Some(value) = entry.get("single_sided").and_then(Value::as_bool) {
                meander.single_sided = value;
            }
            meander
        }
    })
}

pub fn read_tuning(file: &ProjectFile) -> Value {
    let kinds = load_tuning(file);
    let out: Map<String, Value> = TUNING_KINDS
        .iter()
        .zip(kinds)
        .map(|((name, _, _), meander)| {
            let entry = json!({
                "min_amplitude": meander.min_amplitude,
                "max_amplitude": meander.max_amplitude,
                "spacing": meander.spacing,
                "corner_style": if meander.fillet { "fillet" } else { "chamfer" },
                "corner_radius_percentage": meander.corner_radius_percentage,
                "single_sided": meander.single_sided,
            });
            ((*name).to_string(), entry)
        })
        .collect();
    Value::Object(out)
}

pub const TUNING_PATTERNS: CommandDef = CommandDef {
    name: "tuning_patterns.set",
    effects: &[],
    title: "Set tuning pattern defaults",
    description: "Sets the default properties of length-tuning patterns for single tracks, differential pairs, and \
                  differential pair skew, as the Length-tuning Patterns page of Board Setup does. Lengths are in \
                  nanometres; corner_style is chamfer or fillet. An absent field keeps its value. The setup query \
                  with page tuning_patterns returns them.",
    args: &[
        ArgDef::new("single_track", ArgKind::Json, "Single track: min_amplitude, max_amplitude, spacing, corner_style, corner_radius_percentage, single_sided."),
        ArgDef::new("diff_pair", ArgKind::Json, "Differential pairs: the fields of single_track."),
        ArgDef::new("diff_pair_skew", ArgKind::Json, "Differential pair skew: the fields of single_track."),
    ],
    kicad_actions: &[],
    run: tuning_patterns_set,
};

fn tuning_patterns_set(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let mut kinds = load_tuning(commit.project_file()?);
    for ((name, _, _), meander) in TUNING_KINDS.iter().zip(&mut kinds) {
        let Some(given) = object(args, name)? else { continue };
        if let Some(value) = length(given, name, "min_amplitude")? {
            meander.min_amplitude = value;
        }
        if let Some(value) = length(given, name, "max_amplitude")? {
            meander.max_amplitude = value;
        }
        if let Some(value) = length(given, name, "spacing")? {
            meander.spacing = value;
        }
        match field(given, "corner_style").map(Value::as_str) {
            None => {}
            Some(Some("chamfer")) => meander.fillet = false,
            Some(Some("fillet")) => meander.fillet = true,
            Some(_) => return Err(CommandError::argument(name, "corner_style is chamfer or fillet".to_string())),
        }
        if let Some(value) = length(given, name, "corner_radius_percentage")? {
            meander.corner_radius_percentage = value;
        }
        if let Some(value) = flag(given, name, "single_sided")? {
            meander.single_sided = value;
        }
    }
    let settings: Map<String, Value> = TUNING_KINDS
        .iter()
        .zip(kinds)
        .map(|((_, key, _), meander)| {
            let entry = json!({
                "min_amplitude": mm(meander.min_amplitude),
                "max_amplitude": mm(meander.max_amplitude),
                "spacing": mm(meander.spacing),
                "corner_style": if meander.fillet { 1 } else { 0 },
                "corner_radius_percentage": meander.corner_radius_percentage,
                "single_sided": meander.single_sided,
            });
            ((*key).to_string(), entry)
        })
        .collect();
    commit.edit_project(|file| {
        file.set(&format!("{DESIGN_SETTINGS}.tuning_pattern_settings"), Value::Object(settings));
        Ok(())
    })
}

pub const STYLE_FLAGS: [(&str, &str); 5] = [
    ("style_fp_fields", "apply_defaults_to_fp_fields"),
    ("style_fp_text", "apply_defaults_to_fp_text"),
    ("style_fp_shapes", "apply_defaults_to_fp_shapes"),
    ("style_fp_dimensions", "apply_defaults_to_fp_dimensions"),
    ("style_fp_barcodes", "apply_defaults_to_fp_barcodes"),
];

pub fn read_formatting(file: &ProjectFile, board: Option<&Board>) -> Value {
    let fallback = Board::default();
    let plot = &board.unwrap_or(&fallback).plot_params;
    let mut out = json!({ "dash_ratio": plot.dashed_line_dash_ratio, "gap_ratio": plot.dashed_line_gap_ratio });
    for (arg, key) in STYLE_FLAGS {
        out[arg] = json!(file.get(&format!("{DESIGN_SETTINGS}.defaults.{key}")).and_then(Value::as_bool).unwrap_or(false));
    }
    out
}

pub const FORMATTING: CommandDef = CommandDef {
    name: "board_formatting.set",
    effects: &[],
    title: "Set board formatting",
    description: "Sets the dash and gap lengths of dashed lines, as ratios of the line width, and whether the board \
                  defaults apply to footprints added to the board, as the Formatting page of Board Setup does. An \
                  absent argument keeps its value. The setup query with page board_formatting returns them.",
    args: &[
        ArgDef::new("dash_ratio", ArgKind::Json, "Dash length as a ratio of the line width."),
        ArgDef::new("gap_ratio", ArgKind::Json, "Gap length as a ratio of the line width."),
        ArgDef::new("style_fp_fields", ArgKind::Bool, "Apply board defaults to footprint fields."),
        ArgDef::new("style_fp_text", ArgKind::Bool, "Apply board defaults to footprint text."),
        ArgDef::new("style_fp_shapes", ArgKind::Bool, "Apply board defaults to non-copper footprint shapes."),
        ArgDef::new("style_fp_dimensions", ArgKind::Bool, "Apply board defaults to footprint dimensions."),
        ArgDef::new("style_fp_barcodes", ArgKind::Bool, "Apply board defaults to footprint barcodes."),
    ],
    kicad_actions: &[],
    run: formatting_set,
};

fn formatting_set(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let ratio = |name: &str| match args.opt_json(name) {
        None | Some(Value::Null) => Ok(None),
        Some(value) => value.as_f64().map(Some).ok_or_else(|| CommandError::argument(name, "the ratio is a number".to_string())),
    };
    let (dash, gap) = (ratio("dash_ratio")?, ratio("gap_ratio")?);
    commit.edit_board_settings(|settings| {
        if let Some(dash) = dash {
            settings.plot.dashed_line_dash_ratio = dash;
        }
        if let Some(gap) = gap {
            settings.plot.dashed_line_gap_ratio = gap;
        }
        Ok(())
    })?;
    let flags: Vec<(&str, bool)> = STYLE_FLAGS.iter().filter_map(|(arg, key)| args.opt_bool(arg).map(|on| (*key, on))).collect();
    if flags.is_empty() {
        return Ok(());
    }
    commit.edit_project(|file| {
        for (key, on) in flags {
            file.set(&format!("{DESIGN_SETTINGS}.defaults.{key}"), json!(on));
        }
        Ok(())
    })
}

pub fn read_mask_paste(file: &ProjectFile, board: Option<&Board>) -> Value {
    let fallback = Board::default();
    let board = board.unwrap_or(&fallback);
    let settings = BoardDesignSettings::load(Some(file), board);
    let design = &board.design;
    json!({
        "solder_mask_expansion": design.solder_mask_expansion,
        "solder_mask_min_width": design.solder_mask_min_width,
        "solder_mask_to_copper_clearance": settings.solder_mask_to_copper_clearance,
        "tent_vias_front": design.tent_vias_front,
        "tent_vias_back": design.tent_vias_back,
        "solder_paste_margin": design.solder_paste_margin,
        "solder_paste_margin_ratio": design.solder_paste_margin_ratio,
        "allow_soldermask_bridges_in_fps": design.allow_soldermask_bridges_in_fps,
    })
}

pub const MASK_PASTE: CommandDef = CommandDef {
    name: "mask_paste.set",
    effects: &[],
    title: "Set solder mask and paste",
    description: "Sets the board's solder mask and paste values, as the Solder Mask/Paste page of Board Setup does. \
                  Lengths are in nanometres; the paste ratio is a fraction (-0.05 is -5%). An absent argument keeps \
                  its value. The setup query with page mask_paste returns them.",
    args: &[
        ArgDef::new("solder_mask_expansion", ArgKind::Integer, "Solder mask expansion."),
        ArgDef::new("solder_mask_min_width", ArgKind::Integer, "Solder mask minimum web width."),
        ArgDef::new("solder_mask_to_copper_clearance", ArgKind::Integer, "Solder mask to copper clearance."),
        ArgDef::new("tent_vias_front", ArgKind::Bool, "Tent vias on the front."),
        ArgDef::new("tent_vias_back", ArgKind::Bool, "Tent vias on the back."),
        ArgDef::new("solder_paste_margin", ArgKind::Integer, "Solder paste clearance: the absolute part."),
        ArgDef::new("solder_paste_margin_ratio", ArgKind::Json, "Solder paste clearance: the part relative to pad size, as a fraction."),
        ArgDef::new("allow_soldermask_bridges_in_fps", ArgKind::Bool, "Allow bridged solder mask apertures between pads within footprints."),
    ],
    kicad_actions: &[],
    run: mask_paste_set,
};

fn mask_paste_set(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let ratio = match args.opt_json("solder_paste_margin_ratio") {
        None | Some(Value::Null) => None,
        Some(value) => Some(value.as_f64().ok_or_else(|| CommandError::argument("solder_paste_margin_ratio", "the ratio is a number".to_string()))?),
    };
    let int = |name: &str| args.opt_int(name).map(|value| value as i32);
    commit.edit_board_settings(|settings| {
        let design = &mut settings.design;
        if let Some(value) = int("solder_mask_expansion") {
            design.solder_mask_expansion = value;
        }
        if let Some(value) = int("solder_mask_min_width") {
            design.solder_mask_min_width = value;
        }
        if let Some(value) = args.opt_bool("tent_vias_front") {
            design.tent_vias_front = value;
        }
        if let Some(value) = args.opt_bool("tent_vias_back") {
            design.tent_vias_back = value;
        }
        if let Some(value) = int("solder_paste_margin") {
            design.solder_paste_margin = value;
        }
        if let Some(value) = ratio {
            design.solder_paste_margin_ratio = value;
        }
        if let Some(value) = args.opt_bool("allow_soldermask_bridges_in_fps") {
            design.allow_soldermask_bridges_in_fps = value;
        }
        Ok(())
    })?;
    if let Some(value) = args.opt_int("solder_mask_to_copper_clearance") {
        commit.edit_project(|file| {
            file.set(&format!("{DESIGN_SETTINGS}.rules.solder_mask_to_copper_clearance"), mm(value));
            Ok(())
        })?;
    }
    Ok(())
}
