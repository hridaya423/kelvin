use std::collections::BTreeSet;
use std::path::Path;

use kelvin_engine::action::find_action;
use rune::Tx;

use super::keymap::Action;
use super::layout_tests::{rect_of, runtime};
use super::palette::menu::{Pick, Row, flyout_rows, pick};
use super::palette::Target;
use super::sheet_strip::{GROUPS, SHEET_FLYOUT};
use super::{State, View, open};

const PIC: &str = "D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro";

const KICAD_TOOLBAR: [&str; 82] = [
    "common.Control.toggleGrid",
    "common.Control.editGrids",
    "common.Control.toggleGridOverrides",
    "common.Control.imperialUnits",
    "common.Control.mils",
    "common.Control.metricUnits",
    "common.Control.cursorSmallCrosshairs",
    "common.Control.cursorFullCrosshairs",
    "common.Control.cursor45Crosshairs",
    "eeschema.EditorControl.showHiddenPins",
    "eeschema.EditorControl.lineModeFree",
    "eeschema.EditorControl.lineModeOrthonal",
    "eeschema.EditorControl.lineMode45",
    "eeschema.EditorControl.annotateAutomatically",
    "eeschema.EditorTool.showHierarchy",
    "common.Control.showProperties",
    "common.Control.toggleBoundingBoxes",
    "common.Interactive.selectSetRect",
    "common.Interactive.selectSetLasso",
    "eeschema.EditorControl.highlightNetTool",
    "eeschema.InteractiveDrawing.placeSymbol",
    "eeschema.InteractiveDrawing.placePowerSymbol",
    "eeschema.InteractiveDrawingLineWireBus.drawWires",
    "eeschema.InteractiveDrawingLineWireBus.drawBuses",
    "eeschema.InteractiveDrawing.placeBusWireEntry",
    "eeschema.InteractiveDrawing.placeNoConnect",
    "eeschema.InteractiveDrawing.placeJunction",
    "eeschema.InteractiveDrawing.placeLabel",
    "eeschema.InteractiveDrawing.placeClassLabel",
    "eeschema.InteractiveDrawing.placeGlobalLabel",
    "eeschema.InteractiveDrawing.placeHierarchicalLabel",
    "eeschema.InteractiveDrawing.drawRuleArea",
    "eeschema.InteractiveDrawing.drawSheet",
    "eeschema.InteractiveDrawing.placeSheetPin",
    "eeschema.InteractiveDrawing.syncAllSheetsPins",
    "eeschema.InteractiveDrawing.placeSchematicText",
    "eeschema.InteractiveDrawing.drawTextBox",
    "eeschema.InteractiveDrawing.drawTable",
    "eeschema.InteractiveDrawing.drawRectangle",
    "eeschema.InteractiveDrawing.drawCircle",
    "eeschema.InteractiveDrawing.drawArc",
    "eeschema.InteractiveDrawing.drawBezier",
    "eeschema.InteractiveDrawingLineWireBus.drawLines",
    "eeschema.InteractiveDrawing.placeImage",
    "common.Interactive.deleteTool",
    "common.Control.new",
    "common.Control.open",
    "common.Control.save",
    "eeschema.EditorControl.schematicSetup",
    "common.Control.pageSettings",
    "common.Control.print",
    "common.Control.plot",
    "common.Interactive.paste",
    "common.Interactive.undo",
    "common.Interactive.redo",
    "common.Interactive.find",
    "common.Interactive.findAndReplace",
    "common.Control.zoomRedraw",
    "common.Control.zoomInCenter",
    "common.Control.zoomOutCenter",
    "common.Control.zoomFitScreen",
    "common.Control.zoomFitObjects",
    "common.Control.zoomTool",
    "eeschema.NavigateTool.back",
    "eeschema.NavigateTool.up",
    "eeschema.NavigateTool.forward",
    "eeschema.InteractiveEdit.rotateCCW",
    "eeschema.InteractiveEdit.rotateCW",
    "eeschema.InteractiveEdit.mirrorV",
    "eeschema.InteractiveEdit.mirrorH",
    "common.Interactive.group",
    "common.Interactive.ungroup",
    "common.Control.showSymbolEditor",
    "common.Control.showSymbolBrowser",
    "common.Control.showFootprintEditor",
    "eeschema.EditorControl.annotate",
    "eeschema.InspectionTool.runERC",
    "eeschema.EditorControl.showSimulator",
    "eeschema.EditorControl.assignFootprints",
    "eeschema.EditorControl.editSymbolFields",
    "eeschema.EditorControl.generateBOM",
    "eeschema.EditorControl.showPcbNew",
];

const NOT_IN_KELVIN: [&str; 3] = ["common.Control.toggleBoundingBoxes", "common.Control.new", "common.Control.open"];

fn loaded() -> Option<State> {
    let path = Path::new(PIC);
    if !path.is_file() {
        return None;
    }
    let mut s = State::blank();
    s.install(open::open(path, s.look(), None).unwrap());
    s.set_view(View::Schematic);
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
fn every_toolbar_action_of_the_schematic_editor_has_a_button_in_the_strip_or_an_entry_in_its_flyout() {
    let Some(s) = loaded() else { return crate::test_skip::skipped() };
    let actions: Vec<Action> = GROUPS.iter().flat_map(|group| group.iter().map(|kind| kind.action())).chain([Action::ClearSelection]).collect();
    let strip: BTreeSet<&str> = s.keymap.binds.iter().filter(|bind| actions.contains(&bind.action)).map(|bind| bind.id).collect();
    let rows = flyout_rows(&s, &SHEET_FLYOUT);
    let flyout: BTreeSet<&str> = items(&rows).into_iter().map(|(label, _, _)| label).collect();
    let mut lacking = Vec::new();
    for id in KICAD_TOOLBAR {
        let Some(action) = find_action(id) else { continue };
        if !strip.contains(id) && !flyout.contains(action.get_menu_label()) {
            lacking.push(id);
        }
    }
    super::gap_list::check("NOT_IN_KELVIN (shell/sheet_toolbar_tests.rs)", &NOT_IN_KELVIN, &lacking);
    for (label, pick, _) in items(&rows) {
        assert!(matches!(pick, Pick::Run(Target::Command(_) | Target::Engine(_))), "{label} runs a command");
    }
}

fn choose(s: &mut State, id: &str) {
    let label = find_action(id).expect("KiCad has the action").get_menu_label();
    let rows = flyout_rows(s, &SHEET_FLYOUT);
    let (_, chosen, disabled) = items(&rows).into_iter().find(|(shown, _, _)| *shown == label).unwrap_or_else(|| panic!("{label} is in the flyout"));
    assert!(disabled.is_none(), "{label} is off: {disabled:?}");
    let chosen = chosen.clone();
    pick(s, &chosen, &mut Tx::default());
}

#[test]
fn the_entries_of_the_schematic_flyout_run_their_action() {
    let Some(mut s) = loaded() else { return crate::test_skip::skipped() };
    let hierarchy = s.ui.hierarchy_open;
    choose(&mut s, "eeschema.EditorTool.showHierarchy");
    assert_ne!(s.ui.hierarchy_open, hierarchy, "Show Hierarchy toggles the panel");
    choose(&mut s, "common.Interactive.deleteTool");
    assert!(s.tools.active.is_some(), "the Delete tool starts");
    super::tools::cancel(&mut s);
    let inspector = s.ui.inspector_open;
    choose(&mut s, "common.Control.showProperties");
    assert_ne!(s.ui.inspector_open, inspector, "Show Properties toggles the panel");
}

#[test]
fn the_more_button_of_the_schematic_strip_opens_the_flyout_under_it_and_a_second_press_closes_it() {
    let path = Path::new(PIC);
    if !path.is_file() {
        return crate::test_skip::skipped();
    }
    let mut rt = runtime(1440.0, 900.0);
    rt.update(|s: &mut State, _| {
        s.install(open::open(path, s.look(), None).unwrap());
        s.manager.shown = false;
        s.set_view(View::Schematic);
    });
    for _ in 0..60 {
        rt.frame(1.0 / 60.0);
    }
    let [x, y, w, h] = rect_of(&rt, "sch-tool-more");
    let centre = (x + w / 2.0, y + h / 2.0);
    rt.pointer_down(centre.0, centre.1);
    rt.pointer_up(centre.0, centre.1);
    for _ in 0..30 {
        rt.frame(1.0 / 60.0);
    }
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
