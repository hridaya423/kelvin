use crate::shell::{State, View};

pub fn bus(s: &mut State) {
    s.set_view(View::Schematic);
    s.show_bus_syntax_help();
}
