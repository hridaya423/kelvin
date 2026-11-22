use kelvin_engine::action::find_action;

use super::palette::menu::{Row, rows};
use super::State;
use crate::shell::symbol_editor::tests::editor;

const ABSENT: &[(&str, &str)] = &[("eeschema.InteractiveSelection.SelectConnection", "Kelvin has no action that selects a connection in the symbol editor")];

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
        GRID | RULE => entry.to_owned(),
        id => find_action(id).unwrap_or_else(|| panic!("{id} is an action of KiCad")).get_menu_label().to_owned(),
    }
}

fn without_absent(expected: &[&str]) -> Vec<String> {
    let mut kept: Vec<String> = Vec::new();
    for entry in expected.iter().filter(|e| !ABSENT.iter().any(|(name, _)| name == *e)) {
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
    let want = without_absent(&expected.iter().copied().filter(|e| *e != ZOOM).collect::<Vec<_>>());
    assert_eq!(shown(state), want);
}

#[test]
fn the_context_menu_of_the_symbol_editor_lists_the_entries_of_the_selection_tool_menu_of_kicad_in_its_order() {
    let Some(mut s) = editor() else { return };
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
