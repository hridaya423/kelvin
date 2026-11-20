use kelvin_engine::library::LibraryKind;
use rune::TextEdit;

use crate::shell::State;

pub fn symbols(s: &mut State) {
    s.open_library_tables(LibraryKind::Symbol);
}

pub fn project(s: &mut State) {
    s.open_library_tables(LibraryKind::Symbol);
    s.library_tables_tab(1);
}

pub fn error(s: &mut State) {
    s.open_library_tables(LibraryKind::Symbol);
    s.library_tables_add();
    let row = s.library_tables.as_ref().expect("open").side().map_or(0, |side| side.entries.len()) - 1;
    super::edit_of(s, row, super::URI).clone_from(&TextEdit::new("${KIPRJMOD}/new.kicad_sym"));
    s.library_tables_ok();
}

pub fn footprints(s: &mut State) {
    s.open_library_tables(LibraryKind::Footprint);
}
