use std::collections::HashSet;
use std::path::Path;

use super::{BOARD, State, View, open};

const PIC: &str = "D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro";

fn board() -> Option<State> {
    if !Path::new(PIC).is_file() {
        return None;
    }
    let mut s = State::blank();
    s.install(open::open(Path::new(PIC), s.look(), None).unwrap());
    s.set_view(View::Board);
    s.canvases[BOARD].set_viewport([1200.0, 800.0]);
    s.fit(View::Board, false);
    Some(s)
}

#[test]
fn a_cross_probe_moves_and_zooms_the_view_only_as_the_cross_probing_settings_allow() {
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    let id = s.engine.as_ref().unwrap().design().pcb().footprints[0].uuid;
    s.set_selection(HashSet::from([id]));
    let view = |s: &State| (s.canvases[BOARD].center, s.canvases[BOARD].points_per_nm);
    let start = view(&s);
    s.ui.pcbnew.base.params.cross_probing_center_on_items = false;
    s.cross_probe(false);
    assert_eq!(view(&s), start, "center on cross-probed items is off");
    s.ui.pcbnew.base.params.cross_probing_center_on_items = true;
    s.ui.pcbnew.base.params.cross_probing_zoom_to_fit = false;
    s.cross_probe(false);
    let (center, scale) = view(&s);
    assert_ne!(center, start.0, "the view centres on the item");
    assert_eq!(scale, start.1, "zoom to fit is off");
    s.ui.pcbnew.base.params.cross_probing_zoom_to_fit = true;
    s.cross_probe(false);
    assert_ne!(view(&s).1, start.1, "the view zooms to the item");
}

#[test]
fn the_other_editor_takes_the_selection_only_with_select_objects_corresponding_to_the_selection() {
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    let id = s.engine.as_ref().unwrap().design().pcb().footprints[0].uuid;
    for (setting, selected) in [(false, false), (true, true)] {
        s.set_view(View::Board);
        s.set_selection(HashSet::from([id]));
        s.probe_other = true;
        s.ui.eeschema.base.params.cross_probing_on_selection = setting;
        s.set_view(View::Schematic);
        assert_eq!(!s.selected.is_empty(), selected, "on selection {setting}");
    }
}

#[test]
fn a_net_of_the_board_highlights_in_the_schematic_only_with_highlight_cross_probed_nets() {
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    let code = s.doc.nets.iter().find(|n| n.name == "GND").map(|n| n.code).unwrap();
    for (setting, highlighted) in [(false, false), (true, true)] {
        s.set_net(None);
        s.ui.eeschema.base.params.cross_probing_auto_highlight = setting;
        s.set_net(Some(code));
        assert_eq!(!s.sheets.as_ref().unwrap().highlighted.is_empty(), highlighted, "highlight cross-probed nets {setting}");
    }
}
