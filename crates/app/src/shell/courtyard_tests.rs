use std::path::Path;

use kelvin_engine::geom::V2;
use kelvin_engine::kiid::Kiid;

use super::keymap::Action;
use super::{State, open};

fn pic_path() -> &'static str {
    crate::test_ref::demo("pic_programmer/pic_programmer.kicad_pro")
}

struct Pair {
    moving: Kiid,
    from: V2,
    onto: V2,
}

fn loaded() -> (State, Pair) {
    let path = Path::new(pic_path());
    let mut s = State::blank();
    s.install(open::open(path, s.look(), None).unwrap());
    s.ui.view = super::View::Board;
    let (moving, from, onto) = super::tools::conflicting_pair(&s).expect("one of the first footprints collides when it moves onto another");
    let pair = Pair { moving, from, onto };
    (s, pair)
}

fn pointer(s: &State, at: V2) -> [f32; 2] {
    super::tools::screen(s, at)
}

#[test]
fn moving_a_footprint_onto_another_shades_the_colliding_courtyards_and_the_setting_turns_it_off() {
    let (mut s, pair) = loaded();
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
    let (mut s, pair) = loaded();
    s.set_selection([pair.moving].into_iter().collect());
    s.ui.pointer = Some(pointer(&s, pair.from));
    s.run(Action::DragTrack45);
    let target = pointer(&s, pair.onto);
    super::tools::moved(&mut s, target, &mut rune::Tx::default());
    assert!(super::tools::courtyard_shades(&s) > 0, "the courtyard of the footprint that stays is shaded");
}

fn cold(project: &str) -> State {
    let mut s = State::blank();
    s.install(open::open(Path::new(crate::test_ref::demo_for("courtyard-cold", project)), s.look(), None).unwrap());
    s.ui.view = super::View::Board;
    s
}

fn move_onto(s: &mut State, pair: &Pair, action: Action) {
    s.set_selection([pair.moving].into_iter().collect());
    s.ui.pointer = Some(pointer(s, pair.from));
    s.run(action);
    let target = pointer(s, pair.onto);
    super::tools::moved(s, target, &mut rune::Tx::default());
}

fn shaded_after_the_build(s: &mut State) -> Vec<Vec<V2>> {
    let started = std::time::Instant::now();
    while super::tools::courtyard_shades(s) == 0 {
        super::tools::take_courtyards(s);
        assert!(started.elapsed().as_secs() < 120, "the build lands and the shading follows");
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    super::tools::courtyard_outlines(s).to_vec()
}

#[test]
fn a_move_that_starts_on_a_cold_courtyard_session_shades_after_the_build_what_a_warm_one_shades() {
    for action in [Action::Move, Action::DragTrack45] {
        let (mut warm, pair) = loaded();
        move_onto(&mut warm, &pair, action);
        let expected = super::tools::courtyard_outlines(&warm).to_vec();
        assert!(!expected.is_empty());
        let mut s = cold("pic_programmer/pic_programmer.kicad_pro");
        move_onto(&mut s, &pair, action);
        assert_eq!(shaded_after_the_build(&mut s), expected, "{action:?}");
    }
}

#[test]
fn a_footprint_released_before_the_courtyard_build_lands_is_placed_where_a_warm_move_places_it() {
    let (mut warm, pair) = loaded();
    move_onto(&mut warm, &pair, Action::Move);
    super::tools::click_at_cursor(&mut warm, false);
    let mut s = cold("pic_programmer/pic_programmer.kicad_pro");
    move_onto(&mut s, &pair, Action::Move);
    super::tools::click_at_cursor(&mut s, false);
    let placed = |s: &State| s.engine.as_ref().unwrap().design().pcb().footprints.iter().find(|f| f.uuid == pair.moving).unwrap().pos;
    assert_ne!(placed(&s), pair.from, "the footprint moved");
    assert_eq!(placed(&s), placed(&warm));
}

fn frames_of_a_move(s: &mut State, pair: &Pair) -> [f64; 2] {
    s.engine.as_ref().unwrap().prepare_board_lookups();
    s.set_selection([pair.moving].into_iter().collect());
    s.ui.pointer = Some(pointer(s, pair.from));
    let target = pointer(s, pair.onto);
    let started = std::time::Instant::now();
    s.run(Action::Move);
    let key = started.elapsed().as_secs_f64() * 1000.0;
    let started = std::time::Instant::now();
    super::tools::moved(s, target, &mut rune::Tx::default());
    [key, started.elapsed().as_secs_f64() * 1000.0]
}

fn place_another_footprint(s: &mut State, pair: &Pair) {
    let (other, at) = s.engine.as_ref().unwrap().design().pcb().footprints.iter().find(|f| f.uuid != pair.moving && f.pos != pair.onto).map(|f| (f.uuid, f.pos)).unwrap();
    move_onto(s, &Pair { moving: other, from: at, onto: V2::new(at.x + 2_000_000, at.y) }, Action::Move);
    super::tools::click_at_cursor(s, false);
    s.finish_edit();
    assert_ne!(s.engine.as_ref().unwrap().design().pcb().footprints.iter().find(|f| f.uuid == other).unwrap().pos, at, "the other footprint is placed");
}

#[test]
#[ignore = "frame budget on jetson, optimized code only: cargo test --profile perf -p kelvin-app --bin kelvin-app a_move_on_a_cold_courtyard_session_of_jetson -- --ignored --nocapture"]
fn a_move_on_a_cold_courtyard_session_of_jetson_starts_within_a_frame_once_the_board_lookups_are_built() {
    const JETSON: &str = "jetson-agx-thor-baseboard/jetson-agx-thor-baseboard.kicad_pro";
    let mut warm = cold(JETSON);
    let (moving, from, onto) = super::tools::conflicting_pair(&warm).expect("two footprints of jetson collide");
    let pair = Pair { moving, from, onto };
    let mut s = cold(JETSON);
    for case in ["a project just opened", "after a placement", "after an undo", "after the idle drop"] {
        match case {
            "after a placement" => {
                place_another_footprint(&mut s, &pair);
                place_another_footprint(&mut warm, &pair);
            }
            "after an undo" => {
                for state in [&mut s, &mut warm] {
                    state.run(Action::Undo);
                    state.finish_edit();
                }
            }
            "after the idle drop" => std::thread::sleep(std::time::Duration::from_secs(12)),
            _ => {}
        }
        let [key, first_move] = frames_of_a_move(&mut s, &pair);
        let at_once = super::tools::courtyard_shades(&s) > 0;
        let shaded = shaded_after_the_build(&mut s);
        super::tools::cancel(&mut s);
        eprintln!("jetson {case}: key frame {key:.1} ms, first move frame {first_move:.1} ms, shaded at once {at_once}, {} outlines", shaded.len());
        assert!(key < 16.0 && first_move < 16.0, "{case}: the frames of the move take {key:.1} and {first_move:.1} ms");
        move_onto(&mut warm, &pair, Action::Move);
        assert_eq!(shaded, shaded_after_the_build(&mut warm), "{case}");
        super::tools::cancel(&mut warm);
    }
}
