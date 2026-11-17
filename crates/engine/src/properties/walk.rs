use crate::pcb::board::Board;
use crate::pcb::footprint::Footprint;
use crate::pcb::item::Drawing;
use crate::pcb::track::BoardTrack;
use crate::sch::lib_symbol::LibItem;
use crate::sch::screen::{SchItem, Screen};

use super::item::{Cx, ItemMut};

pub fn drawing<'a>(drawing: &'a mut Drawing) -> ItemMut<'a> {
    match drawing {
        Drawing::Shape(s) => ItemMut::PcbShape(s),
        Drawing::Text(t) => ItemMut::PcbText(t),
        Drawing::Dimension(d) => ItemMut::Dimension(d),
        Drawing::Target(t) => ItemMut::Target(t),
        Drawing::TextBox(t) => ItemMut::PcbTextBox(t),
        Drawing::ReferenceImage(i) => ItemMut::ReferenceImage(i),
        Drawing::Table(t) => ItemMut::PcbTable(t),
        Drawing::Barcode(b) => ItemMut::Barcode(b),
    }
}

fn footprint(cx: &Cx, footprint: &mut Footprint, visit: &mut impl FnMut(ItemMut, &Cx)) {
    let child = Cx { in_footprint: true, ..*cx };
    for field in &mut footprint.fields {
        visit(ItemMut::PcbField(field), &child);
    }
    for pad in &mut footprint.pads {
        visit(ItemMut::Pad(pad), &child);
    }
    for item in &mut footprint.drawings {
        if let Drawing::Table(table) = item {
            for cell in &mut table.cells {
                visit(ItemMut::PcbTableCell(cell), &child);
            }
        }
        visit(drawing(item), &child);
    }
    for zone in &mut footprint.zones {
        visit(ItemMut::Zone(zone), &child);
    }
    for group in &mut footprint.groups {
        visit(ItemMut::PcbGroup(group), &child);
    }
    for point in &mut footprint.points {
        visit(ItemMut::Point(point), &child);
    }
    visit(ItemMut::Footprint(footprint), cx);
}

/// Every item of a board, children before the item that holds them, each with its context.
pub fn walk_board(board: &mut Board, mut visit: impl FnMut(ItemMut, &Cx)) {
    let nets = board.nets.clone();
    let cx = Cx { nets: &nets, has_board: true, legacy_teardrops: board.legacy_teardrops, ..Cx::default() };
    for fp in &mut board.footprints {
        footprint(&cx, fp, &mut visit);
    }
    for item in &mut board.drawings {
        if let Drawing::Table(table) = item {
            for cell in &mut table.cells {
                visit(ItemMut::PcbTableCell(cell), &cx);
            }
        }
        visit(drawing(item), &cx);
    }
    for track in &mut board.tracks {
        match track {
            BoardTrack::Track(t) => visit(ItemMut::Track(t), &cx),
            BoardTrack::Via(v) => visit(ItemMut::Via(v), &cx),
        }
    }
    for zone in &mut board.zones {
        visit(ItemMut::Zone(zone), &cx);
    }
    for group in &mut board.groups {
        visit(ItemMut::PcbGroup(group), &cx);
    }
    for generator in &mut board.generators {
        visit(ItemMut::TuningPattern(generator), &cx);
    }
    for point in &mut board.points {
        visit(ItemMut::Point(point), &cx);
    }
}

/// Every item of a schematic screen and of its cached library symbols.
pub fn walk_screen(screen: &mut Screen, mut visit: impl FnMut(ItemMut, &Cx)) {
    let cx = Cx { has_board: false, ..Cx::default() };
    for item in &mut screen.items {
        match item {
            SchItem::Symbol(symbol) => {
                let lib = screen.lib_symbols.get(&symbol.sch_symbol_library_name());
                let cx = Cx {
                    has_lib_part: lib.is_some(),
                    parent_multi_unit: lib.is_some_and(|l| l.unit_count > 1),
                    parent_multi_body_style: lib.is_some_and(|l| l.is_multi_body_style()),
                    ..cx
                };
                for field in &mut symbol.fields {
                    visit(ItemMut::SchField(field), &cx);
                }
                for pin in &mut symbol.pins {
                    visit(ItemMut::SchSymbolPin(pin), &cx);
                }
                visit(ItemMut::SchSymbol(symbol), &cx);
            }
            SchItem::Bitmap(i) => visit(ItemMut::SchBitmap(i), &cx),
            SchItem::Sheet(sheet) => {
                for field in &mut sheet.fields {
                    visit(ItemMut::SchField(field), &cx);
                }
                for pin in &mut sheet.pins {
                    visit(ItemMut::SchSheetPin(pin), &cx);
                }
                visit(ItemMut::SchSheet(sheet), &cx);
            }
            SchItem::Junction(i) => visit(ItemMut::SchJunction(i), &cx),
            SchItem::NoConnect(i) => visit(ItemMut::SchNoConnect(i), &cx),
            SchItem::BusEntry(i) => visit(ItemMut::SchBusEntry(i), &cx),
            SchItem::Line(i) => visit(ItemMut::SchLine(i), &cx),
            SchItem::Shape(i) => visit(ItemMut::SchShape(i), &cx),
            SchItem::RuleArea(i) => visit(ItemMut::SchRuleArea(i), &cx),
            SchItem::Text(i) => visit(ItemMut::SchText(i), &cx),
            SchItem::Label(label) => {
                for field in &mut label.fields {
                    visit(ItemMut::SchField(field), &cx);
                }
                visit(ItemMut::SchLabel(label), &cx);
            }
            SchItem::TextBox(i) => visit(ItemMut::SchTextBox(i), &cx),
            SchItem::Table(table) => {
                for cell in &mut table.cells {
                    visit(ItemMut::SchTextBox(cell), &cx);
                }
                visit(ItemMut::SchTable(table), &cx);
            }
            SchItem::Group(i) => visit(ItemMut::SchGroup(i), &cx),
        }
    }
    for symbol in screen.lib_symbols.values_mut() {
        let library_cx = Cx {
            library_editor: true,
            in_symbol: true,
            parent_multi_unit: symbol.unit_count > 1,
            parent_multi_body_style: symbol.is_multi_body_style(),
            ..cx
        };
        for field in &mut symbol.fields {
            visit(ItemMut::SchField(field), &library_cx);
        }
        for item in &mut symbol.items {
            match item {
                LibItem::Shape(s) => visit(ItemMut::SchShape(s), &library_cx),
                LibItem::Text(t) => visit(ItemMut::SchText(t), &library_cx),
                LibItem::TextBox(t) => visit(ItemMut::SchTextBox(t), &library_cx),
                LibItem::Pin(p) => visit(ItemMut::SchPin(p), &library_cx),
            }
        }
        visit(ItemMut::LibSymbol(symbol), &library_cx);
    }
}
