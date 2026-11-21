// Port of KiCad 10.0.8 pcbnew/board.cpp (BOARD::SetProject) for the settings that a loaded board hands to its project:
// m_LegacyNetclassesLoaded moves the net classes and the pattern assignments to the net settings of the project, and
// m_LegacyDesignSettingsLoaded keeps the design rules of the board in the board settings of the project.

use std::fs;
use std::path::Path;

use serde_json::json;

use crate::pcb::board::Board;
use crate::project::project_file::{NetClassPattern, ProjectFile};

use super::project_import::{refused, write};
use super::setup::net_classes::project_net_class;
use super::CommandError;

const NM_PER_MM: f64 = 1e6;

pub(super) fn store_loaded_settings(project_file: &Path, board: &mut Board) -> Result<(), CommandError> {
    let loaded = board.legacy.loaded_net_settings.take();
    if loaded.is_none() && !board.legacy.design_settings_loaded {
        return Ok(());
    }
    let mut project = ProjectFile::parse(&fs::read_to_string(project_file).map_err(refused)?).map_err(refused)?;
    if let Some(loaded) = loaded {
        let mut settings = project.net_settings();
        let mut default = loaded.default_net_class.clone();
        default.priority = i32::MAX;
        settings.classes = std::iter::once(default).chain(loaded.net_classes.into_values()).map(|class| project_net_class(&class)).collect();
        settings.netclass_patterns = loaded.pattern_assignments.into_iter().map(|(pattern, netclass)| NetClassPattern { pattern, netclass }).collect();
        project.set_net_settings(&settings);
    }
    if board.legacy.design_settings_loaded {
        let legacy = &board.legacy;
        let rules = [
            ("min_clearance", legacy.min_clearance),
            ("min_track_width", legacy.track_min_width),
            ("min_via_annular_width", legacy.vias_min_annular_width),
            ("min_via_diameter", legacy.vias_min_size),
            ("min_through_hole_diameter", legacy.min_through_drill),
            ("min_hole_to_hole", legacy.hole_to_hole_min),
            ("min_microvia_diameter", legacy.micro_vias_min_size),
            ("min_microvia_drill", legacy.micro_vias_min_drill),
            ("min_copper_edge_clearance", legacy.copper_edge_clearance),
            ("min_hole_clearance", legacy.hole_clearance),
        ];
        for (key, value) in rules {
            if let Some(value) = value {
                project.set(&format!("board.design_settings.rules.{key}"), json!(f64::from(value) / NM_PER_MM));
            }
        }
    }
    write(project_file, &project.write())
}
