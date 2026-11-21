use std::path::Path;

use super::{State, View, open};
use crate::fields_table::{Column, table};

const PIC: &str = "D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro";

#[test]
fn an_attribute_that_a_sheet_sets_shows_on_and_the_cell_does_not_flip() {
    let Some(source) = Path::new(PIC).parent().filter(|directory| directory.is_dir()) else { return };
    let directory = std::env::temp_dir().join(format!("kelvin-fields-table-inherited-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(&directory).unwrap();
    for entry in std::fs::read_dir(source).unwrap().filter_map(Result::ok).filter(|e| e.path().is_file()) {
        std::fs::copy(entry.path(), directory.join(entry.file_name())).unwrap();
    }
    let root = directory.join("pic_programmer.kicad_sch");
    let text = std::fs::read_to_string(&root).unwrap().replace("
", "
");
    let start = text.find("
	(sheet").or_else(|| text.find("
  (sheet")).expect("the root sheet holds a sheet");
    let block = &text[start..];
    let at = block.find("(dnp no)").expect("a sheet states its dnp attribute");
    let marked = format!("{}{}(dnp yes){}", &text[..start], &block[..at], &block[at + "(dnp no)".len()..]);
    std::fs::write(&root, marked).unwrap();
    let mut s = State::blank();
    s.install(open::open(&directory.join("pic_programmer.kicad_pro"), s.look(), None).unwrap());
    s.set_view(View::Schematic);
    s.open_fields_table();
    table(&mut s).columns.push(Column { name: "${DNP}".into(), label: "DNP".into(), show: true, group_by: false });
    s.fields_table_load();
    let column = table(&mut s).columns.iter().position(|column| column.name == "${DNP}").expect("the table lists the DNP attribute");
    let held = table(&mut s).rows.iter().position(|row| row.inherited.get(column) == Some(&true)).expect("the symbols of the marked sheet inherit the attribute");
    assert!(table(&mut s).rows.iter().any(|row| row.inherited.get(column) != Some(&true)), "the other symbols do not");
    assert_eq!(table(&mut s).rows[held].cells[column], "1", "the cell shows the effective state");
    let mut tx = rune::Tx::default();
    s.fields_table_begin(held, column, None, &mut tx);
    assert_eq!(table(&mut s).rows[held].cells[column], "1", "a press changes nothing");
    assert!(table(&mut s).status.as_ref().is_some_and(|status| status.text.starts_with("A sheet of the hierarchy")), "the status names the reason");
    assert!(!s.engine.as_ref().unwrap().can_undo(), "no edit was made");
}
