// Port of KiCad 10.0.8 pcbnew/tools/global_edit_tool.cpp (GLOBAL_EDIT_TOOL::Migrate3DModels) and pcbnew/dialogs/dialog_migrate_3d_models.cpp (the Replace button with the
// best candidate of every row selected).

use kelvin_engine::core::Call;
use serde_json::json;

use super::{State, View};

impl State {
    pub(super) fn migrate_3d_models(&mut self) {
        if self.ui.view != View::Board {
            return;
        }
        let call = Call { command: "board.migrate_3d_models".into(), args: json!({}) };
        if let Err(error) = self.engine_apply(call) {
            self.toast("Not done", error, false);
            return;
        }
        let references = self.last_output["replaced"].as_u64().unwrap_or(0);
        if references == 0 {
            self.toast("Migrate 3D Models", "No VRML model that a search path misses has a STEP candidate.", false);
        } else {
            let names = self.last_output["names"].as_u64().unwrap_or(0);
            self.toast("Migrate 3D model references", format!("{references} references of {names} VRML models now point at STEP models."), true);
        }
    }
}
