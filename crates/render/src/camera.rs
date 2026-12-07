use bytemuck::{Pod, Zeroable};
use kelvin_engine::geom::V2;

use crate::scene::Scene;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    pub center: [f64; 2],
    pub pixels_per_nm: f64,
}

impl Camera {
    pub fn fit(min: V2, max: V2, size: (u32, u32), margin_px: f64) -> Camera {
        let span = [f64::from(max.x) - f64::from(min.x), f64::from(max.y) - f64::from(min.y)];
        let room = [(f64::from(size.0) - 2.0 * margin_px).max(1.0), (f64::from(size.1) - 2.0 * margin_px).max(1.0)];
        Camera {
            center: [(f64::from(min.x) + f64::from(max.x)) / 2.0, (f64::from(min.y) + f64::from(max.y)) / 2.0],
            pixels_per_nm: (room[0] / span[0].max(1.0)).min(room[1] / span[1].max(1.0)),
        }
    }

    pub fn world_at(&self, pixel: [f64; 2], size: (u32, u32)) -> [f64; 2] {
        [
            self.center[0] + (pixel[0] - f64::from(size.0) / 2.0) / self.pixels_per_nm,
            self.center[1] + (pixel[1] - f64::from(size.1) / 2.0) / self.pixels_per_nm,
        ]
    }

    pub fn zoom_about(&mut self, pixel: [f64; 2], size: (u32, u32), factor: f64) {
        let fixed = self.world_at(pixel, size);
        self.pixels_per_nm *= factor;
        let moved = self.world_at(pixel, size);
        self.center = [self.center[0] + fixed[0] - moved[0], self.center[1] + fixed[1] - moved[1]];
    }

    pub(crate) fn view(&self, size: (u32, u32), scene: &Scene) -> View {
        let limit = |v: f64| v.floor().clamp(f64::from(i32::MIN), f64::from(i32::MAX));
        let whole = [limit(self.center[0]), limit(self.center[1])];
        let frac = [self.center[0] - whole[0], self.center[1] - whole[1]];
        View {
            center: [whole[0] as i32, whole[1] as i32],
            anchor: [
                (f64::from(size.0) / 2.0 - frac[0] * self.pixels_per_nm) as f32,
                (f64::from(size.1) / 2.0 - frac[1] * self.pixels_per_nm) as f32,
            ],
            size: [size.0 as f32, size.1 as f32],
            scale: self.pixels_per_nm as f32,
            dim_normal: u32::from(scene.dim_normal),
            lod_scale: scene.lod_scale,
            faint_alpha: scene.faint_alpha,
            min_line_px: scene.min_line_px,
            dim: if scene.light_ground() { DIM_ON_LIGHT } else { DIM },
            clip: [0.0, 0.0, size.0 as f32, size.1 as f32],
            also: [0.0, 0.0, size.0 as f32, size.1 as f32],
            visible_layers: [u32::MAX; 4],
            elements: u32::MAX,
            pad: [0; 3],
        }
    }
}

const DIM: f32 = 0.28;
const DIM_ON_LIGHT: f32 = 0.42;

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub(crate) struct View {
    pub center: [i32; 2],
    pub anchor: [f32; 2],
    pub size: [f32; 2],
    pub scale: f32,
    pub dim_normal: u32,
    pub lod_scale: f32,
    pub faint_alpha: f32,
    pub min_line_px: f32,
    pub dim: f32,
    pub clip: [f32; 4],
    pub also: [f32; 4],
    pub visible_layers: [u32; 4],
    pub elements: u32,
    pub pad: [u32; 3],
}
