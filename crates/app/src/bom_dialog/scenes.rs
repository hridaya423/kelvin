use crate::shell::{State, View};

fn open_on_sheet(s: &mut State) {
    s.set_view(View::Schematic);
    s.open_bom_dialog();
}

pub fn open(s: &mut State) {
    open_on_sheet(s);
    s.bom_dialog_select(1);
}

pub fn run(s: &mut State) {
    open_on_sheet(s);
    s.bom_dialog_select(1);
    s.bom_dialog_generate();
}

pub fn missing(s: &mut State) {
    open_on_sheet(s);
    if let Some(dialog) = s.bom_dialog.as_mut() {
        dialog.entries.push(super::Entry::from_setting(&serde_json::json!({ "name": "bom_for_the_shop", "path": "bom_for_the_shop.py" })));
    }
    let last = s.bom_dialog.as_ref().map_or(0, |dialog| dialog.entries.len() - 1);
    s.bom_dialog_select(last);
}
