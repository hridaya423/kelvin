use serde_json::json;

use crate::shell::State;

fn open_on(s: &mut State, lib_id: &str) {
    s.show_symbol_editor();
    s.open_library_symbol(lib_id.into(), true);
}

pub fn warnings(s: &mut State) {
    open_on(s, "Device:R");
    s.symbol_call("lib_pin.add", json!({ "at": [0, 0], "number": "1", "name": "again" }));
    s.symbol_call("lib_pin.add", json!({ "at": [2_540_000, 0], "number": "3", "name": "off grid", "length": 1_000_000 }));
    s.open_symbol_checker();
}

pub fn clean(s: &mut State) {
    open_on(s, "Device:R");
    s.open_symbol_checker();
}
