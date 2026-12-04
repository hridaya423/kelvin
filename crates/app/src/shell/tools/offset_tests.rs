use rune::Mods;

use super::super::keymap::Action;
use super::super::{State, View, open, select_footprints};
use super::{Active, measure, offset_pending};

const PIC: &str = "D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro";

fn board() -> Option<State> {
    let path = std::path::Path::new(PIC);
    if !path.is_file() {
        return None;
    }
    let mut s = State::blank();
    s.install(open::open(path, s.look(), None).unwrap());
    s.ui.view = View::Board;
    Some(s)
}

fn position(s: &State, reference: &str) -> (i32, i32) {
    let footprint = s.engine.as_ref().unwrap().design().pcb().footprints.iter().find(|footprint| footprint.reference() == reference).unwrap();
    (footprint.pos.x, footprint.pos.y)
}

#[test]
fn the_offset_tool_takes_two_points_asks_for_the_offset_and_moves_the_selection_by_the_changed_vector() {
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    s.run(Action::InteractiveOffset);
    assert!(s.tools.active.is_none(), "an empty selection starts nothing");
    select_footprints(&mut s, &["U1"]);
    let before = position(&s, "U1");
    s.run(Action::InteractiveOffset);
    assert!(matches!(&s.tools.active, Some(Active::Measure(m)) if m.is_offset()), "the tool runs on the selection");
    assert_eq!(super::board_tool(&s), Some(Action::InteractiveOffset));

    measure::click(&mut s, [600.0, 400.0], Mods::default());
    assert!(matches!(&s.tools.active, Some(Active::Measure(m)) if m.awaiting_second_point()), "the first point is the reference point on the item");
    assert!(s.palette.form.is_none());
    measure::click(&mut s, [700.0, 380.0], Mods::default());
    let (to_reference, vector) = offset_pending(&s).expect("the second point opens the dialog with the measured vector");
    assert_eq!((to_reference.x, to_reference.y), (-vector.x, -vector.y));
    assert!(vector.x != 0 || vector.y != 0);
    let form = s.palette.form.as_ref().expect("the dialog is open");
    assert_eq!(form.dialog.map(|dialog| dialog.title), Some("Offset Item"));
    let values = form.values();
    assert_eq!(values["x"].as_f64(), Some(f64::from(vector.x)), "the dialog starts at the measured vector");
    assert_eq!(values["y"].as_f64(), Some(f64::from(vector.y)));

    s.palette.form.as_mut().unwrap().fill_length("x", i64::from(vector.x) + 2_540_000);
    super::super::palette::form::apply(&mut s);
    let after = position(&s, "U1");
    assert_eq!((after.0 - before.0, after.1 - before.1), (2_540_000, 0), "the move is the measured vector plus the change the dialog made");
    assert!(offset_pending(&s).is_none(), "the tool goes on after the dialog");
    assert!(matches!(&s.tools.active, Some(Active::Measure(m)) if m.is_offset() && !m.awaiting_second_point()));
    s.history_apply(false).unwrap();
    assert_eq!(position(&s, "U1"), before, "one undo step");
}

#[test]
fn a_dialog_left_with_the_measured_vector_moves_nothing() {
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    select_footprints(&mut s, &["U1"]);
    let before = position(&s, "U1");
    s.run(Action::InteractiveOffset);
    measure::click(&mut s, [600.0, 400.0], Mods::default());
    measure::click(&mut s, [650.0, 450.0], Mods::default());
    assert!(s.palette.form.is_some());
    super::super::palette::form::apply(&mut s);
    assert_eq!(position(&s, "U1"), before);
}

#[test]
fn a_cursor_key_refreshes_the_preview_of_the_running_tool_to_the_new_cursor_position() {
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    s.canvases[super::super::BOARD].set_viewport([1200.0, 800.0]);
    s.ui.pointer = Some([600.0, 400.0]);
    s.run(Action::Measure);
    measure::click(&mut s, [600.0, 400.0], Mods::default());
    let grid = i32::try_from(s.grid()).expect("the grid fits");
    let ends = |s: &State| match &s.tools.active {
        Some(Active::Measure(measure)) => measure.ends(),
        _ => panic!("the measure tool runs"),
    };
    s.run(Action::CursorStep(1, 0, false));
    let (origin, end) = ends(&s);
    assert_eq!((end.x - origin.x, end.y - origin.y), (grid, 0), "one key press moves the free end of the ruler one grid step");
    s.run(Action::CursorStep(0, 1, true));
    let (origin, end) = ends(&s);
    assert_eq!((end.x - origin.x, end.y - origin.y), (grid, 10 * grid), "Control moves it ten steps, and the ruler follows without a mouse move");
}
