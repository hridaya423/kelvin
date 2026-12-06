// Port of KiCad 10.0.8 pcbnew/dialogs/panel_setup_text_and_graphics.cpp (TransferDataFromWindow),
// pcbnew/dialogs/panel_setup_dimensions.cpp and the `defaults` parameters of pcbnew/board_design_settings.cpp.

use serde_json::{Map, Value, json};

use crate::libeval::units::{EdaDataType, EdaUnits, PCB_IU_SCALE};
use crate::project::project_file::ProjectFile;
use crate::properties::units::string_from_value;
use crate::settings::params::{Param, ParamEnum, ParamScaled, Spec};

use super::super::args::{ArgDef, ArgKind, Args};
use super::super::commands::CommandDef;
use super::super::commit::Commit;
use super::super::CommandError;
use super::{DESIGN_SETTINGS, mm};

#[derive(Clone, Copy)]
enum Stored {
    Scaled(i32, i32, i32),
    Flag(bool),
    Choice(i32, i32, i32),
    Raw(i32),
    Real(f64, f64, f64),
}

const fn stroke(default: i32) -> Stored {
    Stored::Scaled(default, 1, 100_000_000)
}

const fn size(default: i32) -> Stored {
    Stored::Scaled(default, 1_000, 250_000_000)
}

const PARAMS: [(&str, &str, Stored); 51] = [
    ("silk_line_width", "silk_line_width", stroke(100_000)),
    ("silk_text_size_v", "silk_text_size_v", size(1_000_000)),
    ("silk_text_size_h", "silk_text_size_h", size(1_000_000)),
    ("silk_text_thickness", "silk_text_thickness", stroke(100_000)),
    ("silk_text_italic", "silk_text_italic", Stored::Flag(false)),
    ("silk_text_upright", "silk_text_upright", Stored::Flag(true)),
    ("copper_line_width", "copper_line_width", stroke(200_000)),
    ("copper_text_size_v", "copper_text_size_v", size(1_500_000)),
    ("copper_text_size_h", "copper_text_size_h", size(1_500_000)),
    ("copper_text_thickness", "copper_text_thickness", stroke(300_000)),
    ("copper_text_italic", "copper_text_italic", Stored::Flag(false)),
    ("copper_text_upright", "copper_text_upright", Stored::Flag(true)),
    ("board_outline_line_width", "board_outline_line_width", stroke(50_000)),
    ("courtyard_line_width", "courtyard_line_width", stroke(50_000)),
    ("fab_line_width", "fab_line_width", stroke(100_000)),
    ("fab_text_size_v", "fab_text_size_v", size(1_000_000)),
    ("fab_text_size_h", "fab_text_size_h", size(1_000_000)),
    ("fab_text_thickness", "fab_text_thickness", stroke(150_000)),
    ("fab_text_italic", "fab_text_italic", Stored::Flag(false)),
    ("fab_text_upright", "fab_text_upright", Stored::Flag(true)),
    ("other_line_width", "other_line_width", stroke(100_000)),
    ("other_text_size_v", "other_text_size_v", size(1_000_000)),
    ("other_text_size_h", "other_text_size_h", size(1_000_000)),
    ("other_text_thickness", "other_text_thickness", stroke(150_000)),
    ("other_text_italic", "other_text_italic", Stored::Flag(false)),
    ("other_text_upright", "other_text_upright", Stored::Flag(true)),
    ("dimension_units", "dimension_units", Stored::Choice(3, 0, 3)),
    ("dimension_precision", "dimension_precision", Stored::Choice(4, 0, 9)),
    ("dimension_units_format", "dimensions.units_format", Stored::Choice(0, 0, 2)),
    ("dimension_suppress_zeroes", "dimensions.suppress_zeroes", Stored::Flag(true)),
    ("dimension_text_position", "dimensions.text_position", Stored::Choice(0, 0, 1)),
    ("dimension_keep_text_aligned", "dimensions.keep_text_aligned", Stored::Flag(true)),
    ("dimension_arrow_length", "dimensions.arrow_length", Stored::Raw(1_270_000)),
    ("dimension_extension_offset", "dimensions.extension_offset", Stored::Raw(500_000)),
    ("zone_fill_mode", "zones.fill_mode", Stored::Choice(0, 0, 1)),
    ("zone_min_clearance", "zones.min_clearance", Stored::Scaled(500_000, 0, 25_000_000)),
    ("zone_min_thickness", "zones.min_thickness", Stored::Scaled(250_000, 25_000, 25_000_000)),
    ("zone_hatch_thickness", "zones.hatch_thickness", Stored::Scaled(1_000_000, 0, 25_000_000)),
    ("zone_hatch_gap", "zones.hatch_gap", Stored::Scaled(1_500_000, 0, 25_000_000)),
    ("zone_hatch_orientation", "zones.hatch_orientation", Stored::Real(0.0, -180.0, 180.0)),
    ("zone_hatch_smoothing_level", "zones.hatch_smoothing_level", Stored::Choice(0, 0, 2)),
    ("zone_hatch_smoothing_value", "zones.hatch_smoothing_value", Stored::Real(0.1, 0.0, 1.0)),
    ("zone_thermal_relief_gap", "zones.thermal_relief_gap", Stored::Scaled(500_000, 0, 25_000_000)),
    ("zone_thermal_relief_spoke_width", "zones.thermal_relief_spoke_width", Stored::Scaled(500_000, 0, 25_000_000)),
    ("zone_pad_connection", "zones.pad_connection", Stored::Choice(1, 0, 3)),
    ("zone_corner_smoothing", "zones.corner_smoothing", Stored::Choice(0, 0, 2)),
    ("zone_corner_radius", "zones.corner_radius", Stored::Scaled(0, 0, 100_000_000)),
    ("zone_remove_islands", "zones.remove_islands", Stored::Choice(0, 0, 2)),
    ("zone_min_island_area", "zones.min_island_area", Stored::Real(10.0, 0.0, 1_000_000.0)),
    ("zone_border_display_style", "zones.border_display_style", Stored::Choice(2, 0, 3)),
    ("zone_border_hatch_pitch", "zones.border_hatch_pitch", Stored::Scaled(500_000, 100_000, 2_000_000)),
];

pub const LAYER_CLASSES: [(&str, &str, bool); 6] = [
    ("Silk Layers", "silk", true),
    ("Copper Layers", "copper", true),
    ("Edge Cuts", "board_outline", false),
    ("Courtyards", "courtyard", false),
    ("Fab Layers", "fab", true),
    ("Other Layers", "other", true),
];

pub const LINE_WIDTH_RANGE: (i64, i64) = (5_000, 100_000_000);
pub const TEXT_SIZE_RANGE: (i64, i64) = (1_000, 250_000_000);

pub fn read_defaults(file: &ProjectFile) -> Value {
    let settings = file.get(DESIGN_SETTINGS).cloned().unwrap_or(Value::Null);
    let mut out = Map::new();
    for (arg, key, stored) in PARAMS {
        let path = format!("defaults.{key}");
        let value = match stored {
            Stored::Scaled(default, min, max) => {
                let mut value = default;
                ParamScaled::new(path, default, 1e-6).limits(min, max).load(&mut value, &settings, true);
                json!(value)
            }
            Stored::Flag(default) => {
                let mut value = default;
                Param::new(path, default).load(&mut value, &settings, true);
                json!(value)
            }
            Stored::Choice(default, min, max) => {
                let mut value = default;
                ParamEnum::new(path, default, min, max).load(&mut value, &settings, true);
                json!(value)
            }
            Stored::Raw(default) => {
                let mut value = default;
                Param::new(path, default).load(&mut value, &settings, true);
                json!(value)
            }
            Stored::Real(default, min, max) => {
                let mut value = default;
                Param::new(path, default).limits(min, max).load(&mut value, &settings, true);
                json!(value)
            }
        };
        out.insert(arg.to_owned(), value);
    }
    Value::Object(out)
}

pub fn check_layer_class(label: &str, line: i64, text: Option<(i64, i64, i64)>, units: EdaUnits) -> Result<(), String> {
    let shown = |iu: i64| string_from_value(&PCB_IU_SCALE, units, iu as f64, true, EdaDataType::Distance);
    let (min_width, max_width) = LINE_WIDTH_RANGE;
    let mut errors = Vec::new();
    if line < min_width || line > max_width {
        errors.push(format!("{label}: Incorrect line width.\nIt must be between {} and {}", shown(min_width), shown(max_width)));
    }
    if let Some((width, height, thickness)) = text {
        let (min_size, max_size) = TEXT_SIZE_RANGE;
        let max_thickness = max_width.min(width.min(height) / 4);
        if width < min_size || height < min_size || width > max_size || height > max_size {
            errors.push(format!("{label}: Text size is incorrect.\nSize must be between {} and {}", shown(min_size), shown(max_size)));
        } else if thickness > max_thickness {
            errors.push(format!("{label}: Text thickness is too large.\nIt will be truncated to {}", shown(max_thickness)));
        } else if thickness < min_width {
            errors.push(format!("{label}: Text thickness is too small.\nIt will be truncated to {}", shown(min_width)));
        }
    }
    if errors.is_empty() { Ok(()) } else { Err(errors.join("\n\n")) }
}

pub const DEFAULTS: CommandDef = CommandDef {
    name: "board_defaults.set",
    effects: &[],
    title: "Set board defaults",
    description: "Sets the default properties of new graphics, text and dimensions, as the Defaults page of Board \
                  Setup does. Per layer class (silk, copper, fab, other) the line width, text width (text_size_h), \
                  text height (text_size_v), text thickness, italic and keep-upright flags; the line width of \
                  board_outline and courtyard; and the dimension units (0 inches, 1 mils, 2 millimetres, 3 automatic), \
                  precision (0 to 5 digits), units format (0 1234, 1 1234 mm, 2 1234 (mm)), zero suppression, text \
                  position (0 outside, 1 inline), text alignment, arrow length and extension offset. Lengths are in \
                  nanometres. An absent argument keeps its value. The setup query with page board_defaults returns them.",
    args: &[
        ArgDef::new("silk_line_width", ArgKind::Integer, "Silk layers: line thickness."),
        ArgDef::new("silk_text_size_v", ArgKind::Integer, "Silk layers: text height."),
        ArgDef::new("silk_text_size_h", ArgKind::Integer, "Silk layers: text width."),
        ArgDef::new("silk_text_thickness", ArgKind::Integer, "Silk layers: text thickness."),
        ArgDef::new("silk_text_italic", ArgKind::Bool, "Silk layers: italic text."),
        ArgDef::new("silk_text_upright", ArgKind::Bool, "Silk layers: keep text upright."),
        ArgDef::new("copper_line_width", ArgKind::Integer, "Copper layers: line thickness."),
        ArgDef::new("copper_text_size_v", ArgKind::Integer, "Copper layers: text height."),
        ArgDef::new("copper_text_size_h", ArgKind::Integer, "Copper layers: text width."),
        ArgDef::new("copper_text_thickness", ArgKind::Integer, "Copper layers: text thickness."),
        ArgDef::new("copper_text_italic", ArgKind::Bool, "Copper layers: italic text."),
        ArgDef::new("copper_text_upright", ArgKind::Bool, "Copper layers: keep text upright."),
        ArgDef::new("board_outline_line_width", ArgKind::Integer, "Edge cuts: line thickness."),
        ArgDef::new("courtyard_line_width", ArgKind::Integer, "Courtyards: line thickness."),
        ArgDef::new("fab_line_width", ArgKind::Integer, "Fab layers: line thickness."),
        ArgDef::new("fab_text_size_v", ArgKind::Integer, "Fab layers: text height."),
        ArgDef::new("fab_text_size_h", ArgKind::Integer, "Fab layers: text width."),
        ArgDef::new("fab_text_thickness", ArgKind::Integer, "Fab layers: text thickness."),
        ArgDef::new("fab_text_italic", ArgKind::Bool, "Fab layers: italic text."),
        ArgDef::new("fab_text_upright", ArgKind::Bool, "Fab layers: keep text upright."),
        ArgDef::new("other_line_width", ArgKind::Integer, "Other layers: line thickness."),
        ArgDef::new("other_text_size_v", ArgKind::Integer, "Other layers: text height."),
        ArgDef::new("other_text_size_h", ArgKind::Integer, "Other layers: text width."),
        ArgDef::new("other_text_thickness", ArgKind::Integer, "Other layers: text thickness."),
        ArgDef::new("other_text_italic", ArgKind::Bool, "Other layers: italic text."),
        ArgDef::new("other_text_upright", ArgKind::Bool, "Other layers: keep text upright."),
        ArgDef::new("dimension_units", ArgKind::Integer, "Dimension units: 0 inches, 1 mils, 2 millimetres, 3 automatic."),
        ArgDef::new("dimension_precision", ArgKind::Integer, "Dimension precision: the number of digits, 0 to 5."),
        ArgDef::new("dimension_units_format", ArgKind::Integer, "Dimension units format: 0 1234, 1 1234 mm, 2 1234 (mm)."),
        ArgDef::new("dimension_suppress_zeroes", ArgKind::Bool, "Suppress trailing zeroes in dimension text."),
        ArgDef::new("dimension_text_position", ArgKind::Integer, "Dimension text position: 0 outside, 1 inline."),
        ArgDef::new("dimension_keep_text_aligned", ArgKind::Bool, "Keep dimension text aligned with the dimension line."),
        ArgDef::new("dimension_arrow_length", ArgKind::Integer, "Dimension arrow length."),
        ArgDef::new("dimension_extension_offset", ArgKind::Integer, "Dimension extension line offset."),
        ArgDef::new("zone_fill_mode", ArgKind::Integer, "Default zones: fill mode, 0 solid, 1 hatched."),
        ArgDef::new("zone_min_clearance", ArgKind::Integer, "Default zones: clearance."),
        ArgDef::new("zone_min_thickness", ArgKind::Integer, "Default zones: minimum width."),
        ArgDef::new("zone_hatch_thickness", ArgKind::Integer, "Default zones: hatch line width."),
        ArgDef::new("zone_hatch_gap", ArgKind::Integer, "Default zones: hatch gap."),
        ArgDef::new("zone_hatch_orientation", ArgKind::Number, "Default zones: hatch orientation in degrees."),
        ArgDef::new("zone_hatch_smoothing_level", ArgKind::Integer, "Default zones: hatch smoothing effort, 0 none, 1 chamfer, 2 round corners."),
        ArgDef::new("zone_hatch_smoothing_value", ArgKind::Number, "Default zones: hatch smoothing value, 0 to 1."),
        ArgDef::new("zone_thermal_relief_gap", ArgKind::Integer, "Default zones: thermal relief gap."),
        ArgDef::new("zone_thermal_relief_spoke_width", ArgKind::Integer, "Default zones: thermal relief spoke width."),
        ArgDef::new("zone_pad_connection", ArgKind::Integer, "Default zones: pad connection, 0 none, 1 thermal relief, 2 solid, 3 thermal relief for through-hole pads."),
        ArgDef::new("zone_corner_smoothing", ArgKind::Integer, "Default zones: corner smoothing, 0 none, 1 chamfer, 2 fillet."),
        ArgDef::new("zone_corner_radius", ArgKind::Integer, "Default zones: corner smoothing radius."),
        ArgDef::new("zone_remove_islands", ArgKind::Integer, "Default zones: islands, 0 always remove, 1 never remove, 2 below the area limit."),
        ArgDef::new("zone_min_island_area", ArgKind::Number, "Default zones: the island area limit in square millimetres."),
        ArgDef::new("zone_border_display_style", ArgKind::Integer, "Default zones: outline display, 0 none, 1 diagonal full, 2 diagonal edge."),
        ArgDef::new("zone_border_hatch_pitch", ArgKind::Integer, "Default zones: outline hatch pitch."),
    ],
    kicad_actions: &[],
    run: defaults_set,
};

fn defaults_set(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let current = read_defaults(commit.project_file()?);
    let int = |arg: &str| args.opt_int(arg).or_else(|| current[arg].as_i64()).unwrap_or(0);
    for (label, prefix, text) in LAYER_CLASSES {
        let field = |suffix: &str| format!("{prefix}_{suffix}");
        let touched = PARAMS.iter().any(|&(arg, _, stored)| {
            arg.starts_with(prefix)
                && match stored {
                    Stored::Flag(_) => args.opt_bool(arg).is_some(),
                    Stored::Scaled(..) | Stored::Choice(..) | Stored::Raw(_) => args.opt_int(arg).is_some(),
                    Stored::Real(..) => args.opt_number(arg).is_some(),
                }
        });
        if !touched {
            continue;
        }
        let sizes = text.then(|| (int(&field("text_size_h")), int(&field("text_size_v")), int(&field("text_thickness"))));
        check_layer_class(label, int(&field("line_width")), sizes, EdaUnits::Mm).map_err(CommandError::Refused)?;
    }
    for (arg, _, stored) in PARAMS {
        if let Stored::Choice(_, min, max) = stored
            && let Some(value) = args.opt_int(arg)
            && (value < i64::from(min) || value > i64::from(max))
        {
            return Err(CommandError::argument(arg, format!("the value is between {min} and {max}")));
        }
    }
    for (arg, _, stored) in PARAMS {
        if let Stored::Scaled(_, min, max) = stored
            && arg.starts_with("zone_")
            && let Some(value) = args.opt_int(arg)
            && (value < i64::from(min) || value > i64::from(max))
        {
            return Err(CommandError::argument(arg, format!("the value is between {min} and {max} nanometres")));
        }
    }
    let changes: Vec<(String, Value)> = PARAMS
        .iter()
        .filter_map(|&(arg, key, stored)| {
            let (value, same) = match stored {
                Stored::Scaled(..) => (mm(args.opt_int(arg)?), args.opt_int(arg) == current[arg].as_i64()),
                Stored::Flag(_) => (json!(args.opt_bool(arg)?), args.opt_bool(arg) == current[arg].as_bool()),
                Stored::Choice(..) | Stored::Raw(_) => (json!(args.opt_int(arg)?), args.opt_int(arg) == current[arg].as_i64()),
                Stored::Real(..) => (json!(args.opt_number(arg)?), args.opt_number(arg) == current[arg].as_f64()),
            };
            (!same).then(|| (format!("{DESIGN_SETTINGS}.defaults.{key}"), value))
        })
        .collect();
    if changes.is_empty() {
        return Ok(());
    }
    commit.edit_project(|file| {
        for (path, value) in changes {
            file.set(&path, value);
        }
        Ok(())
    })
}
