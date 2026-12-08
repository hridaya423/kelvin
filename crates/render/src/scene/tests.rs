use super::*;

#[test]
fn a_hit_test_finds_the_shapes_that_a_test_of_every_shape_finds() {
    let mut scene = Scene::new([0.0; 3]);
    let layer = scene.add_layer(LayerStyle { color: [1.0; 3], opacity: 1.0, visible: true });
    for (k, (x, y)) in (-8..8).flat_map(|x| (-6..6).map(move |y| (x, y))).enumerate() {
        let c = V2::new(x * 50_000, y * 47_000);
        let shape = match k % 5 {
            0 => Shape::Circle { center: c, radius: 21_000 },
            1 => Shape::Segment { a: c, b: c + V2::new(61_000, 33_000), width: 9_000 },
            2 => Shape::Rect { center: c, size: V2::new(30_000, 12_000), rotation: 0.4 * k as f64 },
            3 => Shape::Arc { center: c, radius: 18_000, start: c + V2::new(18_000, 0), end: c + V2::new(0, 18_000), width: 4_000 },
            _ => Shape::Polygon { outline: vec![c, c + V2::new(40_000, 5_000), c + V2::new(10_000, 37_000)], holes: Vec::new() },
        };
        scene.insert(layer, &shape);
    }
    for at in (-90..90).flat_map(|x| (-60..60).map(move |y| V2::new(x * 4_999 + 7, y * 4_001 - 3))) {
        for slop in [0, 2_500, 14_000] {
            let brute: Vec<u32> = (0..scene.slots.len() as u32)
                .filter(|&id| {
                    let (prims, tris) = scene.elements(id);
                    prims.iter().any(|p| hit::prim_hit(p, at, f64::from(slop))) || tris.iter().any(|t| hit::tri_hit(t, at))
                })
                .collect();
            let found: Vec<u32> = scene.hit_test(at, slop).iter().map(|(h, _)| h.0).collect();
            assert_eq!(found, brute, "hits at {at:?}, slop {slop}");
            let first = scene.first_hit(at, slop, &|h| h.0 % 3 == 1).map(|h| h.0);
            assert_eq!(first, brute.iter().copied().find(|id| id % 3 == 1), "first accepted hit at {at:?}, slop {slop}");
        }
    }
}

#[test]
fn a_hit_index_built_while_every_rayon_worker_waits_on_it_needs_no_worker() {
    let mut scene = Scene::new([0.0; 3]);
    let layer = scene.add_layer(LayerStyle { color: [1.0; 3], opacity: 1.0, visible: true });
    for k in 0..4_096 {
        scene.insert(layer, &Shape::Circle { center: V2::new((k % 64) * 50_000, (k / 64) * 50_000), radius: 21_000 });
    }
    let (sender, receiver) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        rayon::in_place_scope(|scope| {
            for _ in 0..rayon::current_num_threads() {
                scope.spawn(|_| {
                    std::thread::sleep(std::time::Duration::from_millis(200));
                    scene.hit_test(V2::new(0, 0), 10);
                });
            }
            scene.build_hit_index();
        });
        sender.send(()).unwrap();
    });
    assert!(receiver.recv_timeout(std::time::Duration::from_secs(120)).is_ok(), "the hit index's initializer waits for a rayon worker while every worker waits on its cell");
}

#[test]
fn zoomed_out_shapes_are_not_hit_until_the_scale_passes_their_threshold() {
    let mut scene = Scene::new([0.0; 3]);
    let layer = scene.add_layer(LayerStyle { color: [1.0; 3], opacity: 1.0, visible: true });
    let shape = Shape::Circle { center: V2::new(0, 0), radius: 1000 };
    let shown = scene.insert_lod(layer, &shape, 0.0, 0.0);
    let late = scene.insert_lod(layer, &shape, 2.0, 0.0);
    scene.lod_scale = 1.0;
    assert_eq!(scene.hit_test(V2::new(0, 0), 10).iter().map(|h| h.0).collect::<Vec<_>>(), vec![shown]);
    scene.lod_scale = 3.0;
    assert_eq!(scene.hit_test(V2::new(0, 0), 10).iter().map(|h| h.0).collect::<Vec<_>>(), vec![shown, late]);
}

#[test]
fn many_highlights_at_once_leave_the_scene_as_one_at_a_time_does() {
    let build = || {
        let mut scene = Scene::new([0.0; 3]);
        let layers = [(); 2].map(|()| scene.add_layer(LayerStyle { color: [1.0; 3], opacity: 1.0, visible: true }));
        let handles: Vec<Handle> = (0..23).map(|k| scene.insert(layers[k % 2], &Shape::Circle { center: V2::new(k as i32 * 50_000, 0), radius: 21_000 })).collect();
        (scene, handles)
    };
    let (mut one, handles) = build();
    let (mut many, _) = build();
    let kinds = [Emphasis::Highlight, Emphasis::Keep, Emphasis::Hidden, Emphasis::Dim, Emphasis::Normal];
    let rounds: [Vec<(Handle, Emphasis)>; 3] = [
        handles.iter().map(|&h| (h, Emphasis::Highlight)).collect(),
        handles.iter().enumerate().step_by(2).map(|(k, &h)| (h, kinds[k % 5])).chain([(handles[1], Emphasis::Normal), (handles[1], Emphasis::Highlight), (handles[3], Emphasis::Normal)]).collect(),
        handles.iter().map(|&h| (h, Emphasis::Normal)).collect(),
    ];
    for round in rounds {
        round.iter().for_each(|&(h, e)| one.set_emphasis(h, e));
        many.set_emphasis_of_many(round.iter().copied());
        assert_eq!(one.emphasis.items, many.emphasis.items);
        assert!(many.lit_words_cover_the_lit(), "clear_emphasis visits only the noted words");
        for (a, b) in one.layers.iter().zip(&many.layers) {
            assert_eq!(a.highlighted, b.highlighted);
        }
    }
}
