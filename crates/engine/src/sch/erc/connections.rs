// Port of KiCad 10.0.8 eeschema/erc/erc.cpp (TestLabelMultipleWires, TestFourWayJunction, TestNoConnectPins).

use std::collections::BTreeMap;

use crate::geom::V2;
use crate::sch::connectivity::items::{ItemId, ItemType, symbol_pins};
use crate::sch::label::LabelKind;
use crate::sch::lib_symbol::PinType;

use super::Erc;
use super::item::{ErcCode, ErcItem};

/// A `std::map<VECTOR2I, std::vector<SCH_ITEM*>>`. `VECTOR2::operator<` compares squared lengths, so two points at the
/// same distance from the origin share one entry, under the point that created it.
struct PointMap {
    entries: BTreeMap<i64, (V2, Vec<ItemId>)>,
}

impl PointMap {
    fn new() -> PointMap {
        PointMap { entries: BTreeMap::new() }
    }

    fn key(point: V2) -> i64 {
        i64::from(point.x) * i64::from(point.x) + i64::from(point.y) * i64::from(point.y)
    }

    fn entry(&mut self, point: V2) -> &mut Vec<ItemId> {
        &mut self.entries.entry(Self::key(point)).or_insert_with(|| (point, Vec::new())).1
    }

    fn get_mut(&mut self, point: V2) -> Option<&mut Vec<ItemId>> {
        self.entries.get_mut(&Self::key(point)).map(|(_, items)| items)
    }

    fn iter(&self) -> impl Iterator<Item = (V2, &Vec<ItemId>)> {
        self.entries.values().map(|(point, items)| (*point, items))
    }
}

impl Erc<'_, '_> {
    /// The graph items of a screen in `Items()` order: by type, then file order, the pins of a sheet in order.
    fn screen_items_in_order(&self, screen: usize) -> Vec<ItemId> {
        let graph = &self.netlist.graph;
        let items = &self.netlist.design.screen(screen).items;
        let mut order: Vec<usize> = (0..items.len()).collect();
        order.sort_by_key(|&i| items[i].type_rank());
        let mut ids = Vec::new();
        for index in order {
            let Some(first) = graph.table.first[screen][index] else { continue };
            let mut id = first;
            while id < graph.table.items.len() && graph.table.items[id].screen == screen && graph.table.items[id].index == index {
                ids.push(id);
                id += 1;
            }
        }
        ids
    }

    /// `ERC_TESTER::TestLabelMultipleWires`.
    pub(super) fn test_label_multiple_wires(&mut self) {
        let graph = &self.netlist.graph;
        let design = self.netlist.design;
        let mut markers = Vec::new();
        for &sheet in &self.netlist.loaded.hierarchy {
            let screen = design.sheets[sheet].screen;
            let ids = self.screen_items_in_order(screen);
            let mut map = PointMap::new();
            for &id in &ids {
                if graph.table.items[id].ty == ItemType::Label(LabelKind::Local) {
                    map.entry(graph.table.items[id].start).push(id);
                }
            }
            for (point, labels) in map.iter() {
                let lines: Vec<ItemId> = ids
                    .iter()
                    .copied()
                    .filter(|&id| {
                        let line = &graph.table.items[id];
                        matches!(line.ty, ItemType::Wire | ItemType::Bus) && bounding_box_holds(line.start, line.end, line.pen_width, point)
                    })
                    .filter(|&id| !graph.table.items[id].is_end_point(point))
                    .collect();
                if lines.len() > 1 {
                    let message = format!("Label connects more than one wire at {}, {}", point.x, point.y);
                    let item = ErcItem::new(ErcCode::LabelMultipleWires)
                        .items(Some(graph.item_ref(labels[0])), Some(graph.item_ref(lines[0])))
                        .message(message)
                        .sheet_specific(sheet);
                    markers.push((item, point, screen));
                }
            }
        }
        for (item, position, screen) in markers {
            self.add_marker(item, position, screen);
        }
    }

    /// `ERC_TESTER::TestFourWayJunction`.
    pub(super) fn test_four_way_junction(&mut self) {
        let graph = &self.netlist.graph;
        let design = self.netlist.design;
        let mut markers = Vec::new();
        for &sheet in &self.netlist.loaded.hierarchy {
            let screen = design.sheets[sheet].screen;
            let mut map = PointMap::new();
            for index in self.screen_symbols(screen) {
                let symbol = design.symbol(screen, index);
                for pin in symbol_pins(&graph.table, design, screen, index, symbol, sheet) {
                    let entry = map.entry(graph.table.items[pin].start);
                    let visible = |id: ItemId| graph.table.items[id].pin.as_ref().is_some_and(|p| p.visible);
                    let same_symbol = entry.iter().position(|&other| {
                        graph.table.items[other].ty == ItemType::Pin && graph.table.items[other].index == index
                    });
                    match same_symbol {
                        Some(at) => {
                            if visible(pin) && !visible(entry[at]) {
                                entry[at] = pin;
                            }
                        }
                        None => entry.push(pin),
                    }
                }
            }
            for id in self.screen_items_in_order(screen) {
                let line = &graph.table.items[id];
                if matches!(line.ty, ItemType::Wire | ItemType::Bus) {
                    map.entry(line.start).push(id);
                    map.entry(line.end).push(id);
                }
            }
            for (point, items) in map.iter() {
                if items.len() >= 4 {
                    let message = format!("Four items connected at {}, {}", point.x, point.y);
                    let item = ErcItem::new(ErcCode::FourWayJunction)
                        .items(Some(graph.item_ref(items[0])), Some(graph.item_ref(items[1])))
                        .message(message)
                        .sheet_specific(sheet);
                    markers.push((item, point, screen));
                }
            }
        }
        for (item, position, screen) in markers {
            self.add_marker(item, position, screen);
        }
    }

    /// `ERC_TESTER::TestNoConnectPins`.
    pub(super) fn test_no_connect_pins(&mut self) {
        let graph = &self.netlist.graph;
        let design = self.netlist.design;
        let kind = |id: ItemId| graph.table.items[id].pin.as_ref().map(|p| p.electrical);
        let mut markers = Vec::new();
        for &sheet in &self.netlist.loaded.hierarchy {
            let screen = design.sheets[sheet].screen;
            let mut map = PointMap::new();
            let pins_of = |index: usize| symbol_pins(&graph.table, design, screen, index, design.symbol(screen, index), sheet);
            for index in self.screen_symbols(screen) {
                for pin in pins_of(index) {
                    if kind(pin) == Some(PinType::Nc) {
                        map.entry(graph.table.items[pin].start).push(pin);
                    }
                }
            }
            let mut seen_symbols = Vec::new();
            for id in self.screen_items_in_order(screen) {
                let item = &graph.table.items[id];
                match item.ty {
                    ItemType::Pin => {
                        if seen_symbols.contains(&item.index) {
                            continue;
                        }
                        seen_symbols.push(item.index);
                        for pin in pins_of(item.index) {
                            if kind(pin) != Some(PinType::Nc)
                                && let Some(entry) = map.get_mut(graph.table.items[pin].start)
                            {
                                entry.push(pin);
                            }
                        }
                    }
                    ItemType::NoConnect | ItemType::Notes => {}
                    _ => {
                        for point in item.connection_points() {
                            if let Some(entry) = map.get_mut(point) {
                                entry.push(id);
                            }
                        }
                    }
                }
            }
            for (point, items) in map.iter() {
                if items.len() > 1 && !items.iter().all(|&id| kind(id) == Some(PinType::Nc)) {
                    let item = ErcItem::new(ErcCode::NoconnectConnected)
                        .items(Some(graph.item_ref(items[0])), Some(graph.item_ref(items[1])))
                        .message("Pin with 'no connection' type is connected".to_string())
                        .sheet_specific(sheet);
                    markers.push((item, point, screen));
                }
            }
        }
        for (item, position, screen) in markers {
            self.add_marker(item, position, screen);
        }
    }
}

/// The R-tree query `Overlapping( SCH_LINE_T, aPoint )`: the point lies in the line's bounding box, which
/// `SCH_LINE::GetBoundingBox` widens by half the pen width.
fn bounding_box_holds(start: V2, end: V2, pen_width: i32, point: V2) -> bool {
    let half = pen_width / 2;
    let (min_x, max_x) = (start.x.min(end.x) - half, start.x.max(end.x) + half);
    let (min_y, max_y) = (start.y.min(end.y) - half, start.y.max(end.y) + half);
    (min_x..=max_x).contains(&point.x) && (min_y..=max_y).contains(&point.y)
}
