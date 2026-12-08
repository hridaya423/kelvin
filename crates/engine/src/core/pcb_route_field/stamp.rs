use crate::geom::seg::Seg;
use crate::geom::shape::ShapeRef;
use crate::geom::shape_arc::ShapeArc;
use crate::geom::V2;

use super::{CAP, TILE};

const SLACK_OF_ROUNDING: i32 = 10_000;

fn span(shape: &ShapeRef<'_>, reach: i32, y: i32, low: i32, high: i32) -> (i32, i32) {
    let ShapeRef::Segment(segment) = shape else { return (low, high) };
    let (a, b) = (segment.get_start(), segment.get_end());
    let radius = f64::from(reach + CAP + (segment.width() + 1) / 2);
    let (dx, dy) = (f64::from(b.x) - f64::from(a.x), f64::from(b.y) - f64::from(a.y));
    if dy.abs() < 1.0 {
        return (low, high);
    }
    let t = ((f64::from(y) - f64::from(a.y)) / dy).clamp(0.0, 1.0);
    let centre = f64::from(a.x) + t * dx;
    let half = radius * dx.hypot(dy) / dy.abs();
    (low.max((centre - half).floor() as i32), high.min((centre + half).ceil() as i32))
}

struct Ring {
    centre: V2,
    inner: i64,
    outer: i64,
}

impl Ring {
    fn of(arc: &ShapeArc, limit: i32) -> Option<Ring> {
        let centre = arc.center();
        let radius = (centre - arc.p0()).to_v2d().euclidean_norm();
        let closes_on_itself = arc.central_angle().as_degrees() > 180.0 && (arc.p0() - arc.p1()).squared_euclidean_norm() < Seg::square(limit);
        if radius >= f64::from(i32::MAX) / 2.0 || closes_on_itself {
            return None;
        }
        let band = i64::from(limit) + i64::from(arc.width() / 2) + i64::from(SLACK_OF_ROUNDING);
        let inner = (radius as i64 - band).max(0);
        let outer = radius as i64 + band;
        Some(Ring { centre, inner: inner * inner, outer: outer.saturating_mul(outer) })
    }

    fn holds(&self, at: V2) -> bool {
        let distance = (at - self.centre).squared_euclidean_norm();
        distance >= self.inner && distance <= self.outer
    }
}

pub(in crate::core) fn stamp(cells: &mut [i32], corner: V2, pitch: i32, shape: &ShapeRef<'_>, reach: i32) -> usize {
    let limit = reach + CAP;
    let bbox = shape.bbox(limit);
    let first = |low: i32, origin: i32| (low - origin).div_euclid(pitch).max(0);
    let last = |high: i32, origin: i32| (high - origin).div_euclid(pitch).min(TILE - 1);
    let (x0, x1) = (first(bbox.left(), corner.x), last(bbox.right(), corner.x));
    let (y0, y1) = (first(bbox.top(), corner.y), last(bbox.bottom(), corner.y));
    let ring = match shape {
        ShapeRef::Arc(arc) => Ring::of(arc, limit).map(|ring| (*arc, ring)),
        _ => None,
    };
    let mut touched = 0;
    for iy in y0..=y1 {
        let y = corner.y + iy * pitch;
        let (low, high) = span(shape, reach, y, bbox.left(), bbox.right());
        for ix in first(low, corner.x).max(x0)..=last(high, corner.x).min(x1) {
            let mut actual = 0;
            let at = V2::new(corner.x + ix * pitch, y);
            // Forced by SHAPE_ARC::Collide(SEG): every candidate point of a segment without length is that point.
            let collides = match &ring {
                Some((arc, ring)) => ring.holds(at) && arc.collide_point(at, limit, Some(&mut actual), None),
                None => shape.collide_seg(&Seg::new(at, at), limit, Some(&mut actual), None),
            };
            if collides {
                let cell = &mut cells[(iy * TILE + ix) as usize];
                *cell = (*cell).min(actual - reach);
                touched += 1;
            }
        }
    }
    touched
}
