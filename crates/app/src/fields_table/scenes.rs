use rune::{TextEdit, Tx};

use super::{Step, table};
use crate::shell::{State, View};

fn open_on_sheet(s: &mut State) {
    s.set_view(View::Schematic);
    s.open_fields_table();
}

pub fn open(s: &mut State) {
    open_on_sheet(s);
}

pub fn grouped(s: &mut State) {
    open_on_sheet(s);
    if s.fields_table.is_some() {
        s.fields_table_group_symbols();
    }
}

pub fn filter(s: &mut State) {
    open_on_sheet(s);
    if s.fields_table.is_none() {
        return;
    }
    table(s).filter = TextEdit::new("R1*");
    s.fields_table_filter();
}

/// The Value cell of the first row in its editor.
pub fn edit(s: &mut State) {
    open_on_sheet(s);
    let Some(column) = s.fields_table.as_ref().and_then(|t| t.shown().into_iter().find(|(_, c)| c.name == "Value").map(|(at, _)| at)) else { return };
    let mut tx = Tx::default();
    s.fields_table_begin(0, column, None, &mut tx);
}

/// An edit that committed with Enter: the footer says what changed and offers Undo, and the next row is active.
pub fn edited(s: &mut State) {
    open_on_sheet(s);
    let Some(column) = s.fields_table.as_ref().and_then(|t| t.shown().into_iter().find(|(_, c)| c.name == "Value").map(|(at, _)| at)) else { return };
    let mut tx = Tx::default();
    s.fields_table_begin(0, column, Some("4k7"), &mut tx);
    s.fields_table_commit(Step::Down, &mut tx);
}

/// A user field added and open in the field list, and a second Add that the table refuses.
pub fn field(s: &mut State) {
    open_on_sheet(s);
    if s.fields_table.is_none() {
        return;
    }
    let mut tx = Tx::default();
    table(s).new_field = TextEdit::new("MPN");
    s.fields_table_add_field(&mut tx);
    let Some(at) = table(s).columns.iter().position(|c| c.name == "MPN") else { return };
    s.fields_table_select_field(at);
    table(s).new_field = TextEdit::new("MPN");
    s.fields_table_add_field(&mut tx);
}

/// A mandatory field open: its name and its removal are disabled with the reason.
pub fn mandatory(s: &mut State) {
    open_on_sheet(s);
    let Some(at) = s.fields_table.as_ref().and_then(|t| t.columns.iter().position(|c| c.name == "Footprint")) else { return };
    s.fields_table_select_field(at);
}

pub fn none(s: &mut State) {
    open_on_sheet(s);
    if s.fields_table.is_none() {
        return;
    }
    table(s).filter = TextEdit::new("ZZZ*");
    s.fields_table_filter();
}
