mod compositor;
mod timer;

use kelvin_render::{Camera, Scene};
use rune::{Drag, El, MagnifyEvent, Phase, Tx, WheelEvent};

pub use compositor::CanvasCompositor;

pub const CANVAS_MARK: u32 = 0x6B76;
const ZOOM_PER_POINT: f64 = 0.004;
const MIN_POINTS_PER_NM: f64 = 1e-7;
const MAX_POINTS_PER_NM: f64 = 20.0;
const COAST_SECONDS: f64 = 0.3;
const COAST_STOP_POINTS_PER_SECOND: f64 = 4.0;
const VELOCITY_WINDOW_SECONDS: f64 = 0.1;

#[derive(Clone, Copy, Debug, Default)]
pub struct Timing {
    pub scene_gpu_ms: f32,
    pub ui_gpu_ms: f32,
    pub encode_cpu_ms: f32,
    pub readings: u64,
}

pub struct Canvas {
    pub scene: Scene,
    pub center: [f64; 2],
    pub points_per_nm: f64,
    pub timing: Timing,
    viewport: [f64; 2],
    grab: Option<[f64; 2]>,
    trail: Vec<(f64, [f64; 2])>,
    velocity: [f64; 2],
    coasted_at: f64,
}

impl Canvas {
    pub fn new(scene: Scene, center: [f64; 2], points_per_nm: f64) -> Canvas {
        Canvas {
            scene,
            center,
            points_per_nm,
            timing: Timing::default(),
            viewport: [0.0; 2],
            grab: None,
            trail: Vec::new(),
            velocity: [0.0; 2],
            coasted_at: 0.0,
        }
    }

    pub fn camera(&self, pixels_per_point: f64) -> Camera {
        Camera { center: self.center, pixels_per_nm: self.points_per_nm * pixels_per_point }
    }

    pub fn viewport(&self) -> [f64; 2] {
        self.viewport
    }

    pub fn zoom_about(&mut self, point: [f64; 2], factor: f64) {
        let offset = [point[0] - self.viewport[0] / 2.0, point[1] - self.viewport[1] / 2.0];
        let fixed = [self.center[0] + offset[0] / self.points_per_nm, self.center[1] + offset[1] / self.points_per_nm];
        self.points_per_nm = (self.points_per_nm * factor).clamp(MIN_POINTS_PER_NM, MAX_POINTS_PER_NM);
        self.center = [fixed[0] - offset[0] / self.points_per_nm, fixed[1] - offset[1] / self.points_per_nm];
    }

    pub fn drag(&mut self, drag: &Drag, clock: f64) {
        match drag.phase {
            Phase::Down => {
                self.grab = Some(self.center);
                self.velocity = [0.0; 2];
                self.trail.clear();
                self.trail.push((clock, self.center));
            }
            Phase::Move => {
                let Some(start) = self.grab else { return };
                self.center = [start[0] - f64::from(drag.dx) / self.points_per_nm, start[1] - f64::from(drag.dy) / self.points_per_nm];
                self.trail.push((clock, self.center));
                self.trail.retain(|(t, _)| clock - t <= VELOCITY_WINDOW_SECONDS);
            }
            Phase::Up => {
                self.grab = None;
                self.trail.retain(|(t, _)| clock - t <= VELOCITY_WINDOW_SECONDS);
                if let (Some(first), Some(last)) = (self.trail.first(), self.trail.last()) {
                    let dt = last.0 - first.0;
                    if dt > 0.0 && !drag.cancelled() {
                        self.velocity = [(last.1[0] - first.1[0]) / dt, (last.1[1] - first.1[1]) / dt];
                        self.coasted_at = clock;
                    }
                }
                self.trail.clear();
            }
        }
    }

    pub(crate) fn coast(&mut self, clock: f64) -> bool {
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

    pub(crate) fn set_viewport(&mut self, viewport: [f64; 2]) {
        self.viewport = viewport;
    }
}

pub fn slot<S: 'static>(access: fn(&mut S) -> &mut Canvas) -> El {
    rune::effect(CANVAS_MARK)
        .key("canvas")
        .w_full()
        .h_full()
        .on_wheel(move |s: &mut S, e: WheelEvent, tx: &mut Tx| {
            access(s).zoom_about([f64::from(e.x), f64::from(e.y)], (f64::from(e.dy) * ZOOM_PER_POINT).exp());
            tx.live_only();
            true
        })
        .on_magnify(move |s: &mut S, e: MagnifyEvent, tx: &mut Tx| {
            access(s).zoom_about([f64::from(e.x), f64::from(e.y)], 1.0 + f64::from(e.delta));
            tx.live_only();
            true
        })
        .on_drag(move |s: &mut S, d: &mut Drag, tx: &mut Tx| {
            access(s).drag(d, tx.clock());
            tx.live_only();
        })
}
