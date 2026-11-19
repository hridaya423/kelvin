use kelvin_engine::core::Call;
use serde_json::json;

use super::super::State;
use super::super::model::SymbolAction;
use super::super::palette;

impl State {
    pub fn symbol_action(&mut self, action: SymbolAction) {
        match action {
            SymbolAction::UpdateFromLibrary => {
                let ids: Vec<String> = self.shown_selection().iter().map(ToString::to_string).collect();
                self.engine_call(Call { command: "symbol.update".into(), args: json!({ "ids": ids }) });
            }
            SymbolAction::Change => {
                self.ui.palette_open = true;
                palette::open_form(self, "symbol.update");
            }
        }
    }
}
