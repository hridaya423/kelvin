use std::path::Path;

use kelvin_engine::core::Call;
use kelvin_engine::geom::V2;
use kelvin_engine::kiid::Kiid;
use kelvin_engine::sch::screen::SchItem;
use serde_json::json;

use super::select::Modifiers;
use super::sheet::point;
use crate::shell::keymap::Action;
use crate::shell::sheets::box_of;
use crate::shell::{SHEET, State, View, open, props};

const PIC: &str = "D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro";

fn with_sheet_and_table() -> Option<State> {
    let path = Path::new(PIC);
    if !path.is_file() {
        return None;
    }
    let mut s = State::blank();
    s.install(open::open(path, s.look(), None).unwrap());
    s.set_view(View::Schematic);
    let document = {
        let schematic = s.engine.as_ref()?.design().schematic();
        let current = schematic.hierarchy.first()?.screen;
        schematic.screens[current].file.file_name()?.to_string_lossy().into_owned()
    };
    s.canvases[SHEET].points_per_nm = 0.01;
    s.engine_call(Call {
        command: "sheet.add".into(),
        args: json!({ "document": document, "name": "Power", "file": "power.kicad_sch", "at": [12_700_000, 12_700_000], "size": [25_400_000, 25_400_000] }),
    });
    let sheet = sheet_id(&s)?;
    s.engine_call(Call { command: "sheet_pin.add".into(), args: json!({ "sheet": sheet.to_string(), "name": "CLK", "side": "left", "shape": "input" }) });
    s.engine_call(Call {
        command: "table.add".into(),
        args: json!({ "document": document, "start": [50_800_000, 76_200_000], "end": [101_600_000, 101_600_000], "cells": ["A", "B", "C", "D"] }),
    });
    Some(s)
}

fn sheet_id(s: &State) -> Option<Kiid> {
    s.engine.as_ref()?.design().schematic().screens.iter().flat_map(|loaded| loaded.screen.items.iter()).find_map(|item| match item {
        SchItem::Sheet(sheet) if sheet.name() == "Power" => Some(sheet.uuid),
        _ => None,
    })
}

fn centre(s: &State, id: Kiid) -> V2 {
    let sheets = s.sheets.as_ref().unwrap();
    let sub = sheets.subs.iter().find(|sub| sub.id == id).expect("the scene has handles for the item");
    let (lo, hi) = sub.cell.or_else(|| box_of(&s.canvases[SHEET].scene, &sub.handles)).expect("the item has a box");
    V2::new(lo.x + (hi.x - lo.x) / 2, lo.y + (hi.y - lo.y) / 2)
}

#[test]
fn a_click_on_a_sheet_pin_or_a_table_cell_selects_it_and_the_inspector_reads_its_rows() {
    let Some(mut s) = with_sheet_and_table() else { return crate::test_skip::skipped() };
    let (pin, cells): (Kiid, Vec<Kiid>) = {
        let design = s.engine.as_ref().unwrap().design();
        let items = || design.schematic().screens.iter().flat_map(|loaded| loaded.screen.items.iter());
        let pin = items().find_map(|item| if let SchItem::Sheet(sheet) = item { sheet.pins.first().map(|pin| pin.uuid) } else { None }).expect("the sheet has its pin");
        let cells = items().find_map(|item| if let SchItem::Table(table) = item { Some(table.cells.iter().map(|cell| cell.uuid).collect()) } else { None }).expect("the table is drawn");
        (pin, cells)
    };
    assert!(cells.len() >= 4, "the table has cells: {}", cells.len());

    let picked = point(&s, centre(&s, pin), 6.0, Modifiers::default());
    assert_eq!(picked.kept.iter().map(|candidate| candidate.id).collect::<Vec<_>>(), vec![pin], "the click takes the pin and not the sheet");
    assert!(picked.kept[0].label.starts_with("Hierarchical Sheet Pin"), "{}", picked.kept[0].label);

    let picked = point(&s, centre(&s, cells[3]), 6.0, Modifiers::default());
    assert_eq!(picked.kept.iter().map(|candidate| candidate.id).collect::<Vec<_>>(), vec![cells[3]], "the click takes the cell and not the table");

    s.set_selection(std::iter::once(pin).collect());
    assert_eq!(s.shown_selection(), vec![pin], "the selection shows the pin");
    let kinds = |s: &State, id: Kiid| {
        let design = s.engine.as_ref().unwrap().design();
        let screen = s.sheets.as_ref().unwrap().screen(design.schematic());
        props::screen_items(screen, &[id], &Default::default()).iter().map(|picked| picked.item.variant_name()).collect::<Vec<_>>()
    };
    assert_eq!(kinds(&s, pin), vec!["SchSheetPin"]);
    assert_eq!(kinds(&s, cells[1]), vec!["SchTextBox"]);
}

fn shown_of(s: &State, name: &str) -> Option<crate::shell::model::PropValue> {
    s.inspected(name).map(|row| row.value.clone())
}

#[test]
fn the_inspector_of_a_sheet_pin_shows_the_fields_of_its_dialog_and_edits_the_pin_with_the_command_of_the_dialog() {
    use rune::{TextEdit, Tx};

    use kelvin_engine::sch::label::LabelShape;

    let Some(mut s) = with_sheet_and_table() else { return crate::test_skip::skipped() };
    let pin_id = {
        let design = s.engine.as_ref().unwrap().design();
        design.schematic().screens.iter().flat_map(|loaded| loaded.screen.items.iter()).find_map(|item| if let SchItem::Sheet(sheet) = item { sheet.pins.first().map(|pin| pin.uuid) } else { None }).expect("the sheet has its pin")
    };
    s.set_selection(std::iter::once(pin_id).collect());
    let rows: Vec<(String, String)> = s.doc.selection.as_ref().expect("the pin has an inspector").groups.iter().flat_map(|group| group.props.iter().map(|row| (group.title.clone(), row.name.clone()))).collect();
    let names: Vec<&str> = rows.iter().map(|(_, name)| name.as_str()).collect();
    assert_eq!(names, ["Name", "Shape", "Font", "Text Size", "Bold", "Italic", "Color"]);
    assert!(rows.iter().all(|(group, _)| group == "Sheet Pin"));
    let mut tx = Tx::default();
    s.begin_edit("Name", &mut tx);
    s.ui.inspect.field = TextEdit::new("RESET");
    s.ui.inspect.field.focused = true;
    assert!(s.commit_edit(&mut tx), "{:?}", s.ui.inspect.error);
    s.begin_edit("Shape", &mut tx);
    s.choose(1, &mut tx);
    s.begin_edit("Text Size", &mut tx);
    s.ui.inspect.field = TextEdit::new("2 mm");
    s.ui.inspect.field.focused = true;
    assert!(s.commit_edit(&mut tx), "{:?}", s.ui.inspect.error);
    let pin = {
        let design = s.engine.as_ref().unwrap().design();
        design.schematic().screens.iter().flat_map(|loaded| loaded.screen.items.iter()).find_map(|item| if let SchItem::Sheet(sheet) = item { sheet.pins.iter().find(|pin| pin.uuid == pin_id).cloned() } else { None }).expect("the pin stays")
    };
    assert_eq!((pin.text.text.as_str(), pin.shape, pin.text.size.y), ("RESET", LabelShape::Output, 20_000));
    assert_eq!(shown_of(&s, "Font"), Some(crate::shell::model::PropValue::Text("Default Font".into())));
    s.begin_edit("Font", &mut tx);
    let Some(crate::shell::inspector::Popup::Choice { options, index, .. }) = &s.ui.inspect.popup else { panic!("the Font row opens a list of fonts") };
    let labels: Vec<&str> = options.iter().map(|choice| choice.label.as_str()).collect();
    assert_eq!((&labels[..2], *index), (&["Default Font", "KiCad Font"][..], 0), "the list starts with the two fonts of KiCad and marks the font of the pin");
    let kicad = options[1].value;
    s.choose(kicad, &mut tx);
    s.begin_edit("Bold", &mut tx);
    s.begin_edit("Italic", &mut tx);
    let styled = {
        let design = s.engine.as_ref().unwrap().design();
        design.schematic().screens.iter().flat_map(|loaded| loaded.screen.items.iter()).find_map(|item| if let SchItem::Sheet(sheet) = item { sheet.pins.iter().find(|pin| pin.uuid == pin_id).cloned() } else { None }).expect("the pin stays")
    };
    assert_eq!((styled.text.font.as_str(), styled.text.bold, styled.text.italic), ("KiCad Font", true, true));
    assert_eq!(shown_of(&s, "Bold"), Some(crate::shell::model::PropValue::Flag(true)));
    s.begin_edit("Bold", &mut tx);
    assert_eq!(shown_of(&s, "Bold"), Some(crate::shell::model::PropValue::Flag(false)), "a second press clears it");
    let shown = |name: &str| s.inspected(name).map(|row| row.value.clone());
    assert_eq!(shown("Name"), Some(crate::shell::model::PropValue::Text("RESET".into())));
    s.begin_edit("Name", &mut tx);
    s.ui.inspect.field = TextEdit::new("");
    s.ui.inspect.field.focused = true;
    assert!(!s.commit_edit(&mut tx), "an empty name is refused");
    assert!(s.ui.inspect.error.is_some());
}

#[test]
fn the_inspector_of_a_table_cell_shows_the_width_of_its_column_and_the_height_of_its_row() {
    use crate::shell::model::PropValue;

    let Some(mut s) = with_sheet_and_table() else { return crate::test_skip::skipped() };
    let cell = {
        let design = s.engine.as_ref().unwrap().design();
        design.schematic().screens.iter().flat_map(|loaded| loaded.screen.items.iter()).find_map(|item| if let SchItem::Table(table) = item { table.cells.get(3).map(|cell| cell.uuid) } else { None }).expect("the table has cells")
    };
    s.set_selection(std::iter::once(cell).collect());
    let distance = |name: &str| match s.inspected(name).map(|row| row.value.clone()) {
        Some(PropValue::Distance { iu, .. }) => iu,
        other => panic!("{name}: {other:?}"),
    };
    assert!(distance("Column Width") > 0 && distance("Row Height") > 0, "{} x {}", distance("Column Width"), distance("Row Height"));
}

#[test]
fn the_palette_runs_the_table_cell_commands_on_the_selected_cells() {
    let Some(mut s) = with_sheet_and_table() else { return crate::test_skip::skipped() };
    let table = |s: &State| {
        s.engine.as_ref().unwrap().design().schematic().screens.iter().flat_map(|loaded| loaded.screen.items.iter()).find_map(|item| if let SchItem::Table(table) = item { Some(table.clone()) } else { None }).expect("the table is drawn")
    };
    let before = table(&s);
    s.set_selection(std::iter::once(before.cells[3].uuid).collect());
    s.open_symbol_form("table.add_row_above", &mut rune::Tx::default());
    crate::shell::palette::form::apply(&mut s);
    let after = table(&s);
    assert_eq!(after.row_count(), before.row_count() + 1, "the form takes the selected cell and adds a row");
}

#[test]
fn table_properties_of_a_schematic_table_edit_the_cell_texts_and_the_border() {
    use crate::shell::model::ItemAction;

    let Some(mut s) = with_sheet_and_table() else { return crate::test_skip::skipped() };
    let table = |s: &State| {
        s.engine.as_ref().unwrap().design().schematic().screens.iter().flat_map(|loaded| loaded.screen.items.iter()).find_map(|item| if let SchItem::Table(table) = item { Some(table.clone()) } else { None }).expect("the table is drawn")
    };
    let before = table(&s);
    s.set_selection(std::iter::once(before.cells[3].uuid).collect());
    {
        let schematic = s.engine.as_ref().unwrap().design().schematic();
        let sheets = s.sheets.as_ref().unwrap();
        let picked = props::screen_items(sheets.screen(schematic), &[before.cells[3].uuid], &schematic.hierarchy[sheets.current].path);
        assert!(matches!(props::item_actions(&picked).as_slice(), [ItemAction::TableProperties]), "a selected cell offers the dialog");
    }
    s.item_action(ItemAction::TableProperties);
    let form = s.palette.form.as_mut().expect("the dialog opens on the selected cell");
    assert_eq!(form.dialog.map(|d| d.title), Some("Table Properties"));
    let help = form.dialog.unwrap().buttons.iter().find(|button| button.label == "Syntax help").expect("the dialog has the link");
    (help.press)(&mut s);
    let window = s.syntax_help.as_ref().expect("the window opens");
    assert!(window.document.lines().iter().any(|line| matches!(line, crate::syntax_help::Line::Row("^{superscript}", _))), "the markup help of schematic text");
    assert!(s.palette.form.is_some(), "the dialog stays open under the window");
    s.close_syntax_help();
    let form = s.palette.form.as_mut().unwrap();
    let draft = form.table.as_mut().expect("the grid is loaded");
    assert_eq!(draft.cells.len(), before.cells.len());
    draft.cells[0] = rune::TextEdit::new("Ref");
    form.toggle("external_border", false);
    form.toggle("header_border", false);
    crate::shell::palette::form::apply(&mut s);
    assert!(s.palette.form.is_none());
    let edited = table(&s);
    assert_eq!(edited.cells[0].text.text, "Ref");
    assert!(!edited.stroke_external && edited.border_stroke.width == -1);
}

#[test]
fn delete_clears_the_text_of_a_selected_cell_and_rotate_turns_its_whole_table() {
    let Some(mut s) = with_sheet_and_table() else { return crate::test_skip::skipped() };
    let table = |s: &State| {
        s.engine.as_ref().unwrap().design().schematic().screens.iter().flat_map(|loaded| loaded.screen.items.iter()).find_map(|item| if let SchItem::Table(table) = item { Some(table.clone()) } else { None }).expect("the table is drawn")
    };
    let before = table(&s);
    s.set_selection(std::iter::once(before.cells[1].uuid).collect());
    s.run(Action::Delete);
    let cleared = table(&s);
    assert_eq!(cleared.cells.len(), before.cells.len(), "the cell stays in its table");
    assert_eq!(cleared.cells[1].text.text, "");
    assert_eq!(cleared.cells[0].text.text, "A");
    s.set_selection(std::iter::once(cleared.cells[2].uuid).collect());
    s.run(Action::Rotate);
    let turned = table(&s);
    assert_ne!(turned.cells[0].start, cleared.cells[0].start, "the cells of the table moved with the turn: {:?} against {:?}", turned.cells[0].start, cleared.cells[0].start);
}

#[test]
fn a_move_of_a_selected_cell_carries_its_whole_table_and_undo_puts_it_back() {
    let Some(mut s) = with_sheet_and_table() else { return crate::test_skip::skipped() };
    let first_start = |s: &State| {
        s.engine.as_ref().unwrap().design().schematic().screens.iter().flat_map(|loaded| loaded.screen.items.iter()).find_map(|item| if let SchItem::Table(table) = item { Some((table.cells[0].start, table.cells[3].start)) } else { None }).expect("the table is drawn")
    };
    let (first, last) = first_start(&s);
    let id = s.engine.as_ref().unwrap().design().schematic().screens.iter().flat_map(|loaded| loaded.screen.items.iter()).find_map(|item| if let SchItem::Table(table) = item { Some(table.cells[1].uuid) } else { None }).unwrap();
    s.set_selection(std::iter::once(id).collect());
    let grab = centre(&s, id);
    s.ui.pointer = Some(super::screen(&s, grab));
    s.run(Action::Move);
    assert!(matches!(&s.tools.active, Some(super::Active::Move(_))), "Move starts on a selected cell");
    let target = super::screen(&s, V2::new(grab.x + 2_540_000, grab.y + 5_080_000));
    super::edit::moved(&mut s, target, rune::Mods::default());
    super::edit::commit(&mut s);
    let (moved_first, moved_last) = first_start(&s);
    assert_eq!(moved_first - first, V2::new(2_540_000, 5_080_000), "the table follows the drag of one cell");
    assert_eq!(moved_last - last, V2::new(2_540_000, 5_080_000), "every cell moves with the table");
    s.history_apply(false).unwrap();
    assert_eq!(first_start(&s), (first, last), "one undo step restores the table");
}
