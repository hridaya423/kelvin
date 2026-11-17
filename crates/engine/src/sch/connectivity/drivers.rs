// Port of KiCad 10.0.8 eeschema/connection_graph.cpp: CONNECTION_SUBGRAPH::GetDriverPriority, GetNameForDriver,
// ResolveDrivers, and CONNECTION_GRAPH::resolveAllDrivers.

use std::collections::BTreeSet;

use crate::sch::label::{LabelKind, LabelShape};
use crate::sch::lib_symbol::PinType;
use crate::sch::std_sort;

use super::connection::escape_net_name;
use super::graph::{ConnectionGraph, Priority, SgId, wx_less};
use super::items::{ItemId, ItemType, default_net_name};

impl<'a> ConnectionGraph<'a> {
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
            std_sort::sort_by(&mut candidates, |&a, &b| self.candidate_less(sg, sheet, a, b));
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
    pub(super) fn resolve_all_drivers(&mut self) {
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
}
