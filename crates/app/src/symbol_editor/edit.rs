// The edits of the symbol view's tools: each is one engine command on the open symbol, as the symbol editor's tools
// (eeschema/tools/symbol_editor_edit_tool.cpp, symbol_editor_move_tool.cpp, symbol_editor_drawing_tools.cpp) commit one
// undo step each.

use kelvin_engine::kiid::Kiid;
use serde_json::{Value, json};

use crate::shell::State;

impl State {
    /// The reason that the drawing of the open symbol cannot change, if it cannot: a derived symbol draws its parent.
    pub fn symbol_drawing_locked(&self) -> Option<String> {
        let editor = &self.symbol_editor;
        let name = editor.open.as_deref()?.split_once(':')?.1;
        (!editor.parent.is_empty()).then(|| format!("{name} derives from {}; its drawing is the parent's. Edit {} or flatten {name} first.", editor.parent, editor.parent))
    }

    /// One engine command on the open symbol; a refusal shows as a toast and the drawing stays as it was.
    pub fn symbol_call(&mut self, command: &str, mut args: Value) -> bool {
        let Some((library, symbol)) = self.symbol_editor.open.as_deref().and_then(|lib_id| lib_id.split_once(':')).map(|(a, b)| (a.to_owned(), b.to_owned())) else { return false };
        args["library"] = json!(library);
        args["symbol"] = json!(symbol);
        match self.apply_symbol_call(command, args) {
            Ok(()) => true,
            Err(reason) => {
                self.toast("Not done", reason, false);
                false
            }
        }
    }

    /// `command` on the parts `ids` name: the draw items by id, the fields by name.
    pub fn symbol_edit_parts(&mut self, command: &str, ids: &[Kiid], mut extra: Value) -> bool {
        let parts = &self.symbol_editor.parts;
        let picked = || ids.iter().filter_map(|id| parts.iter().find(|p| p.id == *id));
        let items: Vec<String> = picked().filter(|p| p.field.is_none()).map(|p| p.id.to_string()).collect();
        let fields: Vec<&str> = picked().filter_map(|p| p.field.as_deref()).collect();
        if items.is_empty() && fields.is_empty() {
            return false;
        }
        extra["ids"] = json!(items);
        extra["fields"] = json!(fields);
        self.symbol_call(command, extra)
    }

    /// `command` on the parts that the view shows selected.
    pub fn symbol_edit_selection(&mut self, command: &str, extra: Value) -> bool {
        let ids = self.shown_selection();
        self.symbol_edit_parts(command, &ids, extra)
    }

    /// The selection takes the part with `id`, as pressing its row in the pin list does.
    pub fn select_symbol_part(&mut self, id: Kiid) {
        self.set_selection([id].into_iter().collect());
    }
}
