// Port of KiCad 10.0.8 3d-viewer/3d_canvas/eda_3d_canvas.cpp (SetView3D, the mouse handlers, DisplayStatus),
// common/gal/hidpi_gl_3D_canvas.cpp (OnMouseMoveCamera, OnMouseWheelCamera), 3d-viewer/3d_viewer/tools/
// eda_3d_controller.cpp (the actions of the 3D viewer), 3d-viewer/3d_viewer/eda_3d_viewer_frame.cpp (LoadSettings,
// NewDisplay) and 3d-viewer/3d_rendering/raytracing/shapes3D/bbox_3d_ray.cpp (BBOX_3D::Intersect): the 3D view of
// the open board.

mod gpu;
mod stage;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex};
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::Instant;

use kelvin_engine::pcb::board::Board;
use kelvin_engine::pcb::export::vrml::loaded_board;
use kelvin_engine::pcb::item_bbox::footprint_bbox;
use kelvin_engine::pcb::model3d::cache::ModelCache;
use kelvin_engine::pcb::model3d::viewer::board_adapter::{BoardAdapter, FOLLOW_PLOT_SETTINGS, RANGE_SCALE_3D};
use kelvin_engine::project::project_file::ProjectFile;
use kelvin_engine::settings::eda_3d_viewer_settings::Eda3dViewerSettings;
use kelvin_render::model3d::camera::{CameraInterpolation, ProjectionType, TrackBall, View3dType};
use kelvin_render::model3d::glm::{self, Vec3};
use kelvin_render::model3d::render_3d_opengl::SceneLists;
use kelvin_render::model3d::{create_scene, dimension_shapes};

use super::keymap::Action;
use super::{HEADLESS_OPEN_AT, State, View};

pub use gpu::Viewer3dGpu;
pub use stage::{stage, status};

pub const MARK: u32 = 0x6B33;
const ROTATION_INCREMENT: f64 = 10.0;
const DELTA_MOVE_STEP_FACTOR: f32 = 0.7;
const WHEEL_ZOOM: f32 = 1.1;
const ZOOM_STEP: f32 = 1.26;

/// The status messages of `BOARD_ADAPTER::InitSettings` and `RENDER_3D_OPENGL::reload` at the steps that the build
/// reports.
const STAGES: [&str; 4] = ["Build board outline", "Load OpenGL: board", "Loading 3D models...", "Load OpenGL: layers"];

/// The board's 3D settings and display lists, built on a thread of their own.
pub struct Built {
    pub adapter: BoardAdapter,
    pub lists: SceneLists,
    pub warning: Option<String>,
    pub seconds: f64,
}

struct Running {
    result: Receiver<Result<Built, String>>,
    stage: Arc<AtomicU8>,
}

pub struct Viewer3d {
    pub camera: TrackBall,
    pub built: Option<Built>,
    pub failed: Option<String>,
    running: Option<Running>,
    stale: bool,
    /// Counts the builds, so that the GPU side uploads each new one once.
    pub generation: u64,
    /// `m_mouse_is_moving`: a drag or a wheel moved the camera since the last button press.
    mouse_is_moving: bool,
    /// Device pixels per point, from the last frame.
    pub scale: f32,
    /// The project's `S3D_CACHE`, kept across builds, with the board directory that it resolves from.
    model_cache: Option<(PathBuf, Arc<Mutex<ModelCache>>)>,
}

impl Default for Viewer3d {
    fn default() -> Viewer3d {
        Viewer3d {
            camera: TrackBall::new(2.0 * RANGE_SCALE_3D),
            built: None,
            failed: None,
            running: None,
            stale: true,
            generation: 0,
            mouse_is_moving: false,
            scale: 1.0,
            model_cache: None,
        }
    }
}

/// `EDA_3D_VIEWER_FRAME::LoadSettings` on the defaults of `EDA_3D_VIEWER_SETTINGS`: its preset is the legacy flag,
/// which the frame turns into `FOLLOW_PLOT_SETTINGS` without the stackup colours.
fn viewer_settings() -> Eda3dViewerSettings {
    let mut cfg = Eda3dViewerSettings::default();
    cfg.use_stackup_colors = false;
    cfg.current_layer_preset = FOLLOW_PLOT_SETTINGS.to_owned();
    cfg
}

/// `EDA_3D_VIEWER_FRAME::NewDisplay`: `BOARD_ADAPTER::InitSettings` and `RENDER_3D_OPENGL::reload`.
fn build(board: Board, project: Option<ProjectFile>, cache: &Mutex<ModelCache>, stage: &AtomicU8) -> Result<Built, String> {
    let started = Instant::now();
    let (board, connectivity) = loaded_board(&board, project.as_ref());
    let board = Arc::new(board);
    let mut adapter = BoardAdapter::new(board.clone(), Arc::new(connectivity), dimension_shapes, viewer_settings());
    let visible = adapter.visible_layers();
    adapter.set_visible_layers(&visible);
    let footprint_box = |index: usize| footprint_bbox(&board, &board.footprints[index], true).unwrap_or_default();
    let warning = adapter.init_settings(&footprint_box).map_err(|error| error.message)?;
    stage.store(1, Ordering::Relaxed);
    let mut scene = create_scene::reload(&adapter, &mut TrackBall::new(2.0 * RANGE_SCALE_3D));
    stage.store(2, Ordering::Relaxed);
    let mut cache = cache.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    scene.models = create_scene::load_3d_models(&adapter, &mut cache);
    stage.store(3, Ordering::Relaxed);
    let lists = SceneLists::new(&scene);
    Ok(Built { adapter, lists, warning, seconds: started.elapsed().as_secs_f64() })
}

/// `BBOX_3D::Intersect( const RAY&, float* )`: the distance along the ray to the box. A slab test, which gives the
/// same distance as KiCad's ray slopes for a ray that starts outside the box.
fn intersect(min: Vec3, max: Vec3, origin: Vec3, direction: Vec3) -> Option<f32> {
    let (mut near, mut far) = (f32::NEG_INFINITY, f32::INFINITY);
    for axis in 0..3 {
        let inverse = 1.0 / direction[axis];
        let (a, b) = ((min[axis] - origin[axis]) * inverse, (max[axis] - origin[axis]) * inverse);
        near = near.max(a.min(b));
        far = far.min(a.max(b));
    }
    (near <= far && far >= 0.0).then_some(near)
}

impl Viewer3d {
    pub fn building(&self) -> bool {
        self.running.is_some()
    }

    pub fn stage(&self) -> &'static str {
        self.running.as_ref().map_or("", |running| STAGES[usize::from(running.stage.load(Ordering::Relaxed)).min(STAGES.len() - 1)])
    }

    pub fn board_changed(&mut self) {
        self.stale = true;
    }

    /// `delta_move` of `SetView3D` and `OnMouseWheelCamera`.
    fn delta_move(&self) -> f32 {
        DELTA_MOVE_STEP_FACTOR * self.camera.zoom
    }

    /// `request_start_moving_camera` with the animation off: the keys of the viewer move the camera at once.
    fn finish_move(&mut self) {
        self.camera.interpolate(1.0);
    }

    /// `EDA_3D_CANVAS::SetView3D` for the views and the flip.
    fn view(&mut self, view: View3dType) {
        self.camera.interpolation_mode = CameraInterpolation::Bezier;
        self.camera.set_t0_and_t1_current_t();
        self.camera.view_command_t1(view);
        self.finish_move();
    }

    /// `EDA_3D_CANVAS::SetView3D` for `VIEW3D_PAN_*`.
    fn pan_by(&mut self, delta: Vec3) {
        self.camera.interpolation_mode = CameraInterpolation::Linear;
        self.camera.set_t0_and_t1_current_t();
        self.camera.pan_t1(delta);
        self.finish_move();
    }

    /// `EDA_3D_CANVAS::SetView3D` for `VIEW3D_FIT_SCREEN`.
    fn fit_screen(&mut self) {
        self.camera.interpolation_mode = CameraInterpolation::Bezier;
        self.camera.set_t0_and_t1_current_t();
        self.camera.reset_t1();
        self.finish_move();
    }

    /// `EDA_3D_CANVAS::SetView3D` for `VIEW3D_ZOOM_IN` and `VIEW3D_ZOOM_OUT`.
    fn zoom_step(&mut self, factor: f32) {
        self.camera.interpolation_mode = CameraInterpolation::Bezier;
        self.camera.set_t0_and_t1_current_t();
        if self.camera.zoom_t1(factor) {
            self.finish_move();
        }
    }

    /// `EDA_3D_CANVAS::move_pivot_based_on_cur_mouse_position`.
    fn move_pivot(&mut self) {
        let Some(built) = &self.built else { return };
        let Some((origin, direction)) = self.camera.make_ray_at_current_mouse_position() else { return };
        let bbox = &built.adapter.board_bounding_box;
        let Some(hit) = intersect(bbox.min, bbox.max, origin, direction) else { return };
        self.camera.interpolation_mode = CameraInterpolation::Bezier;
        self.camera.set_t0_and_t1_current_t();
        self.camera.set_look_at_pos_t1(glm::add(origin, glm::scale(direction, hit)));
        self.camera.reset_xy_pos_t1();
        self.finish_move();
    }

    /// `CAMERA::Zoom` about the pointer: the camera pans so that the point under the pointer stays there.
    fn zoom_about(&mut self, native: [f32; 2], factor: f32) -> bool {
        let camera = &mut self.camera;
        let [width, height] = camera.window_size.map(|size| size as f32);
        let half_height = match camera.projection_type {
            ProjectionType::Ortho => glm::length(camera.camera_pos_init) * camera.zoom * camera.frustum.tang,
            ProjectionType::Perspective => -camera.camera_pos[2] * camera.frustum.tang,
        };
        let before = camera.zoom;
        if !camera.zoom(factor) {
            return false;
        }
        let applied = before / camera.zoom;
        let ndc = [2.0 * native[0] / width - 1.0, 1.0 - 2.0 * native[1] / height];
        let shift = 1.0 / applied - 1.0;
        camera.pan([ndc[0] * camera.frustum.ratio * half_height * shift, ndc[1] * half_height * shift, 0.0]);
        true
    }
}

impl State {
    /// Starts a build of the 3D view when the board changed since the last one.
    pub fn start_3d_build(&mut self, force: bool) {
        let viewer = &mut self.viewer3d;
        if viewer.running.is_some() || !(force || viewer.stale) {
            return;
        }
        let Some(engine) = &self.engine else { return };
        let Some((path, board)) = engine.design().board.as_ref() else { return };
        let board_dir = path.parent().unwrap_or(Path::new("")).to_path_buf();
        if viewer.model_cache.as_ref().is_none_or(|(dir, _)| *dir != board_dir) {
            let cache = ModelCache::new(engine.project.as_ref(), &board_dir);
            viewer.model_cache = Some((board_dir, Arc::new(Mutex::new(cache))));
        }
        let cache = viewer.model_cache.as_ref().map(|(_, cache)| cache.clone()).expect("the model cache was just set");
        let (board, project) = (board.clone(), engine.project.as_ref().map(|project| project.file.clone()));
        let (send, result) = channel();
        let stage = Arc::new(AtomicU8::new(0));
        let waker = self.waker.clone();
        let reported = stage.clone();
        std::thread::Builder::new()
            .name("kelvin-3d-view".into())
            .spawn(move || {
                let _ = send.send(build(board, project, &cache, &reported));
                if let Some(waker) = waker {
                    waker();
                }
            })
            .expect("the 3D view thread starts");
        viewer.stale = false;
        viewer.failed = None;
        viewer.running = Some(Running { result, stage });
    }

    /// Shows the 3D view once its thread has built it. A headless run waits for it from `HEADLESS_OPEN_AT` on, so that
    /// an earlier snapshot shows the build in progress.
    pub fn take_3d_build(&mut self, now: f64) -> bool {
        let viewer = &mut self.viewer3d;
        let Some(running) = &viewer.running else { return false };
        let received = match (rune::is_headless(), now >= HEADLESS_OPEN_AT) {
            (true, false) => return false,
            (true, true) => running.result.recv().map_err(|_| TryRecvError::Disconnected),
            (false, _) => running.result.try_recv(),
        };
        let result = match received {
            Err(TryRecvError::Empty) => return false,
            Err(TryRecvError::Disconnected) => Err("The 3D view stopped before it finished.".to_owned()),
            Ok(result) => result,
        };
        viewer.running = None;
        match result {
            Ok(built) => {
                eprintln!("kelvin: 3D view built in {:.0} ms, {} triangles", built.seconds * 1000.0, built.lists.vertices.len() / 3);
                viewer.camera.set_board_look_at_pos(built.adapter.board_center);
                viewer.generation += 1;
                let warning = built.warning.clone();
                viewer.built = Some(built);
                if let Some(warning) = warning {
                    self.toast("3D view", warning, false);
                }
            }
            Err(message) => viewer.failed = Some(message),
        }
        true
    }

    /// Leaves a first build that has not finished; the thread's result is dropped when it arrives.
    fn cancel_3d_build(&mut self) {
        self.viewer3d.running = None;
        self.viewer3d.stale = true;
        if self.viewer3d.built.is_none() {
            self.set_view(View::Board);
        }
    }

    pub fn show_3d_view(&mut self) {
        self.set_view(View::Board3d);
        self.start_3d_build(false);
    }

    /// `EDA_3D_CANVAS::DisplayStatus` into the status strip.
    pub fn read_3d_status(&mut self) {
        let camera = &self.viewer3d.camera;
        let shown = self.viewer3d.built.is_some();
        self.cursor.set(if shown { format!("dx {:3.2}  dy {:3.2}", camera.camera_pos[0], camera.camera_pos[1]) } else { String::new() });
        self.zoom.set(if shown { format!("{:3.2}", 1.0 / camera.zoom) } else { String::new() });
    }

    /// The actions of `EDA_3D_CONTROLLER` and the common zoom actions in the 3D view. False for an action that the
    /// 3D view leaves to the shell.
    pub fn run_3d(&mut self, action: Action) -> bool {
        if action == Action::ClearSelection && self.viewer3d.running.is_some() {
            self.cancel_3d_build();
            return true;
        }
        if action == Action::V3dReload {
            self.start_3d_build(true);
            return true;
        }
        let viewer = &mut self.viewer3d;
        let rotation = ROTATION_INCREMENT.to_radians() as f32;
        let delta_move = viewer.delta_move();
        match action {
            Action::V3dViewTop => viewer.view(View3dType::Top),
            Action::V3dViewBottom => viewer.view(View3dType::Bottom),
            Action::V3dViewLeft => viewer.view(View3dType::Left),
            Action::V3dViewRight => viewer.view(View3dType::Right),
            Action::V3dViewFront => viewer.view(View3dType::Front),
            Action::V3dViewBack => viewer.view(View3dType::Back),
            Action::V3dFlip => viewer.view(View3dType::Flip),
            Action::V3dHome | Action::ZoomFit => viewer.fit_screen(),
            Action::V3dPivot => viewer.move_pivot(),
            Action::V3dMoveLeft => viewer.pan_by([-delta_move, 0.0, 0.0]),
            Action::V3dMoveRight => viewer.pan_by([delta_move, 0.0, 0.0]),
            Action::V3dMoveUp => viewer.pan_by([0.0, delta_move, 0.0]),
            Action::V3dMoveDown => viewer.pan_by([0.0, -delta_move, 0.0]),
            Action::V3dRotateXcw => viewer.camera.rotate_x(-rotation),
            Action::V3dRotateXccw => viewer.camera.rotate_x(rotation),
            Action::V3dRotateYcw => viewer.camera.rotate_y(rotation),
            Action::V3dRotateYccw => viewer.camera.rotate_y(-rotation),
            Action::V3dRotateZcw => viewer.camera.rotate_z(-rotation),
            Action::V3dRotateZccw => viewer.camera.rotate_z(rotation),
            Action::V3dToggleOrtho => viewer.camera.toggle_projection(),
            Action::ZoomIn => viewer.zoom_step(ZOOM_STEP),
            Action::ZoomOut => viewer.zoom_step(1.0 / ZOOM_STEP),
            Action::ZoomSelection | Action::SelectAll | Action::Delete => {}
            _ => return false,
        }
        true
    }
}
