use kelvin_engine::geom::V2;
use kelvin_engine::pcb::board::Board;

use super::{BoardScene, Inputs, ItemId, ViewOptions};
use crate::scene::{Emphasis, Handle};

fn boards() -> Vec<(&'static str, Board, f64)> {
    let preview = kelvin_engine::pcb::parse_board(include_str!("../color_preview_board.kicad_pcb")).expect("the preview board parses");
    vec![("preview", preview.clone(), 2e-5), ("preview zoomed out", preview, 5e-6)]
}

fn build(board: &Board, zoom: f64, joined: bool) -> BoardScene {
    BoardScene::built_from(board, &Inputs::default(), ViewOptions::default(), zoom, joined)
}

fn mulberry(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9E3779B97F4A7C15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D049BB133111EB);
    z ^ (z >> 31)
}

fn probes(scene: &BoardScene, board: &Board, count: usize) -> Vec<V2> {
    let mut seed = 12345u64;
    let mut out = Vec::new();
    let items: Vec<ItemId> = super::board_items(board);
    let mut with_box: Vec<(V2, V2)> = Vec::new();
    for &item in &items {
        for &h in scene.handles(item) {
            if let Some(b) = scene.scene.bounds(h) {
                with_box.push(b);
            }
        }
    }
    for _ in 0..count {
        let (lo, hi) = with_box[(mulberry(&mut seed) as usize) % with_box.len()];
        let rx = (mulberry(&mut seed) % 1000) as i64;
        let ry = (mulberry(&mut seed) % 1000) as i64;
        let x = lo.x as i64 + (hi.x as i64 - lo.x as i64) * rx / 1000;
        let y = lo.y as i64 + (hi.y as i64 - lo.y as i64) * ry / 1000;
        out.push(V2::new(x as i32, y as i32));
    }
    out
}

type Entry = (Option<ItemId>, u64, (V2, V2));

fn by_prim(scene: &BoardScene, at: V2, slop: i32) -> Vec<Entry> {
    scene.scene.hit_test_by_prim(at, slop).into_iter().map(|(h, d, b)| (scene.item_of(h), d.to_bits(), b)).collect()
}

fn per_item_min(scene: &BoardScene, at: V2, slop: i32) -> Vec<(Option<ItemId>, u64)> {
    let mut m: std::collections::BTreeMap<Option<ItemId>, f64> = Default::default();
    for (h, d) in scene.scene.hit_test(at, slop) {
        let e = m.entry(scene.item_of(h)).or_insert(f64::INFINITY);
        *e = e.min(d);
    }
    m.into_iter().map(|(k, v)| (k, v.to_bits())).collect()
}

fn items_in(scene: &BoardScene, lo: V2, hi: V2) -> Vec<Option<ItemId>> {
    let mut v: Vec<Option<ItemId>> = scene.scene.query(lo, hi).into_iter().map(|h| scene.item_of(h)).collect();
    v.sort();
    v.dedup();
    v
}

#[test]
fn hits_and_queries_of_a_scene_with_joined_runs_equal_those_of_one_slot_for_each_shape() {
    for (name, board, zoom) in boards() {
        let (new, old) = (build(&board, zoom, true), build(&board, zoom, false));
        assert!(new.scene.slot_count() < old.scene.slot_count());
        let points = probes(&old, &board, 4000);
        let (mut diff_hits, mut diff_min, mut diff_first, mut diff_query, mut examples) = (0, 0, 0, 0, Vec::new());
        for &at in &points {
            for slop in [0, 3_000, 30_000, 150_000] {
                let (a, b) = (by_prim(&new, at, slop), by_prim(&old, at, slop));
                if a != b {
                    diff_hits += 1;
                    if examples.len() < 5 {
                        examples.push(format!("by_prim {at:?} slop {slop}: new {a:?} old {b:?}"));
                    }
                }
                if per_item_min(&new, at, slop) != per_item_min(&old, at, slop) {
                    diff_min += 1;
                }
                let first = |s: &BoardScene| s.scene.first_hit(at, slop, &|_| true).and_then(|h| s.item_of(h));
                if first(&new) != first(&old) {
                    diff_first += 1;
                }
                let (lo, hi) = (V2::new(at.x - slop.max(1000), at.y - slop.max(1000)), V2::new(at.x + slop.max(1000), at.y + slop.max(1000)));
                if items_in(&new, lo, hi) != items_in(&old, lo, hi) {
                    diff_query += 1;
                    if examples.len() < 10 {
                        let (a, b) = (items_in(&new, lo, hi), items_in(&old, lo, hi));
                        let extra: Vec<_> = a.iter().filter(|i| !b.contains(i)).collect();
                        let missing: Vec<_> = b.iter().filter(|i| !a.contains(i)).collect();
                        examples.push(format!("query {lo:?}..{hi:?}: only new {extra:?}, only old {missing:?}"));
                    }
                }
            }
        }
        assert_eq!((diff_hits, diff_min, diff_first), (0, 0, 0), "{name}: hover and pick answers differ: {examples:?}");
        assert_eq!(diff_query, 0, "{name}: Scene::query answers differ: {examples:?}");
    }
}

#[test]
fn hits_and_queries_after_a_drag_equal_those_of_one_slot_for_each_shape() {
    for (name, board, zoom) in boards() {
        let (mut new, mut old) = (build(&board, zoom, true), build(&board, zoom, false));
        let items: Vec<ItemId> = super::board_items(&board).into_iter().filter(|&i| old.handles(i).len() > 1).step_by(7).take(40).collect();
        let hs = |s: &BoardScene| -> Vec<Handle> { items.iter().flat_map(|&i| s.handles(i).to_vec()).collect() };
        let by = V2::new(150_000, -90_000);
        let (hn, ho) = (hs(&new), hs(&old));
        new.scene.translate_all(&hn, by);
        old.scene.translate_all(&ho, by);
        let points = probes(&old, &board, 1500);
        let mut diffs = 0;
        for &at in &points {
            for slop in [0, 30_000] {
                if by_prim(&new, at, slop) != by_prim(&old, at, slop) {
                    diffs += 1;
                }
                let (lo, hi) = (V2::new(at.x - 5000, at.y - 5000), V2::new(at.x + 5000, at.y + 5000));
                if items_in(&new, lo, hi) != items_in(&old, lo, hi) {
                    diffs += 1;
                }
            }
        }
        assert_eq!(diffs, 0, "{name}");
    }
}

#[test]
fn every_lit_emphasis_word_is_cleared_after_any_sequence_of_edits() {
    for (name, board, zoom) in boards() {
        let mut a = build(&board, zoom, true);
        let b0 = build(&board, zoom, true);
        let n = a.scene.slot_count() as u64;
        let mut seed = 99u64;
        let mut spare = b0;
        for round in 0..400 {
            let r = mulberry(&mut seed) % 10;
            let h = Handle((mulberry(&mut seed) % n) as u32);
            match r {
                0..=3 => {
                    let e = [Emphasis::Highlight, Emphasis::Dim, Emphasis::Keep, Emphasis::Hidden, Emphasis::Normal][(mulberry(&mut seed) % 5) as usize];
                    a.scene.set_emphasis(h, e);
                }
                4 => {
                    let hs: Vec<Handle> = (0..20).map(|_| Handle((mulberry(&mut seed) % n) as u32)).collect();
                    a.scene.translate_all(&hs, V2::new(1000 * (round as i32 % 7 + 1), 500));
                }
                5 => a.scene.settle(),
                6 => {
                    let mut c = a.scene.clone();
                    assert!(c.lit_words_cover_the_lit(), "{name}: clone loses lit words");
                    c.clear_emphasis();
                    assert!(c.emphasis_words().iter().all(|&w| w == 0), "{name}: a clone is left lit");
                }
                7 => {
                    spare.scene.share_with(&a.scene);
                    assert!(spare.scene.lit_words_cover_the_lit());
                    let old = std::mem::replace(&mut a.scene, spare.scene.clone());
                    a.scene.inherit_upload(old);
                    assert!(a.scene.lit_words_cover_the_lit(), "{name}: inherit_upload loses lit words");
                }
                8 => {
                    a.scene.clear_emphasis();
                    assert!(a.scene.emphasis_words().iter().all(|&w| w == 0), "{name}: round {round}: lit words left after clear_emphasis");
                }
                _ => {
                    for k in 0..30 {
                        let x = Handle(((h.0 as usize + k * 13) % n as usize) as u32);
                        a.scene.set_emphasis(x, Emphasis::Highlight);
                    }
                }
            }
            assert!(a.scene.lit_words_cover_the_lit(), "{name}: round {round} op {r}: a non-zero emphasis word is not in lit_words");
        }
    }
}

#[test]
fn a_scene_caught_up_in_place_shows_the_view_that_it_is_given() {
    let (_, board, zoom) = boards().remove(0);
    let mut other = ViewOptions::default();
    other.opacity.track = 0.3;
    other.opacity.pad = 0.4;
    let mut caught = build(&board, zoom, true);
    let before = caught.drawn_digest();
    assert!(caught.caught_up(&board, &Inputs::default(), &other, zoom, &[]));
    let whole = BoardScene::build(&board, &Inputs::default(), other, zoom);
    assert_ne!(before, whole.drawn_digest(), "the two views draw differently");
    assert_eq!(caught.drawn_digest(), whole.drawn_digest());
}
