use std::collections::BTreeSet;
use std::path::Path;

use kelvin_engine::action::find_action;
use kelvin_engine::kiid::Kiid;
use rune::Tx;

use super::board_strip::{FLYOUT, FOOTPRINT_GROUPS};
use super::keymap::Action;
use super::layout_tests::{rect_of, runtime};
use super::palette::menu::{Pick, Row, flyout_rows, pick};
use super::tools;
use super::palette::Target;
use super::{State, View, open};

const PIC: &str = "D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro";
const DOCUMENT: &str = "Package_SO:SOIC-8_3.9x4.9mm_P1.27mm";

const KICAD_TOOLBAR: [&str; 51] = [
    "common.Control.toggleGrid",
    "common.Control.toggleGridOverrides",
    "pcbnew.Control.padDisplayMode",
    "pcbnew.Control.graphicOutlines",
    "pcbnew.Control.textOutlines",
    "common.Control.highContrastMode",
    "common.Control.toggleBoundingBoxes",
    "common.Control.showLibraryTree",
    "pcbnew.Control.showLayersManager",
    "common.Control.showProperties",
    "pcbnew.PadTool.placePad",
    "pcbnew.InteractiveDrawing.ruleArea",
    "pcbnew.InteractiveDrawing.line",
    "pcbnew.InteractiveDrawing.arc",
    "pcbnew.InteractiveDrawing.rectangle",
    "pcbnew.InteractiveDrawing.circle",
    "pcbnew.InteractiveDrawing.graphicPolygon",
    "pcbnew.InteractiveDrawing.bezier",
    "pcbnew.InteractiveDrawing.placeReferenceImage",
    "pcbnew.InteractiveDrawing.text",
    "pcbnew.InteractiveDrawing.textbox",
    "pcbnew.InteractiveDrawing.drawTable",
    "common.Interactive.deleteTool",
    "pcbnew.InteractiveDrawing.placePoint",
    "pcbnew.InteractiveDrawing.setAnchor",
    "common.Control.gridSetOrigin",
    "common.Interactive.measureTool",
    "pcbnew.ModuleEditor.newFootprint",
    "pcbnew.ModuleEditor.createFootprint",
    "common.Control.save",
    "common.Control.print",
    "common.Interactive.undo",
    "common.Interactive.redo",
    "common.Control.zoomRedraw",
    "common.Control.zoomInCenter",
    "common.Control.zoomOutCenter",
    "common.Control.zoomFitScreen",
    "common.Control.zoomTool",
    "pcbnew.InteractiveEdit.rotateCcw",
    "pcbnew.InteractiveEdit.rotateCw",
    "pcbnew.InteractiveEdit.mirrorVertically",
    "pcbnew.InteractiveEdit.mirrorHoriontally",
    "common.Interactive.group",
    "common.Interactive.ungroup",
    "pcbnew.ModuleEditor.footprintProperties",
    "pcbnew.ModuleEditor.padTable",
    "pcbnew.PadTool.defaultPadProperties",
    "common.Control.showDatasheet",
    "pcbnew.ModuleEditor.checkFootprint",
    "pcbnew.ModuleEditor.loadFootprintFromBoard",
    "pcbnew.ModuleEditor.saveFootprintToBoard",
];

const NOT_DRAWN_YET: [&str; 14] = [
    "pcbnew.InteractiveDrawing.textbox",
    "pcbnew.InteractiveDrawing.ruleArea",
    "pcbnew.InteractiveDrawing.text",
    "pcbnew.InteractiveDrawing.placeReferenceImage",
    "pcbnew.InteractiveDrawing.drawTable",
    "pcbnew.InteractiveDrawing.orthogonalDimension",
    "pcbnew.InteractiveDrawing.alignedDimension",
    "pcbnew.InteractiveDrawing.centerDimension",
    "pcbnew.InteractiveDrawing.radialDimension",
    "pcbnew.InteractiveDrawing.leader",
    "pcbnew.InteractiveDrawing.placePoint",
    "common.Control.gridSetOrigin",
    "common.Interactive.group",
    "common.Interactive.ungroup",
];

const NOT_IN_KELVIN: [&str; 3] = [
    "common.Control.toggleGridOverrides",
    "common.Control.toggleBoundingBoxes",
    "pcbnew.ModuleEditor.createFootprint",
];

fn loaded() -> Option<State> {
    let path = Path::new(PIC);
    if !path.is_file() {
        return None;
    }
    let mut s = State::blank();
    s.install(open::open(path, s.look(), None).unwrap());
    s.show_footprint_editor();
    s.open_library_footprint(DOCUMENT.into(), true);
    Some(s)
}

fn items(rows: &[Row]) -> Vec<(&str, &Pick, Option<&'static str>)> {
    rows.iter()
        .flat_map(|row| match row {
            Row::Item { label, pick, disabled, .. } => vec![(label.as_str(), pick, *disabled)],
            Row::Submenu { rows, .. } => items(rows),
            Row::Separator => Vec::new(),
        })
        .collect()
}

#[test]
fn every_toolbar_action_of_the_footprint_editor_has_a_button_in_the_strip_or_an_entry_in_its_flyout() {
    let Some(s) = loaded() else { return };
    assert_eq!(s.ui.view, View::Footprint);
    let strip: BTreeSet<&str> = FOOTPRINT_GROUPS.iter().flat_map(|group| group.iter().map(|action| s.keymap.binding(*action).id)).chain([s.keymap.binding(Action::ClearSelection).id]).collect();
    let rows = flyout_rows(&s, &FLYOUT);
    let flyout: BTreeSet<&str> = items(&rows).into_iter().map(|(label, _, _)| label).collect();
    let mut lacking = Vec::new();
    for id in KICAD_TOOLBAR {
        let label = find_action(id).expect("KiCad has the action").get_menu_label();
        if !strip.contains(id) && !flyout.contains(label) {
            lacking.push(id);
        }
    }
    assert_eq!(lacking, NOT_IN_KELVIN, "the actions that have no control are the ones whose ledger rows are not done");
    for (label, pick, _) in items(&rows) {
        assert!(matches!(pick, Pick::Run(Target::Command(_) | Target::Engine(_))), "{label} runs a command");
    }
}

fn choose(s: &mut State, id: &str) {
    let label = find_action(id).expect("KiCad has the action").get_menu_label();
    let rows = flyout_rows(s, &FLYOUT);
    let (_, chosen, disabled) = items(&rows).into_iter().find(|(shown, _, _)| *shown == label).unwrap_or_else(|| panic!("{label} is in the flyout"));
    assert!(disabled.is_none(), "{label} is off: {disabled:?}");
    let chosen = chosen.clone();
    pick(s, &chosen, &mut Tx::default());
}

fn orientations(s: &State) -> Vec<f64> {
    s.footprint_editor.board.as_ref().unwrap().footprints[0].pads.iter().map(|pad| pad.padstack.orientation.degrees()).collect()
}

#[test]
fn the_entries_of_the_flyout_run_their_action_in_the_footprint_editor() {
    let Some(mut s) = loaded() else { return };
    let pads: Vec<Kiid> = s.footprint_editor.board.as_ref().unwrap().footprints[0].pads.iter().map(|pad| pad.uuid).collect();
    s.set_selection(pads[..1].iter().copied().collect());
    let before = orientations(&s);
    choose(&mut s, "pcbnew.InteractiveEdit.rotateCcw");
    assert_ne!(orientations(&s), before, "Rotate Counterclockwise turns the selected pad");
    choose(&mut s, "common.Interactive.undo");
    assert_eq!(orientations(&s), before, "Undo takes the turn back");
    choose(&mut s, "pcbnew.InteractiveEdit.mirrorHoriontally");
    assert_eq!(s.palette.form.as_ref().map(|form| form.name), Some("footprint_item.mirror"), "Mirror opens the command of the footprint, not the one of the board");
    s.palette.form = None;

    let layers = s.ui.layers_open;
    choose(&mut s, "pcbnew.Control.showLayersManager");
    assert_ne!(s.ui.layers_open, layers, "Show Layers Manager toggles the panel");
    let contrast = s.appearance.high_contrast;
    choose(&mut s, "common.Control.highContrastMode");
    assert_ne!(s.appearance.high_contrast, contrast, "Inactive Layer Display Mode changes the contrast");

    let rows = flyout_rows(&s, &FLYOUT);
    let group = items(&rows).into_iter().find(|(label, _, _)| *label == "Group Items").expect("the flyout has Group Items");
    assert_eq!(group.2, Some("The footprint editor does not group items yet."), "the footprint editor says why it cannot group");
}

#[test]
fn a_tool_of_the_footprint_editor_starts_or_its_entry_says_why_not() {
    let Some(mut s) = loaded() else { return };
    for group in FOOTPRINT_GROUPS {
        for action in group {
            s.run(*action);
            assert!(s.tools.active.is_some(), "{} starts its tool", s.keymap.binding(*action).id);
            tools::cancel(&mut s);
        }
    }
    for id in ["common.Interactive.deleteTool", "pcbnew.InteractiveDrawing.setAnchor"] {
        choose(&mut s, id);
        assert!(s.tools.active.is_some(), "{id} starts its tool");
        tools::cancel(&mut s);
    }
    let rows = flyout_rows(&s, &FLYOUT);
    let off: Vec<&str> = items(&rows).into_iter().filter(|(_, _, disabled)| disabled.is_some_and(|reason| reason.contains("footprint editor does not"))).map(|(label, _, _)| label).collect();
    let expected: Vec<&str> = NOT_DRAWN_YET.iter().map(|id| find_action(id).unwrap().get_menu_label()).collect();
    let mut sorted_off = off.clone();
    sorted_off.sort_unstable();
    let mut sorted_expected = expected.clone();
    sorted_expected.sort_unstable();
    assert_eq!(sorted_off, sorted_expected, "the entries that the footprint editor cannot run yet say so");
    for id in NOT_DRAWN_YET.iter().filter(|id| **id != "common.Interactive.group" && **id != "common.Interactive.ungroup" && **id != "common.Control.gridSetOrigin") {
        let action = s.keymap.binds.iter().find(|bind| bind.id == *id).map(|bind| bind.action).expect("the keymap has the action");
        s.run(action);
        assert!(s.tools.active.is_none(), "{id} does not start a tool in the footprint editor yet");
    }
}

#[test]
fn the_more_button_opens_the_flyout_under_the_strip_and_a_second_press_closes_it() {
    let path = Path::new(PIC);
    if !path.is_file() {
        return;
    }
    let mut rt = runtime(1440.0, 900.0);
    rt.update(|s: &mut State, _| {
        s.install(open::open(path, s.look(), None).unwrap());
        s.manager.shown = false;
        s.show_footprint_editor();
        s.open_library_footprint(DOCUMENT.into(), true);
    });
    for _ in 0..60 {
        rt.frame(1.0 / 60.0);
    }
    let [x, y, w, h] = rect_of(&rt, "board-tool-more");
    let centre = (x + w / 2.0, y + h / 2.0);
    rt.pointer_down(centre.0, centre.1);
    rt.pointer_up(centre.0, centre.1);
    for _ in 0..30 {
        rt.frame(1.0 / 60.0);
    }
    eprintln!("DEBUG button {:?} menu {:?} scrim {:?}", rect_of(&rt, "board-tool-more"), rect_of(&rt, "context-menu"), rt.elements().iter().filter(|e| e.key.as_deref().is_some_and(|k| k.starts_with("context"))).map(|e| (e.key.clone(), e.rect)).collect::<Vec<_>>());
    let [menu_x, menu_y, menu_w, _] = rect_of(&rt, "context-menu");
    assert!(menu_y >= y + h, "the flyout starts at {menu_y}, under the button that ends at {}", y + h);
    assert!((menu_x + menu_w - (x + w)).abs() < 1.0, "the flyout ends at {}, where the button ends: {}", menu_x + menu_w, x + w);
    rt.pointer_down(centre.0, centre.1);
    rt.pointer_up(centre.0, centre.1);
    for _ in 0..30 {
        rt.frame(1.0 / 60.0);
    }
    let mut open = false;
    rt.update(|s: &mut State, _| open = s.palette.menu.is_some());
    assert!(!open, "a second press on the button closes the flyout");
}
