use std::path::Path;

use kelvin_engine::sch::screen::Screen;

use super::super::{declared, schematic_menu};
use super::*;

fn symbol(screen: &Screen, power: bool, units: bool) -> Option<Kiid> {
    screen.items.iter().find_map(|item| {
        let SchItem::Symbol(symbol) = item else { return None };
        let lib = screen.lib_symbols.get(&symbol.sch_symbol_library_name())?;
        ((lib.power != PowerKind::Normal) == power && (lib.unit_count >= 2) == units).then_some(symbol.uuid)
    })
}

fn line(screen: &Screen, layer: LineLayer) -> Option<Kiid> {
    screen.items.iter().find_map(|item| matches!(item, SchItem::Line(line) if line.layer == layer).then(|| item.uuid()))
}

fn label(screen: &Screen, kind: LabelKind) -> Option<Kiid> {
    screen.items.iter().find_map(|item| matches!(item, SchItem::Label(label) if label.kind == kind).then(|| item.uuid()))
}

fn junction(screen: &Screen) -> Option<Kiid> {
    screen.items.iter().find_map(|item| matches!(item, SchItem::Junction(_)).then(|| item.uuid()))
}

fn sheet(screen: &Screen) -> Option<Kiid> {
    screen.items.iter().find_map(|item| matches!(item, SchItem::Sheet(sheet) if !sheet.pins.is_empty()).then(|| item.uuid()))
}

fn sheet_pin(screen: &Screen) -> Option<Kiid> {
    screen.items.iter().find_map(|item| match item {
        SchItem::Sheet(sheet) => sheet.pins.first().map(|pin| pin.uuid),
        _ => None,
    })
}

fn pick(s: &mut State, picker: &dyn Fn(&Screen) -> Option<Kiid>) -> Option<Kiid> {
    let count = s.engine.as_ref().unwrap().design().schematic.as_ref().unwrap().hierarchy.len();
    for index in 0..count {
        s.go_to_sheet(index);
        let schematic = s.engine.as_ref().unwrap().design().schematic.as_ref().unwrap();
        if let Some(id) = picker(s.sheets.as_ref().unwrap().screen(schematic)) {
            return Some(id);
        }
    }
    None
}

fn projects_path() -> [&'static str; 3] {
    [
        crate::test_ref::demo("complex_hierarchy/complex_hierarchy.kicad_pro"),
        crate::test_ref::demo("pic_programmer/pic_programmer.kicad_pro"),
        crate::test_ref::demo("interf_u/interf_u.kicad_pro"),
    ]
}

const TRANSFORM: &str = "Transform Selection[rotateCCW rotateCW mirrorV mirrorH]";
const ATTRIBUTES: &str = "Attributes[setExcludeFromSimulation setExcludeFromBOM setExcludeFromBoard setExcludeFromPosFiles setDNP]";
const LINE_PLACING: &str = "placeJunction placeLabel placeClassLabel placeGlobalLabel placeHierarchicalLabel breakWire slice assignNetclass findNetInInspector";

fn whole(middle: &str, copy_as_text: bool) -> String {
    let text = if copy_as_text { " copyAsText" } else { "" };
    format!("{middle} - cut copy{text} paste pasteSpecial delete duplicate - selectAll unselectAll - Zoom Grid")
}

#[test]
fn the_menu_of_the_wire_tool_lists_the_entries_of_its_init_for_the_idle_tool_and_while_a_segment_is_drawn() {
    let project = &projects_path()[0];
    let mut s = State::blank();
    s.install(crate::shell::open::open(Path::new(project), s.look(), None).unwrap());
    s.set_view(View::Schematic);
    tools::start_sheet_draw(&mut s, SheetDrawKind::Wire);
    assert!(is_wire_tool(&s));
    let names = |s: &State| declared(s, &super::super::wire_tool_menu()).join(" ");
    assert_eq!(names(&s), "cancel - drawWires drawBuses undoLastSegment switchPosture - placeJunction placeLabel placeClassLabel placeGlobalLabel placeHierarchicalLabel breakWire slice - SelectNode SelectConnection - Zoom Grid", "the idle wire tool");
    tools::sheet_draw_scene(&mut s, SheetDrawKind::Wire, &[(0, 0)], (1_000_000, 0), true);
    assert_eq!(names(&s), "cancel - undoLastSegment switchPosture finish - Zoom Grid", "while a segment is drawn only Cancel, the always entries, Finish, Zoom and Grid stay");
    let rows = super::super::rows(&s);
    assert_eq!(rows.len(), 8, "the menu that a right click opens has the same rows: {rows:?}", rows = rows.len());
}

#[test]
fn the_menu_of_the_other_drawing_tools_holds_leave_sheet_and_the_outline_entries_of_the_rule_area_tool() {
    let project = &projects_path()[0];
    let mut s = State::blank();
    s.install(crate::shell::open::open(Path::new(project), s.look(), None).unwrap());
    s.set_view(View::Schematic);
    let names = |s: &State| declared(s, &super::super::drawing_tool_menu()).join(" ");
    tools::start_sheet_draw(&mut s, SheetDrawKind::Label);
    assert!(is_sheet_tool(&s) && !is_wire_tool(&s));
    assert_eq!(names(&s), "cancel - Zoom Grid", "on the root sheet a label tool has the basic menu of every schematic tool");
    tools::start_sheet_draw(&mut s, SheetDrawKind::RuleArea);
    assert_eq!(names(&s), "cancel - closeOutline deleteLastPoint - Zoom Grid");
    s.go_to_sheet(1);
    assert_eq!(names(&s), "cancel - leaveSheet closeOutline deleteLastPoint - Zoom Grid", "below the root sheet Leave Sheet comes first");
}

#[test]
fn the_tools_outside_the_drawing_tools_open_the_basic_menu_of_a_schematic_tool_and_the_symbol_editor_tools_add_finish() {
    let project = &projects_path()[0];
    let mut s = State::blank();
    s.install(crate::shell::open::open(Path::new(project), s.look(), None).unwrap());
    s.set_view(View::Schematic);
    assert!(!is_other_tool(&s));
    s.tools.active = Some(tools::Active::Delete);
    assert!(is_other_tool(&s));
    let rows = super::super::rows(&s);
    let labels: Vec<&str> = rows
        .iter()
        .map(|row| match row {
            Row::Item { label, .. } => label.as_str(),
            Row::Submenu { title, .. } => title,
            _ => "-",
        })
        .collect();
    assert_eq!(labels, ["Cancel", "-", "Zoom", "Grid"], "the basic menu of SCH_TOOL_BASE: Cancel, a separator, Zoom and Grid");
    s.tools.active = None;
    s.set_view(View::Symbol);
    let names = |s: &State| declared(s, &super::super::symbol_tool_menu()).join(" ");
    tools::start_symbol_draw(&mut s, tools::SymbolDrawKind::Rectangle);
    assert_eq!(names(&s), "cancel - Zoom Grid", "a new shape has not started: no Finish");
    tools::symbol_draw_scene(&mut s, tools::SymbolDrawKind::Polyline, &[(0, 0), (1_000_000, 0)], (2_000_000, 0));
    assert_eq!(names(&s), "cancel - finish - Zoom Grid", "a polyline with points can finish");
}

#[test]
fn swap_unit_labels_shows_for_two_units_of_one_symbol_and_not_for_one_unit_or_two_symbols() {
    let mut ran = false;
    for project in projects_path().iter().filter(|project| Path::new(project).is_file()) {
        let mut s = State::blank();
        s.install(crate::shell::open::open(Path::new(project), s.look(), None).unwrap());
        s.set_view(View::Schematic);
        let Some(first) = pick(&mut s, &|screen| symbol(screen, false, true)) else { continue };
        let schematic = s.engine.as_ref().unwrap().design().schematic.as_ref().unwrap();
        let screen = s.sheets.as_ref().unwrap().screen(schematic);
        let path = &schematic.hierarchy[s.sheets.as_ref().unwrap().current].path;
        let reference_of = |id: Kiid| screen.items.iter().find_map(|item| match item {
            SchItem::Symbol(symbol) if symbol.uuid == id => Some((kelvin_engine::sch::annotate::symbol_ref(symbol, path), symbol.unit)),
            _ => None,
        });
        let (reference, unit) = reference_of(first).unwrap();
        let sibling = screen.items.iter().find_map(|item| match item {
            SchItem::Symbol(symbol) if symbol.uuid != first && reference_of(symbol.uuid) == Some((reference.clone(), symbol.unit)) && symbol.unit != unit => Some(symbol.uuid),
            _ => None,
        });
        let other = screen.items.iter().find_map(|item| match item {
            SchItem::Symbol(symbol) if kelvin_engine::sch::annotate::symbol_ref(symbol, path) != reference => Some(symbol.uuid),
            _ => None,
        });
        let Some(sibling) = sibling else { continue };
        let names = |s: &State| declared(s, &schematic_menu()).join(" ");
        s.set_selection([first, sibling].into_iter().collect());
        assert!(names(&s).contains("swapUnitLabels"), "two units of {reference} in {project}: {}", names(&s));
        s.set_selection([first].into_iter().collect());
        assert!(!names(&s).contains("swapUnitLabels"), "one unit");
        s.set_selection([first, other.unwrap()].into_iter().collect());
        assert!(!names(&s).contains("swapUnitLabels"), "two symbols with two references");
        ran = true;
        break;
    }
    assert!(ran);
}

#[test]
fn a_polyline_offers_remove_corner_only_with_the_pointer_on_a_corner_and_the_action_removes_that_corner() {
    let shape = Kiid::parse("dddddddd-0000-4000-8000-000000000001").unwrap();
    let directory = std::env::temp_dir().join(format!("kelvin-corner-menu-{}", std::process::id()));
    std::fs::create_dir_all(&directory).unwrap();
    let path = directory.join("t.kicad_sch");
    std::fs::write(
        &path,
        "(kicad_sch (version 20260306) (generator \"eeschema\") (generator_version \"10.0\") (uuid \"dddddddd-0000-4000-8000-0000000000ff\") (paper \"A4\") (lib_symbols)              (polyline (pts (xy 0 0) (xy 30 0) (xy 30 20) (xy 0 20)) (stroke (width 0) (type default)) (fill (type none)) (uuid \"dddddddd-0000-4000-8000-000000000001\")) (embedded_fonts no))
",
    )
    .unwrap();
    let mut s = State::blank();
    s.install(crate::shell::open::open(&path, s.look(), None).unwrap());
    s.set_view(View::Schematic);
    s.set_selection([shape].into_iter().collect());
    s.canvases[crate::shell::SHEET].jump_to(([150_000.0, 100_000.0], 1.0e-4));
    let names = |s: &State| declared(s, &schematic_menu()).join(" ");
    s.ui.pointer = Some(tools::screen(&s, V2::new(150_000, 100_000)));
    assert!(names(&s).contains("addCorner") && !names(&s).contains("removeCorner"), "pointer between corners: {}", names(&s));
    s.ui.pointer = Some(tools::screen(&s, V2::new(300_000, 200_000)));
    assert!(names(&s).contains("removeCorner"), "pointer on a corner: {}", names(&s));
    s.run_kicad_action("eeschema.PointEditor.removeCorner");
    let schematic = s.engine.as_ref().unwrap().design().schematic.as_ref().unwrap();
    let left = s.sheets.as_ref().unwrap().screen(schematic).items.iter().find_map(|item| match item {
        SchItem::Shape(found) if found.uuid == shape => Some(found.points.clone()),
        _ => None,
    });
    assert_eq!(left, Some(vec![V2::new(0, 0), V2::new(300_000, 0), V2::new(0, 200_000)]));
}

#[test]
fn a_selected_group_offers_enter_group_and_the_entered_group_offers_leave_group() {
    let path = Path::new(crate::test_ref::corpus("kicad/qa/data/eeschema/nested_groups.kicad_sch"));
    let mut s = State::blank();
    s.install(crate::shell::open::open(path, s.look(), None).unwrap());
    s.set_view(View::Schematic);
    let schematic = s.engine.as_ref().unwrap().design().schematic.as_ref().unwrap();
    let group = s.sheets.as_ref().unwrap().screen(schematic).items.iter().find_map(|item| match item {
        SchItem::Group(group) => Some(group.uuid),
        _ => None,
    });
    let group = group.expect("the file holds groups");
    let names = |s: &State| declared(s, &schematic_menu()).join(" ");
    assert!(!names(&s).contains("groupEnter") && !names(&s).contains("groupLeave"), "nothing selected: {}", names(&s));
    s.set_selection([group].into_iter().collect());
    assert!(names(&s).contains("groupEnter") && !names(&s).contains("groupLeave"), "a selected group: {}", names(&s));
    s.enter_group();
    assert_eq!(s.entered_group(), Some(group));
    assert!(names(&s).contains("groupLeave"), "inside a group: {}", names(&s));
}

#[test]
fn merge_cells_shows_for_a_full_block_of_cells_and_unmerge_cells_for_a_merged_cell() {
    let project = crate::test_ref::demo("pic_programmer/pic_programmer.kicad_pro");
    let mut s = State::blank();
    s.install(crate::shell::open::open(Path::new(project), s.look(), None).unwrap());
    s.set_view(View::Schematic);
    s.canvases[crate::shell::SHEET].points_per_nm = 0.01;
    let document = {
        let schematic = s.engine.as_ref().unwrap().design().schematic();
        schematic.screens[schematic.hierarchy[0].screen].file.file_name().unwrap().to_string_lossy().into_owned()
    };
    s.engine_call(kelvin_engine::core::Call { command: "table.add".into(), args: serde_json::json!({ "document": document, "start": [20_000_000, 20_000_000], "end": [140_000_000, 60_000_000], "cells": (0..40).map(|k| format!("c{k}")).collect::<Vec<_>>() }) });
    let cells = |s: &State| -> (i32, Vec<Kiid>) {
        let schematic = s.engine.as_ref().unwrap().design().schematic.as_ref().unwrap();
        s.sheets.as_ref().unwrap().screen(schematic).items.iter().find_map(|item| match item {
            SchItem::Table(table) => Some((table.column_count, table.cells.iter().map(|cell| cell.uuid).collect())),
            _ => None,
        }).expect("the table was added")
    };
    let (columns, ids) = cells(&s);
    assert!(columns >= 3 && ids.len() as i32 >= 2 * columns, "the table has three columns and two rows at least");
    let columns = columns as usize;
    let names = |s: &State| declared(s, &schematic_menu()).join(" ");
    s.set_selection([ids[0], ids[1], ids[columns], ids[columns + 1]].into_iter().collect());
    assert_eq!(s.shown_selection().len(), 4, "the four cells are selected: {:?} of {}", s.shown_selection(), s.sheets.as_ref().unwrap().subs.len());
    assert!(names(&s).contains("mergeCells") && !names(&s).contains("unmergeCell"), "a block of four cells: {}", names(&s));
    s.set_selection([ids[0], ids[2]].into_iter().collect());
    assert!(!names(&s).contains("mergeCells"), "two cells with a gap are no block");
    s.set_selection([ids[0]].into_iter().collect());
    assert!(!names(&s).contains("mergeCells") && !names(&s).contains("unmergeCell"), "one separate cell");
    let block: Vec<String> = [ids[0], ids[1], ids[columns], ids[columns + 1]].iter().map(ToString::to_string).collect();
    s.engine_call(kelvin_engine::core::Call { command: "table.merge_cells".into(), args: serde_json::json!({ "ids": block }) });
    s.set_selection([ids[0]].into_iter().collect());
    assert!(names(&s).contains("unmergeCell"), "the merged cell offers Unmerge Cells: {}", names(&s));
}

#[test]
fn the_menu_of_a_selected_cell_offers_the_row_column_edit_and_export_entries_in_order_and_edit_table_opens_the_properties() {
    let project = crate::test_ref::demo("pic_programmer/pic_programmer.kicad_pro");
    let mut s = State::blank();
    s.install(crate::shell::open::open(Path::new(project), s.look(), None).unwrap());
    s.set_view(View::Schematic);
    let names = |s: &State| declared(s, &schematic_menu());
    assert!(!names(&s).iter().any(|name| name.contains("addRowAbove")), "no cell is selected");
    crate::shell::palette::scenes::context_table_cell(&mut s);
    s.palette.menu = None;
    let shown = names(&s).join(" ");
    let order: Vec<usize> = ["addRowAbove", "addRowBelow", "addColBefore", "addColAfter", "deleteRows", "deleteColumns", "mergeCells", "editTable", "exportTableCSV"]
        .iter()
        .map(|name| shown.find(name).unwrap_or_else(|| panic!("{name} is offered: {shown}")))
        .collect();
    assert!(order.windows(2).all(|pair| pair[0] < pair[1]), "KiCad's order: {shown}");
    assert!(!shown.contains("unmergeCell"), "no merged cell is selected");
    assert!(crate::shell::kicad_action::disabled(&s, "pcbnew.TableEditor.editTable").is_none());
    s.run_kicad_action("pcbnew.TableEditor.editTable");
    assert_eq!(s.palette.form.as_ref().and_then(|form| form.dialog.map(|dialog| dialog.title)), Some("Table Properties"));
}

#[test]
fn the_symbol_unit_submenu_lists_the_units_of_the_selected_symbol_and_a_pick_changes_the_unit() {
    let mut ran = false;
    for project in projects_path().iter().filter(|project| Path::new(project).is_file()) {
        let mut s = State::blank();
        s.install(crate::shell::open::open(Path::new(project), s.look(), None).unwrap());
        s.set_view(View::Schematic);
        let Some(id) = pick(&mut s, &|screen| symbol(screen, false, true)) else { continue };
        s.set_selection([id].into_iter().collect());
        let rows = unit_rows(&s);
        let (_, symbol, lib) = selected_placed_symbol(&s).unwrap();
        let unit = symbol.unit;
        let Some(Row::Item { label, .. }) = rows.iter().find(|row| matches!(row, Row::Item { checked: Some(true), .. })) else { panic!("the current unit is checked in {project}: {rows:?}") };
        assert_eq!(label.chars().next(), Some(char::from(b'A' + (unit - 1) as u8)), "units are named by their letter: {label}");
        assert!(label.ends_with("(already placed)"), "the symbol holds its own unit, as in KiCad");
        assert_eq!(rows.iter().filter(|row| matches!(row, Row::Item { pick: Pick::SymbolUnit(..), .. })).count() as i32, lib.unit_count);
        let target = (1..=lib.unit_count).find(|candidate| *candidate != unit).unwrap();
        super::super::pick(&mut s, &Pick::SymbolUnit(id, target), &mut rune::Tx::default());
        if s.confirm.is_open() {
            crate::shell::confirm::answer(&mut s, crate::shell::confirm::Reply::No);
        }
        let (_, symbol, _) = selected_placed_symbol(&s).unwrap();
        assert_eq!(symbol.unit, target, "the pick changes the unit of the symbol in {project}");
        ran = true;
        break;
    }
    assert!(ran);
}

fn placed_units(s: &State, reference: &str) -> Vec<i32> {
    let design = s.engine.as_ref().unwrap().design();
    let path = design.schematic.as_ref().unwrap().hierarchy[0].path.clone();
    let mut units: Vec<i32> = design
        .documents()
        .into_iter()
        .filter(|doc| matches!(doc, kelvin_engine::core::DocId::Screen(_)))
        .flat_map(|doc| design.screen(doc).items.iter())
        .filter_map(|item| match item {
            SchItem::Symbol(symbol) if kelvin_engine::sch::annotate::symbol_ref(symbol, &path) == reference => Some(symbol.unit),
            _ => None,
        })
        .collect();
    units.sort();
    units
}

fn unit_held_elsewhere(s: &mut State) -> Option<(Kiid, i32, String)> {
    let count = s.engine.as_ref().unwrap().design().schematic.as_ref().unwrap().hierarchy.len();
    for index in 0..count {
        s.go_to_sheet(index);
        let design = s.engine.as_ref().unwrap().design();
        let screen = s.sheets.as_ref().unwrap().screen(design.schematic.as_ref().unwrap());
        for item in &screen.items {
            let SchItem::Symbol(symbol) = item else { continue };
            let Some(lib) = screen.lib_symbols.get(&symbol.sch_symbol_library_name()) else { continue };
            for unit in (1..=lib.unit_count).filter(|unit| *unit != symbol.unit) {
                if let Some(sheet) = kelvin_engine::core::sch_symbol::sheet_of_other_unit(design, symbol.uuid, unit) {
                    return Some((symbol.uuid, unit, sheet));
                }
            }
        }
    }
    None
}

#[test]
fn choosing_a_unit_that_is_placed_already_asks_to_swap_or_duplicate_and_the_answer_decides_the_other_unit() {
    let mut ran = false;
    for project in projects_path().iter().filter(|project| Path::new(project).is_file()) {
        let mut s = open(project);
        let Some((id, target, sheet)) = unit_held_elsewhere(&mut s) else { continue };
        let reference = |s: &State| {
            let design = s.engine.as_ref().unwrap().design();
            let path = design.schematic.as_ref().unwrap().hierarchy[0].path.clone();
            let (_, symbol, _) = (|| {
                let screen = s.sheets.as_ref()?.screen(design.schematic.as_ref()?);
                screen.items.iter().find_map(|item| match item {
                    SchItem::Symbol(symbol) if symbol.uuid == id => Some((id, symbol, ())),
                    _ => None,
                })
            })()
            .unwrap();
            kelvin_engine::sch::annotate::symbol_ref(symbol, &path)
        };
        let reference = reference(&s);
        let before = placed_units(&s, &reference);
        s.set_selection([id].into_iter().collect());
        super::select_unit(&mut s, id, target);
        assert!(s.confirm.is_open(), "{project}: unit {target} is held on sheet {sheet}");
        assert_eq!(placed_units(&s, &reference), before, "nothing changes before the answer");
        crate::shell::confirm::answer(&mut s, crate::shell::confirm::Reply::Cancel);
        assert_eq!(placed_units(&s, &reference), before, "Cancel changes nothing");
        super::select_unit(&mut s, id, target);
        crate::shell::confirm::answer(&mut s, crate::shell::confirm::Reply::Yes);
        assert_eq!(placed_units(&s, &reference), before, "Swap keeps each unit placed once");
        let (_, symbol, _) = selected_placed_symbol(&s).unwrap();
        assert_eq!(symbol.unit, target);
        let mut s = open(project);
        let (id, target, _) = unit_held_elsewhere(&mut s).unwrap();
        s.set_selection([id].into_iter().collect());
        super::select_unit(&mut s, id, target);
        crate::shell::confirm::answer(&mut s, crate::shell::confirm::Reply::No);
        let after = placed_units(&s, &reference);
        assert_eq!(after.iter().filter(|unit| **unit == target).count(), 2, "Duplicate puts the unit on two symbols: {after:?}");
        ran = true;
        break;
    }
    assert!(ran, "no sample project holds a unit twice");
}

#[test]
fn the_context_menu_of_the_schematic_shows_for_each_kind_of_item_the_entries_of_kicad_in_its_order() {
    let cases: Vec<(&str, Box<dyn Fn(&Screen) -> Option<Kiid>>, String)> = vec![
        ("wire", Box::new(|screen| line(screen, LineLayer::Wire)), whole(&format!("SelectConnection - move drag AlignToGrid - {TRANSFORM} properties {LINE_PLACING}"), false)),
        ("junction", Box::new(junction), whole(&format!("SelectConnection - move drag AlignToGrid - {TRANSFORM} properties assignNetclass findNetInInspector"), false)),
        ("bus", Box::new(|screen| line(screen, LineLayer::Bus)), whole(&format!("SelectConnection - move drag AlignToGrid - {TRANSFORM} properties {LINE_PLACING}"), false)),
        (
            "symbol",
            Box::new(|screen| symbol(screen, false, false)),
            whole(&format!("SelectConnection - selectOnPCB move drag AlignToGrid - {TRANSFORM} {ATTRIBUTES} properties Edit Main Fields[editReference editValue editFootprint] autoplaceFields editWithSymbolEditor changeSymbol updateSymbol showDatasheet"), false),
        ),
        (
            "power symbol",
            Box::new(|screen| symbol(screen, true, false)),
            whole(&format!("SelectConnection - selectOnPCB move drag AlignToGrid - {TRANSFORM} {ATTRIBUTES} properties autoplaceFields editWithSymbolEditor changeSymbol updateSymbol assignNetclass findNetInInspector"), false),
        ),
        (
            "label",
            Box::new(|screen| label(screen, LabelKind::Local)),
            whole(&format!("SelectConnection - move drag AlignToGrid - {TRANSFORM} properties autoplaceFields Change To[toCLabel toHLabel toGLabel toText toTextBox] assignNetclass findNetInInspector"), true),
        ),
        (
            "hierarchical label",
            Box::new(|screen| label(screen, LabelKind::Hierarchical)),
            whole(&format!("SelectConnection - move drag AlignToGrid - {TRANSFORM} properties autoplaceFields Change To[toLabel toCLabel toGLabel toText toTextBox] assignNetclass findNetInInspector"), true),
        ),
        (
            "sheet",
            Box::new(sheet),
            whole("enterSheet selectOnPCB move drag AlignToGrid - Transform Selection[rotateCCW rotateCW mirrorV mirrorH] Attributes[setExcludeFromSimulation setExcludeFromBOM setExcludeFromBoard setDNP] properties autoplaceFields placeSheetPin autoplaceAllSheetPins syncSheetPins editPageNumber", false),
        ),
        ("sheet pin", Box::new(sheet_pin), whole(&format!("SelectConnection - move drag AlignToGrid - {TRANSFORM} properties assignNetclass findNetInInspector"), true)),
    ];
    let mut seen = Vec::new();
    for project in projects_path().iter().filter(|project| Path::new(project).is_file()) {
        let mut s = State::blank();
        s.install(crate::shell::open::open(Path::new(project), s.look(), None).unwrap());
        s.set_view(View::Schematic);
        assert_eq!(declared(&s, &schematic_menu()).join(" "), "drawWires drawBuses - paste pasteSpecial duplicate - selectAll unselectAll - Zoom Grid", "nothing selected in {project}");
        for (name, picker, expected) in &cases {
            if seen.contains(name) {
                continue;
            }
            let Some(id) = pick(&mut s, picker.as_ref()) else { continue };
            s.set_selection([id].into_iter().collect());
            let shown = declared(&s, &schematic_menu()).join(" ");
            assert_eq!(&shown.replace("leaveSheet ", ""), expected, "{name} in {project}");
            seen.push(*name);
        }
    }
    if projects_path().iter().all(|project| Path::new(project).is_file()) {
        assert_eq!(seen.len(), cases.len(), "every kind of item was found in the projects");
    }
}

fn symbol_with_pins(screen: &Screen, count: usize) -> Option<(Kiid, Vec<Kiid>)> {
    screen.items.iter().find_map(|item| {
        let SchItem::Symbol(symbol) = item else { return None };
        let lib = screen.lib_symbols.get(&symbol.sch_symbol_library_name())?;
        let placed = kelvin_engine::sch::wires::symbol_pins(symbol, Some(lib));
        (lib.power == PowerKind::Normal && placed.len() >= count).then(|| (symbol.uuid, placed.iter().take(count).map(|pin| pin.uuid).collect()))
    })
}

fn open(project: &str) -> State {
    let mut s = State::blank();
    s.install(crate::shell::open::open(Path::new(project), s.look(), None).unwrap());
    s.set_view(View::Schematic);
    s
}

#[test]
fn pins_in_the_selection_show_the_swap_entries_the_pin_helpers_and_nothing_else_of_the_symbol() {
    let mut ran = false;
    for project in projects_path().iter().filter(|project| Path::new(project).is_file()) {
        let mut s = open(project);
        let Some((symbol, pins)) = pick(&mut s, &|screen| symbol_with_pins(screen, 2).map(|(symbol, _)| symbol)).and_then(|_| {
            let count = s.engine.as_ref().unwrap().design().schematic.as_ref().unwrap().hierarchy.len();
            (0..count).find_map(|index| {
                s.go_to_sheet(index);
                let schematic = s.engine.as_ref().unwrap().design().schematic.as_ref().unwrap();
                symbol_with_pins(s.sheets.as_ref().unwrap().screen(schematic), 2)
            })
        }) else { continue };
        s.set_selection(pins.iter().copied().collect());
        assert_eq!(s.shown_selection().len(), 2, "both pins are part of the selection that the editor shows in {project}");
        assert!(multiple_pins_idle(&s) && all_pins_or_sheet_pins(&s));
        assert!(!swap_pins_allowed(&s), "Swap Pins needs the preference Allow unconstrained pin swaps");
        s.ui.eeschema.input_allow_unconstrained_pin_swaps = true;
        assert!(swap_pins_allowed(&s));
        assert!(!single_multi_function_pin(&s) && !single_symbol(&s));
        s.set_selection([pins[0]].into_iter().collect());
        assert!(!multiple_pins_idle(&s) && all_pins_or_sheet_pins(&s), "one pin: the helpers, no swap");
        s.set_selection([pins[0], symbol].into_iter().collect());
        assert!(!all_pins_or_sheet_pins(&s) && !multiple_pins_idle(&s), "a pin with its symbol is neither");
        ran = true;
        break;
    }
    assert!(ran);
}

#[test]
fn the_pin_helpers_put_a_wire_stub_a_no_connect_or_a_label_on_each_selected_pin_and_select_what_they_made() {
    let mut ran = false;
    for project in projects_path().iter().filter(|project| Path::new(project).is_file()) {
        let mut s = open(project);
        let count = s.engine.as_ref().unwrap().design().schematic.as_ref().unwrap().hierarchy.len();
        let Some(pins) = (0..count).find_map(|index| {
            s.go_to_sheet(index);
            let schematic = s.engine.as_ref().unwrap().design().schematic.as_ref().unwrap();
            let screen = s.sheets.as_ref().unwrap().screen(schematic);
            let free: Vec<Kiid> = screen
                .items
                .iter()
                .filter_map(|item| match item {
                    SchItem::Symbol(symbol) => screen.lib_symbols.get(&symbol.sch_symbol_library_name()).map(|lib| (symbol, lib)),
                    _ => None,
                })
                .flat_map(|(symbol, lib)| kelvin_engine::sch::wires::symbol_pins(symbol, Some(lib)))
                .filter(|pin| !screen.items.iter().any(|item| match item { SchItem::Line(line) => line.start == pin.position || line.end == pin.position, SchItem::NoConnect(flag) => flag.position == pin.position, SchItem::Label(label) => label.text.pos == pin.position, _ => false }))
                .map(|pin| pin.uuid)
                .take(2)
                .collect();
            (free.len() == 2).then_some(free)
        }) else { continue };
        let items = |s: &State| {
            let schematic = s.engine.as_ref().unwrap().design().schematic.as_ref().unwrap();
            let screen = s.sheets.as_ref().unwrap().screen(schematic);
            (screen.items.iter().filter(|item| matches!(item, SchItem::NoConnect(_))).count(), screen.items.iter().filter(|item| matches!(item, SchItem::Line(_))).count(), screen.items.iter().filter(|item| matches!(item, SchItem::Label(_))).count())
        };
        let before = items(&s);
        s.set_selection(pins.iter().copied().collect());
        super::super::pick(&mut s, &Pick::PinHelper("no_connect"), &mut rune::Tx::default());
        assert_eq!(items(&s), (before.0 + 2, before.1, before.2), "a no-connect flag on each pin in {project}: {:?}", s.ui.toasts.last());
        assert!(s.shown_selection().is_empty(), "No Connect clears the selection");
        s.set_selection(pins.iter().copied().collect());
        super::super::pick(&mut s, &Pick::PinHelper("wire"), &mut rune::Tx::default());
        assert_eq!(items(&s), (before.0 + 2, before.1 + 2, before.2), "a wire stub on each pin: {:?}", s.ui.toasts.last().map(|t| format!("{t:?}")));
        assert_eq!(s.shown_selection().len(), 2, "the new wires are selected");
        assert!(matches!(&s.tools.active, Some(crate::shell::tools::Active::Move(m)) if m.pin_wiring()), "Wire starts the drag of the new wire ends");
        s.tools.active = None;
        s.set_selection(pins.iter().copied().collect());
        super::super::pick(&mut s, &Pick::PinHelper("global_label"), &mut rune::Tx::default());
        assert_eq!(items(&s), (before.0 + 2, before.1 + 2, before.2 + 2), "a label on each pin");
        let schematic = s.engine.as_ref().unwrap().design().schematic.as_ref().unwrap();
        let screen = s.sheets.as_ref().unwrap().screen(schematic);
        let made: Vec<&kelvin_engine::sch::label::Label> = screen.items.iter().filter_map(|item| match item { SchItem::Label(label) if s.selected.contains(&label.uuid) => Some(label), _ => None }).collect();
        assert_eq!(made.len(), 2, "the new labels are selected");
        assert!(made.iter().all(|label| label.kind == LabelKind::Global && !label.text.text.is_empty()));
        ran = true;
        break;
    }
    assert!(ran);
}

#[test]
fn the_pin_function_submenu_lists_the_alternates_of_the_selected_pin_and_a_pick_sets_the_function() {
    let project = crate::test_ref::demo("cm5_minima/CM5_MINIMA_3.kicad_pro");
    let mut s = open(project);
    let count = s.engine.as_ref().unwrap().design().schematic.as_ref().unwrap().hierarchy.len();
    let mut found = None;
    for index in 0..count {
        s.go_to_sheet(index);
        let schematic = s.engine.as_ref().unwrap().design().schematic.as_ref().unwrap();
        let screen = s.sheets.as_ref().unwrap().screen(schematic);
        found = screen.items.iter().find_map(|item| {
            let SchItem::Symbol(symbol) = item else { return None };
            let lib = screen.lib_symbols.get(&symbol.sch_symbol_library_name())?;
            symbol.pins.iter().find_map(|pin| match lib.items.get(pin.lib_pin?)? {
                kelvin_engine::sch::lib_symbol::LibItem::Pin(lib_pin) if lib_pin.alternates.len() >= 2 => Some((pin.uuid, symbol.uuid, pin.number.clone())),
                _ => None,
            })
        });
        if found.is_some() {
            break;
        }
    }
    let (pin, symbol, number) = found.expect("the project has a pin with alternate functions");
    s.set_selection([pin].into_iter().collect());
    assert!(single_multi_function_pin(&s));
    let rows = pin_function_rows(&s);
    let (_, _, lib_pin) = selected_symbol_pin(&s).unwrap();
    assert_eq!(rows.len(), 1 + lib_pin.alternates.keys().filter(|name| **name != lib_pin.name).count());
    let Some(Row::Item { label, pick: Pick::PinAlt(..), checked: Some(true), .. }) = rows.first() else { panic!("the base function is checked first: {rows:?}") };
    assert_eq!(label, &lib_pin.name);
    let Some(Row::Item { label: alternate, pick, .. }) = rows.get(1) else { panic!("an alternate follows") };
    let alternate = alternate.clone();
    super::super::pick(&mut s, pick, &mut rune::Tx::default());
    let (_, placed, _) = selected_symbol_pin(&s).unwrap();
    assert_eq!((placed.alt.as_str(), placed.number.as_str(), s.shown_selection().len()), (alternate.as_str(), number.as_str(), 1), "the pick sets the alternate of pin {number} of {symbol}");
    let rows = pin_function_rows(&s);
    assert!(matches!(&rows[1], Row::Item { checked: Some(true), .. }) && matches!(&rows[0], Row::Item { checked: Some(false), .. }));
}

#[test]
fn the_swap_pins_action_exchanges_the_positions_of_two_selected_pins_only_with_the_preference_on_and_swap_pin_labels_reports_a_pin_without_a_label() {
    use crate::shell::keymap::Action;
    let positions = |s: &State, symbol: Kiid, pins: &[Kiid]| -> Vec<V2> {
        let schematic = s.engine.as_ref().unwrap().design().schematic.as_ref().unwrap();
        let screen = s.sheets.as_ref().unwrap().screen(schematic);
        let SchItem::Symbol(symbol) = screen.items.iter().find(|item| item.uuid() == symbol).unwrap() else { unreachable!() };
        let lib = screen.lib_symbols.get(&symbol.sch_symbol_library_name());
        let placed = kelvin_engine::sch::wires::symbol_pins(symbol, lib);
        pins.iter().map(|id| placed.iter().find(|pin| pin.uuid == *id).unwrap().position).collect()
    };
    let mut ran = false;
    for project in projects_path().iter().filter(|project| Path::new(project).is_file()) {
        let mut s = open(project);
        let count = s.engine.as_ref().unwrap().design().schematic.as_ref().unwrap().hierarchy.len();
        let Some((symbol, pins)) = (0..count).find_map(|index| {
            s.go_to_sheet(index);
            let schematic = s.engine.as_ref().unwrap().design().schematic.as_ref().unwrap();
            symbol_with_pins(s.sheets.as_ref().unwrap().screen(schematic), 2)
        }) else { continue };
        let before = positions(&s, symbol, &pins);
        s.set_selection(pins.iter().copied().collect());
        s.run(Action::Command("eeschema.InteractiveEdit.swapPins"));
        assert_eq!(positions(&s, symbol, &pins), before, "nothing moves while the preference is off in {project}");
        s.ui.eeschema.input_allow_unconstrained_pin_swaps = true;
        s.run(Action::Command("eeschema.InteractiveEdit.swapPins"));
        let after = positions(&s, symbol, &pins);
        if before[0] == before[1] {
            continue;
        }
        assert_eq!(after, vec![before[1], before[0]], "the two pins exchange their positions in {project}: {:?}", s.ui.toasts.last());
        s.set_selection(pins.iter().copied().collect());
        s.run(Action::Command("eeschema.InteractiveEdit.swapPinLabels"));
        assert!(s.ui.toasts.last().is_some_and(|toast| toast.title == "Not done"), "pins without labels are refused: {:?}", s.ui.toasts.last());
        ran = true;
        break;
    }
    assert!(ran);
}
