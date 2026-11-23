use crate::shell::{State, View, tools};

pub fn open(s: &mut State) {
    s.set_view(View::Board);
    tools::place_tuning_patterns(s, 2);
    s.open_generators_dialog();
}

pub fn selected(s: &mut State) {
    open(s);
    let ids: Vec<_> = s.generators_tables().into_iter().flat_map(|table| table.rows).map(|row| row.id).collect();
    if let [first, second, ..] = ids[..] {
        s.generators_row(first, false);
        s.generators_row(second, true);
    }
}
