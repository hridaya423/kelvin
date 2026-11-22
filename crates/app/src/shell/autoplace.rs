// Port of KiCad 10.0.8 pcbnew/autorouter/autoplace_tool.cpp (AUTOPLACE_TOOL::autoplaceSelected, autoplaceOffboard): the two actions of the Place menu.

use kelvin_engine::core::Call;
use serde_json::json;

use super::{State, View};

impl State {
    pub(super) fn autoplace(&mut self, selected: bool) {
        if self.ui.view != View::Board {
            return;
        }
        let args = if selected {
            let ids: Vec<String> = self.shown_selection().iter().map(ToString::to_string).collect();
            json!({ "ids": ids })
        } else {
            json!({})
        };
        let command = if selected { "board.autoplace_selected" } else { "board.autoplace_offboard" };
        if let Err(error) = self.engine_apply(Call { command: command.into(), args }) {
            self.toast("Autoplace Footprints", error, false);
            return;
        }
        let placed = self.last_output["placed"].as_array().map_or(0, Vec::len);
        self.toast("Autoplace Footprints", format!("{placed} footprints placed."), true);
    }
}
