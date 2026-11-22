use kelvin_engine::geom::V2;

use super::keymap::Action;
use super::{State, View, tools};

#[test]
fn the_drill_origin_tool_places_the_origin_with_one_click_and_reset_sets_it_to_zero_and_both_undo() {
    let path = std::path::Path::new("D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro");
    if !path.is_file() {
        return;
    }
    let mut s = State::blank();
    s.install(crate::shell::open::open(path, s.look(), None).unwrap());
    s.ui.view = View::Board;
    let origin = |s: &State| s.engine.as_ref().unwrap().design().pcb().design.aux_origin;
    let initial = origin(&s);
    assert_ne!(initial, V2::ZERO, "the board stores a drill origin");
    s.run(Action::DrillOrigin);
    assert!(s.tools.active.is_some(), "the tool waits for a click");
    let at = V2::new(50_000_000, 40_000_000);
    tools::drill_origin_click(&mut s, at);
    assert!(s.tools.active.is_none(), "the drill origin is a one-shot tool");
    let placed = origin(&s);
    assert!((placed.x - at.x).abs() < 5_000_000 && (placed.y - at.y).abs() < 5_000_000, "{placed:?} is near the click");
    s.run(Action::DrillResetOrigin);
    assert_eq!(origin(&s), V2::ZERO);
    s.engine.as_mut().unwrap().undo().unwrap();
    assert_eq!(origin(&s), placed);
    s.engine.as_mut().unwrap().undo().unwrap();
    assert_eq!(origin(&s), initial);
}

#[test]
fn the_grid_origin_tool_places_the_grid_origin_with_one_click_and_undo_takes_it_back() {
    let path = std::path::Path::new("D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro");
    if !path.is_file() {
        return;
    }
    let mut s = State::blank();
    s.install(crate::shell::open::open(path, s.look(), None).unwrap());
    s.ui.view = View::Board;
    let origin = |s: &State| s.engine.as_ref().unwrap().design().pcb().design.grid_origin;
    let drill = s.engine.as_ref().unwrap().design().pcb().design.aux_origin;
    let initial = origin(&s);
    s.run(Action::GridSetOrigin);
    assert!(matches!(s.tools.active, Some(tools::Active::Origin("grid"))), "the tool waits for a click");
    let at = V2::new(60_000_000, 45_000_000);
    tools::grid_origin_click(&mut s, at);
    assert!(s.tools.active.is_none(), "the grid origin is a one-shot tool");
    let placed = origin(&s);
    assert!((placed.x - at.x).abs() < 5_000_000 && (placed.y - at.y).abs() < 5_000_000, "{placed:?} is near the click");
    assert_eq!(s.engine.as_ref().unwrap().design().pcb().design.aux_origin, drill, "the drill origin stays");
    s.engine.as_mut().unwrap().undo().unwrap();
    assert_eq!(origin(&s), initial);
}
