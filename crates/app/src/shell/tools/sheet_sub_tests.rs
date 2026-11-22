use std::path::Path;

use kelvin_engine::core::Call;
use kelvin_engine::geom::V2;
use kelvin_engine::kiid::Kiid;
use kelvin_engine::sch::screen::SchItem;
use serde_json::json;

use super::select::Modifiers;
use super::sheet::point;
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
    let Some(mut s) = with_sheet_and_table() else { return };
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
