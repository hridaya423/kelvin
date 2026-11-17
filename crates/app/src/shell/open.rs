use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};
use std::time::Instant;

use kelvin_engine::core::Engine;
use kelvin_engine::settings::color4d::Color4d;
use kelvin_render::Scene;
use rune::Waker;

use super::model::Document;
use super::sheets::Sheets;

pub struct Opened {
    pub engine: Engine,
    pub sheets: Option<Sheets>,
    pub sheet_scene: Option<Scene>,
    pub doc: Document,
    pub parse_ms: f64,
    pub scene_ms: f64,
}

pub enum Opening {
    Empty,
    Loading { path: PathBuf, result: Receiver<Result<Opened, String>> },
    Failed { path: PathBuf, message: String },
    Ready,
}

/// The project file that a command-line argument names: the file itself, or the one `.kicad_pro` in a directory.
pub fn project_file(arg: &Path) -> Result<PathBuf, String> {
    if !arg.is_dir() {
        return Ok(arg.to_path_buf());
    }
    let entries = std::fs::read_dir(arg).map_err(|error| format!("{}: {error}", arg.display()))?;
    let mut projects: Vec<PathBuf> = entries.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "kicad_pro")).collect();
    projects.sort();
    projects.into_iter().next().ok_or_else(|| format!("{} holds no .kicad_pro file", arg.display()))
}

/// Opens the project and builds the first sheet's scene in `colors`.
pub fn open(path: &Path, colors: Vec<(i32, Color4d)>) -> Result<Opened, String> {
    let started = Instant::now();
    let file = project_file(path)?;
    let engine = Engine::open(&file).map_err(|error| error.to_string())?;
    let mut sheets = engine.design().schematic.as_ref().map(|schematic| Sheets::new(schematic, engine.project.as_ref()));
    let doc = Document::from_engine(&engine, &sheets.as_ref().map(|s| s.entries.iter().map(|e| e.path.clone()).collect::<Vec<_>>()).unwrap_or_default());
    let parse_ms = started.elapsed().as_secs_f64() * 1000.0;
    let started = Instant::now();
    let sheet_scene = match (engine.design().schematic.as_ref(), sheets.as_mut()) {
        (Some(schematic), Some(sheets)) => Some(sheets.build(schematic, colors)),
        _ => None,
    };
    let scene_ms = started.elapsed().as_secs_f64() * 1000.0;
    Ok(Opened { engine, sheets, sheet_scene, doc, parse_ms, scene_ms })
}

/// Opens the project on its own thread; `waker` wakes the window when the result is ready.
pub fn spawn(path: PathBuf, colors: Vec<(i32, Color4d)>, waker: Waker) -> Opening {
    let (send, result) = channel();
    let from = path.clone();
    std::thread::Builder::new()
        .name("kelvin-open".into())
        .spawn(move || {
            let _ = send.send(open(&from, colors));
            waker();
        })
        .expect("the open thread starts");
    Opening::Loading { path, result }
}
