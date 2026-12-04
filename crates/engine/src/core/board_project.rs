// Port of KiCad 10.0.8 pcbnew/board.cpp (BOARD::SetProject: with m_LegacyNetclassesLoaded the net classes of the board
// replace those of the project, and with m_LegacyDesignSettingsLoaded the design settings of the board, which hold the
// constructor values of pcbnew/board_design_settings.cpp and the values of the board file, replace those of the
// project), pcbnew/files.cpp (PCB_EDIT_FRAME::OpenProjectFiles: the legacy view moves to the local settings and the
// inferred copper edge clearance; PCB_EDIT_FRAME::SavePcbFile: a board without a project file gets <name>.kicad_pro and
// <name>.kicad_prl through SETTINGS_MANAGER::SaveProjectAs) and common/project/project_file.cpp (the project of a
// board that has only a legacy <name>.pro).

use serde_json::{Value, json};

use crate::pcb::board::Board;
use crate::pcb::legacy_settings::{LAYER_CLASS_COUNT, class_line_default, class_text_defaults};
use crate::pcb::net_settings::NetSettings;
use crate::project::local_settings::LocalSettings;
use crate::project::project_file::ProjectFile;

use super::project_import_settings::{apply_loaded_net_settings, infer_legacy_edge_clearance};

const DESIGN_SETTINGS: &str = "board.design_settings";
const CLASS_KEYS: [(&str, bool); LAYER_CLASS_COUNT] =
    [("silk", true), ("copper", true), ("board_outline", false), ("courtyard", false), ("fab", true), ("other", true)];

fn mm(value: i32) -> Value {
    json!(f64::from(value) / 1e6)
}

fn legacy_netclasses_loaded(board: &Board) -> bool {
    !board.legacy.net_classes.is_empty() || board.legacy.loaded_net_settings.is_some()
}

pub(super) fn legacy_settings_loaded(board: &Board) -> bool {
    legacy_netclasses_loaded(board) || board.legacy.design_settings_loaded
}

fn store_legacy_design_settings(project: &mut ProjectFile, board: &Board) {
    let legacy = &board.legacy;
    let set = |project: &mut ProjectFile, key: &str, value: Value| project.set(&format!("{DESIGN_SETTINGS}.{key}"), value);
    project.set(DESIGN_SETTINGS, json!({ "meta": { "filename": "board_design_settings.json" } }));
    let rules = [
        ("min_clearance", legacy.min_clearance),
        ("min_track_width", legacy.track_min_width),
        ("min_via_annular_width", legacy.vias_min_annular_width),
        ("min_via_diameter", legacy.vias_min_size),
        ("min_through_hole_diameter", legacy.min_through_drill),
        ("min_hole_to_hole", legacy.hole_to_hole_min),
        ("min_microvia_diameter", legacy.micro_vias_min_size),
        ("min_microvia_drill", legacy.micro_vias_min_drill),
        ("min_copper_edge_clearance", Some(legacy.copper_edge_clearance.unwrap_or_else(|| infer_legacy_edge_clearance(board)))),
        ("min_hole_clearance", legacy.hole_clearance),
        ("max_error", Some(board.design.max_error)),
    ];
    for (key, value) in rules {
        if let Some(value) = value {
            set(project, &format!("rules.{key}"), mm(value));
        }
    }
    for (class, (key, has_text)) in CLASS_KEYS.iter().enumerate() {
        set(project, &format!("defaults.{key}_line_width"), mm(legacy.line_thickness[class].unwrap_or_else(|| class_line_default(class))));
        if !has_text {
            continue;
        }
        let (size, thickness) = class_text_defaults(class);
        let (h, v) = legacy.text_size[class].unwrap_or((size.x, size.y));
        set(project, &format!("defaults.{key}_text_size_h"), mm(h));
        set(project, &format!("defaults.{key}_text_size_v"), mm(v));
        set(project, &format!("defaults.{key}_text_thickness"), mm(legacy.text_thickness[class].unwrap_or(thickness)));
        set(project, &format!("defaults.{key}_text_italic"), json!(legacy.text_italic[class]));
        set(project, &format!("defaults.{key}_text_upright"), json!(legacy.text_upright[class]));
    }
    if let Some(units) = legacy.dimension_units {
        set(project, "defaults.dimension_units", json!(units));
    }
    if let Some(precision) = legacy.dimension_precision {
        set(project, "defaults.dimension_precision", json!(precision));
    }
    let (width, height) = legacy.pad_size.unwrap_or((1_270_000, 1_270_000));
    set(project, "defaults.pads", json!({ "width": mm(width), "height": mm(height), "drill": mm(legacy.pad_drill.unwrap_or(800_000)) }));
    if let Some(clearance) = legacy.zone_clearance {
        set(project, "defaults.zones.min_clearance", mm(clearance));
    }
    set(project, "track_widths", Value::Array(legacy.track_widths.iter().map(|&width| mm(width)).collect()));
    let vias = legacy.via_dimensions.iter().map(|&(diameter, drill)| json!({ "diameter": mm(diameter), "drill": mm(drill) }));
    set(project, "via_dimensions", Value::Array(vias.collect()));
    let pairs = legacy.diff_pair_dimensions.iter().map(|&(width, gap, via_gap)| json!({ "gap": mm(gap), "via_gap": mm(via_gap), "width": mm(width) }));
    set(project, "diff_pair_dimensions", Value::Array(pairs.collect()));
}

pub(super) fn set_project(project: &mut ProjectFile, board: &Board) {
    if board.legacy.design_settings_loaded {
        store_legacy_design_settings(project, board);
    }
    if legacy_netclasses_loaded(board) {
        apply_loaded_net_settings(project, NetSettings::load(None, &board.legacy).loaded(), -1);
        for key in ["net_settings.net_colors", "net_settings.netclass_assignments"] {
            if project.get(key).is_some_and(Value::is_null) {
                project.set(key, json!({}));
            }
        }
    }
}

pub(super) fn new_project_files(board: &Board, stem: &str, legacy_project: Option<&str>) -> (String, String) {
    let mut project = legacy_project.map_or_else(|| ProjectFile::parse("{}").expect("an empty object parses"), ProjectFile::migrate_from_legacy);
    project.set("meta.filename", json!(format!("{stem}.kicad_pro")));
    project.set(&format!("{DESIGN_SETTINGS}.defaults.pads"), json!({ "width": 1.27, "height": 1.27, "drill": 0.8 }));
    set_project(&mut project, board);
    project.complete_for_save(stem);
    project.set("meta.version", json!(3));
    project.set("schematic.top_level_sheets", json!([]));
    let mut local = LocalSettings::new_default("");
    local.set_legacy_view(board.legacy.visible_layers, board.legacy.visible_items.as_ref());
    local.apply_defaults();
    local.set("meta.filename", json!(format!("{stem}.kicad_prl")));
    (project.write(), local.write())
}
