use rune::Tx;

use super::{Filter, NUMBER, table};
use crate::shell::State;

fn open_on_symbol(s: &mut State) {
    s.show_symbol_editor();
    s.open_library_symbol("Amplifier_Operational:LM2904".into(), true);
    s.open_pin_table();
}

pub fn open(s: &mut State) {
    open_on_symbol(s);
}

pub fn striped(s: &mut State) {
    s.ui.common.appearance_grid_striping = true;
    open_on_symbol(s);
}

pub fn unit_only(s: &mut State) {
    open_on_symbol(s);
    if s.pin_table.is_some() {
        s.pin_table_filter(Filter::Unit);
    }
}

pub fn edited(s: &mut State) {
    open_on_symbol(s);
    if s.pin_table.is_none() {
        return;
    }
    let mut tx = Tx::default();
    s.pin_table_begin(0, 1, Some("OUT_A"), &mut tx);
    s.pin_table_commit(1, 0, &mut tx);
    s.pin_table_begin(1, 7, Some("5.08"), &mut tx);
    s.pin_table_commit(0, 0, &mut tx);
    s.pin_table_begin(2, 2, None, &mut tx);
    s.pin_table_add();
}

pub fn duplicate(s: &mut State) {
    open_on_symbol(s);
    if s.pin_table.is_none() {
        return;
    }
    s.pin_table_add();
    let t = table(s);
    let at = t.rows.len() - 1;
    t.rows[at].cells[NUMBER] = "1".to_owned();
}

pub fn grouped_by_name(s: &mut State) {
    open_on_symbol(s);
    if s.pin_table.is_none() {
        return;
    }
    s.pin_table_group_by_name();
}

pub fn grouped_selected(s: &mut State) {
    open_on_symbol(s);
    if s.pin_table.is_none() {
        return;
    }
    s.pin_table_mark(1);
    s.pin_table_mark(3);
    s.pin_table_group_selected();
}

pub fn import_errors(s: &mut State) {
    open_on_symbol(s);
    if s.pin_table.is_none() {
        return;
    }
    s.pin_table_read(super::transfer::Source::Text("Number\tColour\n30\tred\n"));
}
