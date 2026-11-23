use crate::shell::State;

pub fn open(s: &mut State) {
    s.set_view(crate::shell::View::Schematic);
    s.open_footprint_assignment();
    s.fp_wait();
}

pub fn loading(s: &mut State) {
    s.set_view(crate::shell::View::Schematic);
    s.open_footprint_assignment_pending(62, 155);
}

pub fn filtered(s: &mut State) {
    open(s);
    s.fp_toggle_filter(1);
}

pub fn assigned(s: &mut State) {
    open(s);
    s.fp_assign();
}

pub fn equ(s: &mut State) {
    open(s);
    s.fp_equ_toggle();
    s.fp_equ_add_named("Resistor_SMD.equ");
    s.fp_equ_add_named("${KIPRJMOD}/parts.equ");
}

pub fn three_d(s: &mut State) {
    open(s);
    s.fp_show_3d(true);
}

pub fn pin_functions(s: &mut State) {
    open(s);
    let at = s.assign.as_ref().and_then(|assign| assign.model.netlist.components.iter().position(|component| component.nets.iter().any(|net| !net.pin_function.is_empty())));
    if let Some(at) = at {
        s.fp_select(at);
    }
    s.assign.as_mut().expect("the tool is open").search = rune::TextEdit::new("D_DO-35_SOD27_P7.62mm");
    s.fp_refresh(false);
}
