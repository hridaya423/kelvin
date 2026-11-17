// Port of KiCad 10.0.8 qa/tests/libs/kimath/geometry/test_vector_utils.cpp.

use super::fixtures::is_close;
use crate::geom::V2;
use crate::geom::seg::Seg;
use crate::geom::vector_utils::{get_length_ratio_from_start, get_nearest_endpoint, point_is_in_direction, point_projects_onto_segment};

#[test]
fn point_is_in_direction_cases() {
    let p0 = V2::new(1000, 1000);
    let ne = V2::new(100, 100);
    let n = V2::new(0, 100);
    let s = V2::new(0, -100);
    let p1_east = p0 + V2::new(1000, 0);
    let p1_west = p0 - V2::new(1000, 0);

    assert!(point_is_in_direction(p1_east, ne, p0));
    assert!(!point_is_in_direction(p1_west, ne, p0));
    assert!(!point_is_in_direction(p1_east, n, p0));
    assert!(!point_is_in_direction(p1_west, n, p0));
    assert!(!point_is_in_direction(p1_east, s, p0));
    assert!(!point_is_in_direction(p1_west, s, p0));
}

#[test]
fn projects_onto_seg() {
    let seg = Seg::new(V2::new(0, 0), V2::new(100, 0));
    assert!(point_projects_onto_segment(V2::new(50, 1000), &seg));
    assert!(!point_projects_onto_segment(V2::new(150, 1000), &seg));
}

#[test]
fn length_ratio() {
    let seg = Seg::new(V2::new(0, 0), V2::new(100, 0));
    assert_eq!(get_length_ratio_from_start(V2::new(0, 0), &seg), 0.0);
    assert_eq!(get_length_ratio_from_start(V2::new(100, 0), &seg), 1.0);
    assert_eq!(get_length_ratio_from_start(V2::new(50, 0), &seg), 0.5);
    assert!(is_close(get_length_ratio_from_start(V2::new(0, 100), &seg), 1.0, 0.0001));
    assert!(is_close(get_length_ratio_from_start(V2::new(0, 50), &seg), 0.5, 0.0001));
}

#[test]
fn nearest_endpoint() {
    let seg = Seg::new(V2::new(0, 0), V2::new(100, 0));
    let cases = [
        ((-100, 0), true),
        ((0, 0), true),
        ((0, 50), true),
        ((50, 0), true),
        ((50, 50), true),
        ((50, -50), true),
        ((200, 0), false),
        ((100, 0), false),
        ((100, 50), false),
    ];
    for ((x, y), expected_start) in cases {
        let expected = if expected_start { seg.a } else { seg.b };
        assert_eq!(get_nearest_endpoint(&seg, V2::new(x, y)), expected, "point ({x}, {y})");
    }
}
