use crate::shell::State;

pub fn open(s: &mut State) {
    s.set_view(crate::shell::View::Schematic);
    s.open_footprint_assignment();
}

pub fn filtered(s: &mut State) {
    open(s);
    s.fp_toggle_filter(1);
}

pub fn assigned(s: &mut State) {
    open(s);
    s.fp_assign();
}
