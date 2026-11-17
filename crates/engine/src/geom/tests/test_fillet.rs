// Port of KiCad 10.0.8 qa/tests/libs/kimath/geometry/test_fillet.cpp.

use super::fixtures::build_square_chain;
use crate::geom::V2;
use crate::geom::eda_angle::{ANGLE_90, ANGLE_180, EdaAngle};
use crate::geom::seg::Seg;
use crate::geom::shape_line_chain::ShapeLineChain;
use crate::geom::shape_poly_set::ShapePolySet;

fn is_within_and_below(value: i32, nominal: i32, below: i32) -> bool {
    value <= nominal && value >= nominal - below
}

fn are_perpendicular(a: V2, b: V2, tolerance: EdaAngle) -> bool {
    let mut angle = (EdaAngle::from_vector(a) - EdaAngle::from_vector(b)).abs();
    if angle > ANGLE_180 {
        angle -= ANGLE_180;
    }
    (angle.as_radians() - ANGLE_90.as_radians()).abs() <= tolerance.as_radians()
}

fn fillet_poly_set(poly_set: &mut ShapePolySet, radius: i32, error: i32) -> ShapePolySet {
    let mut filleted_poly_set = ShapePolySet::new();
    for i in 0..poly_set.outline_count() {
        let filleted = poly_set.fillet_polygon(radius as u32, error, i);
        filleted_poly_set.add_outline(&filleted[0]);
    }
    filleted_poly_set
}

fn test_fillet_segment_constraints(seg: &Seg, rad_centre: V2, radius: i32, error: i32) {
    let diff_a = rad_centre - seg.a;
    let diff_b = rad_centre - seg.b;
    let diff_c = rad_centre - seg.center();
    assert!(is_within_and_below(diff_a.euclidean_norm(), radius, 1), "{seg:?}");
    assert!(is_within_and_below(diff_b.euclidean_norm(), radius, 1), "{seg:?}");
    assert!(is_within_and_below(diff_c.euclidean_norm(), radius, error + 1), "{seg:?}");
    assert!(are_perpendicular(diff_c, seg.a - seg.b, ANGLE_90 / 10.0), "{seg:?}");
}

fn checked_segments(filleted: &ShapePolySet, mut select: impl FnMut(&Seg) -> bool, rad_centre: V2, radius: i32, error: i32) -> usize {
    let mut checked = 0;
    let mut seg_iter = filleted.citerate_segments();
    while seg_iter.valid() {
        let seg = seg_iter.get(filleted);
        if select(&seg) {
            test_fillet_segment_constraints(&seg, rad_centre, radius, error);
            checked += 1;
        }
        seg_iter.advance(filleted);
    }
    checked
}

fn test_square_fillet(square_size: i32, radius: i32, error: i32) {
    let mut square_poly_set = ShapePolySet::new();
    square_poly_set.add_outline(&build_square_chain(square_size, V2::new(0, 0)));
    let filleted = fillet_poly_set(&mut square_poly_set, radius, error);
    assert_eq!(filleted.outline_count(), 1);
    let rad_centre = V2::new(square_size / 2 - radius, square_size / 2 - radius);
    let in_q1 = |p: V2| p.x >= 0 && p.y >= 0;
    let checked = checked_segments(&filleted, |seg| in_q1(seg.a) && in_q1(seg.b), rad_centre, radius, error);
    assert!(checked > 0);
}

fn test_concave_square_fillet(square_size: i32, radius: i32, error: i32) {
    let mut poly_set = ShapePolySet::new();
    let mut poly_line = ShapeLineChain::new();
    poly_line.append(V2::new(0, 0), false);
    poly_line.append(V2::new(0, square_size / 2), false);
    poly_line.append(V2::new(square_size / 2, square_size / 2), false);
    poly_line.append(V2::new(square_size / 2, square_size), false);
    poly_line.append(V2::new(square_size, square_size), false);
    poly_line.append(V2::new(square_size, 0), false);
    poly_line.set_closed(true);
    poly_set.add_outline(&poly_line);
    let filleted = fillet_poly_set(&mut poly_set, radius, error);
    assert_eq!(filleted.outline_count(), 1);
    let rad_centre = V2::new(square_size / 2 - radius, square_size / 2 + radius);
    let within = |p: V2| (p - rad_centre).euclidean_norm() < radius + 1;
    let checked = checked_segments(&filleted, |seg| within(seg.a) && within(seg.b), rad_centre, radius, error);
    assert!(checked > 0);
}

const SQUARE_FILLET_CASES: [(i32, i32, i32); 4] = [(1000, 120, 10), (1000, 10, 1), (1000, 10, 5), (70000, 1000, 1)];

#[test]
fn square_fillet() {
    for (square_size, radius, error) in SQUARE_FILLET_CASES {
        test_square_fillet(square_size, radius, error);
    }
}

#[test]
fn square_concave_fillet() {
    for (square_size, radius, error) in SQUARE_FILLET_CASES {
        test_concave_square_fillet(square_size, radius, error);
    }
}
