use super::tools::Active;
use super::{View, palette::form};

#[test]
fn closing_update_pcb_puts_the_new_footprints_on_the_cursor() {
    let (mut s, dir) = super::assign_tests::assignment_tool("closing_update_pcb");
    s.fp_toggle_filter(0);
    s.fp_assign();
    assert!(s.fp_save(false));
    s.fp_close();
    s.canvases[super::BOARD].set_viewport([1200.0, 800.0]);
    crate::dialogs::open(&mut s, &crate::dialogs::pcb::UPDATE_PCB);
    form::apply(&mut s);
    assert!(s.palette.form.is_some(), "the dialog stays open on its report");
    assert!(s.tools.active.is_none(), "nothing moves while the dialog is open");
    form::close(&mut s);
    assert_eq!(s.ui.view, View::Board);
    let board = s.engine.as_ref().unwrap().design().pcb();
    let added: Vec<_> = board.footprints.iter().map(|footprint| footprint.uuid).collect();
    assert_eq!(added.len(), 1, "one symbol has a footprint");
    assert_eq!(s.shown_selection(), added, "the new footprint is selected");
    assert!(matches!(s.tools.active, Some(Active::Move(_))), "the new footprint follows the cursor");
    let _ = std::fs::remove_dir_all(&dir);
}
