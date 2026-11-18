// Port of KiCad 10.0.8 3d-viewer/3d_rendering/raytracing/shapes2D (filled_circle_2d, ring_2d, round_segment_2d,
// 4pt_polygon_2d and triangle_2d, with ConvertPolygonToTriangles): the 2D objects of the viewer layers.

use crate::geom::shape_poly_set::ShapePolySet;

pub type Sfvec2f = [f32; 2];

const S_MIN_DOT: f32 = f32::EPSILON * 4.0 * f32::EPSILON * 4.0;

fn sub(a: Sfvec2f, b: Sfvec2f) -> Sfvec2f {
    [a[0] - b[0], a[1] - b[1]]
}

fn add(a: Sfvec2f, b: Sfvec2f) -> Sfvec2f {
    [a[0] + b[0], a[1] + b[1]]
}

fn normalize(v: Sfvec2f) -> Sfvec2f {
    let length = (v[0] * v[0] + v[1] * v[1]).sqrt();
    [v[0] / length, v[1] / length]
}

/// `ROUND_SEGMENT_2D`: a segment with round ends.
#[derive(Debug, Clone, PartialEq)]
pub struct RoundSegment2d {
    pub start: Sfvec2f,
    pub end: Sfvec2f,
    pub radius: f32,
    pub radius_squared: f32,
    pub width: f32,
    pub left_start: Sfvec2f,
    pub left_end: Sfvec2f,
    pub left_dir: Sfvec2f,
    pub right_start: Sfvec2f,
    pub right_end: Sfvec2f,
    pub right_dir: Sfvec2f,
}

impl RoundSegment2d {
    pub fn new(start: Sfvec2f, end: Sfvec2f, width: f32) -> RoundSegment2d {
        let dir = normalize(sub(end, start));
        let radius = width / 2.0;
        let left_radius_offset = [-dir[1] * radius, dir[0] * radius];
        let left_start = add(start, left_radius_offset);
        let left_end = add(end, left_radius_offset);
        let right_radius_offset = [-left_radius_offset[0], -left_radius_offset[1]];
        let right_start = add(end, right_radius_offset);
        let right_end = add(start, right_radius_offset);
        RoundSegment2d {
            start,
            end,
            radius,
            radius_squared: radius * radius,
            width,
            left_start,
            left_end,
            left_dir: normalize(sub(left_end, left_start)),
            right_start,
            right_end,
            right_dir: normalize(sub(right_end, right_start)),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Object2d {
    FilledCircle { center: Sfvec2f, radius: f32 },
    Ring { center: Sfvec2f, inner_radius: f32, outer_radius: f32 },
    RoundSegment(RoundSegment2d),
    Polygon4pt([Sfvec2f; 4]),
    Triangle([Sfvec2f; 3]),
}

/// `Is_segment_a_circle`.
pub fn is_segment_a_circle(start: Sfvec2f, end: Sfvec2f) -> bool {
    let vec = sub(end, start);
    start == end || vec[0] * vec[0] + vec[1] * vec[1] <= S_MIN_DOT
}

/// `addFILLED_CIRCLE_2D`.
pub fn add_filled_circle_2d(container: &mut Vec<Object2d>, center: Sfvec2f, radius: f32) {
    if radius > 0.0 {
        container.push(Object2d::FilledCircle { center, radius });
    }
}

/// `addRING_2D`.
pub fn add_ring_2d(container: &mut Vec<Object2d>, center: Sfvec2f, inner_radius: f32, outer_radius: f32) {
    if outer_radius > inner_radius && inner_radius > 0.0 {
        container.push(Object2d::Ring { center, inner_radius, outer_radius });
    }
}

/// `addROUND_SEGMENT_2D`.
pub fn add_round_segment_2d(container: &mut Vec<Object2d>, start: Sfvec2f, end: Sfvec2f, width: f32) {
    if is_segment_a_circle(start, end) {
        add_filled_circle_2d(container, start, width / 2.0);
        return;
    }
    if width > 0.0 {
        container.push(Object2d::RoundSegment(RoundSegment2d::new(start, end, width)));
    }
}

/// `ConvertPolygonToTriangles`: the scale is a `float` parameter in KiCad.
pub fn convert_polygon_to_triangles(poly_list: &mut ShapePolySet, container: &mut Vec<Object2d>, biu_to_3d_units_scale: f32) {
    poly_list.cache_triangulation(false, false);
    let conver_d = f64::from(biu_to_3d_units_scale);
    let point = |p: crate::geom::V2| [(f64::from(p.x) * conver_d) as f32, (-f64::from(p.y) * conver_d) as f32];
    for j in 0..poly_list.triangulated_poly_count() {
        let tri_poly = poly_list.triangulated_polygon(j as i32);
        for i in 0..tri_poly.get_triangle_count() {
            let (a, b, c) = tri_poly.get_triangle(i);
            container.push(Object2d::Triangle([point(a), point(b), point(c)]));
        }
    }
}
