use crate::shell::{State, View};

pub fn open(s: &mut State) {
    s.set_view(View::Board);
    s.open_footprint_viewer();
    s.fpv_click_library("Resistor_SMD");
    s.fpv_click_footprint("R_0603_1608Metric");
}

pub fn filtered(s: &mut State) {
    open(s);
    s.footprint_viewer.as_mut().expect("the viewer is open").footprint_filter = rune::TextEdit::new("0805");
    s.fpv_recreate_footprints();
}

pub fn three_d(s: &mut State) {
    open(s);
    s.fpv_show_3d(true);
}
