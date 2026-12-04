use std::path::Path;

use super::{SHEET, State, View, open};

const GROUPS: &str = "D:/kelvin/ref/kicad/qa/data/eeschema/groups_load_save.kicad_pro";
const PIC: &str = "D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro";

fn opened(path: &str) -> Option<State> {
    Path::new(path).is_file().then_some(())?;
    let mut s = State::blank();
    s.install(open::open(Path::new(path), s.look(), None).unwrap());
    s.set_view(View::Schematic);
    Some(s)
}

#[test]
fn a_sheet_with_a_named_group_draws_again_when_the_zoom_changes_by_a_step_and_not_for_a_small_change() {
    let Some(mut s) = opened(GROUPS) else { return crate::test_skip::skipped() };
    let schematic = s.engine.as_ref().unwrap().design().schematic.as_ref().unwrap();
    assert!(s.sheets.as_ref().unwrap().zoom_dependent(schematic), "the sheet holds a group with a name");
    let zoom = s.canvases[SHEET].points_per_nm;
    s.rebuild_sheet();
    assert_eq!(s.sheets.as_ref().unwrap().zoom, zoom, "the scene is built for the zoom of the canvas");
    assert!(!s.repaint_sheet_detail());
    s.canvases[SHEET].points_per_nm = zoom * 1.02;
    assert!(!s.repaint_sheet_detail(), "a change of 2 percent keeps the scene");
    s.canvases[SHEET].points_per_nm = zoom * 2.0;
    s.ui.now = 10.0;
    assert!(s.repaint_sheet_detail(), "a change of a factor of 2 waits for the zoom to settle");
    assert_eq!(s.sheets.as_ref().unwrap().zoom, zoom, "the zoom step itself changes the camera only");
    s.ui.now = 10.0 + super::sheets::ZOOM_SETTLE / 2.0;
    assert!(s.repaint_sheet_detail());
    assert_eq!(s.sheets.as_ref().unwrap().zoom, zoom, "a zoom that still moves keeps the scene");
    s.canvases[SHEET].points_per_nm = zoom * 2.1;
    s.ui.now = 10.0 + super::sheets::ZOOM_SETTLE;
    assert!(s.repaint_sheet_detail());
    assert_eq!(s.sheets.as_ref().unwrap().zoom, zoom, "each move of the zoom restarts the wait");
    s.ui.now = 10.0 + 3.0 * super::sheets::ZOOM_SETTLE;
    assert!(s.repaint_sheet_detail(), "once the zoom has rested the tab text is drawn again");
    assert_eq!(s.sheets.as_ref().unwrap().zoom, zoom * 2.1);
    assert!(!s.repaint_sheet_detail());
}

#[test]
fn a_sheet_without_a_named_group_or_an_operating_point_keeps_its_scene_at_any_zoom() {
    let Some(mut s) = opened(PIC) else { return crate::test_skip::skipped() };
    s.rebuild_sheet();
    let zoom = s.canvases[SHEET].points_per_nm;
    s.canvases[SHEET].points_per_nm = zoom * 4.0;
    assert!(!s.repaint_sheet_detail());
}
