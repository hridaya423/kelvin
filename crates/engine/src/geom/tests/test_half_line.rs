// Port of KiCad 10.0.8 qa/tests/libs/kimath/geometry/test_half_line.cpp.

use crate::geom::V2;
use crate::geom::box2::Box2I;
use crate::geom::half_line::HalfLine;
use crate::geom::seg::Seg;
use crate::geom::shape_utils::clip_half_line_to_box;

fn hl(a: (i32, i32), b: (i32, i32)) -> HalfLine {
    HalfLine::from_seg(Seg::new(V2::new(a.0, a.1), V2::new(b.0, b.1)))
}

fn seg(a: (i32, i32), b: (i32, i32)) -> Seg {
    Seg::new(V2::new(a.0, a.1), V2::new(b.0, b.1))
}

#[test]
fn contains() {
    let cases = [
        ("Point on the ray", (50, 50), true),
        ("Point on the ray start", (0, 0), true),
        ("Point on the ray end", (100, 100), true),
        ("Point on the ray, past the end", (150, 150), true),
        ("Point on the infinite line, but on the wrong side", (-50, -50), false),
        ("Point to one side", (50, 0), false),
    ];
    for (name, (x, y), expected) in cases {
        assert_eq!(hl((0, 0), (100, 100)).contains(V2::new(x, y)), expected, "{name}");
    }
}

#[test]
fn intersect() {
    let cases = [
        ("Simple cross", hl((-100, -100), (0, 0)), hl((100, -100), (0, 0)), Some(V2::new(0, 0))),
        ("Parallel, no intersection", hl((-100, 0), (-100, 100)), hl((100, 0), (100, 100)), None),
    ];
    for (name, a, b, expected) in cases {
        assert_eq!(a.intersect_half_line(&b), expected, "{name}");
    }
}

#[test]
fn clip_to_box() {
    let b = Box2I::from_size(V2::new(-1000, -1000), V2::new(2000, 2000));
    let cases = [
        ("Center to right edge", hl((0, 0), (100, 0)), Some(seg((0, 0), (1000, 0)))),
        ("Centre to corner", hl((0, 0), (100, 100)), Some(seg((0, 0), (1000, 1000)))),
        ("Ray not in the box", hl((1500, 0), (1600, 0)), None),
        ("Ray starts outside but crosses box", hl((-1500, 0), (0, 0)), Some(seg((-1000, 0), (1000, 0)))),
    ];
    for (name, ray, expected) in cases {
        let clipped = clip_half_line_to_box(&ray, &b);
        assert_eq!(clipped.is_some(), expected.is_some(), "{name}");
        if let (Some(c), Some(e)) = (clipped, expected) {
            assert!((c.a == e.a && c.b == e.b) || (c.a == e.b && c.b == e.a), "{name}: {c:?} vs {e:?}");
        }
    }
}
