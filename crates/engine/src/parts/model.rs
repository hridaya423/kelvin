use std::path::Path;

use super::easyeda::{ModelRef, Sheet, UNIT_MM};
use super::klc::Motion;
use crate::pcb::model3d::step::load_step;

const FAR_FROM_PADS_MM: f64 = 3.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Placement {
    pub offset: [f64; 3],
    pub rotation: [f64; 3],
}

impl Placement {
    pub fn moved(self, motion: Motion) -> Placement {
        let [x, y, z] = self.offset;
        let (x, y) = match motion.quarters % 4 {
            0 => (x, y),
            1 => (-y, x),
            2 => (-x, -y),
            _ => (y, -x),
        };
        let shift = [f64::from(motion.shift.x) / 1e6, -f64::from(motion.shift.y) / 1e6];
        let [rx, ry, rz] = self.rotation;
        let rz = (rz - motion.degrees()).rem_euclid(360.0);
        Placement { offset: [rounded(x + shift[0]), rounded(y + shift[1]), z], rotation: [rx, ry, rounded(if rz > 180.0 { rz - 360.0 } else { rz })] }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Extent {
    pub low: [f64; 3],
    pub high: [f64; 3],
}

pub fn extent_of(step: &Path) -> Option<Extent> {
    let model = load_step(step).ok()?.get_model()?;
    let mut found: Option<Extent> = None;
    for mesh in &model.meshes {
        for position in &mesh.positions {
            let point = position.map(f64::from);
            let extent = found.get_or_insert(Extent { low: point, high: point });
            for axis in 0..3 {
                extent.low[axis] = extent.low[axis].min(point[axis]);
                extent.high[axis] = extent.high[axis].max(point[axis]);
            }
        }
    }
    found
}

fn turn(point: [f64; 3], degrees: [f64; 3]) -> [f64; 3] {
    let mut p = point;
    for (axis, angle) in degrees.into_iter().enumerate() {
        let (sin, cos) = angle.to_radians().sin_cos();
        let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
        let (a, b) = (p[u], p[v]);
        p[u] = a * cos - b * sin;
        p[v] = a * sin + b * cos;
    }
    p
}

fn turned(extent: Extent, degrees: [f64; 3]) -> Extent {
    let corner = |index: usize| {
        let pick = |axis: usize| if index & (1 << axis) == 0 { extent.low[axis] } else { extent.high[axis] };
        turn([pick(0), pick(1), pick(2)], degrees)
    };
    let first = corner(0);
    (1..8).map(corner).fold(Extent { low: first, high: first }, |mut found, point| {
        for axis in 0..3 {
            found.low[axis] = found.low[axis].min(point[axis]);
            found.high[axis] = found.high[axis].max(point[axis]);
        }
        found
    })
}

fn rounded(value: f64) -> f64 {
    let value = (value * 1000.0).round() / 1000.0;
    if value == 0.0 { 0.0 } else { value }
}

pub fn place(model: &ModelRef, sheet: &Sheet, extent: Extent, pads: ([f64; 2], [f64; 2]), notes: &mut Vec<String>) -> Placement {
    let turned = turned(extent, model.rotation);
    let pad_centre = [(pads.0[0] + pads.1[0]) / 2.0, (pads.0[1] + pads.1[1]) / 2.0];
    let reach = ((pads.1[0] - pads.0[0]).powi(2) + (pads.1[1] - pads.0[1]).powi(2)).sqrt() / 2.0 + FAR_FROM_PADS_MM;
    let named = model.origin.map(|origin| [(origin.x - sheet.origin.x) * UNIT_MM, -(origin.y - sheet.origin.y) * UNIT_MM]);
    let target = match named {
        Some(point) if ((point[0] - pad_centre[0]).powi(2) + (point[1] - pad_centre[1]).powi(2)).sqrt() <= reach => point,
        _ => {
            notes.push("the source places the 3D model far from the pads; it is centred on the pads instead".to_string());
            pad_centre
        }
    };
    let centre = |axis: usize| (turned.low[axis] + turned.high[axis]) / 2.0;
    Placement {
        offset: [rounded(target[0] - centre(0)), rounded(target[1] - centre(1)), rounded(model.z * UNIT_MM - turned.low[2])],
        rotation: model.rotation.map(|angle| rounded(-angle)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::vector2d::V2D;

    #[test]
    fn the_turned_model_box_lands_on_the_source_origin() {
        let model = ModelRef { uuid: "a".into(), title: "usb".into(), origin: Some(V2D::new(0.0, 1.1 / UNIT_MM)), rotation: [0.0, 0.0, 180.0], z: -0.85 / UNIT_MM };
        let sheet = Sheet { origin: V2D::new(0.0, 0.0), shapes: Vec::new() };
        let extent = Extent { low: [-4.47, -5.3, -0.85], high: [4.47, 2.6, 3.251] };
        let mut notes = Vec::new();
        let placed = place(&model, &sheet, extent, ([-5.0, -3.0], [5.0, 3.0]), &mut notes);
        assert_eq!(placed.offset, [0.0, -2.45, 0.0]);
        assert_eq!(placed.rotation, [0.0, 0.0, -180.0]);
        assert!(notes.is_empty());
    }
}
