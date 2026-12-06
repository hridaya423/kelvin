use super::{ClipType, Clipper64, FillRule, Path64, Paths64, Point64, PolyTree64};

fn path(points: &[(i64, i64)]) -> Path64 {
    points.iter().map(|&(x, y)| Point64::new(x, y)).collect()
}

#[test]
fn split_owner_cycle_ends_instead_of_overflowing_the_stack() {
    let subject: Paths64 = vec![
        path(&[(36, 27), (63, 27), (63, 45), (72, 45)]),
        path(&[(27, 18), (27, 45), (63, 45)]),
        path(&[(27, 45), (54, 45), (54, 36), (54, 45), (18, 45), (45, 45), (45, 36)]),
    ];
    let clip: Paths64 = vec![path(&[(27, 45), (72, 45), (9, 45), (9, 36)])];
    let worker = std::thread::Builder::new()
        .stack_size(512 << 10)
        .spawn(move || {
            let mut clipper = Clipper64::new();
            clipper.set_preserve_collinear(false);
            clipper.add_subject(&subject);
            clipper.add_clip(&clip);
            let mut tree = PolyTree64::new();
            clipper.execute_tree(ClipType::Xor, FillRule::NonZero, &mut tree, &mut Paths64::new())
        })
        .expect("the thread starts");
    assert!(worker.join().expect("the sweep returns"));
}
