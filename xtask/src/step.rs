use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use kelvin_engine::pcb::model3d::step::{load_step, StepError};
use kelvin_engine::project::env_vars::stock_data_dir;

/// The longest that one model may take. A model that takes longer ends the gate, because a thread that truck leaves in
/// a loop cannot be stopped.
const LIMIT: Duration = Duration::from_secs(60);

fn step_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            step_files(&path, out);
        } else if path.extension().is_some_and(|extension| extension == "step") {
            out.push(path);
        }
    }
}

struct Measure {
    triangles: usize,
    meshes: usize,
    materials: usize,
    diameter: f64,
    suspect: Option<String>,
}

fn measure(path: &Path) -> Result<Measure, StepError> {
    let scene = load_step(path)?;
    let model = scene.get_model().ok_or(StepError::NoGeometry)?;
    let mut low = [f64::MAX; 3];
    let mut high = [f64::MIN; 3];
    let mut suspect = None;
    let mut triangles = 0;
    for mesh in &model.meshes {
        triangles += mesh.face_idx.len() / 3;
        if mesh.normals.len() != mesh.positions.len() || mesh.face_idx.iter().any(|&index| index as usize >= mesh.positions.len()) {
            suspect = Some("a mesh with a bad normal count or index".to_string());
        }
        for position in &mesh.positions {
            for axis in 0..3 {
                let value = f64::from(position[axis]);
                if !value.is_finite() {
                    suspect = Some("a coordinate that is not finite".to_string());
                }
                low[axis] = low[axis].min(value);
                high[axis] = high[axis].max(value);
            }
        }
    }
    let diameter = (0..3).map(|axis| (high[axis] - low[axis]).powi(2)).sum::<f64>().sqrt();
    if suspect.is_none() && !(0.1..=500.0).contains(&diameter) {
        suspect = Some(format!("a bounding box diameter of {diameter:.3} mm"));
    }
    Ok(Measure { triangles, meshes: model.meshes.len(), materials: model.materials.len(), diameter, suspect })
}

/// `cargo xtask step-check [filter [stride]]`: the STEP loader on the `.step` files of KiCad's 3D model library that
/// `KICAD_CLI` points to, every `stride`-th file of those whose path holds `filter`.
pub fn check(rest: &[&str]) -> ExitCode {
    let Some(stock) = stock_data_dir() else {
        eprintln!("step-check: KICAD_CLI is not set; the 3D model library is unknown");
        return ExitCode::FAILURE;
    };
    let filter = rest.first().copied().unwrap_or("");
    let stride: usize = rest.get(1).and_then(|stride| stride.parse().ok()).unwrap_or(1).max(1);
    let mut files = Vec::new();
    step_files(&stock.join("3dmodels"), &mut files);
    files.sort();
    let files: Vec<PathBuf> = files.into_iter().filter(|path| path.to_string_lossy().replace('\\', "/").contains(filter)).step_by(stride).collect();
    let mut loaded = 0;
    let mut errors = [0usize; 5];
    let mut failed = Vec::new();
    let mut suspects = Vec::new();
    let mut slowest: Vec<(f64, String)> = Vec::new();
    let (mut triangles, mut meshes, mut materials) = (0, 0, 0);
    for path in &files {
        let name = path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
        let started = Instant::now();
        let (sender, receiver) = mpsc::channel();
        let target = path.clone();
        thread::spawn(move || {
            let _ = sender.send(measure(&target));
        });
        let Ok(result) = receiver.recv_timeout(LIMIT) else {
            println!("step-check: {name} did not finish in {} s; the gate stops", LIMIT.as_secs());
            return ExitCode::from(2);
        };
        let seconds = started.elapsed().as_secs_f64();
        slowest.push((seconds, name.clone()));
        match result {
            Ok(measure) => {
                loaded += 1;
                triangles += measure.triangles;
                meshes += measure.meshes;
                materials += measure.materials;
                if let Some(reason) = measure.suspect {
                    suspects.push(format!("{name}: {reason}"));
                }
                println!("{name}: {} triangles, {} meshes, {} materials, {:.1} mm, {seconds:.2} s", measure.triangles, measure.meshes, measure.materials, measure.diameter);
            }
            Err(error) => {
                errors[match error {
                    StepError::Unreadable => 0,
                    StepError::Syntax => 1,
                    StepError::NonFinite => 2,
                    StepError::Geometry => 3,
                    StepError::NoGeometry => 4,
                }] += 1;
                println!("{name}: not loaded ({error:?}), {seconds:.2} s");
                failed.push(format!("{name}: {error:?}"));
            }
        }
        let _ = std::io::stdout().flush();
    }
    slowest.sort_by(|a, b| b.0.total_cmp(&a.0));
    println!("step-check: {} files, {loaded} loaded, {} not loaded", files.len(), failed.len());
    println!("step-check: not loaded by cause: unreadable {}, syntax {}, non-finite {}, panic {}, no geometry {}", errors[0], errors[1], errors[2], errors[3], errors[4]);
    println!("step-check: {triangles} triangles, {meshes} meshes, {materials} materials");
    for (seconds, name) in slowest.iter().take(3) {
        println!("step-check: slowest {name} {seconds:.2} s");
    }
    for line in &failed {
        println!("step-check: not loaded: {line}");
    }
    for line in &suspects {
        println!("step-check: suspect: {line}");
    }
    if failed.is_empty() && suspects.is_empty() { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}
