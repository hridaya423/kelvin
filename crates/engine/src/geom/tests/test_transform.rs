use crate::geom::V2;
use crate::geom::box2::Box2I;
use crate::geom::eda_angle::EdaAngle;
use crate::geom::transform::Transform;
use crate::geom::vector2d::V2L;

fn close(angle: EdaAngle, degrees: f64) -> bool {
    (angle.as_degrees() - degrees).abs() < 1e-9
}

#[test]
fn inverse_undoes_rotation() {
    let rotation = Transform::new(0, 1, -1, 0);
    let inverse = rotation.inverse_transform();
    assert_eq!(inverse, Transform::new(0, -1, 1, 0));
    let p = V2::new(3, 7);
    assert_eq!(inverse.transform_coordinate(rotation.transform_coordinate(p)), p);
}

#[test]
fn mirror_flips_box_end() {
    let mirror = Transform::new(1, 0, 0, -1);
    let rect = mirror.transform_box(&Box2I::new(V2::new(2, 3), V2L::new(10, 20)));
    assert_eq!(rect.origin(), V2::new(2, -3));
    assert_eq!(rect.end(), V2::new(12, -23));
}

#[test]
fn map_angles_cases() {
    let cases: &[(&str, fn())] = &[
        ("map_angles_swaps_under_mirror", || {
    let (mut a1, mut a2) = (EdaAngle::degrees(0.0), EdaAngle::degrees(90.0));
    assert!(Transform::new(1, 0, 0, -1).map_angles(&mut a1, &mut a2));
    assert!(close(a1, -90.0) && close(a2, 0.0), "{a1:?} {a2:?}");

}),
        ("map_angles_swaps_under_identity_as_kicad_does", || {
    let (mut a1, mut a2) = (EdaAngle::degrees(10.0), EdaAngle::degrees(20.0));
    assert!(Transform::default().map_angles(&mut a1, &mut a2));
    assert!(close(a1, -340.0) && close(a2, 10.0), "{a1:?} {a2:?}");
}),
    ];
    for &(label, case) in cases {
        if let Err(payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(case)) {
            let message = payload.downcast_ref::<String>().map(String::as_str).or_else(|| payload.downcast_ref::<&str>().copied()).unwrap_or("panic");
            panic!("{label}: {message}");
        }
    }
}

