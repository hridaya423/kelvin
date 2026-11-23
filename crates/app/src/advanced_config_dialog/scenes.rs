use rune::TextEdit;

use crate::shell::State;

pub fn open(s: &mut State) {
    s.open_edit_advanced_config();
    s.advanced_config_toggle(0);
}

pub fn changed(s: &mut State) {
    s.open_edit_advanced_config();
    let dialog = s.edit_advanced_config.as_mut().expect("open");
    let index = crate::advanced_config_dialog::order().into_iter().find(|&index| kelvin_engine::project::advanced_entries::ENTRIES[index].key == "DRCEpsilon").expect("the key exists");
    dialog.edits[index] = TextEdit::new("0.002");
    let key = kelvin_engine::project::advanced_entries::ENTRIES[index].key;
    dialog.entries.set(key, "0.002");
    dialog.filter = TextEdit::new("drc");
}
