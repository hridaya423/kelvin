// Port of KiCad 10.0.8 eeschema/connection_graph.cpp: CONNECTION_SUBGRAPH, Recalculate, updateItemConnectivity,
// buildItemSubGraphs, resolveAllDrivers, collectAllDriverValues, generateGlobalPowerPinSubGraphs and
// generateBusAliasMembers.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use crate::geom::V2;
use crate::sch::label::{LabelKind, LabelShape};
use crate::sch::lib_symbol::PinType;
use crate::sch::screen::SchItem;

use super::connection::{ConnId, ConnectionType, Connections, DriverKind, escape_net_name};
use super::design::Design;
use super::items::{GraphItem, ItemId, ItemTable, ItemType, default_net_name, is_point_on_segment, symbol_pins, test_segment_hit};

pub type SgId = usize;

/// `DANGLING_END_T`, in its order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum EndType {
    Wire,
    Bus,
    Junction,
    Pin,
    Label,
    WireEntry,
    SheetLabel,
    NoConnect,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Priority {
    Invalid = -1,
    None = 0,
    Pin,
    SheetPin,
    HierLabel,
    LocalLabel,
    LocalPowerPin,
    GlobalPowerPin,
    Global,
}

/// A `CONNECTION_SUBGRAPH`.
#[derive(Debug, Clone, Default)]
pub struct Subgraph {
    pub dirty: bool,
    pub absorbed: bool,
    pub is_bus_member: bool,
    pub absorbed_by: Option<SgId>,
    pub absorbed_subgraphs: BTreeSet<SgId>,
    pub code: i64,
    pub multiple_drivers: bool,
    pub strong_driver: bool,
    pub local_driver: bool,
    pub bus_entry: Option<ItemId>,
    pub drivers: BTreeSet<ItemId>,
    pub bus_neighbors: Vec<(ConnId, Vec<SgId>)>,
    pub bus_parents: Vec<(ConnId, Vec<SgId>)>,
    pub hier_pins: BTreeSet<ItemId>,
    pub hier_ports: BTreeSet<ItemId>,
    pub hier_parent: Option<SgId>,
    pub hier_children: Vec<SgId>,
    pub driver: Option<ItemId>,
    pub items: BTreeSet<ItemId>,
    pub no_connect: Option<ItemId>,
    pub sheet: usize,
    pub driver_connection: Option<ConnId>,
    pub name_cache: HashMap<ItemId, String>,
}

pub fn insert_unique<T: PartialEq>(list: &mut Vec<T>, value: T) {
    if !list.contains(&value) {
        list.push(value);
    }
}

pub fn map_entry<K: PartialEq + Copy, V: Default>(map: &mut Vec<(K, V)>, key: K) -> &mut V {
    let at = match map.iter().position(|(k, _)| *k == key) {
        Some(at) => at,
        None => {
            map.push((key, V::default()));
            map.len() - 1
        }
    };
    &mut map[at].1
}

/// The `CONNECTION_GRAPH` after `Recalculate`.
pub struct ConnectionGraph<'a> {
    pub design: &'a Design<'a>,
    pub table: ItemTable,
    pub conns: Connections,
    pub subgraphs: Vec<Subgraph>,
    pub driver_subgraphs: Vec<SgId>,
    item_conns: Vec<Vec<(usize, ConnId)>>,
    connected: HashMap<(ItemId, usize), Vec<ItemId>>,
    candidate: Vec<bool>,
    m_items: Vec<ItemId>,
    pub(super) sheet_to_subgraphs: HashMap<usize, Vec<SgId>>,
    global_power_pins: Vec<(usize, ItemId)>,
    net_name_to_code: HashMap<String, i32>,
    pub(super) bus_name_to_code: HashMap<String, i32>,
    global_label_cache: HashMap<String, Vec<SgId>>,
    local_label_cache: BTreeMap<(usize, String), Vec<SgId>>,
    pub(super) net_name_to_subgraphs: HashMap<String, Vec<SgId>>,
    item_to_subgraph: HashMap<ItemId, Vec<SgId>>,
    /// `m_net_code_to_subgraphs_map`, in insertion order.
    pub net_map: Vec<((String, i32), Vec<SgId>)>,
    net_map_index: HashMap<(String, i32), usize>,
    last_net_code: i32,
    pub(super) last_bus_code: i32,
    last_subgraph_code: i64,
}

impl<'a> ConnectionGraph<'a> {
    /// `CONNECTION_GRAPH::Recalculate( aSheetList, true )` over the design's sheets in their order.
    pub fn recalculate(design: &'a Design<'a>, table: ItemTable, aliases: HashMap<String, Vec<String>>) -> ConnectionGraph<'a> {
        let item_count = table.items.len();
        let sheet_paths = (0..design.sheets.len()).map(|s| design.path_human_readable(s, false, true)).collect();
        let mut graph = ConnectionGraph {
            design,
            table,
            conns: Connections { list: Vec::new(), sheet_paths, aliases },
            subgraphs: Vec::new(),
            driver_subgraphs: Vec::new(),
            item_conns: vec![Vec::new(); item_count],
            connected: HashMap::new(),
            candidate: vec![false; item_count],
            m_items: Vec::new(),
            sheet_to_subgraphs: HashMap::new(),
            global_power_pins: Vec::new(),
            net_name_to_code: HashMap::new(),
            bus_name_to_code: HashMap::new(),
            global_label_cache: HashMap::new(),
            local_label_cache: BTreeMap::new(),
            net_name_to_subgraphs: HashMap::new(),
            item_to_subgraph: HashMap::new(),
            net_map: Vec::new(),
            net_map_index: HashMap::new(),
            last_net_code: 1,
            last_bus_code: 1,
            last_subgraph_code: 1,
        };
        graph.mark_bus_junctions();
        for sheet in 0..design.sheets.len() {
            let entries = graph.sheet_items(sheet);
            graph.update_item_connectivity(sheet, &entries);
            graph.test_dangling_ends(sheet);
        }
        graph.build_connection_graph();
        graph
    }

    pub fn item(&self, id: ItemId) -> &GraphItem {
        &self.table.items[id]
    }

    /// A junction on a bus takes the bus junction layer in the first connectivity pass of a load, before the pass
    /// whose result is used.
    fn mark_bus_junctions(&mut self) {
        let junctions: Vec<ItemId> = (0..self.table.items.len()).filter(|&id| self.table.items[id].ty == ItemType::Junction).collect();
        for id in junctions {
            let item = &self.table.items[id];
            let bus = self.get_bus(item.screen, item.start).is_some();
            self.table.items[id].bus_junction = bus;
        }
    }

    /// The items of a sheet's screen in `Items()` order: by type, then file order.
    fn sheet_items(&self, sheet: usize) -> Vec<usize> {
        let screen = self.design.sheet_screen(sheet);
        let mut order: Vec<usize> = (0..screen.items.len()).collect();
        order.sort_by_key(|&i| screen.items[i].type_rank());
        order
            .into_iter()
            .filter(|&i| match &screen.items[i] {
                SchItem::Line(_) => {
                    let id = self.table.first[self.design.sheets[sheet].screen][i];
                    id.is_some_and(|id| matches!(self.table.items[id].ty, ItemType::Wire | ItemType::Bus))
                }
                SchItem::BusEntry(_) | SchItem::Junction(_) | SchItem::NoConnect(_) | SchItem::Label(_) => true,
                SchItem::Sheet(_) | SchItem::Symbol(_) => true,
                _ => false,
            })
            .collect()
    }

    pub fn connection(&self, item: ItemId, sheet: usize) -> Option<ConnId> {
        self.item_conns[item].iter().find(|(s, _)| *s == sheet).map(|(_, c)| *c)
    }

    fn connectable(&self, item: ItemId) -> bool {
        self.table.items[item].ty != ItemType::Notes
    }

    /// `SCH_ITEM::InitializeConnection`.
    fn initialize_connection(&mut self, item: ItemId, sheet: usize) -> ConnId {
        let conn = match self.connection(item, sheet) {
            Some(conn) => {
                self.conns.reset(conn);
                conn
            }
            None => {
                let conn = self.conns.create(Some(item), sheet);
                self.item_conns[item].push((sheet, conn));
                conn
            }
        };
        self.conns.set_sheet(conn, sheet);
        conn
    }

    pub(super) fn get_or_init_connection(&mut self, item: ItemId, sheet: usize) -> Option<ConnId> {
        if !self.connectable(item) {
            return None;
        }
        Some(match self.connection(item, sheet) {
            Some(conn) => conn,
            None => self.initialize_connection(item, sheet),
        })
    }

    fn clear_connected_items(&mut self, item: ItemId, sheet: usize) {
        if let Some(list) = self.connected.get_mut(&(item, sheet)) {
            list.clear();
        }
    }

    fn add_connection_to(&mut self, item: ItemId, sheet: usize, other: ItemId) {
        let list = self.connected.entry((item, sheet)).or_default();
        if let Err(at) = list.binary_search(&other) {
            list.insert(at, other);
        }
    }

    pub(super) fn connected_items(&self, item: ItemId, sheet: usize) -> Vec<ItemId> {
        self.connected.get(&(item, sheet)).cloned().unwrap_or_default()
    }

    fn screen_item_ids(&self, screen: usize) -> impl Iterator<Item = ItemId> + '_ {
        self.table.items.iter().enumerate().filter(move |(_, item)| item.screen == screen).map(|(id, _)| id)
    }

    /// `SCH_SCREEN::GetBus( aPosition )`: the first bus line that the point hits, with an accuracy of one unit.
    pub(super) fn get_bus(&self, screen: usize, point: V2) -> Option<ItemId> {
        self.screen_item_ids(screen).find(|&id| {
            let item = &self.table.items[id];
            item.ty == ItemType::Bus && item.line_hit_test(point, 1)
        })
    }

    /// `SCH_SCREEN::GetBusesAndWires( aPosition, true )`.
    fn buses_and_wires_through(&self, screen: usize, point: V2) -> Vec<ItemId> {
        self.screen_item_ids(screen)
            .filter(|&id| {
                let item = &self.table.items[id];
                matches!(item.ty, ItemType::Wire | ItemType::Bus)
                    && !item.is_end_point(point)
                    && is_point_on_segment(item.start, item.end, point)
            })
            .collect()
    }

    fn driver_kind(&self, item: Option<ItemId>) -> DriverKind {
        let Some(item) = item else { return DriverKind::Other };
        let item = &self.table.items[item];
        match item.ty {
            ItemType::Label(LabelKind::Global) => DriverKind::GlobalLabel,
            ItemType::Pin => DriverKind::Pin { local_power: item.pin.as_ref().is_some_and(|p| p.is_local_power()) },
            _ => DriverKind::Other,
        }
    }

    pub(super) fn set_driver(&mut self, conn: ConnId, driver: Option<ItemId>) {
        let kind = self.driver_kind(driver);
        self.conns.set_driver(conn, driver, kind);
    }

    /// `CONNECTION_GRAPH::updateItemConnectivity`.
    fn update_item_connectivity(&mut self, sheet: usize, entries: &[usize]) {
        let screen_index = self.design.sheets[sheet].screen;
        let screen = self.design.screen(screen_index);
        let mut connection_map: BTreeMap<V2, Vec<ItemId>> = BTreeMap::new();
        for &index in entries {
            match &screen.items[index] {
                SchItem::Sheet(sheet_item) => {
                    let Some(first) = self.table.first[screen_index][index] else { continue };
                    for id in first..first + sheet_item.pins.len() {
                        self.initialize_connection(id, sheet);
                        self.clear_connected_items(id, sheet);
                        connection_map.entry(self.table.items[id].start).or_default().push(id);
                        self.m_items.push(id);
                    }
                }
                SchItem::Symbol(symbol) => self.update_symbol_connectivity(sheet, screen_index, index, symbol, &mut connection_map),
                _ => {
                    let Some(id) = self.table.first[screen_index][index] else { continue };
                    self.update_generic_item_connectivity(sheet, id, &mut connection_map);
                    let item = self.table.items[id].clone();
                    if item.is_label() {
                        let point = item.start;
                        let overlapping: Vec<ItemId> = self
                            .screen_item_ids(screen_index)
                            .filter(|&other| {
                                let o = &self.table.items[other];
                                matches!(o.ty, ItemType::Wire | ItemType::Bus | ItemType::Notes) && o.line_hit_test(point, -1)
                            })
                            .collect();
                        if overlapping.len() >= 2 {
                            connection_map.entry(point).or_default().extend(overlapping);
                        }
                    }
                    if item.ty == ItemType::Junction {
                        let wires = self.buses_and_wires_through(screen_index, item.start);
                        connection_map.entry(item.start).or_default().extend(wires);
                    }
                }
            }
        }
        for (point, mut connection_vec) in connection_map {
            connection_vec.sort_unstable();
            connection_vec.dedup();
            let bus_line = self.get_bus(screen_index, point);
            for &connected_item in &connection_vec {
                let ty = self.table.items[connected_item].ty;
                if ty == ItemType::Junction {
                    self.table.items[connected_item].bus_junction = bus_line.is_some();
                }
                for &test_item in &connection_vec {
                    if test_item == connected_item {
                        continue;
                    }
                    let test_is_bus = self.table.items[test_item].ty == ItemType::Bus;
                    let connected_is_bus = self.table.items[connected_item].ty == ItemType::Bus;
                    let bus_connection_ok = if ty == ItemType::BusWireEntry {
                        bus_line.is_none() || test_is_bus
                    } else if self.table.items[test_item].ty == ItemType::BusWireEntry {
                        bus_line.is_none() || connected_is_bus
                    } else {
                        true
                    };
                    let a = &self.table.items[connected_item];
                    let b = &self.table.items[test_item];
                    if a.connection_propagates_to(b) && b.connection_propagates_to(a) && bus_connection_ok {
                        self.add_connection_to(connected_item, sheet, test_item);
                    }
                }
            }
        }
    }

    /// `SCH_SCREEN::TestDanglingEnds( &aSheet )`, for the connections that `SCH_LABEL_BASE::UpdateDanglingState` adds
    /// for labels and sheet pins.
    fn test_dangling_ends(&mut self, sheet: usize) {
        let screen_index = self.design.sheets[sheet].screen;
        let screen = self.design.screen(screen_index);
        let mut order: Vec<usize> = (0..screen.items.len()).collect();
        order.sort_by_key(|&i| screen.items[i].type_rank());
        let mut ends: Vec<(EndType, Option<ItemId>, V2)> = Vec::new();
        let mut labels: Vec<ItemId> = Vec::new();
        for index in order {
            let Some(first) = self.table.first[screen_index][index] else { continue };
            match &screen.items[index] {
                SchItem::Line(_) => {
                    let item = &self.table.items[first];
                    let ty = match item.ty {
                        ItemType::Wire => EndType::Wire,
                        ItemType::Bus => EndType::Bus,
                        _ => continue,
                    };
                    ends.push((ty, Some(first), item.start));
                    ends.push((ty, Some(first), item.end));
                }
                SchItem::Label(_) => {
                    ends.push((EndType::Label, Some(first), self.table.items[first].start));
                    labels.push(first);
                }
                SchItem::Sheet(sheet_item) => {
                    for id in first..first + sheet_item.pins.len() {
                        ends.push((EndType::SheetLabel, Some(id), self.table.items[id].start));
                        labels.push(id);
                    }
                }
                SchItem::Symbol(symbol) => {
                    for pin in symbol_pins(&self.table, self.design, screen_index, index, symbol, sheet) {
                        ends.push((EndType::Pin, None, self.table.items[pin].start));
                    }
                }
                SchItem::Junction(_) => ends.push((EndType::Junction, None, self.table.items[first].start)),
                SchItem::NoConnect(_) => ends.push((EndType::NoConnect, Some(first), self.table.items[first].start)),
                SchItem::BusEntry(_) => {
                    let item = &self.table.items[first];
                    ends.push((EndType::WireEntry, None, item.start));
                    ends.push((EndType::WireEntry, None, item.end));
                }
                _ => {}
            }
        }
        let mut by_pos = ends.clone();
        by_pos.sort_by_key(|&(_, _, p)| (p.y, p.x));
        ends.sort_by_key(|&(ty, _, _)| ty);
        for label in labels {
            let position = self.table.items[label].start;
            let mut pin_or_no_connect = false;
            let start = by_pos.partition_point(|&(_, _, p)| (p.y, p.x) < (position.y, position.x));
            for &(ty, item, _) in by_pos[start..].iter().take_while(|&&(_, _, p)| p == position) {
                if item == Some(label) {
                    continue;
                }
                match ty {
                    EndType::Pin => pin_or_no_connect = true,
                    EndType::NoConnect | EndType::Label | EndType::SheetLabel => {
                        pin_or_no_connect = ty == EndType::NoConnect;
                        self.add_connection_to(label, sheet, item.expect("a label end names its item"));
                    }
                    _ => {}
                }
                if pin_or_no_connect {
                    break;
                }
            }
            if pin_or_no_connect {
                continue;
            }
            for wanted in [EndType::Bus, EndType::Wire] {
                let segment = ends
                    .chunks(2)
                    .filter(|pair| pair[0].0 == wanted)
                    .find(|pair| test_segment_hit(position, pair[0].2, pair[1].2, 1))
                    .and_then(|pair| pair[0].1);
                if let Some(line) = segment {
                    self.add_connection_to(label, sheet, line);
                    self.add_connection_to(line, sheet, label);
                    break;
                }
            }
        }
    }

    /// `CONNECTION_GRAPH::updateSymbolConnectivity`.
    fn update_symbol_connectivity(
        &mut self,
        sheet: usize,
        screen: usize,
        index: usize,
        symbol: &crate::sch::symbol::Symbol,
        connection_map: &mut BTreeMap<V2, Vec<ItemId>>,
    ) {
        let pins = symbol_pins(&self.table, self.design, screen, index, symbol, sheet);
        let mut pin_number_map: BTreeMap<String, Vec<ItemId>> = BTreeMap::new();
        for &pin in &pins {
            self.m_items.push(pin);
            let conn = self.initialize_connection(pin, sheet);
            self.update_pin(sheet, pin, conn);
            connection_map.entry(self.table.items[pin].start).or_default().push(pin);
            let number = self.table.items[pin].pin.as_ref().expect("a pin item has pin data").number.clone();
            pin_number_map.entry(number).or_default().push(pin);
        }
        let link = |graph: &mut ConnectionGraph, group: &[ItemId]| {
            for i in 0..group.len() {
                for j in i + 1..group.len() {
                    graph.add_connection_to(group[i], sheet, group[j]);
                    graph.add_connection_to(group[j], sheet, group[i]);
                }
            }
        };
        let Some(lib) = self.design.lib_symbol(screen, symbol) else { return };
        if lib.duplicate_pin_numbers_are_jumpers {
            for group in pin_number_map.values() {
                link(self, group);
            }
        }
        let first = self.table.first[screen][index];
        for group in &lib.jumper_pin_groups {
            let mut members: Vec<ItemId> = Vec::new();
            for number in group {
                let all = first.map(|f| f..f + symbol.pins.len()).into_iter().flatten();
                let mut found = all.clone().find(|&id| self.table.items[id].pin.as_ref().is_some_and(|p| &p.number == number));
                if found.is_none() {
                    found = pins.iter().copied().find(|&id| {
                        self.table.items[id].pin.as_ref().is_some_and(|p| p.stacked_numbers().contains(number))
                    });
                }
                if let Some(found) = found {
                    insert_unique(&mut members, found);
                }
            }
            link(self, &members);
        }
    }

    fn update_pin(&mut self, sheet: usize, pin: ItemId, conn: ConnId) {
        self.conns.set_type(conn, ConnectionType::Net);
        let name = default_net_name(&self.table, self.design, pin, sheet, false);
        self.clear_connected_items(pin, sheet);
        if self.table.items[pin].pin.as_ref().is_some_and(|p| p.is_global_power()) {
            self.conns.set_name(conn, &name);
            self.global_power_pins.push((sheet, pin));
        }
    }

    /// `CONNECTION_GRAPH::updateGenericItemConnectivity`.
    fn update_generic_item_connectivity(&mut self, sheet: usize, item: ItemId, connection_map: &mut BTreeMap<V2, Vec<ItemId>>) {
        let points = self.table.items[item].connection_points();
        self.clear_connected_items(item, sheet);
        self.m_items.push(item);
        let conn = self.initialize_connection(item, sheet);
        match self.table.items[item].ty {
            ItemType::Wire => self.conns.set_type(conn, ConnectionType::Net),
            ItemType::Bus => self.conns.set_type(conn, ConnectionType::Bus),
            ItemType::BusWireEntry => self.conns.set_type(conn, ConnectionType::Net),
            _ => {}
        }
        for point in points {
            connection_map.entry(point).or_default().push(item);
        }
    }

    /// `CONNECTION_GRAPH::buildItemSubGraphs`.
    fn build_item_subgraphs(&mut self) {
        let items = self.m_items.clone();
        for item in items {
            let mut ordered = self.item_conns[item].clone();
            ordered.sort_by_key(|(sheet, _)| *sheet);
            for (sheet, conn) in ordered {
                if self.conns.get(conn).subgraph_code != 0 {
                    continue;
                }
                let sg = self.subgraphs.len();
                let mut subgraph = Subgraph { code: self.last_subgraph_code, sheet, ..Subgraph::default() };
                self.last_subgraph_code += 1;
                self.subgraphs.push(std::mem::take(&mut subgraph));
                self.add_item(sg, item);
                self.conns.list[conn].subgraph_code = self.subgraphs[sg].code;
                self.item_to_subgraph.entry(item).or_default().push(sg);
                let mut memberlist: Vec<ItemId> = Vec::new();
                for connected in self.connected_items(item, sheet) {
                    if self.get_items(connected, sheet) {
                        memberlist.push(connected);
                    }
                }
                let mut i = 0;
                while i < memberlist.len() {
                    let connected_item = memberlist[i];
                    i += 1;
                    if self.table.items[connected_item].ty == ItemType::NoConnect {
                        self.subgraphs[sg].no_connect = Some(connected_item);
                    }
                    let Some(connected_conn) = self.connection(connected_item, sheet) else { continue };
                    if self.conns.get(connected_conn).subgraph_code == 0 {
                        self.conns.list[connected_conn].subgraph_code = self.subgraphs[sg].code;
                        self.item_to_subgraph.entry(connected_item).or_default().push(sg);
                        self.add_item(sg, connected_item);
                        for citem in self.connected_items(connected_item, sheet) {
                            if self.candidate[citem] {
                                continue;
                            }
                            if self.get_items(citem, sheet) {
                                memberlist.push(citem);
                            }
                        }
                    }
                }
                for connected_item in memberlist {
                    self.candidate[connected_item] = false;
                }
                self.subgraphs[sg].dirty = true;
            }
        }
    }

    /// The `get_items` filter of `buildItemSubGraphs`.
    fn get_items(&mut self, item: ItemId, sheet: usize) -> bool {
        let conn = self.get_or_init_connection(item, sheet);
        let unique = !self.candidate[item];
        if let Some(conn) = conn
            && self.conns.get(conn).subgraph_code == 0
        {
            self.candidate[item] = true;
        }
        unique && conn.is_some_and(|conn| self.conns.get(conn).subgraph_code == 0)
    }

    /// `CONNECTION_SUBGRAPH::AddItem`.
    pub(super) fn add_item(&mut self, sg: SgId, item: ItemId) {
        let subgraph = &mut self.subgraphs[sg];
        subgraph.items.insert(item);
        if self.table.items[item].is_driver() {
            subgraph.drivers.insert(item);
        }
        match self.table.items[item].ty {
            ItemType::SheetPin => {
                subgraph.hier_pins.insert(item);
            }
            ItemType::Label(LabelKind::Hierarchical) => {
                subgraph.hier_ports.insert(item);
            }
            _ => {}
        }
    }

    /// `CONNECTION_SUBGRAPH::GetDriverPriority`.
    pub fn driver_priority(&self, driver: Option<ItemId>) -> Priority {
        let Some(driver) = driver else { return Priority::None };
        let item = &self.table.items[driver];
        match item.ty {
            ItemType::SheetPin => Priority::SheetPin,
            ItemType::Label(LabelKind::Hierarchical) => Priority::HierLabel,
            ItemType::Label(LabelKind::Local) => Priority::LocalLabel,
            ItemType::Label(LabelKind::Global) => Priority::Global,
            ItemType::Pin => {
                let pin = item.pin.as_ref().expect("a pin item has pin data");
                let symbol = self.design.symbol(item.screen, item.index);
                let lib_ref = self
                    .design
                    .lib_symbol(item.screen, symbol)
                    .and_then(|lib| lib.field(crate::sch::field::FieldId::Reference))
                    .map(|f| f.text.text.clone())
                    .unwrap_or_default();
                if pin.is_global_power() {
                    Priority::GlobalPowerPin
                } else if pin.is_local_power() {
                    Priority::LocalPowerPin
                } else if symbol.excluded_from_board || lib_ref.starts_with('#') {
                    Priority::None
                } else {
                    Priority::Pin
                }
            }
            _ => Priority::None,
        }
    }

    /// `CONNECTION_SUBGRAPH::driverName`.
    fn driver_name(&self, sg: SgId, item: ItemId) -> String {
        let subgraph = &self.subgraphs[sg];
        let g = &self.table.items[item];
        match g.ty {
            ItemType::Pin => default_net_name(&self.table, self.design, item, subgraph.sheet, subgraph.no_connect.is_some()),
            ItemType::Label(_) => escape_net_name(&self.design.field_shown_text(&g.text, subgraph.sheet)),
            ItemType::SheetPin => {
                let child = self.design.child_sheet(subgraph.sheet, (g.screen, g.index)).unwrap_or(subgraph.sheet);
                escape_net_name(&self.design.field_shown_text(&g.text, child))
            }
            _ => String::new(),
        }
    }

    /// `CONNECTION_SUBGRAPH::GetNameForDriver`.
    pub fn name_for_driver(&mut self, sg: SgId, item: ItemId) -> String {
        let g = &self.table.items[item];
        if g.is_label() && !g.text.contains("${") {
            return escape_net_name(&g.text);
        }
        if let Some(name) = self.subgraphs[sg].name_cache.get(&item) {
            return name.clone();
        }
        let name = self.driver_name(sg, item);
        self.subgraphs[sg].name_cache.insert(item, name.clone());
        name
    }

    /// `CONNECTION_SUBGRAPH::ResolveDrivers`.
    pub(super) fn resolve_drivers(&mut self, sg: SgId) -> bool {
        let mut highest = Priority::Invalid;
        let mut candidates: Vec<ItemId> = Vec::new();
        let mut strong_drivers: BTreeSet<ItemId> = BTreeSet::new();
        self.subgraphs[sg].driver = None;
        let drivers: Vec<ItemId> = self.subgraphs[sg].drivers.iter().copied().collect();
        for item in drivers {
            let priority = self.driver_priority(Some(item));
            if priority >= Priority::HierLabel {
                strong_drivers.insert(item);
            }
            if priority > highest {
                candidates.clear();
                candidates.push(item);
                highest = priority;
            } else if !candidates.is_empty() && priority == highest {
                candidates.push(item);
            }
        }
        if highest >= Priority::HierLabel {
            self.subgraphs[sg].strong_driver = true;
        }
        self.subgraphs[sg].local_driver = highest < Priority::GlobalPowerPin;
        if !candidates.is_empty() {
            if candidates.len() > 1 {
                for &c in &candidates {
                    self.name_for_driver(sg, c);
                }
            }
            let sheet = self.subgraphs[sg].sheet;
            candidates.sort_by(|&a, &b| less_to_ordering(|x, y| self.candidate_less(sg, sheet, x, y), a, b));
            self.subgraphs[sg].driver = candidates.first().copied();
        }
        if strong_drivers.len() > 1 {
            self.subgraphs[sg].multiple_drivers = true;
        }
        if self.subgraphs[sg].strong_driver {
            self.subgraphs[sg].drivers = strong_drivers;
        }
        if let Some(driver) = self.subgraphs[sg].driver {
            let sheet = self.subgraphs[sg].sheet;
            let conn = self.connection(driver, sheet).expect("a driver has a connection on its subgraph's sheet");
            self.subgraphs[sg].driver_connection = Some(conn);
            let name = self.name_for_driver(sg, driver);
            self.conns.configure_from_label(conn, &name);
            self.set_driver(conn, Some(driver));
        } else if !self.subgraphs[sg].is_bus_member {
            self.subgraphs[sg].driver_connection = None;
        }
        self.subgraphs[sg].driver.is_some()
    }

    /// `candidate_cmp` of `ResolveDrivers`. The names of all candidates are in the cache before the sort.
    fn candidate_less(&self, sg: SgId, sheet: usize, a: ItemId, b: ItemId) -> bool {
        let ac = self.connection(a, sheet).expect("a driver has a connection");
        let bc = self.connection(b, sheet).expect("a driver has a connection");
        if self.conns.is_bus(ac) && self.conns.is_bus(bc) {
            if self.conns.is_subset_of(bc, ac) && !self.conns.is_subset_of(ac, bc) {
                return true;
            }
            if !self.conns.is_subset_of(bc, ac) && self.conns.is_subset_of(ac, bc) {
                return false;
            }
        }
        let (ia, ib) = (&self.table.items[a], &self.table.items[b]);
        if ia.ty == ItemType::Pin && ib.ty == ItemType::Pin {
            let (pa, pb) = (ia.pin.as_ref().expect("pin data"), ib.pin.as_ref().expect("pin data"));
            let (a_global, b_global) = (pa.lib_parent_global_power(), pb.lib_parent_global_power());
            if a_global != b_global {
                return a_global;
            }
            let (a_local, b_local) = (pa.lib_parent_local_power(), pb.lib_parent_local_power());
            if a_local != b_local {
                return a_local;
            }
        }
        if ia.ty == ItemType::SheetPin && ib.ty == ItemType::SheetPin && ia.label_shape != ib.label_shape {
            if ia.label_shape == LabelShape::Output {
                return true;
            }
            if ib.label_shape == LabelShape::Output {
                return false;
            }
        }
        let name = |item: ItemId| -> String {
            let g = &self.table.items[item];
            if g.is_label() && !g.text.contains("${") {
                escape_net_name(&g.text)
            } else {
                self.subgraphs[sg].name_cache.get(&item).cloned().unwrap_or_else(|| self.driver_name(sg, item))
            }
        };
        let (a_name, b_name) = (name(a), name(b));
        let (a_low, b_low) = (a_name.contains("-Pad"), b_name.contains("-Pad"));
        if a_low != b_low {
            return !a_low;
        }
        wx_less(&a_name, &b_name)
    }

    /// `CONNECTION_GRAPH::resolveAllDrivers`.
    fn resolve_all_drivers(&mut self) {
        let dirty: Vec<SgId> = (0..self.subgraphs.len()).filter(|&sg| self.subgraphs[sg].dirty).collect();
        for sg in dirty {
            let items: Vec<ItemId> = self.subgraphs[sg].items.iter().copied().collect();
            for item in items {
                match self.table.items[item].ty {
                    ItemType::NoConnect => self.subgraphs[sg].no_connect = Some(item),
                    ItemType::BusWireEntry => self.subgraphs[sg].bus_entry = Some(item),
                    ItemType::Pin => {
                        if self.table.items[item].pin.as_ref().is_some_and(|p| p.electrical == PinType::Nc) {
                            self.subgraphs[sg].no_connect = Some(item);
                        }
                    }
                    _ => {}
                }
            }
            self.resolve_drivers(sg);
            self.subgraphs[sg].dirty = false;
        }
        self.driver_subgraphs = (0..self.subgraphs.len()).filter(|&sg| self.subgraphs[sg].driver.is_some()).collect();
    }

    /// `CONNECTION_GRAPH::collectAllDriverValues`.
    fn collect_all_driver_values(&mut self) {
        for sg in self.driver_subgraphs.clone() {
            let conn = self.subgraphs[sg].driver_connection.expect("a driven subgraph has a driver connection");
            let full_name = self.conns.name(conn, false).to_string();
            let name = self.conns.name(conn, true).to_string();
            self.net_name_to_subgraphs.entry(full_name.clone()).or_default().push(sg);
            if self.conns.kind(conn) == ConnectionType::Bus {
                let prefix_only = format!("{}[]", full_name.split('[').next().unwrap_or(""));
                self.net_name_to_subgraphs.entry(prefix_only).or_default().push(sg);
            }
            self.subgraphs[sg].dirty = true;
            if self.subgraphs[sg].strong_driver {
                let driver = self.subgraphs[sg].driver.expect("a driven subgraph has a driver");
                let sheet = self.subgraphs[sg].sheet;
                let item = &self.table.items[driver];
                match item.ty {
                    ItemType::Label(LabelKind::Local | LabelKind::Hierarchical) => {
                        self.local_label_cache.entry((sheet, name)).or_default().push(sg);
                    }
                    ItemType::Label(LabelKind::Global) => self.global_label_cache.entry(name).or_default().push(sg),
                    ItemType::Pin => {
                        let pin = item.pin.as_ref().expect("pin data");
                        if pin.is_global_power() {
                            self.global_label_cache.entry(name).or_default().push(sg);
                        } else if pin.is_local_power() {
                            self.local_label_cache.entry((sheet, name)).or_default().push(sg);
                        }
                    }
                    _ => {}
                }
            }
        }
    }

    /// `CONNECTION_GRAPH::generateGlobalPowerPinSubGraphs`.
    fn generate_global_power_pin_subgraphs(&mut self) {
        let mut pins = self.global_power_pins.clone();
        let key = |graph: &ConnectionGraph, (sheet, pin): (usize, ItemId)| {
            let item = &graph.table.items[pin];
            let symbol = graph.design.symbol(item.screen, item.index);
            let reference = graph.design.symbol_ref(item.screen, symbol, sheet, false);
            (graph.design.sheets[sheet].path.clone(), reference, item.pin.as_ref().expect("pin data").number.clone())
        };
        let mut keyed: Vec<_> = pins.drain(..).map(|p| (key(self, p), p)).collect();
        keyed.sort_by(|a, b| {
            let (pa, ra, na) = &a.0;
            let (pb, rb, nb) = &b.0;
            pa.cmp(pb).then_with(|| wx_cmp(ra, rb)).then_with(|| wx_cmp(na, nb))
        });
        let mut by_code: HashMap<i32, SgId> = HashMap::new();
        for (_, (sheet, pin)) in keyed {
            let pin_data = self.table.items[pin].pin.clone().expect("pin data");
            let lib_global = pin_data.lib_parent_global_power();
            if !self.connected_items(pin, sheet).is_empty() && !lib_global {
                continue;
            }
            let Some(conn) = self.get_or_init_connection(pin, sheet) else { continue };
            if self.conns.get(conn).subgraph_code > 0 {
                continue;
            }
            let name = if lib_global {
                let item = &self.table.items[pin];
                let symbol = self.design.symbol(item.screen, item.index);
                self.design.symbol_value(symbol, sheet)
            } else {
                pin_data.shown_name.clone()
            };
            self.conns.set_name(conn, &name);
            let code = self.assign_new_net_code(conn);
            self.conns.list[conn].net_code = code;
            let sg = match by_code.get(&code) {
                Some(&sg) => {
                    self.add_item(sg, pin);
                    sg
                }
                None => {
                    let sg = self.subgraphs.len();
                    self.subgraphs.push(Subgraph { code: self.last_subgraph_code, sheet, ..Subgraph::default() });
                    self.last_subgraph_code += 1;
                    self.add_item(sg, pin);
                    self.resolve_drivers(sg);
                    let net_name = self.subgraph_net_name(sg);
                    self.net_map_push((net_name, code), sg);
                    self.driver_subgraphs.push(sg);
                    by_code.insert(code, sg);
                    sg
                }
            };
            self.conns.list[conn].subgraph_code = self.subgraphs[sg].code;
        }
    }

    pub(super) fn net_map_push(&mut self, key: (String, i32), sg: SgId) {
        match self.net_map_index.get(&key) {
            Some(&at) => self.net_map[at].1.push(sg),
            None => {
                self.net_map_index.insert(key.clone(), self.net_map.len());
                self.net_map.push((key, vec![sg]));
            }
        }
    }

    pub(super) fn clear_net_map(&mut self) {
        self.net_map.clear();
        self.net_map_index.clear();
    }

    /// `CONNECTION_GRAPH::generateBusAliasMembers`.
    fn generate_bus_alias_members(&mut self) {
        let mut new_subgraphs = Vec::new();
        for sg in self.driver_subgraphs.clone() {
            for item in self.all_bus_labels(sg) {
                let sheet = self.subgraphs[sg].sheet;
                let dummy = self.conns.create(Some(item), sheet);
                let text = self.design.field_shown_text(&self.table.items[item].text, sheet);
                self.conns.configure_from_label(dummy, &text);
                for member in self.conns.members(dummy) {
                    if !self.conns.is_net(member) {
                        continue;
                    }
                    let name = self.conns.full_local_name(member);
                    let new_conn = self.conns.create(Some(item), sheet);
                    self.conns.set_name(new_conn, &name);
                    self.conns.set_type(new_conn, ConnectionType::Net);
                    let code = self.assign_new_net_code(new_conn);
                    let new_sg = self.subgraphs.len();
                    self.subgraphs.push(Subgraph {
                        driver_connection: Some(new_conn),
                        code: self.last_subgraph_code,
                        sheet,
                        is_bus_member: true,
                        strong_driver: true,
                        ..Subgraph::default()
                    });
                    self.last_subgraph_code += 1;
                    let net_name = self.subgraph_net_name(new_sg);
                    self.net_map_push((net_name, code), new_sg);
                    self.net_name_to_subgraphs.entry(name).or_default().push(new_sg);
                    new_subgraphs.push(new_sg);
                }
            }
        }
        self.driver_subgraphs.extend(new_subgraphs);
    }

    /// `CONNECTION_SUBGRAPH::GetAllBusLabels`.
    fn all_bus_labels(&self, sg: SgId) -> Vec<ItemId> {
        let sheet = self.subgraphs[sg].sheet;
        self.subgraphs[sg]
            .drivers
            .iter()
            .copied()
            .filter(|&item| {
                matches!(self.table.items[item].ty, ItemType::Label(LabelKind::Local | LabelKind::Global | LabelKind::Hierarchical))
                    && self.connection(item, sheet).is_some_and(|c| self.conns.is_bus(c))
            })
            .collect()
    }

    /// `CONNECTION_SUBGRAPH::GetNetName`.
    pub fn subgraph_net_name(&self, sg: SgId) -> String {
        let subgraph = &self.subgraphs[sg];
        let Some(driver) = subgraph.driver else { return String::new() };
        if subgraph.dirty {
            return String::new();
        }
        match self.connection(driver, subgraph.sheet) {
            Some(conn) => self.conns.name(conn, false).to_string(),
            None => String::new(),
        }
    }

    pub(super) fn get_or_create_net_code(&mut self, name: &str) -> i32 {
        if let Some(&code) = self.net_name_to_code.get(name) {
            return code;
        }
        let code = self.last_net_code;
        self.last_net_code += 1;
        self.net_name_to_code.insert(name.to_string(), code);
        code
    }

    pub(super) fn assign_new_net_code(&mut self, conn: ConnId) -> i32 {
        let name = self.conns.name(conn, false).to_string();
        let code = self.get_or_create_net_code(&name);
        self.conns.list[conn].net_code = code;
        code
    }

    pub(super) fn assign_net_codes_to_bus(&mut self, conn: ConnId) {
        let mut to_check = self.conns.members(conn);
        let mut i = 0;
        while i < to_check.len() {
            let member = to_check[i];
            i += 1;
            if self.conns.is_bus(member) {
                to_check.extend(self.conns.members(member));
                continue;
            }
            self.assign_new_net_code(member);
        }
    }

    fn build_connection_graph(&mut self) {
        self.build_item_subgraphs();
        self.resolve_all_drivers();
        self.collect_all_driver_values();
        self.generate_global_power_pin_subgraphs();
        self.generate_bus_alias_members();
        self.process_subgraphs();
        self.finish_connection_graph();
    }
}

pub fn less_to_ordering<T: Copy>(less: impl Fn(T, T) -> bool, a: T, b: T) -> std::cmp::Ordering {
    if less(a, b) {
        std::cmp::Ordering::Less
    } else if less(b, a) {
        std::cmp::Ordering::Greater
    } else {
        std::cmp::Ordering::Equal
    }
}

/// `wxString::operator<`: a comparison of UTF-16 code units.
pub fn wx_less(a: &str, b: &str) -> bool {
    wx_cmp(a, b).is_lt()
}

pub fn wx_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    a.encode_utf16().cmp(b.encode_utf16())
}
