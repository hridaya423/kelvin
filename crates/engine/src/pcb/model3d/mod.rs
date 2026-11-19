// Port of KiCad 10.0.8 pcbnew/pcbnew_jobs_handler.cpp (the board origin of JobExportStep for VRML) with the scene
// that pcbnew/exporters/exporter_vrml.cpp builds.

pub mod cache;
mod idf;
pub mod idf_outlines;
pub mod placement;
pub mod resolver;
pub mod s3d_model;
pub mod sg;
mod sg_cache;
pub mod step;
#[cfg(test)]
mod tests;
pub mod viewer;
pub mod vrml;

use std::path::Path;

use serde_json::{json, Value};

use crate::core::{Args, CommandError, Engine, QueryDef};
use crate::pcb::board::Board;
use crate::pcb::board_bbox::board_edges_bbox;
use crate::pcb::export::vrml::exporter_vrml::BoardScene;
use crate::pcb::export::vrml::export_board_scene;
use crate::pcb::export::{ExportError, Reporter};
use crate::project::project_file::ProjectFile;

/// `S3D_PLUGIN_MANAGER` with the plugins that are ported: VRML for `.wrl` and `.wrz` files, IDF for `.idf` component
/// outlines, STEP for `.stp` and `.step` files (`step`: truck in place of OpenCASCADE). The IDF plugin's palette counter is a static of the plugin in KiCad; here it lives as long as the manager.
pub struct PluginManager {
    idf_color: i32,
}

impl Default for PluginManager {
    fn default() -> Self {
        PluginManager { idf_color: 1 }
    }
}

impl PluginManager {
    /// `Load3DModel`: the plugin of the file's extension, matched without case as on Windows. The IDF plugin's `Load`
    /// takes only `idf` and `IDF`.
    pub fn load_3d_model(&mut self, path: &Path) -> Option<sg::Scene> {
        let ext = path.extension()?.to_string_lossy().into_owned();
        match ext.to_lowercase().as_str() {
            "wrl" | "wrz" => vrml::load_vrml(path),
            "idf" if ext == "idf" || ext == "IDF" => idf::load_idf_outline(path, &mut self.idf_color),
            "stp" | "step" => step::load_step(path).ok(),
            _ => None,
        }
    }
}

/// The centre of `BOARD::ComputeBoundingBox( true, true )` in mm: the origin of a VRML export without a user origin.
pub fn board_centre_mm(board: &Board) -> (f64, f64) {
    let centre = board_edges_bbox(board).centre();
    (f64::from(centre.x) / 1e6, f64::from(centre.y) / 1e6)
}

/// The board in 3D as `pcb export vrml --units mm` builds it: one transform per layer under a top node, coordinates
/// in mm, x to the right, y up (the board's y negated), z up, and the board-edge box centred on the origin.
pub fn board_scene(board: &Board, project: Option<&ProjectFile>, reporter: &mut Reporter) -> Result<BoardScene, ExportError> {
    export_board_scene(board, project, 1.0, None, reporter)
}

fn shape_json(scene: &sg::Scene, shape: usize) -> Value {
    let shape = &scene.shapes[shape];
    let appearance = shape.appearance.map(|a| &scene.appearances[a.index()]);
    let face_set = shape.face_set.map(|f| &scene.face_sets[f.index()]);
    let coords = face_set.and_then(|f| f.coords).map_or(&[][..], |c| &scene.coords[c.index()][..]);
    let normals = face_set.and_then(|f| f.normals).map_or(&[][..], |n| &scene.normals[n.index()][..]);
    let index = face_set.and_then(|f| f.coord_index).map_or(&[][..], |i| &scene.coord_indices[i][..]);
    json!({
        "material": appearance.map(|a| json!({
            "diffuse": a.diffuse,
            "specular": a.specular,
            "emissive": a.emissive,
            "ambient": a.ambient[0],
            "shininess": a.shininess,
            "transparency": a.transparency,
        })),
        "coords": coords,
        "normals": normals,
        "triangles": index,
    })
}

fn board_model3d(engine: &Engine, _: &Args) -> Result<Value, CommandError> {
    let Some((_, board)) = engine.design().board.as_ref() else { return Err(CommandError::Text("no board is loaded".into())) };
    let mut reporter = Reporter::default();
    let project = engine.project.as_ref().map(|project| &project.file);
    let board_scene = board_scene(board, project, &mut reporter).map_err(|error| CommandError::Text(error.message))?;
    let scene = &board_scene.scene;
    let layers: Vec<Value> = board_scene
        .layers
        .iter()
        .map(|(layer, transform)| {
            let shapes: Vec<Value> = scene.transforms[*transform].shapes.iter().map(|s| shape_json(scene, s.index())).collect();
            json!({ "layer": layer, "shapes": shapes })
        })
        .collect();
    let models = placement::model_instances(board, board_scene.origin_mm);
    let warnings: Vec<&String> = reporter.messages.iter().map(|(_, message)| message).collect();
    Ok(json!({ "units": "mm", "layers": layers, "models": models, "warnings": warnings }))
}

pub const BOARD_MODEL3D: QueryDef = QueryDef {
    name: "board.model3d",
    title: "Board 3D scene",
    description: "Returns the board in 3D as `pcb export vrml` builds it: for the board body, each copper, paste, \
                  solder mask and silkscreen layer, and the plated holes, the shapes with their material and their \
                  triangles (coordinates and per-vertex normals, in mm; x right, y up, z up; the board-edge box centred \
                  on the origin). Holes are cut. A layer with no triangles is left out. `models` lists each shown \
                  footprint 3D model with its file name as written in the footprint and its placement in the same \
                  coordinates: scale, then rotation (axis, angle in radians), then translation.",
    args: &[],
    run: board_model3d,
};
