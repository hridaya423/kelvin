use kelvin_engine::action::find_action;

use super::palette::menu::{Row, rows};
use super::State;
use crate::shell::symbol_editor::tests::editor;

const ABSENT: &[(&str, &str)] = &[];

const GRID: &str = "Grid";
const ZOOM: &str = "Zoom";
const RULE: &str = "-";

fn shown(state: &State) -> Vec<String> {
    rows(state)
        .iter()
        .map(|row| match row {
            Row::Item { label, .. } => label.clone(),
            Row::Separator => RULE.to_owned(),
            Row::Submenu { title, .. } => (*title).to_owned(),
        })
        .collect()
}

fn label_of(entry: &str) -> String {
    match entry {
        GRID | ZOOM | RULE => entry.to_owned(),
        id => find_action(id).unwrap_or_else(|| panic!("{id} is an action of KiCad")).get_menu_label().to_owned(),
    }
}

fn without_absent(expected: &[&str], absent: &[(&str, &str)]) -> Vec<String> {
    let mut kept: Vec<String> = Vec::new();
    for entry in expected.iter().filter(|e| !absent.iter().any(|(name, _)| name == *e)) {
        let label = label_of(entry);
        if label == RULE && kept.last().is_none_or(|last| last == RULE) {
            continue;
        }
        kept.push(label);
    }
    while kept.last().is_some_and(|last| last == RULE) {
        kept.pop();
    }
    kept
}

fn select_where(state: &mut State, wanted: &[&str]) {
    let ids = wanted.iter().map(|prefix| state.symbol_editor.parts.iter().find(|p| p.label.starts_with(prefix)).map(|p| p.id).unwrap_or_else(|| panic!("the symbol has a part {prefix}"))).collect();
    state.set_selection(ids);
}

fn check(state: &State, expected: &[&str]) {
    let want = without_absent(expected, ABSENT);
    assert_eq!(shown(state), want);
}

#[test]
fn the_context_menu_of_the_symbol_editor_lists_the_entries_of_the_selection_tool_menu_of_kicad_in_its_order() {
    let Some(mut s) = editor() else { return crate::test_skip::skipped() };
    s.open_library_symbol("Device:R".into(), true);
    s.set_selection(Default::default());
    check(&s, &[
        "common.Interactive.paste",
        RULE,
        "eeschema.InteractiveEdit.symbolProperties",
        "eeschema.InteractiveEdit.pinTable",
        RULE,
        "common.Interactive.selectAll",
        "common.Interactive.unselectAll",
        RULE,
        ZOOM,
        GRID,
    ]);
    select_where(&mut s, &["Pin 1"]);
    check(&s, &[
        "eeschema.InteractiveSelection.SelectConnection",
        RULE,
        "eeschema.InteractiveMove.move",
        "eeschema.AlignToGrid",
        RULE,
        "eeschema.InteractiveEdit.rotateCCW",
        "eeschema.InteractiveEdit.rotateCW",
        "eeschema.InteractiveEdit.mirrorV",
        "eeschema.InteractiveEdit.mirrorH",
        "eeschema.InteractiveEdit.properties",
        "eeschema.InteractiveEdit.assignNetclass",
        "eeschema.InteractiveEdit.findNetInInspector",
        RULE,
        "eeschema.PinEditing.pushPinLength",
        "eeschema.PinEditing.pushPinNameSize",
        "eeschema.PinEditing.pushPinNumSize",
        RULE,
        "common.Interactive.cut",
        "common.Interactive.copy",
        "common.Interactive.copyAsText",
        "common.Interactive.paste",
        "common.Interactive.duplicate",
        "common.Interactive.delete",
        RULE,
        "common.Interactive.selectAll",
        "common.Interactive.unselectAll",
        RULE,
        ZOOM,
        GRID,
    ]);
    select_where(&mut s, &["Pin 1", "Pin 2"]);
    check(&s, &[
        "eeschema.InteractiveSelection.SelectConnection",
        RULE,
        "eeschema.InteractiveMove.move",
        "eeschema.AlignToGrid",
        RULE,
        "eeschema.InteractiveEdit.rotateCCW",
        "eeschema.InteractiveEdit.rotateCW",
        "eeschema.InteractiveEdit.mirrorV",
        "eeschema.InteractiveEdit.mirrorH",
        "eeschema.InteractiveEdit.swap",
        "eeschema.InteractiveEdit.assignNetclass",
        "eeschema.InteractiveEdit.findNetInInspector",
        RULE,
        "common.Interactive.cut",
        "common.Interactive.copy",
        "common.Interactive.copyAsText",
        "common.Interactive.paste",
        "common.Interactive.duplicate",
        "common.Interactive.delete",
        RULE,
        "common.Interactive.selectAll",
        "common.Interactive.unselectAll",
        RULE,
        ZOOM,
        GRID,
    ]);
    select_where(&mut s, &["Rectangle"]);
    check(&s, &[
        "eeschema.InteractiveSelection.SelectConnection",
        RULE,
        "eeschema.InteractiveMove.move",
        "eeschema.AlignToGrid",
        RULE,
        "eeschema.InteractiveEdit.rotateCCW",
        "eeschema.InteractiveEdit.rotateCW",
        "eeschema.InteractiveEdit.mirrorV",
        "eeschema.InteractiveEdit.mirrorH",
        "eeschema.InteractiveEdit.properties",
        RULE,
        "common.Interactive.cut",
        "common.Interactive.copy",
        "common.Interactive.paste",
        "common.Interactive.duplicate",
        "common.Interactive.delete",
        RULE,
        "common.Interactive.selectAll",
        "common.Interactive.unselectAll",
        RULE,
        ZOOM,
        GRID,
    ]);
    select_where(&mut s, &["Field Reference"]);
    check(&s, &[
        "eeschema.InteractiveMove.move",
        "eeschema.AlignToGrid",
        RULE,
        "eeschema.InteractiveEdit.rotateCCW",
        "eeschema.InteractiveEdit.rotateCW",
        "eeschema.InteractiveEdit.mirrorV",
        "eeschema.InteractiveEdit.mirrorH",
        "eeschema.InteractiveEdit.properties",
        RULE,
        "common.Interactive.cut",
        "common.Interactive.copy",
        "common.Interactive.copyAsText",
        "common.Interactive.paste",
        "common.Interactive.duplicate",
        "common.Interactive.delete",
        RULE,
        "common.Interactive.selectAll",
        "common.Interactive.unselectAll",
        RULE,
        ZOOM,
        GRID,
    ]);
    assert!(s.symbol_call("lib_text.add", serde_json::json!({ "text": "note", "at": [0, 0] })));
    s.open_library_symbol("Device:R".into(), true);
    select_where(&mut s, &["Text"]);
    check(&s, &[
        "eeschema.InteractiveMove.move",
        "eeschema.AlignToGrid",
        RULE,
        "eeschema.InteractiveEdit.rotateCCW",
        "eeschema.InteractiveEdit.rotateCW",
        "eeschema.InteractiveEdit.mirrorV",
        "eeschema.InteractiveEdit.mirrorH",
        "eeschema.InteractiveEdit.properties",
        RULE,
        "common.Interactive.cut",
        "common.Interactive.copy",
        "common.Interactive.copyAsText",
        "common.Interactive.paste",
        "common.Interactive.duplicate",
        "common.Interactive.delete",
        RULE,
        "common.Interactive.selectAll",
        "common.Interactive.unselectAll",
        RULE,
        ZOOM,
        GRID,
    ]);
}

const TOOLBAR_ABSENT: &[(&str, &str)] = &[];

#[test]
fn the_actions_flyout_of_the_symbol_editor_lists_the_actions_of_the_toolbars_of_kicad() {
    let Some(mut s) = editor() else { return crate::test_skip::skipped() };
    s.open_library_symbol("Device:R".into(), true);
    let shown: Vec<String> = super::palette::menu::toolbar_rows(&s)
        .iter()
        .map(|row| match row {
            Row::Item { label, .. } => label.clone(),
            Row::Separator => RULE.to_owned(),
            Row::Submenu { title, .. } => (*title).to_owned(),
        })
        .collect();
    let expected = [
        "eeschema.SymbolLibraryControl.newSymbol",
        "common.Control.saveAll",
        "common.Control.save",
        RULE,
        "common.Interactive.undo",
        "common.Interactive.redo",
        RULE,
        "common.Interactive.find",
        "common.Interactive.findAndReplace",
        RULE,
        "common.Control.zoomRedraw",
        "common.Control.zoomInCenter",
        "common.Control.zoomOutCenter",
        "common.Control.zoomFitScreen",
        "common.Control.zoomTool",
        RULE,
        "eeschema.InteractiveEdit.rotateCCW",
        "eeschema.InteractiveEdit.rotateCW",
        "eeschema.InteractiveEdit.mirrorV",
        "eeschema.InteractiveEdit.mirrorH",
        RULE,
        "eeschema.InteractiveEdit.symbolProperties",
        "eeschema.InteractiveEdit.pinTable",
        RULE,
        "common.Control.showDatasheet",
        "eeschema.InspectionTool.checkSymbol",
        RULE,
        "eeschema.SymbolLibraryControl.toggleSyncedPinsMode",
        RULE,
        "eeschema.SymbolLibraryControl.addSymbolToSchematic",
        RULE,
        "common.Control.toggleGrid",
        "common.Control.toggleGridOverrides",
        "common.Control.metricUnits",
        "common.Control.imperialUnits",
        "common.Control.mils",
        "common.Control.cursorSmallCrosshairs",
        "common.Control.cursorFullCrosshairs",
        "common.Control.cursor45Crosshairs",
        RULE,
        "eeschema.SymbolLibraryControl.showElectricalTypes",
        "eeschema.SymbolLibraryControl.showHiddenPins",
        "eeschema.SymbolLibraryControl.showHiddenFields",
        RULE,
        "common.Control.showLibraryTree",
        "common.Control.showProperties",
    ];
    assert_eq!(shown, without_absent(&expected, TOOLBAR_ABSENT));
}

#[test]
fn the_bezier_tool_of_the_symbol_editor_adds_one_curve_after_four_clicks() {
    use crate::shell::keymap::Action;
    use crate::shell::tools::{self, SymbolDrawKind};
    let Some(mut s) = editor() else { return crate::test_skip::skipped() };
    s.open_library_symbol("Device:R".into(), true);
    let count = |s: &State| s.engine.as_ref().unwrap().query("lib_symbol.items", &serde_json::json!({ "library": "Device", "symbol": "R" })).unwrap()["items"].as_array().unwrap().len();
    let before = count(&s);
    s.run(Action::DrawBezier);
    assert_eq!(tools::drawing(&s), Some(SymbolDrawKind::Bezier));
    s.tools.active = None;
    tools::symbol_draw_scene(&mut s, SymbolDrawKind::Bezier, &[(0, 0), (5080, 10160), (10160, 10160), (15240, 0)], (15240, 0));
    tools::finish_symbol_draw(&mut s, &mut rune::Tx::default());
    assert_eq!(count(&s), before + 1);
    s.history_apply(false).unwrap();
    assert_eq!(count(&s), before);
}

#[test]
fn add_symbol_to_schematic_starts_the_placement_of_the_open_symbol_in_the_schematic() {
    use crate::shell::keymap::Action;
    let Some(mut s) = editor() else { return crate::test_skip::skipped() };
    s.open_library_symbol("Device:R".into(), true);
    s.run(Action::SymbolAddToSchematic);
    assert_eq!(s.ui.view, super::View::Schematic);
    assert!(matches!(s.tools.active, Some(super::tools::Active::SheetDraw(_))), "the symbol placement tool runs");
}

#[test]
fn assign_netclass_and_find_net_in_the_symbol_editor_do_nothing_as_in_kicad_where_no_tool_handles_them() {
    let Some(mut s) = editor() else { return crate::test_skip::skipped() };
    s.open_library_symbol("Device:R".into(), true);
    select_where(&mut s, &["Pin 1"]);
    let picks: Vec<_> = rows(&s)
        .into_iter()
        .filter_map(|row| match row {
            Row::Item { label, pick, .. } if label == "Assign Netclass..." || label == "Find in Net Navigator" => Some(pick),
            _ => None,
        })
        .collect();
    assert_eq!(picks.len(), 2);
    let (toasts, selected, palette) = (s.ui.toasts.len(), s.selected.clone(), s.ui.palette_open);
    for choice in &picks {
        super::palette::menu::pick(&mut s, choice, &mut rune::Tx::default());
    }
    assert_eq!((s.ui.toasts.len(), s.selected.clone(), s.ui.palette_open), (toasts, selected, palette));
}

#[test]
fn a_symbol_polyline_offers_create_corner_and_remove_corner_only_with_the_pointer_on_a_corner_and_the_actions_edit_its_points() {
    use kelvin_engine::geom::V2;
    use serde_json::json;
    let Some(mut s) = editor() else { return crate::test_skip::skipped() };
    s.open_library_symbol("Device:R".into(), true);
    assert!(s.symbol_call("lib_shape.add", json!({ "kind": "polyline", "points": [[-5_000_000, -5_000_000], [-5_000_000, 5_000_000], [5_000_000, 5_000_000]] })));
    s.set_selection(Default::default());
    select_where(&mut s, &["Polyline"]);
    s.canvases[crate::shell::SYMBOL].jump_to(([0.0, 0.0], 1.0e-4));
    let corner = |label: &str| label_of(&format!("eeschema.PointEditor.{label}"));
    s.ui.pointer = Some(super::tools::screen(&s, V2::new(-50_000, 0)));
    assert!(shown(&s).contains(&corner("addCorner")) && !shown(&s).contains(&corner("removeCorner")), "{:?}", shown(&s));
    s.ui.pointer = Some(super::tools::screen(&s, V2::new(50_000, 50_000)));
    assert!(shown(&s).contains(&corner("removeCorner")), "{:?}", shown(&s));
    s.run_kicad_action("eeschema.PointEditor.removeCorner");
    assert!(s.symbol_editor.parts.iter().any(|part| part.label == "Polyline, 2 points"), "{:?}", s.symbol_editor.parts.iter().map(|part| &part.label).collect::<Vec<_>>());
    select_where(&mut s, &["Polyline"]);
    s.ui.pointer = Some(super::tools::screen(&s, V2::new(0, 0)));
    s.run_kicad_action("eeschema.PointEditor.addCorner");
    assert!(s.symbol_editor.parts.iter().any(|part| part.label == "Polyline, 3 points"), "{:?}", s.symbol_editor.parts.iter().map(|part| &part.label).collect::<Vec<_>>());
}
