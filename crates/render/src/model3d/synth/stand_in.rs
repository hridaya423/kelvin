use std::collections::HashMap;
use std::fmt::Write as _;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use kelvin_engine::geom::mmh3_hash::Mmh3Hash;
use kelvin_engine::pcb::board::Board;
use kelvin_engine::pcb::footprint::Model3d;
use kelvin_engine::pcb::model3d::cache::ModelCache;
use kelvin_engine::pcb::model3d::s3d_model::{S3dModel, SMesh};
use kelvin_engine::project::pcm::user_cache_base;

use super::{is_missing, synthesize, Package};

const WRL_UNIT_MM: f32 = 2.54;
const CREASE_ANGLE: f32 = 0.698;

#[derive(Clone, Debug)]
pub struct StandIn {
    pub footprint: usize,
    pub reference: String,
    pub package: Package,
    pub file: PathBuf,
}

pub fn with_stand_ins(board: &Board, cache: &mut ModelCache) -> io::Result<(Board, Vec<StandIn>)> {
    let dir = user_cache_base().ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "no user cache folder"))?.join("kelvin").join("10.0").join("3d").join("synth");
    stand_ins_in(&dir, board, cache)
}

pub(super) fn stand_ins_in(dir: &Path, board: &Board, cache: &mut ModelCache) -> io::Result<(Board, Vec<StandIn>)> {
    cache.preload_footprints(&board.footprints);
    let mut display = board.clone();
    let mut made = Vec::new();
    let mut written: HashMap<String, PathBuf> = HashMap::new();
    for (index, footprint) in board.footprints.iter().enumerate() {
        let base_path = cache.footprint_library_path(footprint);
        let installed: Vec<(usize, String)> = footprint
            .models
            .iter()
            .enumerate()
            .filter(|(_, model)| !model.filename.is_empty() && !cache.resolves_as_configured(&model.filename, &base_path))
            .filter_map(|(slot, model)| Some((slot, cache.resolve_loadable(&model.filename, &base_path)?.to_string_lossy().into_owned())))
            .collect();
        for (slot, path) in installed {
            display.footprints[index].models[slot].filename = path;
        }
        if !is_missing(footprint, &base_path, cache) {
            continue;
        }
        let Some(part) = synthesize(board, footprint) else { continue };
        let text = wrl(&part.model);
        let file = match written.get(&text) {
            Some(file) => file.clone(),
            None => {
                let file = store(dir, &text)?;
                written.insert(text, file.clone());
                file
            }
        };
        display.footprints[index].models.push(Model3d { filename: file.to_string_lossy().into_owned(), offset: [0.0; 3], scale: [1.0; 3], rotation: [0.0; 3], opacity: 1.0, show: true });
        made.push(StandIn { footprint: index, reference: footprint.reference().to_string(), package: part.package, file });
    }
    Ok((display, made))
}

fn store(dir: &Path, text: &str) -> io::Result<PathBuf> {
    let mut hash = Mmh3Hash::new(0xA1B2_C3D4);
    hash.add_data(text.as_bytes());
    let file = dir.join(format!("synth_{}.wrl", hash.digest().to_string_hex()));
    if fs::read(&file).is_ok_and(|bytes| bytes == text.as_bytes()) {
        return Ok(file);
    }
    fs::create_dir_all(dir)?;
    let partial = file.with_extension(format!("wrl.{}.part", std::process::id()));
    fs::write(&partial, text)?;
    fs::rename(&partial, &file)?;
    Ok(file)
}

fn welded(mesh: &SMesh) -> (Vec<[f32; 3]>, Vec<u32>) {
    let mut points = Vec::new();
    let mut seen: HashMap<[u32; 3], u32> = HashMap::new();
    let indices = mesh
        .face_idx
        .iter()
        .map(|&index| {
            let point = mesh.positions[index as usize];
            *seen.entry(point.map(f32::to_bits)).or_insert_with(|| {
                points.push(point);
                points.len() as u32 - 1
            })
        })
        .collect();
    (points, indices)
}

pub(super) fn wrl(model: &S3dModel) -> String {
    let mut text = String::from("#VRML V2.0 utf8\n");
    for mesh in &model.meshes {
        let material = &model.materials[mesh.material_idx as usize];
        let [r, g, b] = material.diffuse;
        let [sr, sg, sb] = material.specular;
        let ambient = if r > 0.0 { material.ambient[0] / r } else { 0.2 };
        let _ = writeln!(text, "Shape {{\n appearance Appearance {{ material Material {{ diffuseColor {r} {g} {b} specularColor {sr} {sg} {sb} ambientIntensity {ambient} shininess {} transparency {} }} }}", material.shininess, material.transparency);
        let (points, indices) = welded(mesh);
        let _ = write!(text, " geometry IndexedFaceSet {{\n  creaseAngle {CREASE_ANGLE}\n  coord Coordinate {{ point [");
        for point in points {
            let [x, y, z] = point.map(|v| v / WRL_UNIT_MM);
            let _ = write!(text, "{x:.6} {y:.6} {z:.6},");
        }
        text.push_str("] }\n  coordIndex [");
        for triangle in indices.chunks_exact(3) {
            if triangle[0] != triangle[1] && triangle[1] != triangle[2] && triangle[0] != triangle[2] {
                let _ = write!(text, "{},{},{},-1,", triangle[0], triangle[1], triangle[2]);
            }
        }
        text.push_str("]\n }\n}\n");
    }
    text
}
