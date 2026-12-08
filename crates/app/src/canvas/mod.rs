mod auto_pan;
mod compositor;
pub mod guides;
pub mod picture;
mod timer;
mod wheel;

use kelvin_engine::geom::V2;
use kelvin_render::{Camera, Renderer, Scene, Stager};
use rune::compose::DeviceKey;
use rune::{Drag, El, MagnifyEvent, Phase, PointerButton, Spring, Tx, WheelEvent};

pub use auto_pan::auto_pan_vector;
pub use compositor::{CanvasCompositor, slot_rect};
pub use wheel::{DragAction, Gesture, Scroll, ZoomController, modifier_held};

pub const CANVAS_MARK: u32 = 0x6B76;
const MIN_POINTS_PER_NM: f64 = 1e-7;
const MAX_POINTS_PER_NM: f64 = 20.0;
const COAST_SECONDS: f64 = 0.3;
const COAST_STOP_POINTS_PER_SECOND: f64 = 4.0;
const COAST_START_POINTS_PER_SECOND: f64 = 80.0;
const COAST_LIMIT_POINTS_PER_SECOND: f64 = 4000.0;
const VELOCITY_WINDOW_SECONDS: f64 = 0.1;
const FLIGHT_SETTLED: f32 = 0.001;
pub const FIT_MARGIN: f64 = 48.0;

#[derive(Clone, Copy, Debug, Default)]
pub struct Timing {
    pub scene_gpu_ms: f32,
    pub ui_gpu_ms: f32,
    pub encode_cpu_ms: f32,
    pub upload_cpu_ms: f32,
    pub readings: u64,
    pub clipped: Option<kelvin_render::Overflow>,
}

#[derive(Clone, Copy, Debug)]
struct Flight {
    spring: Spring,
    from: ([f64; 2], f64),
    to: ([f64; 2], f64),
    started: Option<f64>,
}

#[derive(Clone)]
pub struct GpuParts {
    pub key: DeviceKey,
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    pub format: wgpu::TextureFormat,
}

impl GpuParts {
    pub fn renderer(&self) -> Renderer {
        let mut renderer = Renderer::new(&self.device);
        renderer.prepare_targets(&self.device, self.format);
        renderer
    }

    pub fn uploaded(&self, mut renderer: Renderer, scene: &mut Scene) -> Prepared {
        renderer.stager(&self.device, &self.queue).stage_whole(scene);
        renderer.sync(&self.device, &self.queue, scene);
        Prepared { key: self.key, renderer }
    }
}

pub struct Prepared {
    key: DeviceKey,
    renderer: Renderer,
}

pub struct Canvas {
    pub scene: Scene,
    pub gpu: Option<GpuParts>,
    pub prepared: Option<Prepared>,
    pub capture: Option<picture::Capture>,
    pub drawn_whole: bool,
    pub stager: Option<Stager>,
    pub center: [f64; 2],
    pub points_per_nm: f64,
    pub pixels_per_point: f64,
    pub timing: Timing,
    pub calm: bool,
    viewport: [f64; 2],
    grab: Option<[f64; 2]>,
    trail: Vec<(f64, [f64; 2])>,
    velocity: [f64; 2],
    coasted_at: f64,
    flight: Option<Flight>,
    fit: Option<(V2, V2, Insets)>,
    wheel: Option<(f64, bool)>,
    zoom_drag: Option<f64>,
    auto_pan: [f64; 2],
    auto_panned_at: Option<f64>,
}

pub type Insets = [f64; 4];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Touch {
    Zoom,
    PanStart,
    PanEnd,
}

impl Canvas {
    pub fn new(scene: Scene, center: [f64; 2], points_per_nm: f64) -> Canvas {
        Canvas {
            scene,
            gpu: None,
            prepared: None,
            capture: None,
            drawn_whole: false,
            stager: None,
            center,
            points_per_nm,
            pixels_per_point: 1.0,
            timing: Timing::default(),
            calm: false,
            viewport: [0.0; 2],
            grab: None,
            trail: Vec::new(),
            velocity: [0.0; 2],
            coasted_at: 0.0,
            flight: None,
            fit: None,
            wheel: None,
            zoom_drag: None,
            auto_pan: [0.0; 2],
            auto_panned_at: None,
        }
    }

    pub fn fit(&mut self, min: V2, max: V2, insets: Insets) {
        if self.viewport[0] > 0.0 {
            self.jump_to(self.framing(min, max, insets));
        } else {
            self.fit = Some((min, max, insets));
        }
    }

    pub fn camera(&self, pixels_per_point: f64) -> Camera {
        Camera { center: self.center, pixels_per_nm: self.points_per_nm * pixels_per_point }
    }

    pub fn viewport(&self) -> [f64; 2] {
        self.viewport
    }

    pub fn set_viewport(&mut self, viewport: [f64; 2]) {
        self.viewport = viewport;
        if let Some((min, max, insets)) = self.fit.take() {
            self.fit(min, max, insets);
        }
    }

    fn mirror_x(&self) -> f64 {
        if self.scene.mirror { -1.0 } else { 1.0 }
    }

    pub fn world_at(&self, point: [f64; 2]) -> [f64; 2] {
        [
            self.center[0] + self.mirror_x() * (point[0] - self.viewport[0] / 2.0) / self.points_per_nm,
            self.center[1] + (point[1] - self.viewport[1] / 2.0) / self.points_per_nm,
        ]
    }

    pub fn framing(&self, min: V2, max: V2, insets: Insets) -> ([f64; 2], f64) {
        let [left, top, right, bottom] = insets;
        let zoom = fit_scale(min, max, [self.viewport[0] - left - right, self.viewport[1] - top - bottom], FIT_MARGIN);
        (self.centring(min, max, insets, zoom), zoom)
    }

    pub fn centring(&self, min: V2, max: V2, insets: Insets, zoom: f64) -> [f64; 2] {
        let [left, top, right, bottom] = insets;
        [
            (f64::from(min.x) + f64::from(max.x)) / 2.0 - self.mirror_x() * (left - right) / 2.0 / zoom,
            (f64::from(min.y) + f64::from(max.y)) / 2.0 - (top - bottom) / 2.0 / zoom,
        ]
    }

    pub fn jump_to(&mut self, (center, points_per_nm): ([f64; 2], f64)) {
        self.flight = None;
        self.velocity = [0.0; 2];
        self.center = center;
        self.points_per_nm = points_per_nm;
    }

    pub fn flying(&self) -> bool {
        self.flight.is_some()
    }

    pub fn land(&mut self) {
        if let Some(flight) = self.flight.take() {
            self.velocity = [0.0; 2];
            (self.center, self.points_per_nm) = flight.to;
        }
    }

    pub fn destination(&self) -> ([f64; 2], f64) {
        self.flight.map_or((self.center, self.points_per_nm), |flight| flight.to)
    }

    pub fn fly_to(&mut self, (center, points_per_nm): ([f64; 2], f64), spring: Spring) {
        self.velocity = [0.0; 2];
        self.flight = Some(Flight { spring, from: (self.center, self.points_per_nm), to: (center, points_per_nm), started: None });
    }

    pub fn halt(&mut self) {
        self.velocity = [0.0; 2];
    }

    pub fn zoom_about(&mut self, point: [f64; 2], factor: f64) {
        self.halt();
        self.flight = None;
        let fixed = self.world_at(point);
        let offset = [self.mirror_x() * (point[0] - self.viewport[0] / 2.0), point[1] - self.viewport[1] / 2.0];
        self.points_per_nm = (self.points_per_nm * factor).clamp(MIN_POINTS_PER_NM, MAX_POINTS_PER_NM);
        self.center = [fixed[0] - offset[0] / self.points_per_nm, fixed[1] - offset[1] / self.points_per_nm];
    }

    pub fn zoom_target(&self, point: Option<[f64; 2]>, factor: f64, center_on_point: bool) -> ([f64; 2], f64) {
        let points_per_nm = (self.points_per_nm * factor).clamp(MIN_POINTS_PER_NM, MAX_POINTS_PER_NM);
        let Some(point) = point else { return (self.center, points_per_nm) };
        let fixed = self.world_at(point);
        if center_on_point {
            return (fixed, points_per_nm);
        }
        let offset = [self.mirror_x() * (point[0] - self.viewport[0] / 2.0), point[1] - self.viewport[1] / 2.0];
        ([fixed[0] - offset[0] / points_per_nm, fixed[1] - offset[1] / points_per_nm], points_per_nm)
    }

    pub fn zoom_by_rotation(&mut self, point: [f64; 2], rotation: i32, controller: ZoomController, clock: f64) {
        let previous = self.wheel.map(|(at, positive)| (((clock - at) * 1000.0) as i64, positive));
        self.wheel = Some((clock, rotation > 0));
        self.zoom_about(point, controller.scale_for_rotation(rotation, previous));
    }

    pub fn pan_by(&mut self, dx: f64, dy: f64) {
        self.halt();
        self.flight = None;
        self.center = [self.center[0] - self.mirror_x() * dx / self.points_per_nm, self.center[1] - dy / self.points_per_nm];
    }

    pub fn zoom_drag(&mut self, drag: &Drag, zoom_speed: f64) {
        match drag.phase {
            Phase::Down => {
                self.flight = None;
                self.zoom_drag = Some(1.0);
            }
            Phase::Move => {
                let Some(applied) = self.zoom_drag else { return };
                let wanted = (-f64::from(drag.dy) * zoom_speed * 0.001).exp();
                self.zoom_about([f64::from(drag.start_x), f64::from(drag.start_y)], wanted / applied);
                self.zoom_drag = Some(wanted);
            }
            Phase::Up => self.zoom_drag = None,
        }
    }

    pub fn drag(&mut self, drag: &Drag, clock: f64) {
        match drag.phase {
            Phase::Down => {
                self.flight = None;
                self.grab = Some(self.center);
                self.velocity = [0.0; 2];
                self.trail.clear();
                self.trail.push((clock, self.center));
            }
            Phase::Move => {
                let Some(start) = self.grab else { return };
                self.center = [start[0] - self.mirror_x() * f64::from(drag.dx) / self.points_per_nm, start[1] - f64::from(drag.dy) / self.points_per_nm];
                self.trail.push((clock, self.center));
                self.trail.retain(|(t, _)| clock - t <= VELOCITY_WINDOW_SECONDS);
            }
            Phase::Up => {
                self.grab = None;
                self.trail.retain(|(t, _)| clock - t <= VELOCITY_WINDOW_SECONDS);
                if let (Some(first), Some(last)) = (self.trail.first(), self.trail.last()) {
                    let dt = clock - first.0;
                    if dt > 0.0 && !drag.cancelled() && !self.calm {
                        self.velocity = released([(last.1[0] - first.1[0]) / dt, (last.1[1] - first.1[1]) / dt], self.points_per_nm);
                        self.coasted_at = clock;
                    }
                }
                self.trail.clear();
            }
        }
    }

    pub fn step(&mut self, clock: f64) -> bool {
        let flying = self.fly(clock);
        let panning = self.auto_pan_step(clock);
        self.coast(clock) || flying || panning
    }

    fn fly(&mut self, clock: f64) -> bool {
        if self.calm {
            self.land();
        }
        let Some(flight) = self.flight.as_mut() else { return false };
        let started = *flight.started.get_or_insert(clock);
        let t = (clock - started) as f32;
        let (p, v) = flight.spring.sample(0.0, 0.0, 1.0, t);
        let p = f64::from(p);
        let (from, to) = (flight.from, flight.to);
        self.center = [from.0[0] + (to.0[0] - from.0[0]) * p, from.0[1] + (to.0[1] - from.0[1]) * p];
        self.points_per_nm = (from.1.ln() + (to.1.ln() - from.1.ln()) * p).exp();
        if (1.0 - p).abs() < f64::from(FLIGHT_SETTLED) && v.abs() < FLIGHT_SETTLED {
            self.center = to.0;
            self.points_per_nm = to.1;
            self.flight = None;
            return false;
        }
        true
    }

    fn coast(&mut self, clock: f64) -> bool {
        let speed = self.velocity[0].hypot(self.velocity[1]) * self.points_per_nm;
        if self.grab.is_some() || speed < COAST_STOP_POINTS_PER_SECOND {
            self.velocity = [0.0; 2];
            return false;
        }
        let dt = (clock - self.coasted_at).max(0.0);
        self.coasted_at = clock;
        let kept = (-dt / COAST_SECONDS).exp();
        let travelled = COAST_SECONDS * (1.0 - kept);
        self.center = [self.center[0] + self.velocity[0] * travelled, self.center[1] + self.velocity[1] * travelled];
        self.velocity = [self.velocity[0] * kept, self.velocity[1] * kept];
        true
    }
}

fn released(velocity: [f64; 2], points_per_nm: f64) -> [f64; 2] {
    let speed = velocity[0].hypot(velocity[1]) * points_per_nm;
    if speed < COAST_START_POINTS_PER_SECOND {
        return [0.0; 2];
    }
    let kept = (COAST_LIMIT_POINTS_PER_SECOND / speed).min(1.0);
    [velocity[0] * kept, velocity[1] * kept]
}

pub fn fit_scale(min: V2, max: V2, viewport: [f64; 2], margin: f64) -> f64 {
    let size = [f64::from(max.x) - f64::from(min.x), f64::from(max.y) - f64::from(min.y)];
    let room = [(viewport[0] - 2.0 * margin).max(1.0), (viewport[1] - 2.0 * margin).max(1.0)];
    (room[0] / size[0].max(1.0)).min(room[1] / size[1].max(1.0)).clamp(MIN_POINTS_PER_NM, MAX_POINTS_PER_NM)
}

pub fn slot<S: 'static>(index: usize, access: fn(&mut S) -> &mut [Canvas], primary: fn(&mut S, &Drag, &mut Tx)) -> El {
    slot_scrolling(index, access, primary, |_| Scroll::MOUSE, |_, _| false)
}

pub fn slot_scrolling<S: 'static>(index: usize, access: fn(&mut S) -> &mut [Canvas], primary: fn(&mut S, &Drag, &mut Tx), scroll: fn(&S) -> Scroll, touch: fn(&mut S, Touch) -> bool) -> El {
    rune::effect(CANVAS_MARK + index as u32)
        .w_full()
        .h_full()
        .pointer_buttons([PointerButton::Middle, PointerButton::Secondary])
        .on_wheel(move |s: &mut S, e: WheelEvent, tx: &mut Tx| {
            let settings = scroll(s);
            let controller = settings.zoom;
            for gesture in settings.gestures(&e) {
                let canvas = &mut access(s)[index];
                match gesture {
                    Gesture::Zoom(rotation) => canvas.zoom_by_rotation([f64::from(e.x), f64::from(e.y)], rotation, controller, tx.clock()),
                    Gesture::Pan(dx, dy) => canvas.pan_by(dx, dy),
                }
            }
            if !touch(s, Touch::Zoom) {
                tx.live_only();
            }
            true
        })
        .on_magnify(move |s: &mut S, e: MagnifyEvent, tx: &mut Tx| {
            access(s)[index].zoom_about([f64::from(e.x), f64::from(e.y)], 1.0 + f64::from(e.delta));
            if !touch(s, Touch::Zoom) {
                tx.live_only();
            }
            true
        })
        .on_drag(move |s: &mut S, d: &mut Drag, tx: &mut Tx| {
            let button = tx.button();
            if matches!(button, PointerButton::Middle | PointerButton::Secondary) {
                let settings = scroll(s);
                let action = if button == PointerButton::Middle { settings.middle_drag } else { settings.right_drag };
                match action {
                    DragAction::Pan => access(s)[index].drag(d, tx.clock()),
                    DragAction::Zoom => access(s)[index].zoom_drag(d, settings.zoom_speed),
                    DragAction::Nothing => {}
                }
                let edge = match (action, d.phase) {
                    (DragAction::Pan, Phase::Down) => Some(Touch::PanStart),
                    (DragAction::Pan, Phase::Up) => Some(Touch::PanEnd),
                    _ => None,
                };
                if !edge.is_some_and(|edge| touch(s, edge)) {
                    tx.live_only();
                }
            } else {
                if d.phase == Phase::Down {
                    access(s)[index].halt();
                }
                primary(s, d, tx);
            }
        })
}

#[cfg(test)]
mod physics_tests;
