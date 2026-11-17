// Port of KiCad 10.0.8 qa/tests/libs/kimath/geometry/test_shape_poly_set_distance.cpp.

use super::fixtures::{build_h_seg, build_polyset, build_square_chain};
use crate::geom::V2;

const fn mm(mm: i32) -> i32 {
    mm * 1000
}

#[test]
fn seg_distance() {
    let square_10mm_0_0 = build_polyset(&[build_square_chain(mm(10), V2::ZERO)]);
    let squares_10mm_0_0_and_20_0 = build_polyset(&[
        build_square_chain(mm(10), V2::ZERO),
        build_square_chain(mm(10), V2::new(mm(20), mm(0))),
    ]);
    let cases = [
        ("Square poly -> 1D segment", &square_10mm_0_0, build_h_seg(V2::new(mm(0), mm(15)), mm(10)), mm(0), mm(10)),
        ("Square poly -> 2D (thick) segment", &square_10mm_0_0, build_h_seg(V2::new(mm(0), mm(15)), mm(10)), mm(2), mm(9)),
        (
            "Two Squares poly -> 2D segment (nearest second square)",
            &squares_10mm_0_0_and_20_0,
            build_h_seg(V2::new(mm(15), mm(15)), mm(10)),
            mm(2),
            mm(9),
        ),
        ("Square poly -> one intersect", &square_10mm_0_0, build_h_seg(V2::new(mm(-5), mm(0)), mm(10)), mm(0), mm(0)),
        ("Square poly -> multiple intersection", &square_10mm_0_0, build_h_seg(V2::new(mm(-5), mm(0)), mm(20)), mm(0), mm(0)),
        ("Square poly -> 1D seg touching", &square_10mm_0_0, build_h_seg(V2::new(mm(-10), mm(0)), mm(5)), mm(0), mm(0)),
        ("Square poly -> 2D seg (end cap is nearest)", &square_10mm_0_0, build_h_seg(V2::new(mm(-20), mm(0)), mm(10)), mm(2), mm(4)),
    ];
    for (name, polyset, seg, seg_width, exp_dist) in cases {
        let dist = ((polyset.squared_distance_to_seg(&seg, None) as f64).sqrt() - (seg_width / 2) as f64) as i32;
        assert!((dist - exp_dist).abs() <= 1, "{name}: {dist} vs {exp_dist}");
    }
}
