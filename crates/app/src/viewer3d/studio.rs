use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::Duration;

use kelvin_engine::pcb::layer::{PcbLayerId, B_MASK, B_SILKS, F_MASK, F_SILKS};
use kelvin_engine::pcb::model3d::viewer::board_adapter::{BoardAdapter, FOLLOW_PLOT_SETTINGS, LayerFlags};
use kelvin_engine::project::user_settings_dir;
use kelvin_engine::settings::layer_ids::{LAYER_3D_SILKSCREEN_BOTTOM, LAYER_3D_SILKSCREEN_TOP, LAYER_3D_SOLDERMASK_BOTTOM, LAYER_3D_SOLDERMASK_TOP};
use kelvin_render::model3d::camera::TrackBall;
use kelvin_render::model3d::encode_png;
use kelvin_render::model3d::spheres_gizmo::navigator_size;
use kelvin_render::model3d::turntable::turntable_camera;
use kelvin_render::model3d::pbr::{Backdrop, Instances, PlaceKey, Preset, Studio, StudioHeadless, StudioScene, View, instances, place_key};
use rune::{El, el, row, text};
use serde_json::{Value, json};

use super::Viewer3d;
use crate::shell::State;
use crate::shell::chrome::{Weight, button_if, pill};
use crate::shell::keymap::Action;
use crate::theme::{motion, size as sizes, space, text as ty};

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

const AS_MADE: [(i32, PcbLayerId); 4] = [(LAYER_3D_SOLDERMASK_TOP, F_MASK), (LAYER_3D_SOLDERMASK_BOTTOM, B_MASK), (LAYER_3D_SILKSCREEN_TOP, F_SILKS), (LAYER_3D_SILKSCREEN_BOTTOM, B_SILKS)];

pub(super) fn as_made_settings(adapter: &BoardAdapter) -> Option<(Vec<PcbLayerId>, LayerFlags)> {
    let mut visible = adapter.visible_layers();
    let missing: Vec<PcbLayerId> = AS_MADE.iter().filter(|(flag, _)| !visible.test(*flag)).map(|(_, layer)| *layer).collect();
    if adapter.cfg.current_layer_preset != FOLLOW_PLOT_SETTINGS || missing.is_empty() {
        return None;
    }
    for (flag, _) in AS_MADE {
        visible.set(flag, true);
    }
    Some((missing, visible))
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

#[derive(Clone, Default)]
struct Watch {
    done: Arc<AtomicU32>,
    cancel: Arc<AtomicBool>,
    waker: Option<rune::Waker>,
}

impl Watch {
    fn done(&self) -> u32 {
        self.done.load(Ordering::Relaxed)
    }

    fn cancelled(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }

    fn advance(&self) {
        self.done.fetch_add(1, Ordering::Relaxed);
        if let Some(wake) = &self.waker {
            wake();
        }
    }
}

type Taken = Result<Option<String>, String>;

pub struct Capture {
    pub shot: Shot,
    watch: Watch,
    seen: u32,
    result: Option<Receiver<Taken>>,
    blocks: bool,
    clearance: f32,
}

impl Capture {
    fn waiting(shot: Shot) -> Capture {
        Capture { shot, watch: Watch::default(), seen: 0, result: None, blocks: false, clearance: 0.0 }
    }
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

fn shoot(job: Job, mut headless: StudioHeadless, size: (u32, u32), shot: Shot, dir: &Path, stem: &str, watch: &Watch) -> Taken {
    let mut camera = job.camera;
    camera.set_cur_window_size([size.0 as i32, size.1 as i32]);
    let make = || job.instances.clone();
    if shot == Shot::Still {
        if watch.cancelled() {
            return Ok(None);
        }
        let view = View { camera: &camera, preset: job.preset, key: job.key.clone(), backdrop: Backdrop::Clear, selection: job.selection };
        headless.draw(&job.scene, &view, &make);
        let png = encode_png(&headless.rgba(), size);
        if watch.cancelled() {
            return Ok(None);
        }
        let path = free_path(dir, &format!("{stem}-studio"), "png");
        std::fs::write(&path, png).map_err(|error| format!("{}: {error}", path.display()))?;
        return Ok(Some(path.display().to_string()));
    }
    camera = turntable_camera(camera, job.scene.bounds_min, job.scene.bounds_max, TURNTABLE_FRAMES);
    let folder = free_path(dir, &format!("{stem}-turntable"), "frames");
    let mut ffmpeg = std::process::Command::new("ffmpeg");
    ffmpeg
        .args(["-y", "-loglevel", "error", "-framerate", "30", "-i"])
        .arg(folder.join(format!("{stem}-%04d.png")))
        .args(["-c:v", "libx264", "-pix_fmt", "yuv420p", "-crf", "16", "-vf", "pad=ceil(iw/2)*2:ceil(ih/2)*2"])
        .arg(folder.join(format!("{stem}.mp4")))
        .stdin(std::process::Stdio::null());
    quiet(&mut ffmpeg);
    turntable(&folder, stem, watch, ffmpeg, |frame| {
        if frame > 0 {
            camera.rotate_z(std::f32::consts::TAU / TURNTABLE_FRAMES as f32);
        }
        let view = View { camera: &camera, preset: job.preset, key: job.key.clone(), backdrop: Backdrop::Studio, selection: job.selection };
        headless.draw(&job.scene, &view, &make);
        encode_png(&headless.rgba(), size)
    })
}

fn turntable(folder: &Path, stem: &str, watch: &Watch, encoder: std::process::Command, mut draw: impl FnMut(u32) -> Vec<u8>) -> Taken {
    let named = |error: std::io::Error| format!("{}: {error}", folder.display());
    std::fs::create_dir(folder).map_err(named)?;
    for frame in 0..TURNTABLE_FRAMES {
        if watch.cancelled() {
            std::fs::remove_dir_all(folder).map_err(named)?;
            return Ok(None);
        }
        let path = folder.join(format!("{stem}-{:04}.png", frame + 1));
        std::fs::write(&path, draw(frame)).map_err(|error| format!("{}: {error}", path.display()))?;
        watch.advance();
    }
    match encode(encoder, watch) {
        Some(true) => Ok(Some(folder.join(format!("{stem}.mp4")).display().to_string())),
        Some(false) => Ok(Some(folder.display().to_string())),
        None => {
            std::fs::remove_dir_all(folder).map_err(named)?;
            Ok(None)
        }
    }
}

fn encode(mut encoder: std::process::Command, watch: &Watch) -> Option<bool> {
    if watch.cancelled() {
        return None;
    }
    let Ok(mut child) = encoder.spawn() else { return Some(false) };
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return Some(status.success()),
            Ok(None) if watch.cancelled() => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(50)),
            Err(_) => return Some(false),
        }
    }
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
    Started(Receiver<Taken>, Watch),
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
        self.viewer3d.capture = Some(Capture::waiting(shot));
    }

    pub fn cancel_studio_capture(&mut self) {
        let Some(capture) = &self.viewer3d.capture else { return };
        if capture.result.is_some() {
            capture.watch.cancel.store(true, Ordering::Relaxed);
            return;
        }
        self.viewer3d.capture = None;
        self.capture_cancelled();
    }

    fn capture_cancelled(&mut self) {
        self.toast("Capture cancelled", "Nothing was written.", false);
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
        let watch = Watch { waker: self.waker.clone(), ..Watch::default() };
        let seen = watch.clone();
        let started = std::thread::Builder::new().name("kelvin-studio-capture".into()).spawn(move || {
            let _ = send.send(shoot(job, headless, size, shot, &dir, &stem, &seen));
            if let Some(waker) = &seen.waker {
                waker();
            }
        });
        if started.is_err() {
            return Launch::Failed("The capture thread could not start.");
        }
        Launch::Started(result, watch)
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
                Launch::Started(result, watch) => self.viewer3d.capture = Some(Capture { shot, watch, seen: 0, result: Some(result), blocks: rune::is_headless(), clearance: 0.0 }),
                Launch::Wait => return false,
                Launch::Failed(reason) => {
                    self.viewer3d.capture = None;
                    self.toast("Studio capture failed", reason, false);
                }
            }
            return true;
        }
        let clearance = clear_of_navigator(self);
        let Some(capture) = &mut self.viewer3d.capture else { return false };
        let moved = std::mem::replace(&mut capture.clearance, clearance) != clearance;
        let Some(result) = &capture.result else { return false };
        let received = if capture.blocks { result.recv().map_err(|_| TryRecvError::Disconnected) } else { result.try_recv() };
        let outcome = match received {
            Err(TryRecvError::Empty) => {
                let done = capture.watch.done();
                return (std::mem::replace(&mut capture.seen, done) != done) | moved;
            }
            Err(TryRecvError::Disconnected) => Err("The capture stopped before it finished.".to_owned()),
            Ok(outcome) => outcome,
        };
        self.viewer3d.capture = None;
        match (outcome, shot) {
            (Ok(Some(path)), Shot::Still) => self.toast("Picture saved", path, false),
            (Ok(Some(path)), Shot::Turntable) => self.toast("Turntable saved", path, false),
            (Ok(None), _) => self.capture_cancelled(),
            (Err(message), _) => self.toast("Studio capture failed", message, false),
        }
        true
    }

    pub fn capture_scene(&mut self, shot: Shot, done: u32, cancelling: bool) {
        let (send, result) = channel();
        std::mem::forget(send);
        let watch = Watch { done: Arc::new(AtomicU32::new(done)), cancel: Arc::new(AtomicBool::new(cancelling)), waker: None };
        self.viewer3d.capture = Some(Capture { shot, watch, seen: done, result: Some(result), blocks: false, clearance: 0.0 });
    }
}

pub(super) fn progress(s: &State) -> Option<El> {
    let capture = s.viewer3d.capture.as_ref()?;
    let c = &s.theme.c;
    let done = capture.watch.done();
    let cancelling = capture.watch.cancelled();
    let (words, fraction) = match capture.shot {
        _ if cancelling => ("Cancelling\u{2026}".to_owned(), None),
        _ if capture.result.is_none() => ("Preparing the capture\u{2026}".to_owned(), None),
        Shot::Still => ("Rendering 4K picture\u{2026}".to_owned(), None),
        Shot::Turntable if done < TURNTABLE_FRAMES => (format!("Rendering turntable {done} / {TURNTABLE_FRAMES}"), Some(done as f32 / TURNTABLE_FRAMES as f32)),
        Shot::Turntable => ("Encoding the video\u{2026}".to_owned(), None),
    };
    let cancel = button_if(&s.theme.kit, "studio-capture-cancel", "Cancel", Weight::Secondary, !cancelling).press_scale(motion::PRESS_SCALE).on_press(State::cancel_studio_capture);
    let bar = rune_kit::Progress::new(fraction).build(&s.theme.kit).label("Capture progress").w(sizes::COLUMN_L);
    let content = pill(c)
        .key("studio-capture")
        .pl(space::ROW_PAD + space::STRIP_GAP)
        .pr(space::STRIP_PAD)
        .gap(space::ROW_PAD + space::STRIP_GAP)
        .role("group")
        .label("Studio capture")
        .child(text(words).font(ty::FIGURE).color(c.ink).min_w(sizes::COLUMN_XL))
        .child(bar)
        .child(cancel);
    let place = row().key("studio-capture-place").pin(Some(0.0), None, Some(0.0), Some(space::EDGE + space::CONTROL + space::BUTTON_GAP));
    Some(place.child(el().grow(1.0).min_w(clear_of_navigator(s))).child(content).child(el().grow(1.0).min_w(space::EDGE)))
}

fn clear_of_navigator(s: &State) -> f32 {
    let viewer = &s.viewer3d;
    if !viewer.cfg.render_show_navigator || viewer.cfg.render_engine != 0 {
        return space::EDGE;
    }
    let panel = if viewer.panel_shown() { space::EDGE + super::appearance::WIDTH + space::EDGE } else { 0.0 };
    panel + navigator_size(viewer.camera.window_size[1]) as f32 / viewer.scale + space::BUTTON_GAP
}

#[cfg(test)]
mod tests {
    use super::{Look, STILL_SIZE, Shot, TURNTABLE_FRAMES, Watch, fitted, load, save, turntable};
    use crate::shell::State;
    use kelvin_render::model3d::pbr::Preset;
    use std::process::Command;
    use std::sync::atomic::Ordering;
    use std::time::{Duration, Instant};

    fn fresh_folder(test: &str) -> std::path::PathBuf {
        let folder = std::env::temp_dir().join(format!("kelvin-capture-{test}-{}.frames", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        folder
    }

    fn sleeper() -> Command {
        let (program, args): (&str, &[&str]) = if cfg!(windows) { ("powershell", &["-NoProfile", "-Command", "Start-Sleep 60"]) } else { ("sleep", &["60"]) };
        let mut command = Command::new(program);
        command.args(args);
        command
    }

    #[test]
    fn a_cancelled_turntable_stops_at_the_next_frame_and_leaves_nothing() {
        let folder = fresh_folder("frames");
        let watch = Watch::default();
        let mut drawn = 0;
        let taken = turntable(&folder, "board", &watch, sleeper(), |frame| {
            drawn += 1;
            if frame == 2 {
                watch.cancel.store(true, Ordering::Relaxed);
            }
            vec![0]
        });
        assert_eq!((taken, drawn, watch.done()), (Ok(None), 3, 3));
        assert!(!folder.exists());
    }

    #[test]
    fn cancel_during_encoding_stops_the_encoder_and_leaves_nothing() {
        let folder = fresh_folder("encode");
        let watch = Watch::default();
        let canceller = watch.clone();
        let cancel = std::thread::spawn(move || {
            while canceller.done() < TURNTABLE_FRAMES {
                std::thread::sleep(Duration::from_millis(5));
            }
            std::thread::sleep(Duration::from_millis(300));
            canceller.cancel.store(true, Ordering::Relaxed);
        });
        let started = Instant::now();
        assert_eq!(turntable(&folder, "board", &watch, sleeper(), |_| vec![0]), Ok(None));
        assert!(started.elapsed() < Duration::from_secs(30), "the encoder is stopped, not awaited");
        assert!(!folder.exists());
        cancel.join().unwrap();
    }

    fn capturing_in_a_window(owner: &str, width: f32, height: f32) -> rune::Runtime<State> {
        let mut rt = crate::shell::layout_tests::runtime(width, height);
        rt.update(|s: &mut State, _| {
            let path = crate::test_ref::demo_for(owner, "pic_programmer/pic_programmer.kicad_pro");
            s.install(crate::shell::open::open(std::path::Path::new(path), s.look(), None).unwrap());
            s.manager.shown = false;
            s.run(crate::shell::keymap::Action::View3d);
            s.capture_scene(Shot::Turntable, 37, false);
        });
        let started = Instant::now();
        while !rt.elements().iter().any(|e| e.key.as_deref() == Some("studio-capture-cancel")) {
            assert!(started.elapsed() < Duration::from_secs(60), "the 3D view and its capture pill");
            rt.update(|s: &mut State, _| {
                s.take_3d_build(0.0);
            });
            rt.frame(1.0 / 60.0);
            std::thread::sleep(Duration::from_millis(10));
        }
        rt
    }

    #[test]
    fn the_capture_pill_stays_clear_of_the_axis_navigator() {
        let mut rt = capturing_in_a_window("capture-navigator", 960.0, 640.0);
        rt.update(|s: &mut State, _| {
            s.viewer3d.scale = 2.0;
            s.viewer3d.camera.set_cur_window_size([1392, 1224]);
            assert!(s.take_studio_capture(), "a resized view moves the pill without a new frame of the capture");
        });
        for _ in 0..30 {
            rt.frame(1.0 / 60.0);
        }
        let pill = rt.elements().iter().find(|e| e.key.as_deref() == Some("studio-capture")).expect("the capture pill").rect;
        let navigator_right = 12.0 + super::super::appearance::WIDTH + 12.0 + kelvin_render::model3d::spheres_gizmo::navigator_size(1224) as f32 / 2.0;
        assert!(pill[0] >= navigator_right, "the pill starts at {} and the navigator ends at {navigator_right}", pill[0]);
        assert!(pill[0] + pill[2] <= 960.0, "the pill ends at {}", pill[0] + pill[2]);
    }

    #[test]
    fn the_keyboard_alone_cancels_a_running_capture() {
        let mut rt = capturing_in_a_window("capture-keys", 1440.0, 900.0);
        crate::shell::layout_tests::tab_and_return(&mut rt, "studio-capture-cancel");
        assert!(rt.state.viewer3d.capture.as_ref().is_some_and(|capture| capture.watch.cancelled()));
    }

    #[test]
    fn a_cancel_is_reported_once() {
        let said = |s: &State| s.ui.toasts.iter().filter(|toast| toast.title == "Capture cancelled").count();
        let mut s = State::blank();
        s.run_studio(crate::shell::keymap::Action::V3dCaptureTurntable);
        s.cancel_studio_capture();
        s.cancel_studio_capture();
        assert!(!s.viewer3d.capturing());
        assert_eq!(said(&s), 1);

        let mut s = State::blank();
        s.capture_scene(Shot::Turntable, 37, false);
        s.cancel_studio_capture();
        s.cancel_studio_capture();
        assert!(s.viewer3d.capturing(), "a running capture stays until its thread has cleaned up");
        assert_eq!(said(&s), 0);
        let (send, result) = std::sync::mpsc::channel();
        send.send(Ok(None)).unwrap();
        s.viewer3d.capture.as_mut().unwrap().result = Some(result);
        assert!(s.take_studio_capture());
        assert!(!s.take_studio_capture());
        assert_eq!(said(&s), 1);
    }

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
}
