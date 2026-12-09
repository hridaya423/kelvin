use std::path::Path;

use super::{State, View, open};
use crate::fields_table::{Column, table};

fn pic_path() -> &'static str {
    crate::test_ref::demo("pic_programmer/pic_programmer.kicad_pro")
}

#[test]
fn an_attribute_that_a_sheet_sets_shows_on_and_the_cell_does_not_flip() {
    let source = Path::new(pic_path()).parent().unwrap();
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

fn opened_pic() -> State {
    let mut s = State::blank();
    s.install(open::open(Path::new(pic_path()), s.look(), None).unwrap());
    s.set_view(View::Schematic);
    s.open_fields_table();
    s
}

fn row_on_another_sheet(s: &mut State) -> usize {
    let current = s.sheets.as_ref().map(|sheets| sheets.entries[sheets.current].path.clone()).unwrap();
    let active = table(s).active.0;
    table(s).rows.iter().enumerate().position(|(at, row)| at != active && row.members.first().is_some_and(|member| member.sheet != current)).expect("a row lists a symbol of another sheet")
}

#[test]
fn moving_the_active_row_selects_its_symbols_on_the_sheet_that_holds_them() {
    let mut s = opened_pic();
    let row = row_on_another_sheet(&mut s);
    table(&mut s).probe = 1;
    let mut tx = rune::Tx::default();
    s.fields_table_activate(row, 0, &mut tx);
    let members = table(&mut s).rows[row].members.clone();
    let sheets = s.sheets.as_ref().unwrap();
    assert_eq!(sheets.entries[sheets.current].path, members[0].sheet, "the view goes to the sheet of the symbol");
    let ids: std::collections::HashSet<_> = members.iter().filter_map(|member| kelvin_engine::kiid::Kiid::parse(&member.id)).collect();
    assert!(ids.is_subset(&s.selected), "select mode selects every symbol of the row");
}

#[test]
fn highlight_mode_marks_the_first_symbol_and_no_mode_leaves_the_selection() {
    let mut s = opened_pic();
    let row = row_on_another_sheet(&mut s);
    let mut tx = rune::Tx::default();
    table(&mut s).probe = 2;
    s.fields_table_activate(row, 0, &mut tx);
    assert!(s.selected.is_empty(), "cross-probe off changes nothing");
    table(&mut s).probe = 0;
    let other = (0..table(&mut s).rows.len()).find(|&at| at != row && table(&mut s).rows[at].members.len() > 1).unwrap_or(row);
    s.fields_table_activate(other, 0, &mut tx);
    let first = kelvin_engine::kiid::Kiid::parse(&table(&mut s).rows[other].members[0].id).unwrap();
    assert!(s.selected.contains(&first), "highlight mode marks the first symbol of the row");
}

#[test]
fn opening_the_table_starts_on_the_row_of_the_selected_symbol() {
    let mut s = opened_pic();
    let last = table(&mut s).rows.len() - 1;
    let id = kelvin_engine::kiid::Kiid::parse(&table(&mut s).rows[last].members[0].id).unwrap();
    s.fields_table = None;
    s.set_selection([id].into_iter().collect());
    s.open_fields_table();
    assert_eq!(table(&mut s).active.0, last);
}

fn name_variant(s: &mut State, action: crate::fields_table::VariantAction, text: &str) {
    s.fields_table_variant_begin(action);
    table(s).variants.entry.as_mut().unwrap().input = rune::TextEdit::new(text);
    s.fields_table_variant_commit();
}

#[test]
fn the_variant_strip_adds_renames_copies_describes_and_deletes_the_variants_of_the_schematic() {
    use crate::fields_table::VariantAction;
    let mut s = opened_pic();
    assert!(table(&mut s).variants.names.is_empty(), "the project has no variant");
    assert!(table(&mut s).variants.is_default());
    name_variant(&mut s, VariantAction::Add, "Assembly B");
    assert_eq!(table(&mut s).variants.names, ["Assembly B"]);
    assert_eq!(table(&mut s).variants.current, "Assembly B", "a new variant becomes the current one");
    name_variant(&mut s, VariantAction::Description, "Without the sockets");
    assert_eq!(table(&mut s).variants.descriptions["Assembly B"], "Without the sockets");
    name_variant(&mut s, VariantAction::Rename, "Assembly C");
    assert_eq!(table(&mut s).variants.names, ["Assembly C"]);
    s.fields_table_variant_begin(VariantAction::Copy);
    assert_eq!(table(&mut s).variants.entry.as_ref().unwrap().input.text, "Assembly C_copy", "KiCad proposes the name with _copy");
    s.fields_table_variant_commit();
    assert_eq!(table(&mut s).variants.names.len(), 2);
    name_variant(&mut s, VariantAction::Add, "assembly c");
    assert!(table(&mut s).variants.entry.as_ref().unwrap().error.is_some(), "a name that exists without regard to case is refused");
    s.fields_table_variant_cancel();
    s.fields_table_variant_delete();
    assert_eq!(table(&mut s).variants.names, ["Assembly C_copy"]);
    assert!(table(&mut s).variants.is_default(), "the deleted current variant gives way to the default one");
    s.fields_table_choose_variant("Assembly C_copy");
    assert_eq!(table(&mut s).variants.current, "Assembly C_copy");
    s.fields_table_choose_variant(crate::fields_table::DEFAULT_VARIANT);
    assert!(table(&mut s).variants.is_default());
}

#[test]
fn a_cell_edit_while_a_variant_is_current_writes_the_value_of_the_variant_and_leaves_the_default() {
    use crate::fields_table::VariantAction;
    let mut s = opened_pic();
    let value = table(&mut s).columns.iter().position(|column| column.name == "Value").expect("the table lists Value");
    let before = table(&mut s).rows[0].cells[value].clone();
    name_variant(&mut s, VariantAction::Add, "Assembly B");
    let mut tx = rune::Tx::default();
    s.fields_table_begin(0, value, Some("variant-value"), &mut tx);
    assert!(table(&mut s).cell.is_some(), "a variant is edited through the table");
    s.fields_table_commit(crate::fields_table::Step::Stay, &mut tx);
    assert!(table(&mut s).rows.iter().any(|r| r.cells[value] == "variant-value"), "the table shows the value of the variant");
    s.fields_table_choose_variant(crate::fields_table::DEFAULT_VARIANT);
    assert_eq!(table(&mut s).rows[0].cells[value], before, "the default is unchanged");
    s.fields_table_choose_variant("Assembly B");
    assert!(table(&mut s).rows.iter().any(|r| r.cells[value] == "variant-value"), "the variant keeps its value");
    s.fields_table_history(false);
    assert!(table(&mut s).rows.iter().all(|r| r.cells[value] != "variant-value"), "undo takes the value of the variant back");
}

#[test]
fn the_output_file_name_of_the_export_tab_expands_text_variables_and_the_project_folder() {
    let source = Path::new(pic_path()).parent().unwrap();
    let directory = std::env::temp_dir().join(format!("kelvin-fields-table-export-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(&directory).unwrap();
    for entry in std::fs::read_dir(source).unwrap().filter_map(Result::ok).filter(|e| e.path().is_file()) {
        std::fs::copy(entry.path(), directory.join(entry.file_name())).unwrap();
    }
    let mut s = State::blank();
    s.install(open::open(&directory.join("pic_programmer.kicad_pro"), s.look(), None).unwrap());
    s.set_view(View::Schematic);
    s.open_fields_table();
    table(&mut s).export.output = rune::TextEdit::new("${KIPRJMOD}/bom-${PROJECTNAME}/${PROJECTNAME}-${CURRENT_DATE}.csv");
    s.fields_table_export();
    let written: Vec<_> = std::fs::read_dir(directory.join("bom-pic_programmer")).expect("the folder of the pattern is made").filter_map(Result::ok).collect();
    assert_eq!(written.len(), 1);
    let name = written[0].file_name().to_string_lossy().into_owned();
    assert!(name.starts_with("pic_programmer-") && name.ends_with(".csv") && !name.contains('$'), "{name}");
    table(&mut s).export.output = rune::TextEdit::new("${KIPRJMOD}/titled/${COMPANY}-rev${REVISION}-${ISSUE_DATE}.csv");
    s.fields_table_export();
    assert!(directory.join("titled/KiCad-rev2-05 jan 2014.csv").is_file(), "the title block of the current sheet gives the variables of the file name");
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn the_export_runs_beside_the_frame_and_writes_the_text_of_the_preview_of_an_unsaved_design() {
    let source = Path::new(pic_path()).parent().unwrap();
    let directory = std::env::temp_dir().join(format!("kelvin-fields-table-beside-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(&directory).unwrap();
    for entry in std::fs::read_dir(source).unwrap().filter_map(Result::ok).filter(|e| e.path().is_file()) {
        std::fs::copy(entry.path(), directory.join(entry.file_name())).unwrap();
    }
    let mut s = State::blank();
    s.install(open::open(&directory.join("pic_programmer.kicad_pro"), s.look(), None).unwrap());
    s.set_view(View::Schematic);
    s.open_fields_table();
    let value = table(&mut s).columns.iter().position(|column| column.name == "Value").expect("the table lists Value");
    let mut tx = rune::Tx::default();
    s.fields_table_begin(0, value, Some("not-saved-yet"), &mut tx);
    s.fields_table_commit(crate::fields_table::Step::Stay, &mut tx);
    s.fields_table_tab(crate::fields_table::Tab::Export);
    let preview = table(&mut s).export.preview.clone();
    assert!(preview.contains("not-saved-yet"), "{preview}");
    table(&mut s).export.output = rune::TextEdit::new("${KIPRJMOD}/beside/bom.csv");
    s.waker = Some(std::sync::Arc::new(|| {}));
    s.fields_table_export();
    assert_eq!(s.palette.exports.len(), 1, "the export runs beside the frame");
    s.fields_table_export();
    assert!(table(&mut s).status.is_some(), "the second export of the same file is refused");
    assert_eq!(s.palette.exports.len(), 1);
    let started = std::time::Instant::now();
    while !s.palette.exports.is_empty() {
        crate::shell::palette::form_export::poll(&mut s);
        assert!(started.elapsed().as_secs() < 60, "the export did not end");
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    assert_eq!(std::fs::read_to_string(directory.join("beside/bom.csv")).unwrap(), preview);
    assert_eq!(std::fs::read_dir(directory.join("beside")).unwrap().count(), 1, "no temporary file is left");
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn closing_the_fields_table_without_a_project_shows_no_toast_after_a_sort() {
    let source = Path::new(pic_path()).parent().unwrap();
    let directory = std::env::temp_dir().join(format!("kelvin-fields-table-no-project-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(&directory).unwrap();
    for entry in std::fs::read_dir(source).unwrap().filter_map(Result::ok).filter(|e| e.path().is_file()) {
        std::fs::copy(entry.path(), directory.join(entry.file_name())).unwrap();
    }
    std::fs::remove_file(directory.join("pic_programmer.kicad_pro")).unwrap();
    let mut s = State::blank();
    s.install(open::open(&directory.join("pic_programmer.kicad_sch"), s.look(), None).unwrap());
    assert!(s.engine.as_ref().unwrap().project.is_none(), "the sheet opened without its project");
    s.set_view(View::Schematic);
    s.open_fields_table();
    let column = table(&mut s).columns.iter().position(|column| column.name != "${ITEM_NUMBER}").expect("a sortable column");
    s.fields_table_sort(column);
    s.close_fields_table();
    assert!(!s.ui.toasts.iter().any(|toast| toast.detail.contains("no project file")), "toasts: {:?}", s.ui.toasts.iter().map(|toast| (toast.title.clone(), toast.detail.clone())).collect::<Vec<_>>());
    let _ = std::fs::remove_dir_all(&directory);
}
