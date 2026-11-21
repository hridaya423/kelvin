use rune::TextEdit;

use super::Tab;
use crate::shell::State;

fn open_on(s: &mut State, lib_id: &str) {
    s.show_symbol_editor();
    s.open_library_symbol(lib_id.into(), true);
    s.open_lib_properties();
}

pub fn general(s: &mut State) {
    open_on(s, "Amplifier_Operational:LM2904");
    if let Some(p) = s.lib_properties.as_mut() {
        p.keywords = TextEdit::new("dual opamp");
    }
}

pub fn fields(s: &mut State) {
    open_on(s, "Amplifier_Operational:LM2904");
    s.lib_properties_tab(Tab::Fields);
    s.lib_properties_add_field();
}

pub fn units(s: &mut State) {
    open_on(s, "Amplifier_Operational:LM2904");
    s.lib_properties_tab(Tab::Units);
}

pub fn derived(s: &mut State) {
    open_on(s, "Amplifier_Operational:LM358");
    s.lib_properties_tab(Tab::Units);
}

pub fn sim_model(s: &mut State) {
    open_on(s, "Device:R");
    s.lib_properties_tab(Tab::Fields);
    s.lib_properties_edit_sim_model();
}
