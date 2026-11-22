// Port of KiCad 10.0.8 pcbnew/tools/board_editor_control.cpp (BOARD_EDITOR_CONTROL::RepairBoard) and pcbnew/tools/footprint_editor_control.cpp
// (FOOTPRINT_EDITOR_CONTROL::RepairFootprint): the messages after the repair.

use kelvin_engine::core::Call;
use serde_json::json;

use super::{State, View};

impl State {
    pub(super) fn repair_board(&mut self) {
        if self.ui.view != View::Board {
            return;
        }
        let call = Call { command: "board.repair_board".into(), args: json!({}) };
        if let Err(error) = self.engine_apply(call) {
            self.toast("Not done", error, false);
            return;
        }
        self.report_repair("Repair Board", "No board problems found.");
    }

    pub(super) fn repair_footprint(&mut self) {
        let Some(document) = self.footprint_editor.open.clone().filter(|_| self.ui.view == View::Footprint) else {
            self.toast("Repair Footprint", "Open a footprint in the footprint editor first.", false);
            return;
        };
        let call = Call { command: "footprint.repair_footprint".into(), args: json!({ "document": document }) };
        if let Err(error) = self.engine_apply(call) {
            self.toast("Not done", error, false);
            return;
        }
        self.report_repair("Repair Footprint", "No footprint problems found.");
    }

    fn report_repair(&mut self, title: &str, none: &str) {
        let duplicates = self.last_output["duplicates"].as_u64().unwrap_or(0);
        if duplicates == 0 {
            self.toast(title, none, false);
        } else {
            self.toast(format!("{duplicates} potential problems repaired."), format!("{duplicates} duplicate IDs replaced."), true);
        }
    }
}
