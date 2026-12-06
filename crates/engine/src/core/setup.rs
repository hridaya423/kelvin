// Port of KiCad 10.0.8 common/dialogs/panel_text_variables.cpp, common/dialogs/panel_setup_severities.cpp,
// pcbnew/dialogs/panel_setup_constraints.cpp and pcbnew/dialogs/panel_setup_tracks_and_vias.cpp (TransferDataFromWindow
// and the checks of each), with the writers of pcbnew/board_design_settings.cpp and eeschema/erc/erc_settings.cpp.

mod board_rules;
mod component_classes;
mod defaults;
mod enabled_layers;
mod hatch;
mod layers;
use crate::core::ReadScope;
pub use layers::{RemovedItem, items_on_removed_layers};
pub(super) mod net_classes;
mod plot_settings;
mod bom_presets;
mod net_color;
mod viewports_3d;
mod layer_presets;
mod viewports_2d;
mod buses;
mod field_names;
pub(crate) mod pin_map;
mod rules;
mod sch_annotation;
mod sch_formatting;
mod stackup;
pub(crate) mod tuning;

use std::collections::BTreeMap;
use std::path::Path;

use serde_json::{Map, Value, json};

use crate::libeval::units::{EdaDataType, EdaUnits, PCB_IU_SCALE, from_user_unit};
use crate::pcb::board::Board;
use crate::pcb::design_settings::BoardDesignSettings;
use crate::pcb::drc::code::DrcCode;
use crate::pcb::units::mm_to_iu;
use crate::project::project_file::ProjectFile;
use crate::properties::units::string_from_value;
use crate::sch::erc::item::{ErcCode, RPT_SEVERITY_IGNORE};
use crate::sch::erc::settings::ErcSettings;

use super::args::{ArgDef, ArgKind, Args};
use super::commands::CommandDef;
use super::commit::Commit;
use super::queries::QueryDef;
use super::{CommandError, Engine};

pub use board_rules::{global_targets, pad_defaults, set_global_targets, GlobalTargets, FORMATTING, MASK_PASTE, STYLE_FLAGS, TEARDROPS, TEARDROP_TARGETS, TUNING_KINDS, TUNING_PATTERNS};
pub use component_classes::COMPONENT_CLASSES;
pub use enabled_layers::SET_ENABLED_LAYERS;
pub use defaults::{DEFAULTS, LAYER_CLASSES, LINE_WIDTH_RANGE, TEXT_SIZE_RANGE, check_layer_class};
pub use hatch::HATCH_OFFSETS;
pub use layers::LAYERS;
pub use stackup::{EDGE_CONNECTORS, FINISH, FINISHES, REPORT, STACKUP};
pub use tuning::{CALCULATE as TUNING_CALCULATE, TUNING_PROFILES};
pub use rules::{CHECK_RULES, CUSTOM_RULES};
pub use field_names::FIELD_NAME_TEMPLATES;
pub use bom_presets::BOM_PRESETS;
pub use net_color::NET_COLOR;
pub use viewports_3d::VIEWPORTS_3D;
pub use layer_presets::LAYER_PRESETS;
pub use viewports_2d::VIEWPORTS_2D;
pub use buses::{BUS_ALIASES_SET, check_bus_aliases};
pub use pin_map::PIN_MAP_SET;
pub use plot_settings::{LAST_PLOT_PATH, PLOT_SETTINGS};
pub use sch_annotation::{SCHEMATIC_ANNOTATION, UNIT_NOTATIONS};
pub use sch_formatting::{CURRENT_RANGES, HOP_OVER_SIZES, JUNCTION_SIZES, SCHEMATIC_FORMATTING, VOLTAGE_RANGES};
pub use net_classes::{LINE_STYLES, NetClassRow, check_net_classes};

const DESIGN_SETTINGS: &str = "board.design_settings";
const GEOMETRY_MIN_SIZE: i64 = 1000;
const ERROR_SIZE_MM: (f64, f64) = (0.001, 0.1);

pub const TEXT_VARIABLES: CommandDef = CommandDef {
    name: "text_variables.set",
    effects: &[],
    title: "Set text variables",
    description: "Replaces the project's text variables, as the Text Variables page of Board Setup and Schematic Setup \
                  does. The setup query with page text_variables returns them.",
    args: &[
        ArgDef::new("variables", ArgKind::Json, "An object of variable name to value text.").required(),
        ArgDef::new("validate", ArgKind::Bool, "Refuse an empty name or a name with a character that the page refuses. The IPC API turns this off.").default("true"),
    ],
    kicad_actions: &[],
    run: text_variables_set,
};

pub const NETCLASS_ASSIGN: CommandDef = CommandDef {
    name: "netclass.assign",
    effects: &[],
    title: "Assign net class",
    description: "Assigns a net class to net name patterns, as the Assign Netclass dialog of the schematic editor does                   (NET_SETTINGS::SetNetclassPatternAssignment): a bus vector or bus group pattern becomes one pattern                   for each member, and a pattern already assigned to that class is not added again.",
    args: &[
        ArgDef::new("patterns", ArgKind::Texts, "The net name patterns.").required(),
        ArgDef::new("netclass", ArgKind::Text, "The name of a net class of the project.").required(),
    ],
    kicad_actions: &["eeschema.InteractiveEdit.assignNetclass", "pcbnew.EditorControl.assignNetclass"],
    run: net_classes::netclass_assign,
};

pub const NET_CLASSES: CommandDef = CommandDef {
    name: "net_classes.set",
    effects: &[],
    title: "Set net classes",
    description: "Replaces the project's net classes and pattern assignments, as the Net Classes page of Board Setup \
                  and Schematic Setup does. The class named Default is the default class; the order of the others \
                  is their priority. Lengths are in nanometres; an absent or null value leaves the class without it. \
                  The setup query with page net_classes returns them in this form.",
    args: &[
        ArgDef::new(
            "classes",
            ArgKind::Json,
            "The classes: objects with name, clearance, track_width, via_diameter, via_drill, microvia_diameter, \
             microvia_drill, diff_pair_width, diff_pair_gap, tuning_profile, pcb_color, wire_width, bus_width, \
             schematic_color, line_style (0 solid, 1 dashed, 2 dotted, 3 dash-dot, 4 dash-dot-dot, or null).",
        )
        .required(),
        ArgDef::new("patterns", ArgKind::Json, "The pattern assignments: objects with pattern and netclass.").default("[]"),
    ],
    kicad_actions: &[],
    run: net_classes::net_classes_set,
};

pub const NET_CLASSES_MERGE: CommandDef = CommandDef {
    name: "net_classes.merge",
    effects: &[],
    title: "Merge net classes",
    description: "Sets the given values of net classes of the project, as the IPC API command SetNetClasses does: a class                   that the project lacks is made, a value that an entry omits stays as it is, and with replace the classes                   other than Default are removed first. Lengths of the board are in nanometres, wire_width and bus_width                   are in schematic units (100 nm), colours are CSS texts. The priority of an entry that has none is 0.",
    args: &[
        ArgDef::new(
            "classes",
            ArgKind::Json,
            "The entries: objects with name, priority, clearance, track_width, diff_pair_width, diff_pair_gap,              diff_pair_via_gap, via_diameter, via_drill, tuning_profile, pcb_color, wire_width, bus_width, schematic_color.",
        )
        .required(),
        ArgDef::new("replace", ArgKind::Bool, "Remove the classes other than Default first."),
    ],
    kicad_actions: &[],
    run: net_classes::net_classes_merge,
};

pub const BOARD_SEVERITIES: CommandDef = CommandDef {
    name: "drc_severities.set",
    effects: &[],
    title: "Set DRC severities",
    description: "Sets the severity of design rule violations, as the Violation Severity page of Board Setup does. \
                  The setup query with page board_severities lists every rule with its key and severity.",
    args: &[ArgDef::new("severities", ArgKind::Json, "An object of rule key to error, warning, or ignore.").required()],
    kicad_actions: &[],
    run: board_severities_set,
};

pub const SCHEMATIC_SEVERITIES: CommandDef = CommandDef {
    name: "erc_severities.set",
    effects: &[],
    title: "Set ERC severities",
    description: "Sets the severity of electrical rule violations, as the Violation Severity page of Schematic Setup \
                  does. The setup query with page schematic_severities lists every rule with its key and severity.",
    args: &[ArgDef::new("severities", ArgKind::Json, "An object of rule key to error, warning, or ignore.").required()],
    kicad_actions: &[],
    run: schematic_severities_set,
};

pub struct Constraint {
    pub key: &'static str,
    pub label: &'static str,
    pub help: &'static str,
    pub kind: ConstraintKind,
    pub range: Option<(f64, f64, EdaUnits)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConstraintKind {
    Length,
    Count,
    Flag,
}

pub struct ConstraintGroup {
    pub title: &'static str,
    pub fields: &'static [Constraint],
}

const fn length(key: &'static str, label: &'static str, help: &'static str, range: Option<(f64, f64, EdaUnits)>) -> Constraint {
    Constraint { key, label, help, kind: ConstraintKind::Length, range }
}

const INCHES: Option<(f64, f64, EdaUnits)> = Some((0.0, 10.0, EdaUnits::Inch));

pub static CONSTRAINTS: &[ConstraintGroup] = &[
    ConstraintGroup {
        title: "Copper",
        fields: &[
            length("rules.min_clearance", "Minimum clearance:", "The minimum clearance between copper items which do not belong to the same net. If set, this can only be reduced by custom rules.", INCHES),
            length("rules.min_track_width", "Minimum track width:", "The minimum track width. If set, this can only be reduced by custom rules.", INCHES),
            length("rules.min_connection", "Minimum connection width:", "The minimum copper width of connected copper items.", INCHES),
            length("rules.min_via_annular_width", "Minimum annular width:", "The minimum annular ring width. If set, this can only be reduced by custom rules.", INCHES),
            length("rules.min_via_diameter", "Minimum via diameter:", "The minimum via diameter. If set, this can only be reduced by custom rules.", INCHES),
            length("rules.min_hole_clearance", "Copper to hole clearance:", "The minimum clearance between a hole and an unassociated copper item. If set, this can only be reduced by custom rules.", INCHES),
            length("rules.min_copper_edge_clearance", "Copper to edge clearance:", "The minimum clearance between the board edge and any copper item. If set, this can only be reduced by custom rules.", INCHES),
            length("rules.min_groove_width", "Minimum groove for creepage:", "The minimum slot width from DRC creepage checks", INCHES),
        ],
    },
    ConstraintGroup {
        title: "Holes",
        fields: &[
            length("rules.min_through_hole_diameter", "Minimum drill size:", "The minimum drill size. If set, this can only be reduced by custom rules.", Some((2.0, 1000.0, EdaUnits::Mils))),
            length("rules.min_hole_to_hole", "Hole to hole clearance:", "The minimum clearance between two drilled holes. If set, this can only be reduced by custom rules. (Note: does not apply to milled holes.)", INCHES),
        ],
    },
    ConstraintGroup {
        title: "uVias",
        fields: &[
            length("rules.min_microvia_diameter", "Minimum uVia diameter:", "The minimum diameter for micro-vias. If set, this can only be reduced by custom rules.", None),
            length("rules.min_microvia_drill", "Minimum uVia hole:", "The minimum micro-via hole size. If set, this can only be reduced by custom rules.", None),
        ],
    },
    ConstraintGroup {
        title: "Silk",
        fields: &[
            length("rules.min_silk_clearance", "Minimum item clearance:", "Minimum clearance between two items on the same silkscreen layer. If set this can improve legibility.  (Note: does not apply to multiple shapes within a single footprint.)", None),
            length("rules.min_text_height", "Minimum text height:", "", None),
            length("rules.min_text_thickness", "Minimum text thickness:", "", None),
        ],
    },
    ConstraintGroup {
        title: "Arc/Circle Approximations",
        fields: &[length("rules.max_error", "Maximum allowed deviation:", "The maximum allowed deviation between a true arc or circle and segments used to approximate it.  Smaller values produce smoother graphics at the expense of performance.", None)],
    },
    ConstraintGroup {
        title: "Zone Fill Strategy",
        fields: &[
            Constraint { key: "zones_allow_external_fillets", label: "Allow fillets/chamfers outside zone outline", help: "", kind: ConstraintKind::Flag, range: None },
            Constraint { key: "rules.min_resolved_spokes", label: "Minimum thermal relief spoke count:", help: "", kind: ConstraintKind::Count, range: None },
        ],
    },
    ConstraintGroup {
        title: "Length Tuning",
        fields: &[Constraint {
            key: "rules.use_height_for_length_calcs",
            label: "Include stackup height in track length calculations",
            help: "When enabled, the distance between copper layers will be included in track length calculations for tracks with vias.  When disabled, via stackup height is ignored.",
            kind: ConstraintKind::Flag,
            range: None,
        }],
    },
];

pub fn constraint_arg(key: &str) -> &str {
    key.strip_prefix("rules.").unwrap_or(key)
}

pub const CONSTRAINTS_SET: CommandDef = CommandDef {
    name: "constraints.set",
    effects: &[],
    title: "Set design constraints",
    description: "Sets the board's minimum constraints, as the Constraints page of Board Setup does. Lengths are in \
                  nanometres; an absent argument keeps its value. The setup query with page constraints returns them.",
    args: &[
        ArgDef::new("min_clearance", ArgKind::Integer, "Minimum clearance."),
        ArgDef::new("min_track_width", ArgKind::Integer, "Minimum track width."),
        ArgDef::new("min_connection", ArgKind::Integer, "Minimum connection width."),
        ArgDef::new("min_via_annular_width", ArgKind::Integer, "Minimum annular width."),
        ArgDef::new("min_via_diameter", ArgKind::Integer, "Minimum via diameter."),
        ArgDef::new("min_hole_clearance", ArgKind::Integer, "Copper to hole clearance."),
        ArgDef::new("min_copper_edge_clearance", ArgKind::Integer, "Copper to edge clearance."),
        ArgDef::new("min_groove_width", ArgKind::Integer, "Minimum groove for creepage."),
        ArgDef::new("min_through_hole_diameter", ArgKind::Integer, "Minimum drill size."),
        ArgDef::new("min_hole_to_hole", ArgKind::Integer, "Hole to hole clearance."),
        ArgDef::new("min_microvia_diameter", ArgKind::Integer, "Minimum uVia diameter."),
        ArgDef::new("min_microvia_drill", ArgKind::Integer, "Minimum uVia hole."),
        ArgDef::new("min_silk_clearance", ArgKind::Integer, "Minimum silkscreen item clearance."),
        ArgDef::new("min_text_height", ArgKind::Integer, "Minimum text height."),
        ArgDef::new("min_text_thickness", ArgKind::Integer, "Minimum text thickness."),
        ArgDef::new("max_error", ArgKind::Integer, "Maximum allowed deviation of arc approximations; kept between 1 and 100 µm."),
        ArgDef::new("zones_allow_external_fillets", ArgKind::Json, "Allow fillets and chamfers outside the zone outline: true or false."),
        ArgDef::new("min_resolved_spokes", ArgKind::Integer, "Minimum thermal relief spoke count."),
        ArgDef::new("use_height_for_length_calcs", ArgKind::Json, "Include the stackup height in track lengths: true or false."),
    ],
    kicad_actions: &[],
    run: constraints_set,
};

pub const PREDEFINED_SIZES: CommandDef = CommandDef {
    name: "predefined_sizes.set",
    effects: &[],
    title: "Set pre-defined sizes",
    description: "Replaces the board's pre-defined track widths, via sizes, and differential pairs, as the Pre-defined \
                  Sizes page of Board Setup does. Lengths are in nanometres. Each list is sorted, as KiCad sorts it.",
    args: &[
        ArgDef::new("track_widths", ArgKind::Json, "Track widths.").default("[]"),
        ArgDef::new("via_dimensions", ArgKind::Json, "Vias: objects with diameter and drill.").default("[]"),
        ArgDef::new("diff_pair_dimensions", ArgKind::Json, "Differential pairs: objects with width, gap, and via_gap (null for none).")
            .default("[]"),
    ],
    kicad_actions: &[],
    run: predefined_sizes_set,
};

pub const PAGES: &[&str] = &[
    "text_variables",
    "net_classes",
    "board_severities",
    "schematic_severities",
    "constraints",
    "predefined_sizes",
    "teardrops",
    "tuning_patterns",
    "mask_paste",
    "board_formatting",
    "component_classes",
    "custom_rules",
    "board_layers",
    "board_defaults",
    "board_stackup",
    "board_finish",
    "zone_hatch_offsets",
    "tuning_profiles",
    "schematic_formatting",
    "schematic_annotation",
    "field_name_templates",
    "pin_map",
    "bus_aliases",
    "bom_presets",
];

pub const SETUP_QUERY: QueryDef = QueryDef {
    name: "setup",
    effects: &[],
    scope: ReadScope::Any,
    title: "Setup page",
    description: "Returns the values of one page of Board Setup or Schematic Setup in the form that its command takes: \
                  text_variables, net_classes, constraints, and predefined_sizes as the arguments of their set commands; \
                  board_severities and schematic_severities as a list of rules with heading, key, title, and severity.",
    args: &[ArgDef::new("page", ArgKind::Text, "The page.").required().values(PAGES)],
    run: setup_query,
};

fn setup_query(engine: &Engine, args: &Args) -> Result<Value, CommandError> {
    let project = engine.project.as_ref().map(|project| &project.file).ok_or_else(no_project)?;
    let design = engine.design();
    if args.text("page") == "custom_rules" && design.board.is_some() {
        return Ok(rules::custom_rules_page(design.drc_rules.as_deref()));
    }
    let board = design.board.as_ref().map(|(path, board)| (path.as_path(), &**board));
    read_page(args.text("page"), project, board).ok_or_else(|| CommandError::argument("page", "no such page".to_string()))
}

fn no_project() -> CommandError {
    CommandError::Refused("the design has no project file (.kicad_pro), so it has no project settings".to_string())
}

pub fn read_page(page: &str, file: &ProjectFile, board_file: Option<(&Path, &Board)>) -> Option<Value> {
    let board = board_file.map(|(_, board)| board);
    Some(match page {
        "text_variables" => json!({ "variables": file.text_variables() }),
        "net_classes" => net_classes::read(file),
        "board_severities" => json!({ "rules": board_severities(file, board) }),
        "schematic_severities" => json!({ "rules": schematic_severities(file) }),
        "constraints" => read_constraints(file, board),
        "predefined_sizes" => read_sizes(file),
        "teardrops" => board_rules::read_teardrops(file),
        "tuning_patterns" => board_rules::read_tuning(file),
        "mask_paste" => board_rules::read_mask_paste(file, board),
        "board_formatting" => board_rules::read_formatting(file, board),
        "component_classes" => component_classes::read_component_classes(file),
        "board_layers" => layers::read_layers(board),
        "board_defaults" => defaults::read_defaults(file),
        "board_stackup" => stackup::read_stackup(board),
        "board_finish" => stackup::read_finish(board),
        "zone_hatch_offsets" => hatch::read_hatch_offsets(board),
        "tuning_profiles" => tuning::read_tuning_profiles(file, board),
        "schematic_formatting" => sch_formatting::read_schematic_formatting(file),
        "schematic_annotation" => sch_annotation::read_schematic_annotation(file),
        "field_name_templates" => field_names::read_field_name_templates(file),
        "pin_map" => pin_map::read_pin_map(file),
        "bus_aliases" => buses::read_bus_aliases(file),
        "bom_presets" => bom_presets::read_bom_presets(file),
        "custom_rules" => rules::read_custom_rules(board_file.map(|(path, _)| path.with_extension("kicad_dru")).as_deref()),
        _ => return None,
    })
}

pub fn check_range(label: &str, value: i64, (min, max, bounds): (f64, f64, EdaUnits), units: EdaUnits) -> Result<(), String> {
    let description = label.strip_suffix(':').unwrap_or(label);
    let min = from_user_unit(&PCB_IU_SCALE, bounds, min);
    let max = from_user_unit(&PCB_IU_SCALE, bounds, max);
    let bound = |iu: f64| string_from_value(&PCB_IU_SCALE, units, iu, true, EdaDataType::Distance);
    if (value as f64) < min {
        return Err(format!("{description} must be at least {}.", bound(min)));
    }
    if (value as f64) > max {
        return Err(format!("{description} must be less than {}.", bound(max)));
    }
    Ok(())
}

fn mm(iu: i64) -> Value {
    json!(iu as f64 / 1e6)
}

const NAME_EXCLUDES: &str = "{}[]()%~<>\"='`;:.,&?/\\|$";

fn text_variables_set(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let Value::Object(given) = args.json("variables") else {
        return Err(CommandError::argument("variables", "the variables are an object of name to value".to_string()));
    };
    let validate = args.bool("validate");
    let mut variables = BTreeMap::new();
    for (name, value) in given {
        if validate && name.is_empty() {
            return Err(CommandError::Refused("Variable name cannot be empty.".to_string()));
        }
        if validate && name.chars().any(|c| NAME_EXCLUDES.contains(c)) {
            return Err(CommandError::Refused(format!("'{name}' contains invalid character(s)")));
        }
        let Some(value) = value.as_str() else {
            return Err(CommandError::argument("variables", format!("the value of {name:?} is not text")));
        };
        variables.insert(name.clone(), value.to_string());
    }
    commit.edit_project(|file| {
        file.set_text_variables(&variables);
        Ok(())
    })
}

pub fn board_severities(file: &ProjectFile, board: Option<&Board>) -> Vec<Value> {
    let fallback = Board::default();
    let settings = BoardDesignSettings::load(Some(file), board.unwrap_or(&fallback));
    DrcCode::WITH_SEVERITIES
        .iter()
        .map(|&code| {
            let heading = DRC_HEADINGS.iter().find(|(first, _)| *first == code).map(|(_, title)| *title);
            let severity = match settings.severity(code) {
                crate::libeval::drc_rule::Severity::Ignore => "ignore",
                crate::libeval::drc_rule::Severity::Warning => "warning",
                _ => "error",
            };
            json!({ "heading": heading, "key": code.settings_key(), "title": code.title(), "severity": severity })
        })
        .collect()
}

const DRC_HEADINGS: &[(DrcCode, &str)] = &[
    (DrcCode::ShortingItems, "Electrical"),
    (DrcCode::EdgeClearance, "Design for Manufacturing"),
    (DrcCode::DuplicateFootprint, "Schematic Parity"),
    (DrcCode::LengthOutOfRange, "Signal Integrity"),
    (DrcCode::SilkClearance, "Readability"),
    (DrcCode::AllowedItems, "Miscellaneous"),
];

const ERC_HEADINGS: &[(ErcCode, &str)] =
    &[(ErcCode::PinNotConnected, "Connections"), (ErcCode::DuplicateReference, "Conflicts"), (ErcCode::StackedPinSyntax, "Miscellaneous")];

pub fn schematic_severities(file: &ProjectFile) -> Vec<Value> {
    let settings = ErcSettings::from_project(Some(file));
    let mut rows: Vec<Value> = ErcCode::WITH_SEVERITIES
        .iter()
        .filter(|&&code| code != ErcCode::PinToPinWarning)
        .map(|&code| {
            let heading = ERC_HEADINGS.iter().find(|(first, _)| *first == code).map(|(_, title)| *title);
            json!({ "heading": heading, "key": code.key(), "title": code.title(), "severity": severity_name(settings.severity(code)) })
        })
        .collect();
    let pin = ErcCode::PinToPinWarning;
    rows.push(json!({ "heading": null, "key": pin.key(), "title": pin.title(), "severity": severity_name(settings.severity(pin)), "pin_map": true }));
    rows
}

pub(crate) fn severity_name(severity: i32) -> &'static str {
    match severity {
        RPT_SEVERITY_IGNORE => "ignore",
        crate::jobs::RPT_SEVERITY_WARNING => "warning",
        _ => "error",
    }
}

fn given_severities(args: &Args, keys: &[&str]) -> Result<BTreeMap<String, &'static str>, CommandError> {
    let Value::Object(given) = args.json("severities") else {
        return Err(CommandError::argument("severities", "the severities are an object of rule key to severity".to_string()));
    };
    let mut out = BTreeMap::new();
    for (key, value) in given {
        if !keys.contains(&key.as_str()) {
            return Err(CommandError::argument("severities", format!("no rule has the key {key:?}; the setup query lists them")));
        }
        let severity = match value.as_str() {
            Some("error") => "error",
            Some("warning") => "warning",
            Some("ignore") => "ignore",
            _ => return Err(CommandError::argument("severities", format!("the severity of {key:?} is error, warning, or ignore"))),
        };
        out.insert(key.clone(), severity);
    }
    Ok(out)
}

fn write_severities(commit: &mut Commit, path: &str, rows: Vec<Value>, changes: BTreeMap<String, &'static str>) -> Result<(), CommandError> {
    let mut map = Map::new();
    for row in rows {
        let key = row["key"].as_str().expect("a rule has a key").to_string();
        let severity = changes.get(&key).copied().map_or_else(|| row["severity"].clone(), |s| json!(s));
        map.insert(key, severity);
    }
    commit.edit_project(|file| {
        file.set(path, Value::Object(map));
        Ok(())
    })
}

fn board_severities_set(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let keys: Vec<&str> = DrcCode::WITH_SEVERITIES.iter().map(|code| code.settings_key()).collect();
    let changes = given_severities(args, &keys)?;
    let rows = board_severities(commit.project_file()?, commit.design().board.as_ref().map(|(_, board)| &**board));
    write_severities(commit, &format!("{DESIGN_SETTINGS}.rule_severities"), rows, changes)
}

fn schematic_severities_set(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let keys: Vec<&str> = ErcCode::WITH_SEVERITIES.iter().map(|code| code.key()).collect();
    let changes = given_severities(args, &keys)?;
    let rows = schematic_severities(commit.project_file()?);
    write_severities(commit, "erc.rule_severities", rows, changes)
}

fn read_constraints(file: &ProjectFile, board: Option<&Board>) -> Value {
    let fallback = Board::default();
    let settings = BoardDesignSettings::load(Some(file), board.unwrap_or(&fallback));
    let lengths: [(&str, i32); 16] = [
        ("min_clearance", settings.min_clearance),
        ("min_track_width", settings.track_min_width),
        ("min_connection", settings.min_conn),
        ("min_via_annular_width", settings.vias_min_annular_width),
        ("min_via_diameter", settings.vias_min_size),
        ("min_hole_clearance", settings.hole_clearance),
        ("min_copper_edge_clearance", settings.copper_edge_clearance),
        ("min_groove_width", settings.min_groove_width),
        ("min_through_hole_diameter", settings.min_through_drill),
        ("min_hole_to_hole", settings.hole_to_hole_min),
        ("min_microvia_diameter", settings.micro_vias_min_size),
        ("min_microvia_drill", settings.micro_vias_min_drill),
        ("min_silk_clearance", settings.silk_clearance),
        ("min_text_height", settings.min_silk_text_height),
        ("min_text_thickness", settings.min_silk_text_thickness),
        ("max_error", settings.max_error),
    ];
    let mut out: Map<String, Value> = lengths.into_iter().map(|(key, iu)| (key.to_string(), json!(iu))).collect();
    out.insert("zones_allow_external_fillets".into(), json!(settings.zone_keep_external_fillets));
    out.insert("min_resolved_spokes".into(), json!(settings.min_resolved_spokes));
    out.insert("use_height_for_length_calcs".into(), json!(settings.use_height_for_length_calcs));
    Value::Object(out)
}

fn constraints_set(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let fields = CONSTRAINTS.iter().flat_map(|group| group.fields);
    for field in fields.clone().filter(|field| field.kind == ConstraintKind::Length) {
        if let (Some(range), Some(value)) = (field.range, args.opt_int(constraint_arg(field.key))) {
            check_range(field.label, value, range, EdaUnits::Mm).map_err(CommandError::Refused)?;
        }
    }
    let mut writes: Vec<(String, Value)> = Vec::new();
    for field in fields {
        let name = constraint_arg(field.key);
        let path = format!("{DESIGN_SETTINGS}.{}", field.key);
        match field.kind {
            ConstraintKind::Length => {
                if let Some(mut value) = args.opt_int(name) {
                    if name == "max_error" {
                        value = (value as f64).clamp(1e6 * ERROR_SIZE_MM.0, 1e6 * ERROR_SIZE_MM.1).round() as i64;
                    }
                    writes.push((path, mm(value)));
                }
            }
            ConstraintKind::Count => {
                if let Some(value) = args.opt_int(name) {
                    writes.push((path, json!(value)));
                }
            }
            ConstraintKind::Flag => match args.opt_json(name) {
                None | Some(Value::Null) => {}
                Some(Value::Bool(flag)) => writes.push((path, json!(flag))),
                Some(_) => return Err(CommandError::argument(name, "the value is true or false".to_string())),
            },
        }
    }
    commit.edit_project(|file| {
        for (path, value) in writes {
            file.set(&path, value);
        }
        Ok(())
    })
}

fn read_sizes(file: &ProjectFile) -> Value {
    let list = |key: &str| match file.get(&format!("{DESIGN_SETTINGS}.{key}")) {
        Some(Value::Array(entries)) => entries.clone(),
        _ => Vec::new(),
    };
    let iu = |value: &Value| value.as_f64().map(|mm| i64::from(mm_to_iu(mm)));
    let positive = |value: Option<i64>| value.filter(|&v| v > 0);
    let tracks: Vec<Value> = list("track_widths").iter().skip(1).filter_map(|entry| iu(entry).map(|w| json!(w))).collect();
    let vias: Vec<Value> = list("via_dimensions")
        .iter()
        .skip(1)
        .filter_map(|entry| Some(json!({ "diameter": iu(entry.get("diameter")?)?, "drill": positive(iu(entry.get("drill")?)) })))
        .collect();
    let pairs: Vec<Value> = list("diff_pair_dimensions")
        .iter()
        .skip(1)
        .filter_map(|entry| {
            Some(json!({
                "width": iu(entry.get("width")?)?,
                "gap": positive(iu(entry.get("gap")?)),
                "via_gap": positive(iu(entry.get("via_gap")?)),
            }))
        })
        .collect();
    json!({ "track_widths": tracks, "via_dimensions": vias, "diff_pair_dimensions": pairs })
}

fn optional_length(value: Option<&Value>, what: &str) -> Result<Option<i64>, CommandError> {
    match value {
        None | Some(Value::Null) => Ok(None),
        Some(value) => value.as_i64().map(Some).ok_or_else(|| CommandError::argument(what, "a length is an integer in nanometres".to_string())),
    }
}

pub fn check_via(diameter: Option<i64>, drill: Option<i64>) -> Result<(), (bool, &'static str)> {
    if diameter.is_some_and(|d| d < GEOMETRY_MIN_SIZE) {
        return Err((false, "Via diameter is too small."));
    }
    if drill.is_some_and(|d| d < GEOMETRY_MIN_SIZE) {
        return Err((true, "Via drill is too small."));
    }
    match (diameter, drill) {
        (Some(_), None) => Err((true, "No via hole size defined.")),
        (None, Some(_)) => Err((false, "No via diameter defined.")),
        (Some(diameter), Some(drill)) if diameter <= drill => Err((true, "Via hole size must be smaller than via diameter")),
        _ => Ok(()),
    }
}

fn predefined_sizes_set(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let entries = |name: &str| match args.json(name) {
        Value::Array(entries) => Ok(entries.clone()),
        _ => Err(CommandError::argument(name, "the value is a list".to_string())),
    };
    let mut tracks = Vec::new();
    for entry in entries("track_widths")? {
        tracks.push(optional_length(Some(&entry), "track_widths")?.unwrap_or(0));
    }
    let mut vias = Vec::new();
    for (row, entry) in entries("via_dimensions")?.iter().enumerate() {
        let diameter = optional_length(entry.get("diameter"), "via_dimensions")?;
        let drill = optional_length(entry.get("drill"), "via_dimensions")?;
        check_via(diameter, drill).map_err(|(_, message)| CommandError::argument(&format!("via_dimensions[{row}]"), message.to_string()))?;
        vias.push((diameter.unwrap_or(0), drill.unwrap_or(0)));
    }
    let mut pairs = Vec::new();
    for (row, entry) in entries("diff_pair_dimensions")?.iter().enumerate() {
        let width = optional_length(entry.get("width"), "diff_pair_dimensions")?;
        let gap = optional_length(entry.get("gap"), "diff_pair_dimensions")?;
        let via_gap = optional_length(entry.get("via_gap"), "diff_pair_dimensions")?;
        if width.is_some() && gap.is_none() {
            return Err(CommandError::argument(&format!("diff_pair_dimensions[{row}]"), "No differential pair gap defined.".to_string()));
        }
        pairs.push((width.unwrap_or(0), gap.unwrap_or(0), via_gap.unwrap_or(0)));
    }
    tracks.sort();
    vias.sort();
    pairs.sort();
    let tracks: Vec<Value> = std::iter::once(0).chain(tracks).map(mm).collect();
    let vias: Vec<Value> =
        std::iter::once((0, 0)).chain(vias).map(|(diameter, drill)| json!({ "diameter": mm(diameter), "drill": mm(drill) })).collect();
    let pairs: Vec<Value> = std::iter::once((0, 0, 0))
        .chain(pairs)
        .map(|(width, gap, via_gap)| json!({ "width": mm(width), "gap": mm(gap), "via_gap": mm(via_gap) }))
        .collect();
    commit.edit_project(|file| {
        file.set(&format!("{DESIGN_SETTINGS}.track_widths"), Value::Array(tracks));
        file.set(&format!("{DESIGN_SETTINGS}.via_dimensions"), Value::Array(vias));
        file.set(&format!("{DESIGN_SETTINGS}.diff_pair_dimensions"), Value::Array(pairs));
        Ok(())
    })
}

#[cfg(test)]
mod tests;
