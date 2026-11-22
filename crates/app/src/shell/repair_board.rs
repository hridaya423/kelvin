// Port of KiCad 10.0.8 pcbnew/tools/board_editor_control.cpp (BOARD_EDITOR_CONTROL::RepairBoard: the message after the repair).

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
        let duplicates = self.last_output["duplicates"].as_u64().unwrap_or(0);
        if duplicates == 0 {
            self.toast("Repair Board", "No board problems found.", false);
        } else {
            self.toast(format!("{duplicates} potential problems repaired."), format!("{duplicates} duplicate IDs replaced."), true);
        }
    }
}
