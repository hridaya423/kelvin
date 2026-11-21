use rune::Tx;

use crate::shell::State;

fn open_on_footprint(s: &mut State, lib_id: &str) {
    s.show_footprint_editor();
    s.open_library_footprint(lib_id.into(), true);
    s.open_pad_table();
}

pub fn open(s: &mut State) {
    open_on_footprint(s, "Package_SO:SOIC-8_3.9x4.9mm_P1.27mm");
}

pub fn edited(s: &mut State) {
    open_on_footprint(s, "footprints:TO-92");
    if s.pad_table.is_none() {
        return;
    }
    let mut tx = Tx::default();
    s.pad_table_begin(0, 0, Some("B"), &mut tx);
    s.pad_table_commit(1, 0, &mut tx);
    s.pad_table_begin(1, 7, Some("0.9"), &mut tx);
    s.pad_table_commit(0, 0, &mut tx);
    s.pad_table_begin(2, 2, None, &mut tx);
}

pub fn duplicate(s: &mut State) {
    open_on_footprint(s, "Package_SO:SOIC-8_3.9x4.9mm_P1.27mm");
    if let Some(t) = s.pad_table.as_mut() {
        t.rows[1].cells[0] = t.rows[0].cells[0].clone();
    }
}
