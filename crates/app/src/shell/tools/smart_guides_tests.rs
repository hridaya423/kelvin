use std::path::PathBuf;

use kelvin_engine::geom::V2;
use kelvin_engine::pcb::footprint::Footprint;
use rune::Mods;

use super::*;
use crate::shell::keymap::Action;
use crate::shell::open;
use crate::shell::tools::commit_move;

pub(in crate::shell::tools) fn pic(name: &str) -> Option<State> {
    let source = PathBuf::from(std::env::var("KELVIN_REF").ok()?).join("kicad/demos/pic_programmer");
    if !source.is_dir() {
        return None;
    }
    let copy = std::env::temp_dir().join(format!("kelvin-craft-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&copy).unwrap();
    for entry in std::fs::read_dir(&source).unwrap() {
        let entry = entry.unwrap();
        if entry.path().is_file() {
            std::fs::copy(entry.path(), copy.join(entry.file_name())).unwrap();
        }
    }
    let mut s = State::blank();
    s.install(open::open(&copy.join("pic_programmer.kicad_pro"), s.look(), None).unwrap());
    s.canvases[BOARD].set_viewport([1440.0, 900.0]);
    scene(&mut s, [95.0, 115.0], 18.0);
    Some(s)
}

fn part(s: &State, reference: &str) -> Footprint {
    Footprint::clone(s.engine.as_ref().unwrap().design().pcb().footprints.iter().find(|f| f.reference() == reference).unwrap())
}

fn carry(s: &mut State, reference: &str) -> V2 {
    let fp = part(s, reference);
    s.set_selection([fp.uuid].into_iter().collect());
    s.ui.pointer = Some(screen(s, fp.pos));
    s.run(Action::Move);
    fp.pos
}


fn drag_to(s: &mut State, at: V2, mods: Mods) {
    let point = screen(s, at);
    s.ui.pointer = Some(point);
    crate::shell::tools::edit::moved(s, point, mods);
}

#[test]
fn a_move_near_the_pad_column_lands_on_it_and_shift_leaves_kicads_snap() {
    let Some(mut s) = pic("column") else { return crate::test_skip::skipped() };
    let column = part(&s, "R1").pos.x;
    let from = carry(&mut s, "R6");
    assert_ne!(from.x, column, "R6 starts beside the column");
    drag_to(&mut s, V2::new(column + 60_000, from.y - 500_000), Mods::default());
    commit_move(&mut s);
    assert_eq!(part(&s, "R6").pos.x, column, "the magnet puts the pad of R6 on the column");
    s.run(Action::Undo);
    assert_eq!(part(&s, "R6").pos, from);
    carry(&mut s, "R6");
    drag_to(&mut s, V2::new(column + 60_000, from.y - 500_000), Mods { shift: true, ..Mods::default() });
    commit_move(&mut s);
    assert_ne!(part(&s, "R6").pos.x, column, "without guides the part keeps KiCad's snap");
}

#[test]
fn a_cursor_key_nudges_off_a_guide_instead_of_being_pulled_back() {
    let Some(mut s) = pic("nudge") else { return crate::test_skip::skipped() };
    let column = part(&s, "R1").pos.x;
    let from = carry(&mut s, "R6");
    drag_to(&mut s, V2::new(column + 60_000, from.y - 500_000), Mods::default());
    s.run(Action::CursorStep(1, 0, false));
    commit_move(&mut s);
    let after = part(&s, "R6").pos.x;
    assert!(after > column, "one step right of the column, not back on it: {after} against {column}");
}

#[test]
fn the_outline_targets_are_the_straight_edges_and_the_extent_of_the_stitched_board_outline() {
    let Some(s) = pic("outline") else { return crate::test_skip::skipped() };
    let b = s.engine.as_ref().unwrap().design().pcb();
    let found: Vec<(Extent, [bool; 2])> = outline(b).into_iter().map(|t| (t.extent, t.axes)).collect();
    let mut all: Option<Extent> = None;
    let mut straight = 0;
    for points in kelvin_render::pcb::paint::board_outline_loops(b, b.design.max_error) {
        for (k, &from) in points.iter().enumerate() {
            let to = points[(k + 1) % points.len()];
            let one = Extent::new(from, from);
            all = Some(all.map_or(one, |all| all.union(one)));
            let long = |a: i32, b: i32| i64::from(b - a).abs() >= SEGMENT_NM;
            let axes = [from.x == to.x && long(from.y, to.y), from.y == to.y && long(from.x, to.x)];
            if axes != [false; 2] {
                straight += 1;
                assert!(found.contains(&(Extent::new(from, to), axes)), "the edge {from:?} to {to:?} is a target");
            }
        }
    }
    assert!(straight >= 4, "the demo board has straight edges");
    assert_eq!(found.last().map(|(extent, _)| *extent), all, "the last target is the whole board");
}

#[test]
fn a_swept_part_never_gains_a_courtyard_clash_from_the_magnet() {
    let Some(mut s) = pic("courtyard") else { return crate::test_skip::skipped() };
    let moving = part(&s, "R6").uuid;
    let from = carry(&mut s, "R6");
    let smart = prepare(&s, &[moving], None).expect("targets for R6");
    let clashes = |s: &State, by: V2| !s.engine.as_ref().unwrap().courtyard_conflicts(&[moving], by, false).unwrap().is_empty();
    let grid_step = 254_000;
    let on_grid = |v: i32| (v + from.x.signum() * grid_step / 2) / grid_step * grid_step;
    let mut pulled = 0;
    for dy in (-3_000_000..3_000_000).step_by(190_000) {
        for dx in (-2_000_000..2_000_000).step_by(130_000) {
            let raw = V2::new(dx, dy);
            let grid = V2::new(on_grid(dx), on_grid(dy));
            let guided = solve(&s, &smart, raw, grid, [true; 2]);
            if guided.by == grid {
                continue;
            }
            pulled += 1;
            assert!(!clashes(&s, guided.by) || clashes(&s, grid), "the magnet moved R6 from {grid:?} to {:?} and into another courtyard", guided.by);
        }
    }
    assert!(pulled > 20, "the sweep met guides: {pulled}");
}

#[test]
fn flipping_the_view_or_hiding_a_layer_in_a_move_makes_new_targets() {
    let Some(mut s) = pic("stale") else { return crate::test_skip::skipped() };
    let moving = part(&s, "R6").uuid;
    carry(&mut s, "R6");
    let first = prepare(&s, &[moving], None).expect("targets");
    assert!(!first.outline.is_empty());
    let x = first.moving.lo.x;
    s.appearance.flipped = true;
    let flipped = prepare(&s, &[moving], Some(first)).expect("targets");
    assert!(x > 0 && flipped.moving.hi.x == -x, "the kept targets were mirrored again: {:?}", flipped.moving);
    s.doc.layers.iter_mut().filter(|row| i32::from(row.id.0) == EDGE_CUTS.0).for_each(|row| row.visible = false);
    let hidden = prepare(&s, &[moving], Some(flipped)).expect("targets");
    assert!(hidden.outline.is_empty(), "a hidden outline offers no guide");
}

fn crowd(extra: Part) -> Smart {
    let boxed = |x: i32, y: i32| Extent::new(V2::new(x, y), V2::new(x + 1_000_000, y + 1_000_000));
    let close = (0..80).map(|k| Part { target: Target { extent: boxed(2_000_000 + (k % 10) * 1_100_000, 2_000_000 + (k / 10) * 1_100_000), axes: [true; 2], spaced: true, centres_only: false }, back: false });
    Smart { made_for: Seen { revision: 0, layers: Lset::default(), footprints: [true; 2], flipped: false }, moving: boxed(0, 0), bodies: Vec::new(), parts: close.chain([extra]).collect(), outline: Vec::new() }
}

#[test]
fn an_aligned_part_stays_a_candidate_however_many_closer_parts_crowd_the_move() {
    let far = Extent::new(V2::new(0, 30_000_000), V2::new(1_000_000, 31_000_000));
    let smart = crowd(Part { target: Target { extent: far, axes: [true; 2], spaced: true, centres_only: false }, back: false });
    let window = Extent::new(V2::new(-50_000_000, -50_000_000), V2::new(50_000_000, 50_000_000));
    let (targets, _) = near(&smart, smart.moving, window, 10e-6);
    assert!(targets.iter().any(|t| t.extent == far), "{} targets", targets.len());
}

#[test]
fn a_part_of_the_other_side_is_a_target_only_where_it_lies_under_the_move() {
    let window = Extent::new(V2::new(-50_000_000, -50_000_000), V2::new(50_000_000, 50_000_000));
    for (at, expected) in [(500_000, true), (20_000_000, false)] {
        let under = Extent::new(V2::new(at, 0), V2::new(at + 1_000_000, 1_000_000));
        let smart = crowd(Part { target: Target { extent: under, axes: [true; 2], spaced: false, centres_only: true }, back: true });
        let (targets, obstacles) = near(&smart, smart.moving, window, 10e-6);
        assert_eq!(targets.iter().any(|t| t.extent == under), expected, "at {at}");
        assert!(obstacles.iter().all(|o| o.extent != under), "the other side is no courtyard clash");
    }
}
