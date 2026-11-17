// Port of KiCad 10.0.8 eeschema/sch_screen.cpp (TestDanglingEnds) with the UpdateDanglingState of eeschema/sch_line.cpp,
// sch_bus_entry.cpp (SCH_BUS_WIRE_ENTRY) and sch_label.cpp (SCH_LABEL_BASE, also for sheet pins), and the
// m_connected_bus_item part of CONNECTION_GRAPH::updateItemConnectivity in eeschema/connection_graph.cpp.

use crate::geom::V2;
use crate::sch::screen::SchItem;

use super::graph::ConnectionGraph;
use super::items::{ItemId, ItemType, is_point_on_segment, symbol_pins, test_segment_hit};

/// `DANGLING_END_T`, in its order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum End {
    Wire,
    Bus,
    Junction,
    Pin,
    Label,
    WireEntry,
    SheetLabel,
    NoConnect,
}

/// The dangling flags that `LoadSchematic` leaves on every item: each screen keeps the state of the last sheet path
/// in the load order that shows it. Indexed by item id; a label or a sheet pin keeps its flag in `start`.
pub struct Dangling {
    pub start: Vec<bool>,
    pub end: Vec<bool>,
    /// `SCH_BUS_WIRE_ENTRY::m_connected_bus_item`.
    pub connected_bus_item: Vec<Option<ItemId>>,
}

impl ConnectionGraph<'_> {
    pub fn dangling(&self) -> Dangling {
        let count = self.table.items.len();
        let mut state = Dangling { start: vec![true; count], end: vec![true; count], connected_bus_item: vec![None; count] };
        let screens = self.design.schematic.screens.len();
        for screen in 0..screens {
            let Some(sheet) = (0..self.design.sheets.len()).rev().find(|&s| self.design.sheets[s].screen == screen) else { continue };
            self.screen_dangling(sheet, &mut state);
            self.connected_bus_items(screen, &mut state);
        }
        state
    }

    fn screen_dangling(&self, sheet: usize, state: &mut Dangling) {
        let screen_index = self.design.sheets[sheet].screen;
        let screen = self.design.screen(screen_index);
        let mut order: Vec<usize> = (0..screen.items.len()).collect();
        order.sort_by_key(|&i| screen.items[i].type_rank());
        let mut ends: Vec<(End, ItemId, V2)> = Vec::new();
        let mut updated: Vec<ItemId> = Vec::new();
        for index in order {
            let Some(first) = self.table.first[screen_index][index] else { continue };
            let item = &self.table.items[first];
            match &screen.items[index] {
                SchItem::Line(_) => {
                    let ty = match item.ty {
                        ItemType::Wire => End::Wire,
                        ItemType::Bus => End::Bus,
                        _ => continue,
                    };
                    ends.push((ty, first, item.start));
                    ends.push((ty, first, item.end));
                    updated.push(first);
                }
                SchItem::Label(_) => {
                    ends.push((End::Label, first, item.start));
                    updated.push(first);
                }
                SchItem::Sheet(sheet_item) => {
                    for id in first..first + sheet_item.pins.len() {
                        ends.push((End::SheetLabel, id, self.table.items[id].start));
                        updated.push(id);
                    }
                }
                SchItem::Symbol(symbol) => {
                    for pin in symbol_pins(&self.table, self.design, screen_index, index, symbol, sheet) {
                        ends.push((End::Pin, pin, self.table.items[pin].start));
                    }
                }
                SchItem::Junction(_) => ends.push((End::Junction, first, item.start)),
                SchItem::NoConnect(_) => ends.push((End::NoConnect, first, item.start)),
                SchItem::BusEntry(_) => {
                    ends.push((End::WireEntry, first, item.start));
                    ends.push((End::WireEntry, first, item.end));
                    updated.push(first);
                }
                _ => {}
            }
        }
        let mut by_pos = ends.clone();
        crate::sch::std_sort::sort_by(&mut by_pos, |a, b| if a.2.y != b.2.y { a.2.y < b.2.y } else { a.2.x < b.2.x });
        ends.sort_by_key(|&(ty, _, _)| ty);
        let at = |point: V2| {
            let start = by_pos.partition_point(|&(_, _, p)| (p.y, p.x) < (point.y, point.x));
            by_pos[start..].iter().take_while(move |&&(_, _, p)| p == point)
        };
        for id in updated {
            let item = &self.table.items[id];
            match item.ty {
                ItemType::Wire | ItemType::Bus => {
                    let wire = item.ty == ItemType::Wire;
                    let attaches = |&&(ty, other, _): &&(End, ItemId, V2)| {
                        other != id
                            && if wire { ty != End::Bus } else { ty != End::Wire && ty != End::Pin }
                    };
                    state.start[id] = !at(item.start).any(|e| attaches(&e));
                    state.end[id] = !at(item.end).any(|e| attaches(&e));
                }
                ItemType::BusWireEntry => {
                    let (mut has_wire, mut has_bus) = ([false; 2], [false; 2]);
                    let mut i = 0;
                    while i < ends.len() {
                        let (ty, other, point) = ends[i];
                        if other != id {
                            match ty {
                                End::Wire if item.start == point => has_wire[0] = true,
                                End::Wire if item.end == point => has_wire[1] = true,
                                End::Bus => {
                                    i += 1;
                                    let next = ends[i].2;
                                    if is_point_on_segment(point, next, item.start) {
                                        has_bus[0] = true;
                                    } else if is_point_on_segment(point, next, item.end) {
                                        has_bus[1] = true;
                                    }
                                }
                                _ => {}
                            }
                        }
                        i += 1;
                    }
                    let (start, end) = if (has_wire[0] && has_bus[1]) || (has_wire[1] && has_bus[0]) {
                        (false, false)
                    } else if has_wire[0] || has_bus[0] {
                        (false, true)
                    } else if has_wire[1] || has_bus[1] {
                        (true, false)
                    } else {
                        (true, true)
                    };
                    state.start[id] = start;
                    state.end[id] = end;
                }
                _ => {
                    let mut dangling = true;
                    let mut pin_or_no_connect = false;
                    for &(ty, other, _) in at(item.start) {
                        if other == id {
                            continue;
                        }
                        match ty {
                            End::Pin | End::NoConnect => {
                                pin_or_no_connect = true;
                                dangling = false;
                            }
                            End::Label | End::SheetLabel => dangling = false,
                            _ => {}
                        }
                        if pin_or_no_connect {
                            break;
                        }
                    }
                    if !pin_or_no_connect {
                        let hits = |wanted: End| {
                            ends.chunks(2).filter(|pair| pair[0].0 == wanted).any(|pair| test_segment_hit(item.start, pair[0].2, pair[1].2, 1))
                        };
                        if hits(End::Bus) || hits(End::Wire) {
                            dangling = false;
                        }
                    }
                    state.start[id] = dangling;
                }
            }
        }
    }

    /// The bus line that each bus wire entry of a screen connects to, as the connection points of the entry leave it.
    fn connected_bus_items(&self, screen: usize, state: &mut Dangling) {
        let entries: Vec<ItemId> = (0..self.table.items.len())
            .filter(|&id| self.table.items[id].screen == screen && self.table.items[id].ty == ItemType::BusWireEntry)
            .collect();
        for entry in entries {
            let item = &self.table.items[entry];
            let mut points = vec![item.start, item.end];
            points.sort();
            points.dedup();
            let mut connected = None;
            for point in points {
                let others: Vec<ItemId> = (0..self.table.items.len())
                    .filter(|&other| {
                        let o = &self.table.items[other];
                        other != entry && o.screen == screen && o.ty != ItemType::Notes && o.connection_points().contains(&point)
                    })
                    .collect();
                let bus_line = self.get_bus(screen, point);
                if others.is_empty() && bus_line.is_some() {
                    connected = bus_line;
                }
                if let Some(&bus) = others.iter().filter(|&&o| self.table.items[o].ty == ItemType::Bus).last() {
                    connected = Some(bus);
                }
                if connected.is_none() {
                    connected = bus_line;
                }
            }
            state.connected_bus_item[entry] = connected;
        }
    }
}
