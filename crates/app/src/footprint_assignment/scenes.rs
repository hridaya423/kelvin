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
