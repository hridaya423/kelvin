// Port of KiCad 10.0.8 pcbnew/tools/pcb_selection_tool.cpp (PCB_SELECTION_TOOL::doSyncSelection), eeschema/tools/sch_selection_tool.cpp (SCH_SELECTION_TOOL::SyncSelection) and the $SELECT: mail of pcbnew/cross-probing.cpp and eeschema/cross-probing.cpp.

use std::collections::HashSet;

use kelvin_engine::font::strings::{EscapeContext, escape_string, unescape_string};
use kelvin_engine::kiid::Kiid;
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
        let wanted: HashSet<String> = spec.split(',').filter_map(|part| part.strip_prefix('F')).map(unescape_string).collect();
        let found: Vec<(Kiid, usize)> = self.doc.components.iter().filter(|component| wanted.contains(&component.reference)).flat_map(|component| component.symbols.iter().map(|symbol| (symbol.id, symbol.sheet))).collect();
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
