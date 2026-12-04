use std::collections::HashSet;
use std::path::Path;

use super::{State, View, open};

const PIC: &str = "D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro";

#[test]
fn a_cross_probe_flashes_the_selection_every_half_second_and_ends_with_it_restored_only_with_the_setting_on() {
    if !Path::new(PIC).is_file() {
        return crate::test_skip::skipped();
    }
    let mut s = State::blank();
    s.install(open::open(Path::new(PIC), s.look(), None).unwrap());
    s.set_view(View::Board);
    let id = s.engine.as_ref().unwrap().design().pcb().footprints[0].uuid;
    let wanted = HashSet::from([id]);

    s.ui.pcbnew.base.params.cross_probing_flash_selection = false;
    s.set_selection(wanted.clone());
    s.cross_probe(false);
    assert!(!s.tick_cross_flash(10.0), "with the setting off nothing flashes");

    s.ui.pcbnew.base.params.cross_probing_flash_selection = true;
    s.ui.now = 0.0;
    let before = s.selected.clone();
    s.cross_probe(false);
    assert!(!s.tick_cross_flash(0.4), "the first change waits for half a second");
    let mut seen = Vec::new();
    let mut now = 0.5;
    while s.cross_flash_running() {
        assert!(s.tick_cross_flash(now));
        seen.push(!s.selected.is_empty());
        now += 0.5;
    }
    assert_eq!(seen, [false, true, false, true, false, true, true], "the selection clears and returns three times and ends restored");
    assert_eq!(s.selected, before);
}

#[test]
fn a_selection_mail_flashes_the_selection_with_the_setting_of_the_editor_that_gets_it_even_when_the_view_does_not_move() {
    if !Path::new(PIC).is_file() {
        return crate::test_skip::skipped();
    }
    let mut s = State::blank();
    s.install(open::open(Path::new(PIC), s.look(), None).unwrap());
    let reference = s.doc.components.iter().find(|component| !component.symbols.is_empty() && component.footprint_id.is_some()).expect("a placed component").reference.clone();
    let spec = super::sync_selection::footprint_spec(&reference);

    s.set_view(View::Schematic);
    s.ui.eeschema.base.params.cross_probing_center_on_items = false;
    s.ui.eeschema.base.params.cross_probing_flash_selection = false;
    s.ui.pcbnew.base.params.cross_probing_flash_selection = true;
    s.sync_schematic_selection(&spec, false);
    assert!(!s.selected.is_empty());
    assert!(!s.cross_flash_running(), "the schematic editor has the flash off, whatever the board editor has");
    s.ui.eeschema.base.params.cross_probing_flash_selection = true;
    s.sync_schematic_selection(&spec, false);
    assert!(s.cross_flash_running(), "the flash starts without the view centering on the items");

    s.cross_flash = None;
    s.set_view(View::Board);
    s.ui.pcbnew.base.params.cross_probing_center_on_items = false;
    s.ui.pcbnew.base.params.cross_probing_flash_selection = true;
    s.sync_board_selection(&spec, false);
    assert!(s.cross_flash_running(), "the board editor flashes too");
}
