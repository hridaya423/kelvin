use std::path::Path;

use kelvin_engine::geom::V2;
use kelvin_engine::kiid::Kiid;

use super::keymap::Action;
use super::{State, open};

const PIC: &str = "D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro";

struct Pair {
    moving: Kiid,
    from: V2,
    onto: V2,
}

fn loaded() -> Option<(State, Pair)> {
    let path = Path::new(PIC);
    if !path.is_file() {
        return None;
    }
    let mut s = State::blank();
    s.install(open::open(path, s.look(), None).unwrap());
    s.ui.view = super::View::Board;
    let (moving, from, onto) = super::tools::conflicting_pair(&s).expect("one of the first footprints collides when it moves onto another");
    let pair = Pair { moving, from, onto };
    Some((s, pair))
}

fn pointer(s: &State, at: V2) -> [f32; 2] {
    super::tools::screen(s, at)
}

#[test]
fn moving_a_footprint_onto_another_shades_the_colliding_courtyards_and_the_setting_turns_it_off() {
    let Some((mut s, pair)) = loaded() else { return crate::test_skip::skipped() };
    s.set_selection([pair.moving].into_iter().collect());
    s.ui.pointer = Some(pointer(&s, pair.from));
    s.run(Action::Move);
    assert_eq!(super::tools::courtyard_shades(&s), 0, "nothing is shaded before the footprint moves");
    let target = pointer(&s, pair.onto);
    super::tools::moved(&mut s, target, &mut rune::Tx::default());
    assert!(super::tools::courtyard_shades(&s) > 0, "the courtyards that collide after the move are shaded");
    let back = pointer(&s, pair.from);
    super::tools::moved(&mut s, back, &mut rune::Tx::default());
    super::tools::cancel(&mut s);
    s.ui.pcbnew.editing_show_courtyard_collisions = false;
    s.set_selection([pair.moving].into_iter().collect());
    s.ui.pointer = Some(pointer(&s, pair.from));
    s.run(Action::Move);
    let target = pointer(&s, pair.onto);
    super::tools::moved(&mut s, target, &mut rune::Tx::default());
    assert_eq!(super::tools::courtyard_shades(&s), 0, "the setting off shows no collisions");
}

#[test]
fn a_router_drag_of_a_footprint_shades_the_courtyards_it_comes_onto() {
    let Some((mut s, pair)) = loaded() else { return crate::test_skip::skipped() };
    s.set_selection([pair.moving].into_iter().collect());
    s.ui.pointer = Some(pointer(&s, pair.from));
    s.run(Action::DragTrack45);
    let target = pointer(&s, pair.onto);
    super::tools::moved(&mut s, target, &mut rune::Tx::default());
    assert!(super::tools::courtyard_shades(&s) > 0, "the courtyard of the footprint that stays is shaded");
}
