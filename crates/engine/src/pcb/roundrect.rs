// Port of KiCad 10.0.8 libs/kimath/src/geometry/roundrect.cpp (ROUNDRECT::TransformToPolygon for a square-cornered rectangle).

use crate::geom::V2;

use super::polyline::LineChain;
use super::shape::PolySet;

pub fn rect_to_polygon(p0: V2, width: i32, height: i32) -> PolySet {
    let (mut p0, mut w, mut h) = (p0, width, height);
    if w < 0 {
        p0.x += w;
        w = -w;
    }
    if h < 0 {
        p0.y += h;
        h = -h;
    }
    let mut outline = LineChain::default();
    outline.set_closed(true);
    if w > 0 && h > 0 {
        outline.append(p0);
        outline.append(p0 + V2 { x: w, y: 0 });
        outline.append(p0 + V2 { x: w, y: h });
        outline.append(p0 + V2 { x: 0, y: h });
    }
    outline.set_closed(true);
    vec![vec![outline]]
}
