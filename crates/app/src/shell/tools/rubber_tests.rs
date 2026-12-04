use std::path::PathBuf;

use kelvin_engine::geom::V2;
use kelvin_engine::kiid::Kiid;
use kelvin_engine::sch::items::LineLayer;
use kelvin_engine::sch::screen::SchItem;
use kelvin_engine::sch::wires::connection_points;
use rune::Mods;

use super::{commit_move, edit, screen};
use crate::shell::palette::form::sheet_of;
use crate::shell::keymap::Action;
use crate::shell::{SHEET, State, View, open};

const GRID: i32 = 12_700;

fn schematic(name: &str) -> Option<State> {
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
    s.set_view(View::Schematic);
    s.canvases[SHEET].set_viewport([1440.0, 900.0]);
    Some(s)
}

fn items(s: &State) -> Vec<SchItem> {
    let design = s.engine.as_ref().unwrap().design();
    let document = sheet_of(s).0.unwrap();
    design.screen(design.document(&document).unwrap()).items.clone()
}

fn pins(s: &State, id: Kiid) -> (V2, Vec<V2>) {
    let design = s.engine.as_ref().unwrap().design();
    let document = sheet_of(s).0.unwrap();
    let sheet = design.screen(design.document(&document).unwrap());
    let item = sheet.items.iter().find(|item| item.uuid() == id).unwrap();
    let SchItem::Symbol(symbol) = item else { panic!("a symbol") };
    (symbol.position, connection_points(item, &sheet.lib_symbols))
}

fn wires(s: &State) -> Vec<(V2, V2)> {
    items(s)
        .into_iter()
        .filter_map(|item| match item {
            SchItem::Line(line) if line.layer == LineLayer::Wire => Some((line.start, line.end)),
            _ => None,
        })
        .collect()
}

fn ends_at(wires: &[(V2, V2)], at: V2) -> bool {
    wires.iter().any(|&(a, b)| a == at || b == at)
}

fn wired_symbol(s: &State) -> (Kiid, Vec<V2>) {
    let before = wires(s);
    let all = items(s);
    let touching = |at: V2| {
        all.iter()
            .map(|item| match item {
                SchItem::Symbol(_) => pins(s, item.uuid()).1.iter().filter(|&&pin| pin == at).count(),
                SchItem::Junction(junction) => usize::from(junction.position == at) * 2,
                SchItem::Line(line) => usize::from(line.start == at || line.end == at),
                SchItem::Label(label) => usize::from(label.text.pos == at) * 2,
                _ => 0,
            })
            .sum::<usize>()
    };
    all.iter()
        .filter(|item| matches!(item, SchItem::Symbol(_)))
        .filter_map(|item| {
            let pins = pins(s, item.uuid()).1;
            let wired: Vec<V2> = pins.iter().copied().filter(|&pin| ends_at(&before, pin)).collect();
            let clean = pins.iter().all(|&pin| touching(pin) == if wired.contains(&pin) { 2 } else { 1 });
            (wired.len() >= 2 && clean).then_some((item.uuid(), wired))
        })
        .max_by_key(|(_, wired)| wired.len())
        .expect("a symbol whose pins each end at most one wire and touch nothing else")
}

fn point(s: &mut State, at: V2) -> [f32; 2] {
    let point = screen(s, at);
    s.ui.pointer = Some(point);
    point
}

fn carry(s: &mut State, id: Kiid) -> V2 {
    let position = pins(s, id).0;
    s.canvases[SHEET].jump_to(([f64::from(position.x), f64::from(position.y)], 6e-4));
    s.set_selection([id].into_iter().collect());
    point(s, position);
    s.run(Action::Move);
    position
}

fn move_by(s: &mut State, from: V2, by: V2) {
    let at = point(s, from + by);
    edit::moved(s, at, Mods::default());
}

fn status(s: &State) -> String {
    super::status(s).unwrap_or_default()
}

#[test]
fn a_move_takes_the_wires_along_with_right_angles_unless_the_user_asks_for_kicads_move() {
    let Some(mut s) = schematic("rubber") else { return crate::test_skip::skipped() };
    let (id, wired) = wired_symbol(&s);
    let before = wires(&s);
    let from = carry(&mut s, id);
    assert!(status(&s).starts_with("Move \u{b7} wires follow"), "{}", status(&s));
    move_by(&mut s, from, V2::new(6 * GRID, 4 * GRID));
    commit_move(&mut s);
    let (moved_to, _) = pins(&s, id);
    let delta = moved_to - from;
    assert_ne!(delta, V2::ZERO);
    let after = wires(&s);
    for pin in &wired {
        assert!(ends_at(&after, *pin + delta), "the wire of the pin at {pin:?} followed by {delta:?}");
    }
    for wire in after.iter().filter(|wire| !before.contains(wire)) {
        assert!(wire.0.x == wire.1.x || wire.0.y == wire.1.y, "a new or stretched wire is orthogonal: {wire:?}");
    }

    s.run(Action::Undo);
    assert_eq!(wires(&s), before, "one undo step takes the move and its wires back");

    s.ui.move_keeps_wires = false;
    let from = carry(&mut s, id);
    assert_eq!(status(&s), "Move");
    move_by(&mut s, from, V2::new(6 * GRID, 4 * GRID));
    commit_move(&mut s);
    assert_ne!(pins(&s, id).0, from);
    assert_eq!(wires(&s), before, "KiCad's plain move leaves the wires where they are");
}

#[test]
fn the_move_key_again_leaves_the_wires_behind_and_the_drag_key_takes_them_again() {
    let Some(mut s) = schematic("rubber-again") else { return crate::test_skip::skipped() };
    let (id, _) = wired_symbol(&s);
    let before = wires(&s);
    let from = carry(&mut s, id);
    move_by(&mut s, from, V2::new(4 * GRID, 0));
    s.run(Action::Move);
    assert_eq!(status(&s), "Move");
    assert_eq!(wires(&s), before);
    s.run(Action::DragKeep);
    assert_eq!(status(&s), "Drag");
    s.run(Action::Move);
    move_by(&mut s, from + V2::new(4 * GRID, 0), V2::new(0, 4 * GRID));
    commit_move(&mut s);
    assert_ne!(pins(&s, id).0, from);
    assert_eq!(wires(&s), before, "after M again the commit is KiCad's plain move");
}

#[test]
fn the_carried_sheet_shows_the_wires_following_and_gives_the_scene_back_when_the_move_ends() {
    let Some(mut s) = schematic("rubber-preview") else { return crate::test_skip::skipped() };
    let (id, wired) = wired_symbol(&s);
    let before = wires(&s);
    let drawn = |s: &State| s.canvases[SHEET].scene.primitive_count();
    let (serial, count) = (s.canvases[SHEET].scene.serial(), drawn(&s));
    let from = carry(&mut s, id);
    move_by(&mut s, from, V2::new(6 * GRID, 0));
    assert_eq!(s.canvases[SHEET].scene.serial(), serial, "the preview paints into the sheet scene instead of building another");
    assert!(drawn(&s) > count, "the moved symbol and {} wires are painted at their new places", wired.len());
    move_by(&mut s, from + V2::new(6 * GRID, 0), V2::new(-6 * GRID, 0));
    commit_move(&mut s);
    assert_eq!(wires(&s), before);
    assert_eq!(drawn(&s), count, "a move that ends where it began leaves the scene as it was");
    assert_eq!(s.canvases[SHEET].scene.serial(), serial);
}
