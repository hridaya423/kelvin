use crate::shell::{State, View};

pub fn open(s: &mut State) {
    s.set_view(View::Schematic);
    s.open_symbol_viewer();
    s.sv_click_library("Device");
    s.sv_click_symbol("R");
}

pub fn filtered(s: &mut State) {
    open(s);
    s.symbol_viewer.as_mut().expect("the viewer is open").symbol_filter = rune::TextEdit::new("capacitor");
    s.sv_recreate_symbols();
}

pub fn units(s: &mut State) {
    s.set_view(View::Schematic);
    s.open_symbol_viewer();
    s.sv_click_library("74xx");
    s.sv_click_symbol("74LS00");
    s.sv_choose_unit("Unit C");
    s.sv_choose_body_style("Alternate");
}
