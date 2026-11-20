// Port of KiCad 10.0.8 3d-viewer/3d_rendering/raytracing/shapes2D/bbox_2d.cpp.

use kelvin_engine::pcb::model3d::viewer::object_2d::RaySeg2d;

use super::fastmath::{next_float_down, next_float_up};
use super::ray::Ray2d;

fn glm_min(a: f32, b: f32) -> f32 {
    if b < a { b } else { a }
}

fn glm_max(a: f32, b: f32) -> f32 {
    if a < b { b } else { a }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BoundingBox2d {
    pub min: [f32; 2],
    pub max: [f32; 2],
}

impl Default for BoundingBox2d {
    fn default() -> BoundingBox2d {
        BoundingBox2d::reset()
    }
}

impl BoundingBox2d {
    pub fn reset() -> BoundingBox2d {
        BoundingBox2d { min: [f32::MAX; 2], max: [-f32::MAX; 2] }
    }

    pub fn from_point(point: [f32; 2]) -> BoundingBox2d {
        BoundingBox2d { min: point, max: point }
    }

    pub fn new(point_min: [f32; 2], point_max: [f32; 2]) -> BoundingBox2d {
        BoundingBox2d {
            min: [point_min[0].min(point_max[0]), point_min[1].min(point_max[1])],
            max: [point_min[0].max(point_max[0]), point_min[1].max(point_max[1])],
        }
    }

    pub fn is_initialized(&self) -> bool {
        !(self.min[0] == f32::MAX || self.min[1] == f32::MAX || self.max[0] == -f32::MAX || self.max[1] == -f32::MAX)
    }

    pub fn union_point(&mut self, point: [f32; 2]) {
        for axis in 0..2 {
            self.min[axis] = self.min[axis].min(point[axis]);
            self.max[axis] = self.max[axis].max(point[axis]);
        }
    }

    pub fn union(&mut self, other: &BoundingBox2d) {
        for axis in 0..2 {
            self.min[axis] = self.min[axis].min(other.min[axis]);
            self.max[axis] = self.max[axis].max(other.max[axis]);
        }
    }

    pub fn center(&self) -> [f32; 2] {
        [(self.max[0] + self.min[0]) * 0.5, (self.max[1] + self.min[1]) * 0.5]
    }

    pub fn extent(&self) -> [f32; 2] {
        [self.max[0] - self.min[0], self.max[1] - self.min[1]]
    }

    pub fn max_dimension(&self) -> usize {
        let extent = self.extent();
        usize::from(extent[1] > extent[0])
    }

    pub fn perimeter(&self) -> f32 {
        let extent = self.extent();
        2.0 * (extent[0] + extent[1])
    }

    pub fn scale(&mut self, factor: f32) {
        let center = self.center();
        for axis in 0..2 {
            self.min[axis] = (self.min[axis] - center[axis]) * factor + center[axis];
            self.max[axis] = (self.max[axis] - center[axis]) * factor + center[axis];
        }
    }

    pub fn scale_next_up(&mut self) {
        self.min = self.min.map(next_float_down);
        self.max = self.max.map(next_float_up);
    }

    pub fn scale_next_down(&mut self) {
        self.min = self.min.map(next_float_up);
        self.max = self.max.map(next_float_down);
    }

    pub fn intersects_circle(&self, center: [f32; 2], radius_squared: f32) -> bool {
        let mut dist_sq = 0.0;
        for axis in 0..2 {
            if center[axis] < self.min[axis] {
                let dist = center[axis] - self.min[axis];
                dist_sq += dist * dist;
            } else if center[axis] > self.max[axis] {
                let dist = center[axis] - self.max[axis];
                dist_sq += dist * dist;
            }
        }
        dist_sq <= radius_squared
    }

    pub fn intersects(&self, other: &BoundingBox2d) -> bool {
        let x = self.max[0] >= other.min[0] && self.min[0] <= other.max[0];
        let y = self.max[1] >= other.min[1] && self.min[1] <= other.max[1];
        x && y
    }

    pub fn inside_point(&self, point: [f32; 2]) -> bool {
        point[0] >= self.min[0] && point[0] <= self.max[0] && point[1] >= self.min[1] && point[1] <= self.max[1]
    }

    pub fn inside(&self, other: &BoundingBox2d) -> bool {
        self.inside_point(other.min) && self.inside_point(other.max)
    }

    pub fn area(&self) -> f32 {
        let extent = self.extent();
        extent[0] * extent[1]
    }

    fn slab(&self, origin: [f32; 2], inv_dir: [f32; 2]) -> (f32, f32) {
        let tx1 = (self.min[0] - origin[0]) * inv_dir[0];
        let tx2 = (self.max[0] - origin[0]) * inv_dir[0];
        let mut tmin = glm_min(tx1, tx2);
        let mut tmax = glm_max(tx1, tx2);
        let ty1 = (self.min[1] - origin[1]) * inv_dir[1];
        let ty2 = (self.max[1] - origin[1]) * inv_dir[1];
        tmin = glm_max(tmin, glm_min(ty1, ty2));
        tmax = glm_min(tmax, glm_max(ty1, ty2));
        (tmin, tmax)
    }

    pub fn intersect_ray(&self, ray: &Ray2d) -> Option<f32> {
        let (tmin, tmax) = self.slab(ray.origin, ray.inv_dir);
        let t = if tmin > 0.0 { tmin } else { tmax };
        (tmax >= 0.0 && tmax >= tmin).then_some(t)
    }

    pub fn intersect_ray_seg(&self, ray_seg: &RaySeg2d) -> bool {
        let (tmin, tmax) = self.slab(ray_seg.start, ray_seg.inv_dir);
        if tmax >= 0.0 && tmax >= tmin {
            let t = if tmin > 0.0 { tmin } else { tmax };
            return t < ray_seg.length;
        }
        false
    }

    pub fn intersect_range(&self, ray: &Ray2d) -> Option<(f32, f32)> {
        let (tmin, tmax) = self.slab(ray.origin, ray.inv_dir);
        (tmax >= 0.0 && tmax >= tmin).then_some((if tmin > 0.0 { tmin } else { 0.0 }, tmax))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_circle_touches_the_box_when_its_nearest_point_is_within_the_radius() {
        let bounds = BoundingBox2d::new([0.0, 0.0], [2.0, 2.0]);
        assert!(bounds.intersects_circle([3.0, 1.0], 1.0));
        assert!(!bounds.intersects_circle([4.0, 1.0], 1.0));
        assert!(bounds.intersects_circle([1.0, 1.0], 0.01));
    }

    #[test]
    fn a_ray_gives_the_entry_distance_or_the_exit_distance_from_inside() {
        let bounds = BoundingBox2d::new([1.0, 1.0], [3.0, 3.0]);
        assert_eq!(bounds.intersect_ray(&Ray2d::new([0.0, 2.0], [1.0, 0.0])), Some(1.0));
        assert_eq!(bounds.intersect_ray(&Ray2d::new([2.0, 2.0], [1.0, 0.0])), Some(1.0));
        assert_eq!(bounds.intersect_ray(&Ray2d::new([0.0, 5.0], [1.0, 0.0])), None);
        let segment = RaySeg2d::new([0.0, 2.0], [0.5, 2.0]);
        assert!(!bounds.intersect_ray_seg(&segment));
        assert!(bounds.intersect_ray_seg(&RaySeg2d::new([0.0, 2.0], [1.5, 2.0])));
    }
}
