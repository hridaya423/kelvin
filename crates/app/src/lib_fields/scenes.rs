use rune::TextEdit;

use crate::shell::State;

const OPEN: &str = "Amplifier_Operational:LM358";

fn open_on_symbol(s: &mut State, related: bool) {
    s.show_symbol_editor();
    s.open_library_symbol(OPEN.into(), true);
    s.open_lib_fields(related);
}

pub fn open(s: &mut State) {
    open_on_symbol(s, false);
}

pub fn related(s: &mut State) {
    open_on_symbol(s, true);
}

pub fn edited(s: &mut State) {
    open_on_symbol(s, false);
    let t = super::table(s);
    t.filter = TextEdit::new("LM358*");
    s.lib_fields_filter();
    let t = super::table(s);
    if let (Some(&at), Some(column)) = (t.shown_rows.first(), t.columns.iter().position(|column| column.name == "Keywords")) {
        t.rows[at].cells[column] = "dual operational amplifier".to_owned();
    }
    if let (Some(&at), Some(column)) = (t.shown_rows.first(), t.columns.iter().position(|column| column.name == "${EXCLUDE_FROM_BOM}")) {
        t.rows[at].cells[column] = "1".to_owned();
    }
}

pub fn field(s: &mut State) {
    open_on_symbol(s, true);
    let mut tx = rune::Tx::default();
    super::table(s).new_field = TextEdit::new("Manufacturer");
    s.lib_fields_add(&mut tx);
}

pub fn grouped(s: &mut State) {
    open_on_symbol(s, false);
    super::table(s).filter = TextEdit::new("LM3*");
    s.lib_fields_filter();
    if let Some(column) = super::table(s).columns.iter().position(|column| column.name == "Reference") {
        s.lib_fields_group_by(column);
    }
    s.lib_fields_grouping();
    s.lib_fields_expand(0);
}
