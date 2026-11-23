// Port of KiCad 10.0.8 pcbnew/tools/pcb_selection_tool.cpp (PCB_SELECTION_TOOL::doSyncSelection), eeschema/tools/sch_selection_tool.cpp (SCH_SELECTION_TOOL::SyncSelection) and the $SELECT: mail of pcbnew/cross-probing.cpp and eeschema/cross-probing.cpp.

use std::collections::HashSet;

use kelvin_engine::font::strings::{EscapeContext, escape_string, unescape_string};
use kelvin_engine::kiid::Kiid;
use kelvin_engine::sch::screen::SchItem;
use serde_json::json;

use super::tools::Active;
use super::{State, View};

pub struct Mail {
    pub with_nets: bool,
    pub spec: String,
}

pub fn parse(payload: &str) -> Option<Mail> {
    let rest = payload.strip_prefix("$SELECT: ")?;
    let (mode, spec) = rest.split_once(',').unwrap_or((rest, ""));
    Some(Mail { with_nets: mode.trim().parse::<i32>().ok()? == 1, spec: spec.to_owned() })
}

pub fn footprint_spec(reference: &str) -> String {
    format!("F{}", escape_string(reference, EscapeContext::Ipc))
}

impl State {
    pub fn probe_settings(&self) -> (bool, bool) {
        let params = self.cross_probing();
        (params.cross_probing_center_on_items, params.cross_probing_zoom_to_fit)
    }

    pub fn sync_board_selection(&mut self, spec: &str, with_nets: bool) {
        if matches!(self.tools.active, Some(Active::Move(_))) || self.pcb.is_none() {
            return;
        }
        let Some(Ok(found)) = self.engine.as_ref().map(|engine| engine.query("board.sync_selection", &json!({ "spec": spec, "with_nets": with_nets }))) else { return };
        let ids: HashSet<Kiid> = found["ids"].as_array().into_iter().flatten().filter_map(|id| Kiid::parse(id.as_str()?)).collect();
        let any = !ids.is_empty();
        self.set_selection(ids);
        if any {
            self.frame_probed(View::Board);
        }
    }

    pub fn sync_schematic_selection(&mut self, spec: &str) {
        let parts: Vec<&str> = spec.split(',').collect();
        let wanted: HashSet<String> = parts.iter().filter_map(|part| part.strip_prefix('F')).map(unescape_string).collect();
        let mut found: Vec<(Kiid, usize)> = self.doc.components.iter().filter(|component| wanted.contains(&component.reference)).flat_map(|component| component.symbols.iter().map(|symbol| (symbol.id, symbol.sheet))).collect();
        for data in parts.iter().filter_map(|part| part.strip_prefix('P')) {
            let (reference, number) = data.split_once('/').unwrap_or((data, ""));
            found.extend(self.pin_of(&unescape_string(reference), &unescape_string(number)));
        }
        let Some(current) = self.sheets.as_ref().map(|sheets| sheets.current) else { return };
        let count = |sheet: usize| found.iter().filter(|(_, on)| *on == sheet).count();
        let target = if count(current) > 0 { Some(current) } else { found.iter().map(|(_, sheet)| *sheet).max_by_key(|&sheet| (count(sheet), std::cmp::Reverse(sheet))) };
        let Some(target) = target else {
            self.set_selection(HashSet::new());
            return;
        };
        self.go_to_sheet(target);
        self.set_selection(found.iter().filter(|(_, sheet)| *sheet == target).map(|(id, _)| *id).collect());
        self.frame_probed(View::Schematic);
    }

    pub fn pin_of(&self, reference: &str, number: &str) -> Option<(Kiid, usize)> {
        let schematic = self.engine.as_ref()?.design().schematic.as_ref()?;
        self.doc.components.iter().filter(|component| component.reference == reference).flat_map(|component| component.symbols.iter()).find_map(|placed| {
            let screen = &schematic.screens[schematic.hierarchy[placed.sheet].screen].screen;
            screen.items.iter().find_map(|item| match item {
                SchItem::Symbol(symbol) if symbol.uuid == placed.id => symbol.pins.iter().find(|pin| pin.number == number).map(|pin| (pin.uuid, placed.sheet)),
                _ => None,
            })
        })
    }

    pub fn probe_symbol_or_pin(&mut self, reference: &str, pin: Option<&str>) {
        let wanted = reference.to_lowercase();
        let named = self.doc.components.iter().find(|component| component.reference.to_lowercase() == wanted).map(|component| component.reference.clone());
        let status = match (&named, pin) {
            (None, _) => format!("{reference} not found"),
            (Some(_), None) => format!("{reference} found"),
            (Some(named), Some(number)) if self.pin_of(named, number).is_some() => format!("{reference} pin {number} found"),
            (Some(_), Some(number)) => format!("{reference} found but pin {number} not found"),
        };
        if let Some(sheets) = self.sheets.as_mut() {
            sheets.status_text = Some(status);
        }
        let named = named.unwrap_or_else(|| reference.to_owned());
        let pin = pin.filter(|number| self.pin_of(&named, number).is_some());
        let spec = match pin {
            Some(number) => format!("P{}/{}", escape_string(&named, EscapeContext::Ipc), escape_string(number, EscapeContext::Ipc)),
            None => footprint_spec(&named),
        };
        self.sync_schematic_selection(&spec);
    }

    fn frame_probed(&mut self, view: View) {
        if self.ui.view != view {
            self.probe_other = true;
            return;
        }
        let (center, zoom) = self.probe_settings();
        if center && zoom {
            self.cross_probe(false);
            return;
        }
        self.start_cross_flash();
        if center {
            self.focus_on_selection();
        }
    }

    pub fn mail_to_board(&mut self, payload: &str) {
        if let Some(mail) = parse(payload) {
            self.sync_board_selection(&mail.spec, mail.with_nets);
        }
    }

    pub fn mail_to_schematic(&mut self, payload: &str) {
        if let Some(mail) = parse(payload) {
            self.sync_schematic_selection(&mail.spec);
        }
    }
}
