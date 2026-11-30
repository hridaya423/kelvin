use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Instant;

use kelvin_app::canvas::{FIT_MARGIN, GpuParts, Prepared};
use kelvin_engine::core::Engine;
use kelvin_engine::settings::color4d::Color4d;
use kelvin_engine::settings::eeschema_settings::EeschemaSettings;
use kelvin_render::Scene;
use kelvin_render::pcb::{Palette, ViewOptions, Visibility};
use rune::Waker;

use super::layers_panel::Appearance;
use super::model::{Document, layer_rows};
use super::ratsnest::Rules;
use super::pcb::{Connected, Pcb, board_page_source, spawn_connectivity, visible_layers};
use super::sheets::Sheets;

pub struct Opened {
    pub engine: Engine,
    pub sheets: Option<Sheets>,
    pub sheet_scene: Option<Scene>,
    pub pcb: Option<(Pcb, Scene)>,
    pub connecting: Option<Receiver<Connected>>,
    pub connected: bool,
    pub doc: Document,
    pub board_ready: Option<Prepared>,
    pub sheet_ready: Option<Prepared>,
    pub parse_ms: f64,
    pub scene_ms: f64,
    pub board_ms: f64,
}

pub enum Opening {
    Empty,
    Loading { path: PathBuf, result: Receiver<Result<Opened, String>>, gpu: Option<Sender<GpuParts>> },
    Failed { path: PathBuf, message: String },
    Ready,
}

pub struct Look {
    pub sheet_colors: Vec<(i32, Color4d)>,
    pub palette: Palette,
    pub theme: Option<super::layers_panel::colors::Theme>,
    pub viewport: [f64; 2],
    pub eeschema: EeschemaSettings,
    pub display: kelvin_render::pcb::DisplayOptions,
    pub hi_contrast_factor: f64,
    pub ratsnest_global: bool,
    pub ratsnest_curved: bool,
}

pub fn project_file(arg: &Path) -> Result<PathBuf, String> {
    if !arg.is_dir() {
        return Ok(arg.to_path_buf());
    }
    let entries = std::fs::read_dir(arg).map_err(|error| format!("{}: {error}", arg.display()))?;
    let mut projects: Vec<PathBuf> = entries.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "kicad_pro")).collect();
    projects.sort();
    projects.into_iter().next().ok_or_else(|| format!("{} holds no .kicad_pro file", arg.display()))
}

pub fn open(path: &Path, look: Look, waker: Option<Waker>) -> Result<Opened, String> {
    open_on(path, look, waker, None)
}

fn open_on(path: &Path, look: Look, waker: Option<Waker>, gpu: Option<Receiver<GpuParts>>) -> Result<Opened, String> {
    let started = Instant::now();
    let (board_renderer, sheet_renderer) = match gpu {
        Some(parts) => {
            let ((board_send, board_renderer), (sheet_send, sheet_renderer)) = (channel(), channel());
            std::thread::Builder::new()
                .name("kelvin-open-gpu".into())
                .spawn(move || {
                    let Ok(parts) = parts.recv() else { return };
                    let _ = board_send.send((parts.clone(), parts.renderer()));
                    let _ = sheet_send.send((parts.clone(), parts.renderer()));
                })
                .expect("the renderer thread starts");
            (Some(board_renderer), Some(sheet_renderer))
        }
        None => (None, None),
    };
    let file = project_file(path)?;
    let engine = Engine::open(&file).map_err(|error| error.to_string())?;
    engine.prepare_board_lookups_later();
    let built = engine.design().board.as_ref().zip(engine.design().connectivity());
    let connecting = match built {
        Some(_) => None,
        None => engine.design().board.as_ref().map(|(_, board)| spawn_connectivity(board.clone(), waker)),
    };
    let connected = built.is_some();
    let rules = Rules { global: look.ratsnest_global, mode: Appearance::from_engine(&engine).ratsnest_mode, curved: look.ratsnest_curved };
    let parse_ms = started.elapsed().as_secs_f64() * 1000.0;
    let Look { sheet_colors, palette, theme, viewport, eeschema, display, hi_contrast_factor, .. } = look;
    let (layers, active_layer) = layer_rows(&engine);
    let board = engine.design().board.as_ref().map(|(_, board)| {
        let visibility = Visibility { layers: visible_layers(&layers), ..Visibility::all() };
        let (drawing_sheet, file_name) = board_page_source(&engine);
        (board.clone(), ViewOptions { visibility, active_layer: i32::from(active_layer.0), palette, theme, display, hi_contrast_factor, drawing_sheet, file_name, ..ViewOptions::default() })
    });
    let (board_side, (sheets, doc, sheet_scene, sheet_ready, scene_ms)) = std::thread::scope(|s| {
        let board_side = s.spawn(move || {
            let started = Instant::now();
            let mut pcb = board.map(|(board, view)| {
                let (mut pcb, mut scene) = Pcb::new(&board, view, viewport, FIT_MARGIN);
                if let Some((_, connectivity)) = built {
                    pcb.set_ratsnest_rules(&mut scene, rules);
                    pcb.connect(&mut scene, &board, Connected::from_connectivity(&board, connectivity));
                }
                (pcb, scene)
            });
            let board_ms = started.elapsed().as_secs_f64() * 1000.0;
            let board_ready = pcb.as_mut().zip(board_renderer.and_then(|made| made.recv().ok())).map(|((_, scene), (parts, renderer))| parts.uploaded(renderer, scene));
            (pcb, board_ready, board_ms)
        });
        let started = Instant::now();
        let mut sheets = engine.design().schematic.as_ref().map(|schematic| Sheets::new(schematic, engine.project.as_ref()));
        let doc = Document::from_engine(&engine, &sheets.as_ref().map(|s| s.entries.iter().map(|e| e.path.clone()).collect::<Vec<_>>()).unwrap_or_default());
        let sheet_scene = match (engine.design().schematic.as_ref(), sheets.as_mut()) {
            (Some(_), Some(sheets)) => Some(sheets.build(engine.design(), sheet_colors, &eeschema)),
            _ => None,
        };
        let scene_ms = started.elapsed().as_secs_f64() * 1000.0;
        let mut sheet_scene = sheet_scene;
        let sheet_ready = sheet_scene.as_mut().zip(sheet_renderer.and_then(|made| made.recv().ok())).map(|(scene, (parts, renderer))| parts.uploaded(renderer, scene));
        (board_side.join().unwrap_or_else(|panic| std::panic::resume_unwind(panic)), (sheets, doc, sheet_scene, sheet_ready, scene_ms))
    });
    let (pcb, board_ready, board_ms) = board_side;
    Ok(Opened { engine, sheets, sheet_scene, pcb, connecting, connected, doc, board_ready, sheet_ready, parse_ms, scene_ms, board_ms })
}

pub fn spawn(path: PathBuf, look: Look, waker: Waker) -> Opening {
    let (send, result) = channel();
    let (gpu, parts) = channel();
    let from = path.clone();
    std::thread::Builder::new()
        .name("kelvin-open".into())
        .spawn(move || {
            let _ = send.send(open_on(&from, look, Some(waker.clone()), Some(parts)));
            waker();
        })
        .expect("the open thread starts");
    Opening::Loading { path, result, gpu: Some(gpu) }
}
