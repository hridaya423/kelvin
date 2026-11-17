// Port of KiCad 10.0.8 eeschema/erc/erc.cpp (TestSameLocalGlobalLabel, TestSimilarLabels).

use std::collections::HashMap;

use crate::kiid::Kiid;
use crate::sch::connectivity::design::Design;
use crate::sch::connectivity::graph::wx_cmp;
use crate::sch::connectivity::items::{ItemId, ItemType};
use crate::sch::label::LabelKind;

use super::Erc;
use super::describe::shown_text;
use super::item::{ErcCode, ErcItem};
use super::report::item_uuid;

/// A label or a power pin with its shown text, on a sheet.
#[derive(Clone)]
struct Entry {
    text: String,
    item: ItemId,
    sheet: usize,
    uuid: Kiid,
}

impl Erc<'_, '_> {
    fn entry(&self, item: ItemId, text: String, sheet: usize) -> Entry {
        let uuid = item_uuid(self.netlist, self.netlist.graph.item_ref(item));
        Entry { text, item, sheet, uuid }
    }

    fn is_pin(&self, item: ItemId) -> bool {
        self.netlist.graph.table.items[item].ty == ItemType::Pin
    }

    /// `ERC_TESTER::TestSameLocalGlobalLabel`.
    pub(super) fn test_same_local_global_label(&mut self) {
        let graph = &self.netlist.graph;
        let design = self.netlist.design;
        let mut globals: HashMap<String, Entry> = HashMap::new();
        let mut locals: HashMap<String, Entry> = HashMap::new();
        for (_, subgraphs) in &graph.net_map {
            for &sg in subgraphs {
                let sheet = graph.subgraphs[sg].sheet;
                for &id in &graph.subgraphs[sg].items {
                    let item = &graph.table.items[id];
                    let (text, global) = match item.ty {
                        ItemType::Label(kind @ (LabelKind::Local | LabelKind::Global)) => {
                            (shown_text(design, &item.text, sheet), kind == LabelKind::Global)
                        }
                        ItemType::Pin => {
                            let pin = item.pin.as_ref().expect("a pin item has pin data");
                            if !pin.is_power() {
                                continue;
                            }
                            let symbol = design.symbol(item.screen, item.index);
                            let symbol_global = Design::is_global_power(design.lib_symbol(item.screen, symbol));
                            let text = if pin.is_global_power() && !symbol_global {
                                pin.shown_name.clone()
                            } else {
                                design.symbol_value(item.screen, symbol, sheet)
                            };
                            (text, pin.is_global_power())
                        }
                        _ => continue,
                    };
                    let entry = self.entry(id, text.clone(), sheet);
                    let map = if global { &mut globals } else { &mut locals };
                    if map.get(&text).is_none_or(|existing| entry.uuid < existing.uuid) {
                        map.insert(text, entry);
                    }
                }
            }
        }
        let mut markers = Vec::new();
        for (text, global) in &globals {
            let Some(local) = locals.get(text) else { continue };
            let code = if self.is_pin(global.item) && self.is_pin(local.item) {
                ErcCode::SameLocalGlobalPower
            } else {
                ErcCode::SameLocalGlobalLabel
            };
            if !self.settings.is_test_enabled(code) {
                continue;
            }
            let item = ErcItem::new(code)
                .items(Some(graph.item_ref(global.item)), Some(graph.item_ref(local.item)))
                .sheet_specific(global.sheet)
                .sheets(global.sheet, Some(local.sheet));
            markers.push((item, graph.table.items[global.item].start, design.sheets[global.sheet].screen));
        }
        for (item, position, screen) in markers {
            self.add_marker(item, position, screen);
        }
    }

    /// `ERC_TESTER::TestSimilarLabels`.
    pub(super) fn test_similar_labels(&mut self) {
        let graph = &self.netlist.graph;
        let design = self.netlist.design;
        let mut general: HashMap<String, Vec<Entry>> = HashMap::new();
        for (_, subgraphs) in &graph.net_map {
            for &sg in subgraphs {
                let sheet = graph.subgraphs[sg].sheet;
                for &id in &graph.subgraphs[sg].items {
                    let item = &graph.table.items[id];
                    let text = match item.ty {
                        ItemType::Label(LabelKind::Local | LabelKind::Hierarchical | LabelKind::Global) => shown_text(design, &item.text, sheet),
                        ItemType::Pin if item.pin.as_ref().is_some_and(|p| p.is_power()) => {
                            design.symbol_value(item.screen, design.symbol(item.screen, item.index), sheet)
                        }
                        _ => continue,
                    };
                    general.entry(text.to_lowercase()).or_default().push(self.entry(id, text, sheet));
                }
            }
        }
        let mut keys: Vec<&String> = general.keys().collect();
        keys.sort_by(|a, b| wx_cmp(a, b));
        let is_local = |id: ItemId| graph.table.items[id].ty == ItemType::Label(LabelKind::Local);
        let mut markers = Vec::new();
        for key in keys {
            let mut entries = general[key].clone();
            entries.sort_by(|a, b| {
                let (path_a, path_b) = (design.sheets[a.sheet].path.as_string(), design.sheets[b.sheet].path.as_string());
                wx_cmp(&path_a, &path_b).then(a.uuid.cmp(&b.uuid))
            });
            for i in 0..entries.len() {
                for j in i + 1..entries.len() {
                    let (a, b) = (&entries[i], &entries[j]);
                    if a.text == b.text || (is_local(a.item) && is_local(b.item) && a.sheet != b.sheet) {
                        continue;
                    }
                    let code = match (self.is_pin(a.item), self.is_pin(b.item)) {
                        (true, true) => ErcCode::SimilarPower,
                        (true, false) | (false, true) => ErcCode::SimilarLabelAndPower,
                        (false, false) => ErcCode::SimilarLabels,
                    };
                    let item = ErcItem::new(code)
                        .items(Some(graph.item_ref(a.item)), Some(graph.item_ref(b.item)))
                        .sheet_specific(a.sheet)
                        .sheets(a.sheet, Some(b.sheet));
                    markers.push((item, graph.table.items[a.item].start, design.sheets[a.sheet].screen));
                }
            }
        }
        for (item, position, screen) in markers {
            self.add_marker(item, position, screen);
        }
    }
}
