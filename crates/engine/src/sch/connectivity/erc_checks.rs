// Port of KiCad 10.0.8 eeschema/connection_graph.cpp: CONNECTION_GRAPH::RunERC with its ercCheck* functions, and
// GetResolvedSubgraphName.

use std::collections::{BTreeMap, BTreeSet};

use crate::geom::V2;
use crate::sch::erc::describe::shown_text;
use crate::sch::erc::item::{ErcCode, ErcItem, ItemRef, Marker, Part};
use crate::sch::erc::screens::{SCH_DIRECTIVE_LABEL_T, SCH_GLOBAL_LABEL_T, SCH_HIER_LABEL_T, SCH_SHEET_T, Screens};
use crate::sch::erc::settings::ErcSettings;
use crate::sch::label::LabelKind;
use crate::sch::lib_symbol::PinType;
use crate::sch::screen::SchItem;

use super::connection::escape_net_name;
use super::dangling::Dangling;
use super::graph::{ConnectionGraph, Priority, SgId};
use super::items::{ItemId, ItemType};

struct Run<'s> {
    settings: &'s ErcSettings,
    dangling: &'s Dangling,
    screens: &'s mut Screens,
    no_connect_nets: std::collections::HashMap<String, (usize, usize)>,
}

impl Run<'_> {
    fn enabled(&self, code: ErcCode) -> bool {
        self.settings.is_test_enabled(code)
    }

    fn add(&mut self, item: ErcItem, position: V2, screen: usize) {
        self.screens.add(Marker { item, position, screen, excluded: false, comment: String::new() });
    }
}

impl ConnectionGraph<'_> {
    pub fn run_erc(&mut self, settings: &ErcSettings, dangling: &Dangling, screens: &mut Screens) {
        let mut run = Run { settings, dangling, screens, no_connect_nets: std::collections::HashMap::new() };
        let mut seen_drivers = BTreeSet::new();
        for sg in 0..self.subgraphs.len() {
            if self.subgraphs[sg].absorbed {
                continue;
            }
            if let Some(driver) = self.subgraphs[sg].driver
                && !seen_drivers.insert(driver)
            {
                continue;
            }
            if run.enabled(ErcCode::DriverConflict) {
                let started = std::time::Instant::now();
                self.erc_check_multiple_drivers(sg, &mut run);
                crate::stage_trace::add(8, started);
            }
            let started = std::time::Instant::now();
            self.resolve_drivers(sg);
            crate::stage_trace::add(9, started);
            if run.enabled(ErcCode::BusToNetConflict) {
                let started = std::time::Instant::now();
                self.erc_check_bus_to_net_conflicts(sg, &mut run);
                crate::stage_trace::add(10, started);
            }
            if run.enabled(ErcCode::BusEntryConflict) {
                let started = std::time::Instant::now();
                self.erc_check_bus_to_bus_entry_conflicts(sg, &mut run);
                crate::stage_trace::add(11, started);
            }
            if run.enabled(ErcCode::BusToBusConflict) {
                let started = std::time::Instant::now();
                self.erc_check_bus_to_bus_conflicts(sg, &mut run);
                crate::stage_trace::add(12, started);
            }
            if run.enabled(ErcCode::WireDangling) {
                let started = std::time::Instant::now();
                self.erc_check_floating_wires(sg, &mut run);
                crate::stage_trace::add(13, started);
            }
            if run.enabled(ErcCode::UnconnectedWireEndpoint) {
                let started = std::time::Instant::now();
                self.erc_check_dangling_wire_endpoints(sg, &mut run);
                crate::stage_trace::add(14, started);
            }
            if run.enabled(ErcCode::NoconnectConnected) || run.enabled(ErcCode::NoconnectNotConnected) || run.enabled(ErcCode::PinNotConnected) {
                let started = std::time::Instant::now();
                self.erc_check_no_connects(sg, &mut run);
                crate::stage_trace::add(15, started);
            }
            if run.enabled(ErcCode::LabelNotConnected) || run.enabled(ErcCode::LabelSinglePin) {
                let started = std::time::Instant::now();
                self.erc_check_labels(sg, &mut run);
                crate::stage_trace::add(16, started);
            }
        }
        for (slot, name) in names_for_trace().into_iter().enumerate() {
            crate::stage_trace::show(8 + slot, name);
        }
        if run.enabled(ErcCode::LabelNotConnected) {
            self.erc_check_directive_labels(&mut run);
        }
        if run.enabled(ErcCode::HierachicalLabel) || run.enabled(ErcCode::PinNotConnected) {
            self.erc_check_hier_sheets(&mut run);
        }
        if run.enabled(ErcCode::SingleGlobalLabel) {
            self.erc_check_single_global_label(&mut run);
        }
    }

    pub fn item_ref(&self, id: ItemId) -> ItemRef {
        let item = &self.table.items[id];
        let part = match item.ty {
            ItemType::Pin => Part::Pin(item.sub),
            ItemType::SheetPin => Part::SheetPin(item.sub),
            _ => Part::Whole,
        };
        ItemRef { screen: item.screen, index: item.index, part }
    }

    fn sheet_screen_index(&self, sheet: usize) -> usize {
        self.design.sheets[sheet].screen
    }

    pub fn resolved_subgraph_name(&self, sg: SgId) -> String {
        self.net_name_to_subgraphs
            .iter()
            .find(|(_, subgraphs)| subgraphs.contains(&sg))
            .map_or_else(|| self.subgraph_net_name(sg), |(name, _)| name.clone())
    }

    fn erc_check_multiple_drivers(&mut self, sg: SgId, run: &mut Run) {
        if !self.subgraphs[sg].multiple_drivers {
            return;
        }
        let Some(primary) = self.subgraphs[sg].driver else { return };
        let sheet = self.subgraphs[sg].sheet;
        let drivers: Vec<ItemId> = self.subgraphs[sg].drivers.iter().copied().collect();
        for driver in drivers {
            if driver == primary {
                continue;
            }
            let item = &self.table.items[driver];
            let named = matches!(item.ty, ItemType::Label(LabelKind::Global | LabelKind::Hierarchical | LabelKind::Local))
                || (item.ty == ItemType::Pin && item.pin.as_ref().is_some_and(|p| p.is_power()));
            if !named {
                continue;
            }
            let primary_name = self.name_for_driver(sg, primary);
            let secondary_name = self.name_for_driver(sg, driver);
            if primary_name == secondary_name {
                continue;
            }
            let message = format!(
                "Both {primary_name} and {secondary_name} are attached to the same items; {primary_name} will be used in the netlist"
            );
            let erc = ErcItem::new(ErcCode::DriverConflict)
                .items(Some(self.item_ref(primary)), Some(self.item_ref(driver)))
                .sheet_specific(sheet)
                .sheets(sheet, Some(sheet))
                .message(message);
            run.add(erc, self.table.items[driver].start, self.sheet_screen_index(sheet));
            return;
        }
    }

    fn erc_check_bus_to_net_conflicts(&self, sg: SgId, run: &mut Run) {
        let sheet = self.subgraphs[sg].sheet;
        let (mut net_item, mut bus_item) = (None, None);
        for &id in &self.subgraphs[sg].items {
            let item = &self.table.items[id];
            let is_bus = match item.ty {
                ItemType::Wire | ItemType::Bus | ItemType::Notes => item.ty == ItemType::Bus,
                ItemType::Label(LabelKind::Local | LabelKind::Global | LabelKind::Hierarchical) => {
                    self.conns_is_bus_label(&escape_net_name(&shown_text(self.design, &item.text, sheet)))
                }
                ItemType::SheetPin => {
                    let child = self.design.child_sheet(sheet, (item.screen, item.index)).unwrap_or(sheet);
                    self.conns_is_bus_label(&escape_net_name(&shown_text(self.design, &item.text, child)))
                }
                _ => continue,
            };
            if is_bus {
                bus_item.get_or_insert(id);
            } else {
                net_item.get_or_insert(id);
            }
        }
        if let (Some(net), Some(bus)) = (net_item, bus_item) {
            let erc = ErcItem::new(ErcCode::BusToNetConflict).sheet_specific(sheet).items(Some(self.item_ref(net)), Some(self.item_ref(bus)));
            run.add(erc, self.table.items[net].start, self.sheet_screen_index(sheet));
        }
    }

    fn conns_is_bus_label(&self, name: &str) -> bool {
        let name = crate::sch::common::unescape_string(name);
        super::connection::parse_bus_vector(&name).is_some() || super::connection::parse_bus_group(&name).is_some()
    }

    fn erc_check_bus_to_bus_conflicts(&self, sg: SgId, run: &mut Run) {
        let sheet = self.subgraphs[sg].sheet;
        let (mut label, mut port) = (None, None);
        for &id in &self.subgraphs[sg].items {
            let is_bus = || self.connection(id, sheet).is_some_and(|c| self.conns.is_bus(c));
            match self.table.items[id].ty {
                ItemType::Label(LabelKind::Global) if label.is_none() && is_bus() => label = Some(id),
                ItemType::SheetPin | ItemType::Label(LabelKind::Hierarchical) if port.is_none() && is_bus() => port = Some(id),
                _ => {}
            }
        }
        let (Some(label), Some(port)) = (label, port) else { return };
        let (Some(label_conn), Some(port_conn)) = (self.connection(label, sheet), self.connection(port, sheet)) else { return };
        let port_members = self.conns.members(port_conn);
        let matched = self.conns.members(label_conn).iter().any(|&member| {
            port_members.iter().any(|&test| test != member && self.conns.name(member, false) == self.conns.name(test, false))
        });
        if !matched {
            let erc = ErcItem::new(ErcCode::BusToBusConflict).sheet_specific(sheet).items(Some(self.item_ref(label)), Some(self.item_ref(port)));
            run.add(erc, self.table.items[label].start, self.sheet_screen_index(sheet));
        }
    }

    fn erc_check_bus_to_bus_entry_conflicts(&mut self, sg: SgId, run: &mut Run) {
        let Some(driver_conn) = self.subgraphs[sg].driver_connection else { return };
        let sheet = self.subgraphs[sg].sheet;
        let bus_entry = self.subgraphs[sg].items.iter().copied().find(|&id| self.table.items[id].ty == ItemType::BusWireEntry);
        let mut conflict = false;
        let mut bus_wire = None;
        let mut bus_name = String::new();
        if let Some(entry) = bus_entry
            && let Some(wire) = run.dangling.connected_bus_item[entry]
        {
            bus_wire = Some(wire);
            if let (Some(entry_conn), Some(wire_conn)) = (self.connection(entry, sheet), self.connection(wire, sheet)) {
                conflict = true;
                bus_name = self.conns.name(wire_conn, false).to_string();
                let mut test_names = BTreeSet::new();
                test_names.insert(self.conns.full_local_name(entry_conn));
                let base_name = self.design.path_human_readable(sheet, false, false);
                let drivers: Vec<ItemId> = self.subgraphs[sg].drivers.iter().copied().collect();
                for driver in drivers {
                    test_names.insert(format!("{base_name}{}", self.name_for_driver(sg, driver)));
                }
                for member in self.conns.members(wire_conn) {
                    if self.conns.is_bus(member) {
                        if self.conns.members(member).iter().any(|&sub| test_names.contains(&self.conns.full_local_name(sub))) {
                            conflict = false;
                        }
                    } else if test_names.contains(&self.conns.full_local_name(member)) {
                        conflict = false;
                    }
                }
            }
        }
        if conflict && self.driver_priority(self.subgraphs[sg].driver) >= Priority::GlobalPowerPin {
            conflict = false;
        }
        if conflict && let Some(entry) = bus_entry {
            let net_name = self.conns.name(driver_conn, false).to_string();
            let message = format!(
                "Net {} is graphically connected to bus {} but is not a member of that bus",
                crate::sch::common::unescape_string(&net_name),
                crate::sch::common::unescape_string(&bus_name)
            );
            let erc = ErcItem::new(ErcCode::BusEntryConflict)
                .sheet_specific(sheet)
                .items(Some(self.item_ref(entry)), bus_wire.map(|w| self.item_ref(w)))
                .message(message);
            run.add(erc, self.table.items[entry].start, self.sheet_screen_index(sheet));
        }
    }

    fn erc_check_no_connects(&self, sg: SgId, run: &mut Run) {
        let subgraph = &self.subgraphs[sg];
        let sheet = subgraph.sheet;
        let screen = self.sheet_screen_index(sheet);
        if let Some(no_connect) = subgraph.no_connect {
            let net_name = self.resolved_subgraph_name(sg);
            let group = self.net_name_to_subgraphs.get(&net_name);
            let (unique_pins, unique_labels) = match group {
                Some(subgraphs) => *run.no_connect_nets.entry(net_name).or_insert_with(|| self.unique_pins_and_labels(subgraphs)),
                None => self.unique_pins_and_labels(&[sg]),
            };
            let pin = if group.is_some_and(|subgraphs| !subgraphs.contains(&sg)) {
                None
            } else {
                subgraph.items.iter().rev().find(|&&id| self.table.items[id].ty == ItemType::Pin).copied()
            };
            if !subgraph.hier_pins.is_empty() || !subgraph.hier_ports.is_empty() {
                let clean = subgraph.items.iter().all(|&id| {
                    !matches!(
                        self.table.items[id].ty,
                        ItemType::Pin | ItemType::Label(LabelKind::Local | LabelKind::Global | LabelKind::Directive)
                    )
                });
                if clean {
                    return;
                }
            }
            let no_connect_pos = self.table.items[no_connect].start;
            if subgraph.hier_pins.iter().chain(&subgraph.hier_ports).any(|&id| self.table.items[id].start == no_connect_pos) {
                return;
            }
            if self.nc_pin_at(screen, sheet, no_connect_pos) {
                return;
            }
            if unique_pins > 1 && run.enabled(ErcCode::NoconnectConnected) {
                let erc = ErcItem::new(ErcCode::NoconnectConnected).sheet_specific(sheet).sheets(sheet, None);
                let (erc, position) = match pin {
                    Some(pin) => (erc.items(Some(self.item_ref(pin)), Some(self.item_ref(no_connect))), self.table.items[pin].start),
                    None => (erc.item(self.item_ref(no_connect)), no_connect_pos),
                };
                run.add(erc, position, screen);
            }
            if unique_pins == 0 && unique_labels == 0 && run.enabled(ErcCode::NoconnectNotConnected) {
                let erc = ErcItem::new(ErcCode::NoconnectNotConnected).item(self.item_ref(no_connect)).sheet_specific(sheet).sheets(sheet, None);
                run.add(erc, no_connect_pos, screen);
            }
            return;
        }
        let mut has_other_connections = false;
        let mut pins: Vec<ItemId> = Vec::new();
        for &id in &subgraph.items {
            let item = &self.table.items[id];
            if item.ty == ItemType::Pin {
                let data = item.pin.as_ref().expect("a pin item has pin data");
                let parent_power = data.parent_global_power || data.parent_local_power;
                if !has_other_connections && !pins.is_empty() && !parent_power && pins.iter().any(|&other| !self.is_stacked(id, other)) {
                    has_other_connections = true;
                }
                pins.push(id);
            } else if self.driver_priority(Some(id)) != Priority::None {
                has_other_connections = true;
            }
        }
        let pin_data = |id: ItemId| self.table.items[id].pin.as_ref().expect("a pin item has pin data");
        let mut pin = pins.first().copied();
        if let Some(&power) = pins.iter().find(|&&p| pin_data(p).electrical == PinType::PowerIn && !pin_data(p).is_power()) {
            pin = Some(power);
        }
        if let Some(pin) = pin {
            let data = pin_data(pin);
            let lib_parent_power = data.lib_parent_global_power() || data.lib_parent_local_power();
            if !has_other_connections
                && !data.is_power()
                && !lib_parent_power
                && let Some(conn) = self.connection(pin, sheet)
                && self.label_cache_has(self.conns.name(conn, false), sheet, self.conns.name(conn, true))
            {
                has_other_connections = true;
            }
            if !has_other_connections && !matches!(data.electrical, PinType::Nc | PinType::Nic) && run.enabled(ErcCode::PinNotConnected) {
                let erc = ErcItem::new(ErcCode::PinNotConnected).sheet_specific(sheet).sheets(sheet, None).item(self.item_ref(pin));
                run.add(erc, self.table.items[pin].start, screen);
            }
        }
        if pins.len() > 1 {
            for &test in &pins {
                let data = pin_data(test);
                let lib_parent_power = data.lib_parent_global_power() || data.lib_parent_local_power();
                if lib_parent_power && self.connected_items(test, sheet).is_empty() && run.enabled(ErcCode::PinNotConnected) {
                    let erc = ErcItem::new(ErcCode::PinNotConnected).sheet_specific(sheet).sheets(sheet, None).item(self.item_ref(test));
                    run.add(erc, self.table.items[test].start, screen);
                }
            }
        }
    }

    fn unique_pins_and_labels(&self, subgraphs: &[SgId]) -> (usize, usize) {
        let mut unique_pins: Vec<ItemId> = Vec::new();
        let mut unique_labels = 0;
        for &graph in subgraphs {
            for &id in &self.subgraphs[graph].items {
                match self.table.items[id].ty {
                    ItemType::Pin => {
                        if !unique_pins.iter().any(|&other| self.is_stacked(id, other)) {
                            unique_pins.push(id);
                        }
                    }
                    ItemType::Label(LabelKind::Local | LabelKind::Global | LabelKind::Hierarchical) => unique_labels += 1,
                    _ => {}
                }
            }
        }
        (unique_pins.len(), unique_labels)
    }

    pub fn is_stacked(&self, a: ItemId, b: ItemId) -> bool {
        let (ia, ib) = (&self.table.items[a], &self.table.items[b]);
        let (pa, pb) = (ia.pin.as_ref().expect("a pin item has pin data"), ib.pin.as_ref().expect("a pin item has pin data"));
        let passive_or_nic = |t: PinType| matches!(t, PinType::Passive | PinType::Nic);
        (ia.screen, ia.index) == (ib.screen, ib.index)
            && ia.start == ib.start
            && pa.shown_name == pb.shown_name
            && (pa.electrical == pb.electrical || passive_or_nic(pa.electrical) || passive_or_nic(pb.electrical))
    }

    fn nc_pin_at(&self, screen: usize, sheet: usize, point: V2) -> bool {
        self.design.screen(screen).items.iter().enumerate().any(|(index, item)| {
            let SchItem::Symbol(symbol) = item else { return false };
            let Some(first) = self.table.first[screen][index] else { return false };
            let unit = self.design.unit_selection(symbol, sheet);
            (first..first + symbol.pins.len())
                .find(|&id| {
                    let pin = self.table.items[id].pin.as_ref().expect("a pin item has pin data");
                    !(pin.unit > 0 && pin.unit != unit) && self.table.items[id].start == point
                })
                .is_some_and(|id| self.table.items[id].pin.as_ref().is_some_and(|p| p.electrical == PinType::Nc))
        })
    }

    fn erc_check_dangling_wire_endpoints(&self, sg: SgId, run: &mut Run) {
        let sheet = self.subgraphs[sg].sheet;
        let screen = self.sheet_screen_index(sheet);
        for &id in &self.subgraphs[sg].items {
            let item = &self.table.items[id];
            let message = match item.ty {
                ItemType::Wire => "Unconnected wire endpoint",
                ItemType::BusWireEntry => "Unconnected wire to bus entry",
                _ => continue,
            };
            for (dangling, point) in [(run.dangling.start[id], item.start), (run.dangling.end[id], item.end)] {
                if dangling {
                    let erc = ErcItem::new(ErcCode::UnconnectedWireEndpoint).item(self.item_ref(id)).sheet_specific(sheet).message(message.to_string());
                    run.add(erc, point, screen);
                }
            }
        }
    }

    fn erc_check_floating_wires(&self, sg: SgId, run: &mut Run) {
        let subgraph = &self.subgraphs[sg];
        if subgraph.driver.is_some() {
            return;
        }
        let wires: Vec<ItemId> =
            subgraph.items.iter().copied().filter(|&id| matches!(self.table.items[id].ty, ItemType::Wire | ItemType::BusWireEntry)).collect();
        if let Some(&first) = wires.first() {
            let erc = ErcItem::new(ErcCode::WireDangling).sheet_specific(subgraph.sheet).items(Some(self.item_ref(first)), wires.get(1).map(|&w| self.item_ref(w)));
            run.add(erc, self.table.items[first].start, self.sheet_screen_index(subgraph.sheet));
        }
    }

    fn erc_check_labels(&mut self, sg: SgId, run: &mut Run) {
        let Some(driver_conn) = self.subgraphs[sg].driver_connection else { return };
        if self.conns.is_bus(driver_conn) {
            return;
        }
        let sheet = self.subgraphs[sg].sheet;
        let screen = self.sheet_screen_index(sheet);
        let mut has_nc = self.subgraphs[sg].no_connect.is_some();
        let has_pins = |graph: &ConnectionGraph, s: SgId| graph.subgraphs[s].items.iter().filter(|&&id| graph.table.items[id].ty == ItemType::Pin).count();
        let report = |run: &mut Run, graph: &ConnectionGraph, text: ItemId, code: ErcCode| {
            if run.enabled(code) {
                let erc = ErcItem::new(code).sheet_specific(sheet).item(graph.item_ref(text));
                run.add(erc, graph.table.items[text].start, screen);
            }
        };
        let pin_count = has_pins(self, sg);
        let mut label_map: BTreeMap<u8, Vec<ItemId>> = BTreeMap::new();
        for &id in &self.subgraphs[sg].items {
            let rank = match self.table.items[id].ty {
                ItemType::Label(LabelKind::Local) => 0,
                ItemType::Label(LabelKind::Global) => 1,
                ItemType::Label(LabelKind::Hierarchical) => 2,
                _ => continue,
            };
            label_map.entry(rank).or_default().push(id);
            if run.dangling.start[id] {
                report(run, self, id, ErcCode::LabelNotConnected);
                return;
            }
        }
        if label_map.is_empty() {
            return;
        }
        for (_, parents) in &self.subgraphs[sg].bus_parents {
            for &parent in parents {
                if self.subgraphs[parent].no_connect.is_some() {
                    has_nc = true;
                    break;
                }
                let mut hp = self.subgraphs[parent].hier_parent;
                while let Some(h) = hp {
                    if self.subgraphs[h].no_connect.is_some() {
                        has_nc = true;
                        break;
                    }
                    hp = self.subgraphs[h].hier_parent;
                }
            }
        }
        let net_name = self.resolved_subgraph_name(sg);
        if pin_count > 1 {
            return;
        }
        for (rank, labels) in label_map {
            for text in labels {
                let (mut all_pins, mut local_pins) = (pin_count, pin_count);
                let mut has_local_hierarchy = false;
                if !self.subgraphs[sg].hier_pins.is_empty() || !self.subgraphs[sg].hier_ports.is_empty() {
                    let ports: Vec<ItemId> = self.subgraphs[sg].hier_ports.iter().copied().collect();
                    let mut port_names = BTreeSet::new();
                    for port in ports {
                        port_names.insert(self.name_for_driver(sg, port));
                    }
                    if self.subgraphs[sg].hier_pins.len() + port_names.len() > 1 {
                        has_local_hierarchy = true;
                    }
                    'parents: for (_, parents) in &self.subgraphs[sg].bus_parents {
                        for &parent in parents {
                            let p = &self.subgraphs[parent];
                            if p.sheet == sheet && (!p.hier_pins.is_empty() || !p.hier_ports.is_empty()) {
                                has_local_hierarchy = true;
                                break 'parents;
                            }
                        }
                    }
                }
                if let Some(neighbors) = self.net_name_to_subgraphs.get(&net_name) {
                    for &neighbor in neighbors {
                        if neighbor == sg {
                            continue;
                        }
                        let n = &self.subgraphs[neighbor];
                        if n.no_connect.is_some() {
                            has_nc = true;
                        }
                        let neighbor_pins = has_pins(self, neighbor);
                        all_pins += neighbor_pins;
                        if n.sheet == sheet {
                            local_pins += neighbor_pins;
                            if !n.hier_pins.is_empty() || !n.hier_ports.is_empty() {
                                has_local_hierarchy = true;
                            }
                        }
                    }
                }
                if all_pins == 1 && !has_nc {
                    report(run, self, text, ErcCode::LabelSinglePin);
                }
                if all_pins == 0 || (rank == 0 && local_pins == 0 && all_pins > 1 && !has_nc && !has_local_hierarchy) {
                    report(run, self, text, ErcCode::LabelNotConnected);
                }
            }
        }
    }

    fn erc_check_single_global_label(&self, run: &mut Run) {
        let mut label_data: BTreeMap<String, (usize, Option<ItemId>, usize)> = BTreeMap::new();
        for sheet in 0..self.design.sheets.len() {
            let screen = self.sheet_screen_index(sheet);
            for index in run.screens.items_of_type(screen, SCH_GLOBAL_LABEL_T) {
                let id = self.label_id(screen, index);
                let name = escape_net_name(&shown_text(self.design, &self.table.items[id].text, sheet));
                label_data
                    .entry(name)
                    .and_modify(|entry| *entry = (entry.0 + 1, None, sheet))
                    .or_insert((1, Some(id), sheet));
            }
        }
        for (count, item, sheet) in label_data.into_values() {
            if count == 1
                && let Some(item) = item
            {
                let erc = ErcItem::new(ErcCode::SingleGlobalLabel).item(self.item_ref(item)).sheet_specific(sheet).sheets(sheet, None);
                run.add(erc, self.table.items[item].start, self.sheet_screen_index(sheet));
            }
        }
    }

    fn label_id(&self, screen: usize, index: usize) -> ItemId {
        self.table.first[screen][index].expect("a label is a graph item")
    }

    fn erc_check_directive_labels(&self, run: &mut Run) {
        for sheet in 0..self.design.sheets.len() {
            let screen = self.sheet_screen_index(sheet);
            let mut cursor = run.screens.of_type(screen, SCH_DIRECTIVE_LABEL_T);
            while let Some(index) = run.screens.current(screen, &cursor) {
                let id = self.label_id(screen, index.expect("OfType gives no marker"));
                if run.dangling.start[id] {
                    let erc = ErcItem::new(ErcCode::LabelNotConnected).sheet_specific(sheet).item(self.item_ref(id));
                    run.add(erc, self.table.items[id].start, screen);
                }
                run.screens.advance(screen, &mut cursor);
            }
        }
    }

    fn erc_check_hier_sheets(&self, run: &mut Run) {
        let design = self.design;
        for sheet in 0..design.sheets.len() {
            let screen = self.sheet_screen_index(sheet);
            if design.sheets[sheet].path.0.len() == 1 {
                let mut cursor = run.screens.of_type(screen, SCH_HIER_LABEL_T);
                while let Some(index) = run.screens.current(screen, &cursor) {
                    let id = self.label_id(screen, index.expect("OfType gives no marker"));
                    let message = format!(
                        "Hierarchical label '{}' in root sheet cannot be connected to non-existent parent sheet",
                        shown_text(design, &self.table.items[id].text, sheet)
                    );
                    let erc = ErcItem::new(ErcCode::PinNotConnected).item(self.item_ref(id)).message(message);
                    run.add(erc, self.table.items[id].start, screen);
                    run.screens.advance(screen, &mut cursor);
                }
            }
            let mut cursor = run.screens.of_type(screen, SCH_SHEET_T);
            while let Some(index) = run.screens.current(screen, &cursor) {
                let index = index.expect("OfType gives no marker");
                self.erc_check_sheet_pins(sheet, screen, index, run);
                run.screens.advance(screen, &mut cursor);
            }
        }
    }

    fn erc_check_sheet_pins(&self, sheet: usize, screen: usize, index: usize, run: &mut Run) {
        let design = self.design;
        let items = &design.screen(screen).items;
        let SchItem::Sheet(sheet_item) = &items[index] else { return };
        let child = design.child_sheet(sheet, (screen, index));
        let text_sheet = child.unwrap_or(sheet);
        let mut pins: BTreeMap<String, ItemId> = BTreeMap::new();
        let first = self.table.first[screen][index];
        for (sub, pin) in sheet_item.pins.iter().enumerate() {
            let id = first.expect("a sheet with pins has items") + sub;
            if run.enabled(ErcCode::HierachicalLabel) {
                pins.insert(shown_text(design, &pin.text.text, text_sheet), id);
            }
            if run.dangling.start[id] && run.enabled(ErcCode::PinNotConnected) {
                let erc = ErcItem::new(ErcCode::PinNotConnected).item(self.item_ref(id)).sheet_specific(sheet).sheets(sheet, None);
                run.add(erc, self.table.items[id].start, screen);
            }
        }
        if !run.enabled(ErcCode::HierachicalLabel) {
            return;
        }
        let mut labels: BTreeMap<String, ItemId> = BTreeMap::new();
        let mut matched = BTreeSet::new();
        let child_screen = self.design.schematic.sheet_screens[screen]
            .get(items[..index].iter().filter(|i| matches!(i, SchItem::Sheet(_))).count())
            .copied();
        if let Some(child_screen) = child_screen {
            for index in run.screens.items_of_type(child_screen, SCH_HIER_LABEL_T) {
                let id = self.label_id(child_screen, index);
                let text = shown_text(design, &self.table.items[id].text, text_sheet);
                if pins.contains_key(&text) {
                    matched.insert(text);
                } else {
                    labels.insert(text, id);
                }
            }
        }
        for name in &matched {
            pins.remove(name);
        }
        for (name, pin) in pins {
            let message = format!(
                "Sheet pin {} has no matching hierarchical label inside the sheet",
                crate::sch::common::unescape_string(&name)
            );
            let erc = ErcItem::new(ErcCode::HierachicalLabel).item(self.item_ref(pin)).message(message).sheet_specific(sheet).sheets(sheet, None);
            run.add(erc, self.table.items[pin].start, screen);
        }
        let (Some(child), Some(child_screen)) = (child, child_screen) else { return };
        for (name, label) in labels {
            let message = format!(
                "Hierarchical label {} has no matching sheet pin in the parent sheet",
                crate::sch::common::unescape_string(&name)
            );
            let erc = ErcItem::new(ErcCode::HierachicalLabel).item(self.item_ref(label)).message(message).sheet_specific(child).sheets(child, None);
            run.add(erc, self.table.items[label].start, child_screen);
        }
    }
}

fn names_for_trace() -> [&'static str; 9] {
    ["multiple_drivers", "resolve_drivers", "bus_to_net", "bus_entry", "bus_to_bus", "floating_wires", "dangling_endpoints", "no_connects", "labels"]
}
