use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError, channel};

use kelvin_engine::pcb::model3d::viewer::board_adapter::{BoardAdapter, FOLLOW_PLOT_SETTINGS, LayerFlags};
use kelvin_engine::project::user_settings_dir;
use kelvin_engine::settings::eda_3d_viewer_settings::Eda3dViewerSettings;
use kelvin_engine::settings::layer_ids::{LAYER_3D_SILKSCREEN_BOTTOM, LAYER_3D_SILKSCREEN_TOP, LAYER_3D_SOLDERMASK_BOTTOM, LAYER_3D_SOLDERMASK_TOP};
use kelvin_render::model3d::camera::TrackBall;
use kelvin_render::model3d::{encode_png, glm};
use kelvin_render::model3d::pbr::{Backdrop, Instances, PlaceKey, Preset, Studio, StudioHeadless, StudioScene, View, instances, place_key};
use serde_json::{Value, json};

use super::Viewer3d;
use crate::shell::State;
use crate::shell::keymap::Action;

const FILE: &str = "kelvin.json";
pub const STILL_SIZE: (u32, u32) = (3840, 2160);
pub const TURNTABLE_SIZE: (u32, u32) = (1920, 1080);
pub const TURNTABLE_FRAMES: u32 = 120;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Look {
    pub studio: bool,
    pub preset: Preset,
}

impl Default for Look {
    fn default() -> Look {
        Look { studio: true, preset: Preset::default() }
    }
}

fn read(dir: &Path) -> Result<Value, String> {
    let path = dir.join(FILE);
    match std::fs::read_to_string(&path) {
        Ok(text) => serde_json::from_str(&text).map_err(|error| format!("{} is not valid JSON ({error}); fix or delete it", path.display())),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(json!({})),
        Err(error) => Err(format!("{}: {error}", path.display())),
    }
}

pub fn load(dir: &Path) -> Look {
    let settings = read(dir).unwrap_or_else(|_| json!({}));
    let studio = settings.pointer("/viewer3d/look").and_then(Value::as_str) != Some("classic");
    let preset = settings.pointer("/viewer3d/lighting").and_then(Value::as_str).and_then(Preset::from_key).unwrap_or_default();
    Look { studio, preset }
}

pub fn save(dir: &Path, look: Look) -> Result<(), String> {
    let mut settings = read(dir)?;
    settings["viewer3d"] = json!({ "look": if look.studio { "studio" } else { "classic" }, "lighting": look.preset.key() });
    std::fs::create_dir_all(dir).map_err(|error| format!("{}: {error}", dir.display()))?;
    let path = dir.join(FILE);
    kelvin_engine::atomic_file::write(&path, serde_json::to_string_pretty(&settings).expect("a JSON value serializes").as_bytes()).map_err(|error| format!("{}: {error}", path.display()))
}

pub fn at_start() -> Look {
    if crate::dialogs::session_only() {
        return Look::default();
    }
    user_settings_dir().map_or_else(Look::default, |dir| load(&dir))
}

const AS_MADE: [i32; 4] = [LAYER_3D_SOLDERMASK_TOP, LAYER_3D_SOLDERMASK_BOTTOM, LAYER_3D_SILKSCREEN_TOP, LAYER_3D_SILKSCREEN_BOTTOM];

pub(super) fn as_made_settings(adapter: &BoardAdapter) -> Option<(Eda3dViewerSettings, LayerFlags)> {
    let mut visible = adapter.visible_layers();
    if adapter.cfg.current_layer_preset != FOLLOW_PLOT_SETTINGS || AS_MADE.iter().all(|layer| visible.test(*layer)) {
        return None;
    }
    for layer in AS_MADE {
        visible.set(layer, true);
    }
    let mut cfg = adapter.cfg.clone();
    cfg.current_layer_preset = String::new();
    Some((cfg, visible))
}

pub struct StudioGpu {
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    pub studio: Studio,
}

impl StudioGpu {
    pub fn offscreen(&self, size: (u32, u32)) -> StudioHeadless {
        StudioHeadless::on(self.device.clone(), self.queue.clone(), self.studio.share(&self.device), size)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shot {
    Still,
    Turntable,
}

pub struct Capture {
    pub shot: Shot,
    result: Option<Receiver<Result<String, String>>>,
}

fn preset_of(action: Action) -> Option<Preset> {
    match action {
        Action::V3dLightingPorcelain => Some(Preset::Porcelain),
        Action::V3dLightingDarkLab => Some(Preset::DarkLab),
        Action::V3dLightingWarmDesk => Some(Preset::WarmDesk),
        _ => None,
    }
}

pub fn lighting_action(preset: Preset) -> Action {
    match preset {
        Preset::Porcelain => Action::V3dLightingPorcelain,
        Preset::DarkLab => Action::V3dLightingDarkLab,
        Preset::WarmDesk => Action::V3dLightingWarmDesk,
    }
}

fn free_path(dir: &Path, stem: &str, extension: &str) -> PathBuf {
    let first = dir.join(format!("{stem}.{extension}"));
    if !first.exists() {
        return first;
    }
    (2..).map(|n| dir.join(format!("{stem}-{n}.{extension}"))).find(|path| !path.exists()).expect("a free name exists")
}

struct Job {
    scene: Arc<StudioScene>,
    instances: Instances,
    key: PlaceKey,
    camera: TrackBall,
    preset: Preset,
    selection: [f32; 3],
}

#[cfg(windows)]
fn quiet(command: &mut std::process::Command) {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    command.creation_flags(CREATE_NO_WINDOW);
}

#[cfg(not(windows))]
fn quiet(_: &mut std::process::Command) {}

pub fn fitted(view: [i32; 2], frame: (u32, u32)) -> (u32, u32) {
    let (width, height) = (view[0].max(1) as f64, view[1].max(1) as f64);
    let scale = (frame.0 as f64 / width).min(frame.1 as f64 / height);
    (((width * scale).round() as u32).max(1), ((height * scale).round() as u32).max(1))
}

fn reach(camera: &TrackBall, low: [f32; 3], high: [f32; 3]) -> f32 {
    let view_proj = glm::mul(&camera.projection_matrix, &camera.view_matrix);
    (0..8)
        .map(|corner| {
            let pick = |axis: usize| if corner & (1 << axis) == 0 { low[axis] } else { high[axis] };
            let clip = glm::mul_vec4(&view_proj, [pick(0), pick(1), pick(2), 1.0]);
            if clip[3] > 0.0 { clip[0].abs().max(clip[1].abs()) / clip[3] } else { f32::INFINITY }
        })
        .fold(0.0, f32::max)
}

fn widest_turn(camera: &TrackBall, low: [f32; 3], high: [f32; 3]) -> f32 {
    let mut turned = camera.clone();
    (0..TURNTABLE_FRAMES)
        .map(|_| {
            let reached = reach(&turned, low, high);
            turned.rotate_z(std::f32::consts::TAU / TURNTABLE_FRAMES as f32);
            reached
        })
        .fold(0.0, f32::max)
}

fn turntable_camera(mut camera: TrackBall, low: [f32; 3], high: [f32; 3]) -> TrackBall {
    let start = reach(&camera, low, high);
    if !(start > 0.0 && start <= 1.0) {
        return camera;
    }
    for _ in 0..4 {
        let widest = widest_turn(&camera, low, high);
        if widest <= start * 1.01 {
            break;
        }
        let mut out = camera.clone();
        out.zoom(widest / start);
        let mut other = camera.clone();
        other.zoom(start / widest);
        camera = if widest_turn(&out, low, high) <= widest_turn(&other, low, high) { out } else { other };
    }
    camera
}

fn shoot(job: Job, mut headless: StudioHeadless, size: (u32, u32), shot: Shot, dir: &Path, stem: &str) -> Result<String, String> {
    let mut camera = job.camera;
    camera.set_cur_window_size([size.0 as i32, size.1 as i32]);
    let make = || job.instances.clone();
    if shot == Shot::Still {
        let view = View { camera: &camera, preset: job.preset, key: job.key.clone(), backdrop: Backdrop::Clear, selection: job.selection };
        headless.draw(&job.scene, &view, &make);
        let path = free_path(dir, &format!("{stem}-studio"), "png");
        std::fs::write(&path, encode_png(&headless.rgba(), size)).map_err(|error| format!("{}: {error}", path.display()))?;
        return Ok(path.display().to_string());
    }
    camera = turntable_camera(camera, job.scene.bounds_min, job.scene.bounds_max);
    let folder = free_path(dir, &format!("{stem}-turntable"), "frames");
    std::fs::create_dir_all(&folder).map_err(|error| format!("{}: {error}", folder.display()))?;
    for frame in 0..TURNTABLE_FRAMES {
        if frame > 0 {
            camera.rotate_z(std::f32::consts::TAU / TURNTABLE_FRAMES as f32);
        }
        let view = View { camera: &camera, preset: job.preset, key: job.key.clone(), backdrop: Backdrop::Studio, selection: job.selection };
        headless.draw(&job.scene, &view, &make);
        let path = folder.join(format!("{stem}-{:04}.png", frame + 1));
        std::fs::write(&path, encode_png(&headless.rgba(), size)).map_err(|error| format!("{}: {error}", path.display()))?;
    }
    let pattern = folder.join(format!("{stem}-%04d.png"));
    let mp4 = folder.join(format!("{stem}.mp4"));
    let mut ffmpeg = std::process::Command::new("ffmpeg");
    ffmpeg
        .args(["-y", "-loglevel", "error", "-framerate", "30", "-i"])
        .arg(&pattern)
        .args(["-c:v", "libx264", "-pix_fmt", "yuv420p", "-crf", "16", "-vf", "pad=ceil(iw/2)*2:ceil(ih/2)*2"])
        .arg(&mp4)
        .stdin(std::process::Stdio::null());
    quiet(&mut ffmpeg);
    let encoded = ffmpeg.status().is_ok_and(|status| status.success());
    Ok(if encoded { mp4.display().to_string() } else { folder.display().to_string() })
}

impl Viewer3d {
    pub fn capturing(&self) -> bool {
        self.capture.is_some()
    }

    pub fn studio_shown(&self) -> bool {
        self.look.studio && self.cfg.render_engine == 0
    }

    pub fn selection_color(&self) -> [f32; 3] {
        let color = &self.cfg.render_opengl_selection_color;
        [color.r as f32, color.g as f32, color.b as f32]
    }

    pub fn studio_key(&self, built: &super::Built, highlighted: &[usize]) -> PlaceKey {
        place_key(&built.adapter, &built.studio, highlighted)
    }

    pub fn studio_instances(&self, built: &super::Built, highlighted: &[usize]) -> (PlaceKey, Instances) {
        (self.studio_key(built, highlighted), instances(&built.adapter, &built.studio, highlighted))
    }

    pub fn capture_waits_for_gpu(&self) -> bool {
        self.capture.as_ref().is_some_and(|capture| capture.result.is_none())
    }
}

enum Launch {
    Started(Receiver<Result<String, String>>),
    Wait,
    Failed(&'static str),
}

impl State {
    fn set_look(&mut self, look: Look) {
        if look.studio && self.viewer3d.cfg.render_engine != 0 {
            self.viewer3d.set_cfg(|cfg| cfg.render_engine = 0);
            self.viewer3d.tracing.invalidate();
        }
        let before = self.viewer3d.shown_parts();
        self.viewer3d.look = look;
        if self.viewer3d.shown_parts() != before {
            self.refresh_model_parts();
        }
        if !crate::dialogs::session_only()
            && let Some(dir) = user_settings_dir()
            && let Err(reason) = save(&dir, look)
        {
            self.toast("3D look not saved", reason, false);
        }
    }

    pub(super) fn run_studio(&mut self, action: Action) -> bool {
        let look = self.viewer3d.look;
        match action {
            Action::V3dStudioLook => self.set_look(Look { studio: true, ..look }),
            Action::V3dClassicLook => self.set_look(Look { studio: false, ..look }),
            Action::V3dCaptureStill => self.start_studio_capture(Shot::Still),
            Action::V3dCaptureTurntable => self.start_studio_capture(Shot::Turntable),
            Action::V3dFetchModels => self.fetch_stock_models(),
            _ => match preset_of(action) {
                Some(preset) => self.set_look(Look { studio: true, preset }),
                None => return false,
            },
        }
        true
    }

    pub(super) fn studio_checked(&self, action: Action) -> Option<bool> {
        let viewer = &self.viewer3d;
        match action {
            Action::V3dStudioLook => Some(viewer.studio_shown()),
            Action::V3dClassicLook => Some(!viewer.studio_shown()),
            _ => preset_of(action).map(|preset| viewer.studio_shown() && viewer.look.preset == preset),
        }
    }

    fn start_studio_capture(&mut self, shot: Shot) {
        if self.viewer3d.capture.is_some() {
            self.toast("Studio capture", "A capture is still running.", false);
            return;
        }
        self.viewer3d.capture = Some(Capture { shot, result: None });
    }

    fn launch_studio_capture(&mut self, shot: Shot) -> Launch {
        let Some((path, _)) = self.engine.as_ref().and_then(|engine| engine.design().board.as_ref()) else {
            return Launch::Failed("Save the board first: a capture is written next to the board file.");
        };
        let dir = path.parent().unwrap_or(Path::new("")).to_path_buf();
        let stem = path.file_stem().map(|stem| stem.to_string_lossy().into_owned()).unwrap_or_else(|| "board".to_owned());
        let viewer = &self.viewer3d;
        let Some(built) = viewer.built.as_ref() else { return Launch::Failed("There is no 3D view to capture.") };
        let Some(gpu) = viewer.studio_gpu.as_ref() else { return Launch::Wait };
        let highlighted = viewer.highlighted_footprints(built, &self.selected);
        let (key, instances) = viewer.studio_instances(built, &highlighted);
        let size = fitted(viewer.camera.window_size, if shot == Shot::Still { STILL_SIZE } else { TURNTABLE_SIZE });
        let headless = gpu.offscreen(size);
        let job = Job { scene: built.studio.clone(), instances, key, camera: viewer.camera.clone(), preset: viewer.look.preset, selection: viewer.selection_color() };
        let (send, result) = channel();
        let waker = self.waker.clone();
        let started = std::thread::Builder::new().name("kelvin-studio-capture".into()).spawn(move || {
            let _ = send.send(shoot(job, headless, size, shot, &dir, &stem));
            if let Some(waker) = waker {
                waker();
            }
        });
        if started.is_err() {
            return Launch::Failed("The capture thread could not start.");
        }
        let what = if shot == Shot::Still { "a 4K picture" } else { "a turntable of 120 frames" };
        self.toast("Studio capture", format!("Rendering {what}\u{2026}"), false);
        Launch::Started(result)
    }

    pub fn take_studio_capture(&mut self) -> bool {
        let Some(capture) = &self.viewer3d.capture else { return false };
        let shot = capture.shot;
        if capture.result.is_none() {
            let viewer = &self.viewer3d;
            if viewer.built.is_none() || viewer.building() || viewer.camera.window_size[0] <= 0 {
                if viewer.built.is_none() && !viewer.building() {
                    self.viewer3d.capture = None;
                    self.toast("Studio capture failed", "There is no 3D view to capture.", false);
                    return true;
                }
                return false;
            }
            match self.launch_studio_capture(shot) {
                Launch::Started(result) => self.viewer3d.capture = Some(Capture { shot, result: Some(result) }),
                Launch::Wait => return false,
                Launch::Failed(reason) => {
                    self.viewer3d.capture = None;
                    self.toast("Studio capture failed", reason, false);
                }
            }
            return true;
        }
        let Some(result) = &self.viewer3d.capture.as_ref().and_then(|capture| capture.result.as_ref()) else { return false };
        let received = if rune::is_headless() { result.recv().map_err(|_| TryRecvError::Disconnected) } else { result.try_recv() };
        let outcome = match received {
            Err(TryRecvError::Empty) => return false,
            Err(TryRecvError::Disconnected) => Err("The capture stopped before it finished.".to_owned()),
            Ok(outcome) => outcome,
        };
        self.viewer3d.capture = None;
        match (outcome, shot) {
            (Ok(path), Shot::Still) => self.toast("Picture saved", path, false),
            (Ok(path), Shot::Turntable) => self.toast("Turntable saved", path, false),
            (Err(message), _) => self.toast("Studio capture failed", message, false),
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::{Look, STILL_SIZE, fitted, load, reach, save, turntable_camera, widest_turn};
    use kelvin_render::model3d::camera::TrackBall;
    use kelvin_render::model3d::pbr::Preset;

    #[test]
    fn a_capture_keeps_the_shape_of_the_view_inside_4k() {
        assert_eq!(fitted([2380, 1800], STILL_SIZE), (2856, 2160));
        assert_eq!(fitted([2880, 1620], STILL_SIZE), (3840, 2160));
        assert_eq!(fitted([1000, 200], STILL_SIZE), (3840, 768));
    }

    #[test]
    fn a_broken_settings_file_is_not_overwritten() {
        let dir = std::env::temp_dir().join(format!("kelvin-look-broken-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("kelvin.json"), "{ not json").unwrap();
        assert!(save(&dir, Look::default()).is_err());
        assert_eq!(std::fs::read_to_string(dir.join("kelvin.json")).unwrap(), "{ not json");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_look_survives_a_restart_and_keeps_other_settings() {
        let dir = std::env::temp_dir().join(format!("kelvin-look-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("kelvin.json"), r#"{"rendering":{"adapter":"high"}}"#).unwrap();
        assert_eq!(load(&dir), Look::default());
        save(&dir, Look { studio: false, preset: Preset::WarmDesk }).unwrap();
        assert_eq!(load(&dir), Look { studio: false, preset: Preset::WarmDesk });
        let text = std::fs::read_to_string(dir.join("kelvin.json")).unwrap();
        assert!(text.contains("\"adapter\": \"high\""));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_turntable_keeps_a_board_that_fits_the_first_frame_inside_every_frame() {
        let mut camera = TrackBall::new(2.0);
        camera.set_cur_window_size([1920, 1080]);
        let (low, high) = ([-0.9, -0.55, -0.02], [0.9, 0.55, 0.02]);
        let start = reach(&camera, low, high);
        assert!(start > 0.0 && start <= 1.0 && widest_turn(&camera, low, high) > 1.0, "the board fits the first frame and leaves the turned ones: {start}");
        let turned = turntable_camera(camera.clone(), low, high);
        assert!(widest_turn(&turned, low, high) <= start * 1.01, "{} > {start}", widest_turn(&turned, low, high));

        camera.zoom(0.25);
        let close = reach(&camera, low, high);
        assert!(close > 1.0);
        assert_eq!(turntable_camera(camera.clone(), low, high).zoom, camera.zoom, "a view on part of the board is the user's framing");
    }
}
