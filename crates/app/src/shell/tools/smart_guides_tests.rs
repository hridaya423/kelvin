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
    let Some(mut s) = pic("column") else { return };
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
    let Some(mut s) = pic("nudge") else { return };
    let column = part(&s, "R1").pos.x;
    let from = carry(&mut s, "R6");
    drag_to(&mut s, V2::new(column + 60_000, from.y - 500_000), Mods::default());
    s.run(Action::CursorStep(1, 0, false));
    commit_move(&mut s);
    let after = part(&s, "R6").pos.x;
    assert!(after > column, "one step right of the column, not back on it: {after} against {column}");
}
