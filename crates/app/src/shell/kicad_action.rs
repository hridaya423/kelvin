use std::collections::HashSet;

use kelvin_engine::core::{Call, COMMANDS};
use kelvin_engine::kiid::Kiid;
use kelvin_engine::pcb::item::Drawing;
use serde_json::json;

use super::keymap::Action;
use super::palette;
use super::tools;
use super::{State, View};

const NEEDS_SELECTION: [&str; 11] = [
    "pcbnew.InteractiveEdit.rotateCcw",
    "pcbnew.InteractiveEdit.rotateCw",
    "pcbnew.InteractiveEdit.flip",
    "pcbnew.EditorControl.toggleLock",
    "pcbnew.InteractiveEdit.deleteFull",
    "pcbnew.InteractiveEdit.packAndMoveFootprints",
    "pcbnew.InteractiveSelection.SelectConnection",
    "pcbnew.InteractiveSelection.unrouteSegment",
    "pcbnew.PointEditor.addCorner",
    "pcbnew.InteractiveEdit.duplicateIncrementPads",
    "pcbnew.InteractiveEdit.swap",
];

fn selected_table(s: &State) -> bool {
    let selected = s.shown_selection();
    s.engine.as_ref().is_some_and(|engine| engine.design().pcb().drawings.iter().any(|drawing| matches!(drawing, Drawing::Table(table) if selected.contains(&table.uuid) || table.cells.iter().any(|cell| selected.contains(&cell.textbox.uuid)))))
}

fn has_vertices(s: &State) -> bool {
    let selected = s.shown_selection();
    selected.len() == 1 && s.engine.as_ref().is_some_and(|engine| engine.query("board_item.vertices", &json!({ "id": selected[0].to_string() })).is_ok())
}

pub(super) fn disabled(s: &State, id: &str) -> Option<&'static str> {
    let footprint_view = s.ui.view == View::Footprint;
    if !matches!(s.ui.view, View::Board | View::Footprint) {
        return Some("The board and footprint editors do this.");
    }
    match id {
        "pcbnew.ModuleEditor.newFootprint" if !footprint_view => Some("The footprint editor makes new footprints."),
        "pcbnew.ZoneFiller.zoneFillAll" | "pcbnew.ZoneFiller.zoneUnfillAll" if footprint_view => Some("The board editor fills zones."),
        "pcbnew.InteractiveEdit.packAndMoveFootprints" | "pcbnew.InteractiveSelection.unrouteSegment" | "pcbnew.InteractiveEdit.swap" if footprint_view => Some("The board editor does this."),
        "pcbnew.InteractiveEdit.duplicateIncrementPads" if !footprint_view => Some("The footprint editor numbers duplicated pads."),
        "pcbnew.EditorControl.EditFpInFpEditor" if footprint_view => Some("The open footprint is in the footprint editor."),
        "pcbnew.EditorControl.EditFpInFpEditor" if s.selected_footprint().is_none() => Some("Select a footprint first."),
        "pcbnew.InteractiveEdit.editVertices" if footprint_view => Some("The board editor does this."),
        "pcbnew.InteractiveEdit.editVertices" if !has_vertices(s) => Some("Select one zone or polygon first."),
        "pcbnew.Multichannel.generatePlacementRuleAreas" if footprint_view => Some("The board editor does this."),
        "pcbnew.Multichannel.generatePlacementRuleAreas" => crate::dialogs::pcb::generate_rule_areas_why_not(s),
        "pcbnew.Multichannel.repeatLayout" if footprint_view => Some("The board editor does this."),
        "pcbnew.Multichannel.repeatLayout" => crate::dialogs::pcb::repeat_layout_why_not(s),
        "pcbnew.TableEditor.editTable" if footprint_view || !selected_table(s) => Some("Select a table first."),
        "pcbnew.InteractiveEdit.swap" if s.shown_selection().len() < 2 => Some("Select two or more items first."),
        _ if NEEDS_SELECTION.contains(&id) && s.shown_selection().is_empty() => Some("Select something first."),
        _ => None,
    }
}

fn family(s: &State) -> &'static str {
    if s.ui.view == View::Footprint { "footprint_item" } else { "board_item" }
}

fn form_command(s: &State, id: &str) -> Option<&'static str> {
    let footprint_view = s.ui.view == View::Footprint;
    let mut found = COMMANDS.iter().filter(|def| def.kicad_actions.contains(&id));
    let of_view = |name: &str| match s.ui.view {
        View::Footprint => name.starts_with("footprint"),
        View::Board => name.starts_with("board"),
        _ => !name.starts_with("board") && !name.starts_with("footprint"),
    };
    let preferred = found.clone().find(|def| of_view(def.name)).or_else(|| found.clone().find(|def| def.name.starts_with("footprint") == footprint_view));
    preferred.or_else(|| found.next()).map(|def| def.name)
}

impl State {
    fn expanded_selection(&mut self) -> Option<Vec<String>> {
        let ids: Vec<String> = self.shown_selection().iter().map(ToString::to_string).collect();
        let args = json!({ "ids": ids, "pixel": tools::per_point(self) });
        match self.engine.as_ref()?.query("board.expand_connection", &args) {
            Ok(result) => Some(result["ids"].as_array()?.iter().filter_map(|id| id.as_str().map(str::to_owned)).collect()),
            Err(error) => {
                self.toast("Select Connection", error.to_string(), false);
                None
            }
        }
    }

    fn select_connection(&mut self) {
        if let Some(ids) = self.expanded_selection() {
            self.set_selection(ids.iter().filter_map(|id| Kiid::parse(id)).collect::<HashSet<_>>());
        }
    }

    fn delete_full(&mut self) {
        if let Some(ids) = self.expanded_selection() {
            self.selected.clear();
            let command = format!("{}.delete", family(self));
            self.engine_call(Call { command, args: json!({ "ids": ids }) });
        }
    }

    pub(super) fn run_kicad_action(&mut self, id: &'static str) {
        if id == "common.Interactive.duplicate" && self.ui.view == View::Schematic {
            return tools::duplicate(self);
        }
        if id == "common.Interactive.duplicate" && self.ui.view == View::Symbol {
            return self.symbol_duplicate();
        }
        if let Some(reason) = disabled(self, id) {
            self.toast(reason, "", false);
            return;
        }
        match id {
            "pcbnew.InteractiveSelection.SelectConnection" => return self.select_connection(),
            "pcbnew.InteractiveEdit.deleteFull" => return self.delete_full(),
            "common.Interactive.duplicate" if matches!(self.ui.view, View::Board | View::Footprint | View::Schematic) => return tools::duplicate(self),
            "pcbnew.GlobalEdit.updateFootprint" => return self.run(Action::UpdateFootprints),
            "pcbnew.GlobalEdit.changeFootprint" => return self.run(Action::ChangeFootprints),
            _ => {}
        }
        if let Some(edit) = tools::edit_keys::of_id(id) {
            return tools::edit_keys::run(self, edit);
        }
        if let Some(command) = form_command(self, id) {
            self.ui.palette_open = true;
            palette::open_form(self, command);
        }
    }
}
