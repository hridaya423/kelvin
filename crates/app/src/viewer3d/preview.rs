// Port of KiCad 10.0.8 pcbnew/footprint_chooser_frame.cpp (the 3D page of the footprint chooser: the footprint with its models
// on a board of its own, drawn by the scene of the 3D viewer with a camera that the user turns by hand).

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicU8;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::sync::{Arc, Mutex};

use kelvin_engine::pcb::board::Board;
use kelvin_engine::pcb::footprint::Footprint;
use kelvin_engine::pcb::model3d::cache::ModelCache;
use kelvin_engine::pcb::model3d::viewer::board_adapter::RANGE_SCALE_3D;
use kelvin_render::model3d::camera::TrackBall;
use kelvin_render::model3d::spheres_gizmo::SpheresGizmo;
use rune::{Drag, El, Phase, Tx, WheelEvent, effect};

use super::{Built, WHEEL_ZOOM, appearance, build};
use crate::shell::{HEADLESS_OPEN_AT, State};

pub const PREVIEW_MARK: u32 = 0x6B34;
const TILT: f32 = -0.7;
const TURN: f32 = 0.6;
const FRAMING: f32 = 0.45;
const WIDE_FRAMING: f32 = 1.3;

pub struct Preview3d {
    pub lib_id: String,
    pub built: Option<Built>,
    pub failed: Option<String>,
    pub camera: TrackBall,
    pub gizmo: SpheresGizmo,
    pub generation: u64,
    pub scale: f32,
    framing: f32,
    pub moving: bool,
    running: Option<Receiver<Result<Built, String>>>,
    cache: Option<((PathBuf, bool), Arc<Mutex<ModelCache>>)>,
}

impl Default for Preview3d {
    fn default() -> Preview3d {
        Preview3d {
            lib_id: String::new(),
            built: None,
            failed: None,
            camera: TrackBall::new(2.0 * RANGE_SCALE_3D),
            gizmo: SpheresGizmo::default(),
            generation: 0,
            scale: 1.0,
            framing: FRAMING,
            moving: false,
            running: None,
            cache: None,
        }
    }
}

impl Preview3d {
    pub fn building(&self) -> bool {
        self.running.is_some()
    }

    pub(super) fn forget_models(&mut self) {
        self.cache = None;
        self.running = None;
        self.built = None;
        self.lib_id.clear();
    }

    pub(super) fn covers(&self, key: &str) -> bool {
        self.lib_id == key && (self.built.is_some() || self.running.is_some() || self.failed.is_some())
    }

    fn native(&self, x: f32, y: f32) -> [i32; 2] {
        [(x * self.scale).round() as i32, (y * self.scale).round() as i32]
    }

    pub fn drag(&mut self, drag: &Drag) {
        if self.built.is_none() || self.camera.window_size[0] <= 0 {
            return;
        }
        let native = self.native(drag.x, drag.y);
        match drag.phase {
            Phase::Down => self.moving = false,
            Phase::Move => {
                self.camera.drag(native);
                self.moving = true;
            }
            Phase::Up => self.moving = false,
        }
        self.camera.set_cur_mouse_position(native);
    }

    pub fn wheel(&mut self, e: &WheelEvent) -> bool {
        if self.built.is_none() || self.camera.window_size[0] <= 0 {
            return false;
        }
        let rotation = if e.dy != 0.0 { e.dy } else { e.dx };
        self.camera.zoom(if rotation > 0.0 { WHEEL_ZOOM } else { 1.0 / WHEEL_ZOOM })
    }
}

pub fn slot() -> El {
    effect(PREVIEW_MARK)
        .key("footprint-3d")
        .w_full()
        .h_full()
        .on_drag(|s: &mut State, d: &mut Drag, tx: &mut Tx| {
            s.viewer3d.preview.drag(d);
            tx.live_only();
        })
        .on_wheel(|s: &mut State, e: WheelEvent, tx: &mut Tx| {
            let moved = s.viewer3d.preview.wheel(&e);
            tx.live_only();
            moved
        })
}

impl State {
    pub fn start_footprint_3d(&mut self, lib_id: &str) {
        if self.viewer3d.preview.covers(lib_id) {
            return;
        }
        let footprint = self.engine.as_ref().map(|engine| engine.libraries().footprint(lib_id).map_err(|error| error.to_string()));
        self.start_preview(lib_id, footprint, false);
    }

    pub(super) fn start_preview(&mut self, key: &str, footprint: Option<Result<Footprint, String>>, wide: bool) {
        let viewer = &mut self.viewer3d;
        viewer.preview.framing = if wide { WIDE_FRAMING } else { FRAMING };
        viewer.preview.running = None;
        viewer.preview.built = None;
        viewer.preview.failed = None;
        viewer.preview.lib_id = key.to_owned();
        if !viewer.settings_loaded {
            viewer.cfg = appearance::load_settings();
            viewer.settings_loaded = true;
        }
        let chrome = self.theme.c.ground.premul_srgb(1.0);
        let palette = self.ui.layer_colors;
        let Some(engine) = &self.engine else { return };
        let footprint = match footprint {
            Some(Ok(footprint)) => footprint,
            Some(Err(error)) => {
                viewer.preview.failed = Some(error);
                return;
            }
            None => return,
        };
        let mut board = Board::default();
        board.footprints.push(footprint.into());
        let board_dir = engine.design().board.as_ref().and_then(|(path, _)| path.parent().map(Path::to_path_buf)).unwrap_or_default();
        let parts = viewer.shown_parts();
        let key = (board_dir, parts.fill_missing);
        if viewer.preview.cache.as_ref().is_none_or(|(known, _)| *known != key) {
            let cache = parts.model_cache(engine.project.as_ref(), &key.0);
            viewer.preview.cache = Some((key, Arc::new(Mutex::new(cache))));
        }
        let cache = viewer.preview.cache.as_ref().map(|(_, cache)| cache.clone()).expect("the model cache was just set");
        let (project, cfg, colors) = (engine.project.as_ref().map(|project| project.file.clone()), viewer.cfg.clone(), palette.solid(viewer.color_settings.clone()));
        let synthesized = parts.synthesized();
        let (send, result) = channel();
        let waker = self.waker.clone();
        std::thread::Builder::new()
            .name("kelvin-footprint-3d".into())
            .spawn(move || {
                let _ = send.send(build(Arc::new(board), project, cfg, colors, chrome, &cache, synthesized, &AtomicU8::new(0)));
                if let Some(waker) = waker {
                    waker();
                }
            })
            .expect("the footprint 3D thread starts");
        self.viewer3d.preview.running = Some(result);
    }

    pub fn take_footprint_3d(&mut self, now: f64) -> bool {
        let received = self.take_preview_result(now);
        self.refresh_models_preview();
        received
    }

    fn take_preview_result(&mut self, now: f64) -> bool {
        let cfg = self.viewer3d.cfg.clone();
        let preview = &mut self.viewer3d.preview;
        let Some(running) = &preview.running else { return false };
        let received = match (rune::is_headless(), now >= HEADLESS_OPEN_AT) {
            (true, false) => return false,
            (true, true) => running.recv().map_err(|_| TryRecvError::Disconnected),
            (false, _) => running.try_recv(),
        };
        let result = match received {
            Err(TryRecvError::Empty) => return false,
            Err(TryRecvError::Disconnected) => Err("The 3D view stopped before it finished.".to_owned()),
            Ok(result) => result,
        };
        preview.running = None;
        match result {
            Ok(mut built) => {
                built.adapter.cfg = cfg;
                preview.camera = TrackBall::new(2.0 * RANGE_SCALE_3D);
                preview.camera.set_board_look_at_pos(built.adapter.board_center);
                preview.camera.rotate_x(TILT);
                preview.camera.rotate_z(TURN);
                preview.camera.zoom(preview.framing);
                preview.generation += 1;
                preview.built = Some(built);
            }
            Err(message) => preview.failed = Some(message),
        }
        true
    }
}
