use std::path::Path;

use serde_json::json;

use super::palette::form::{self, Outcome};
use super::{State, View, open};

const SUBSHEETS: &str = "D:/kelvin/ref/kicad/demos/simulation/subsheets";

fn components(text: &str) -> usize {
    text.lines().filter(|line| !line.is_empty() && !line.starts_with(['*', '.'])).count()
}

fn export(s: &mut State, directory: &Path, current_sheet_as_root: bool) -> String {
    let _ = std::fs::remove_dir_all(directory);
    s.export_netlist();
    let form = s.palette.form.as_mut().expect("File > Export Netlist opens its form on the schematic view");
    form.export.as_mut().unwrap().path = rune::TextEdit::new(directory.to_string_lossy().as_ref());
    form.choose("format", "spice");
    form.toggle("current_sheet_as_root", current_sheet_as_root);
    form::check(s);
    form::apply(s);
    let outcome = s.palette.form.as_ref().map(|form| matches!(form.outcome, Outcome::Failed(_)));
    assert!(s.palette.form.is_none(), "the export ran and closed the form: {outcome:?}");
    std::fs::read_to_string(directory.join("mainsheet.cir")).unwrap()
}

#[test]
fn use_current_sheet_as_root_is_a_spice_option_that_lists_the_sheet_on_view_and_the_sheets_below_it() {
    let source = Path::new(SUBSHEETS);
    if !source.is_dir() {
        return;
    }
    let work = std::env::temp_dir().join(format!("kelvin-netlist-form-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&work);
    std::fs::create_dir_all(&work).unwrap();
    for entry in std::fs::read_dir(source).unwrap().filter_map(Result::ok).filter(|e| e.path().is_file()) {
        std::fs::copy(entry.path(), work.join(entry.file_name())).unwrap();
    }
    let mut s = State::blank();
    s.install(open::open(&work.join("mainsheet.kicad_pro"), s.look(), None).unwrap());
    s.set_view(View::Schematic);
    assert!(super::netlist::shown(&json!({ "format": "spice" }), "current_sheet_as_root"));
    assert!(super::netlist::shown(&json!({ "format": "spicemodel" }), "current_sheet_as_root"));
    assert!(!super::netlist::shown(&json!({ "format": "kicadsexpr" }), "current_sheet_as_root"), "the box belongs to the two SPICE formats");
    let whole = export(&mut s, &work.join("out-whole"), false);
    assert_eq!(export(&mut s, &work.join("out-root"), true), whole, "the root sheet on view gives the whole netlist");
    assert!(s.sheets.as_mut().unwrap().go(1), "the project has a sub sheet");
    let part = export(&mut s, &work.join("out-part"), true);
    assert!(components(&part) > 0 && components(&part) < components(&whole), "{} against {}", components(&part), components(&whole));
    let _ = std::fs::remove_dir_all(&work);
}
