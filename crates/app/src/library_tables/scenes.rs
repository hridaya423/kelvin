use kelvin_engine::library::LibraryKind;
use kelvin_engine::project::library_table::{LibraryTable, LibraryTableRow, LibraryTableType};
use rune::TextEdit;

use crate::shell::State;

pub fn symbols(s: &mut State) {
    s.open_library_tables(LibraryKind::Symbol);
}

pub fn design_blocks(s: &mut State) {
    s.run(crate::shell::keymap::Action::ManageDesignBlockLibraries);
    s.library_tables_tab(1);
    s.library_tables_add();
    let row = s.library_tables.as_ref().expect("open").side().map_or(0, |side| side.entries.len()) - 1;
    super::edit_of(s, row, super::NICKNAME).clone_from(&TextEdit::new("Extra"));
    super::edit_of(s, row, super::URI).clone_from(&TextEdit::new("${KIPRJMOD}/extra.kicad_blocks"));
    super::edit_of(s, row, super::FORMAT).clone_from(&TextEdit::new("KiCad"));
}

pub fn project(s: &mut State) {
    s.open_library_tables(LibraryKind::Symbol);
    s.library_tables_tab(1);
}

pub fn bad_row(s: &mut State) {
    s.open_library_tables(LibraryKind::Symbol);
    s.library_tables_add();
    let row = s.library_tables.as_ref().expect("open").side().map_or(0, |side| side.entries.len()) - 1;
    super::edit_of(s, row, super::URI).clone_from(&TextEdit::new("${KIPRJMOD}/new.kicad_sym"));
}

pub fn error(s: &mut State) {
    bad_row(s);
    s.library_tables_ok();
}

pub fn filter(s: &mut State) {
    s.open_library_tables(LibraryKind::Symbol);
    super::filter_of(s).clone_from(&TextEdit::new("power"));
}

pub fn footprints(s: &mut State) {
    s.open_library_tables(LibraryKind::Footprint);
}

pub fn migrate(s: &mut State) {
    s.open_library_tables(LibraryKind::Symbol);
    s.library_tables_add();
    let row = s.library_tables.as_ref().expect("open").selected.unwrap_or_default();
    for (column, text) in [(super::NICKNAME, "old_parts"), (super::URI, "${KIPRJMOD}/old_parts.lib"), (super::FORMAT, "Legacy")] {
        super::edit_of(s, row, column).clone_from(&TextEdit::new(text));
    }
    s.library_tables_migrate();
}

pub fn options(s: &mut State) {
    s.open_library_tables(LibraryKind::Footprint);
    s.library_tables_select(0);
    super::edit_of(s, 0, super::OPTIONS).clone_from(&TextEdit::new("debug_level=2|username=reader"));
    s.library_tables_edit_options();
    s.options_choose(4);
}

pub fn nested(s: &mut State) {
    s.open_library_tables(LibraryKind::Symbol);
    s.library_tables_tab(1);
    let Some(directory) = s.engine.as_ref().and_then(|engine| engine.project.as_ref()).and_then(|project| project.path.parent().map(std::path::Path::to_path_buf)) else { return };
    let inner = LibraryTableRow { nickname: "vendor_parts".into(), library_type: "KiCad".into(), uri: "${KIPRJMOD}/vendor_parts.kicad_sym".into(), description: "Parts from the vendor".into(), ..LibraryTableRow::default() };
    let table = LibraryTable { table_type: LibraryTableType::Symbol, version: Some(7), rows: vec![inner] };
    std::fs::write(directory.join("vendor-sym-table"), table.write()).expect("scene library_tables nested: write vendor-sym-table");
    s.library_tables_add();
    let row = s.library_tables.as_ref().expect("open").selected.unwrap_or_default();
    for (column, text) in [(super::NICKNAME, "vendor"), (super::URI, "${KIPRJMOD}/vendor-sym-table"), (super::FORMAT, "Table")] {
        super::edit_of(s, row, column).clone_from(&TextEdit::new(text));
    }
    s.library_tables_open_table();
}
