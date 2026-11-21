use std::path::{Path, PathBuf};

use serde_json::json;

use super::palette::form::{self, Outcome};
use super::plot::to_open;
use super::{State, View, open};

const PIC: &str = "D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro";

fn schematic() -> Option<State> {
    let path = Path::new(PIC);
    if !path.is_file() {
        return None;
    }
    let mut s = State::blank();
    s.install(open::open(path, s.look(), None).unwrap());
    s.set_view(View::Schematic);
    Some(s)
}

fn plot_current_page_svg(s: &mut State, directory: &Path) -> String {
    let _ = std::fs::remove_dir_all(directory);
    s.plot();
    let form = s.palette.form.as_mut().expect("File > Plot opens its form on the schematic view");
    form.export.as_mut().unwrap().path = rune::TextEdit::new(directory.to_string_lossy().as_ref());
    form.choose("format", "svg");
    form.toggle("plot_all", false);
    form::check(s);
    form::apply(s);
    let outcome = s.palette.form.as_ref().map(|form| format!("{:?}", matches!(form.outcome, Outcome::Failed(_))));
    assert!(s.palette.form.is_none(), "the plot ran and closed the form: {outcome:?}");
    let file = std::fs::read_dir(directory).unwrap().filter_map(Result::ok).map(|e| e.path()).find(|p| p.extension().is_some_and(|x| x == "svg")).expect("the plot wrote an SVG file");
    std::fs::read_to_string(file).unwrap()
}

fn leftover_copies() -> Vec<PathBuf> {
    let prefix = format!("kelvin-plot-{}-", std::process::id());
    std::fs::read_dir(std::env::temp_dir()).unwrap().filter_map(Result::ok).map(|e| e.path()).filter(|p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with(&prefix))).collect()
}

#[test]
fn the_plot_takes_the_sheet_in_memory_and_leaves_the_file_and_no_copy_behind() {
    let Some(mut s) = schematic() else { return };
    let directory = std::env::temp_dir().join(format!("kelvin-plot-memory-test-{}", std::process::id()));
    let saved = plot_current_page_svg(&mut s, &directory);
    let root = s.engine.as_ref().unwrap().design().file(kelvin_engine::core::DocId::Screen(0)).to_path_buf();
    let on_disk = std::fs::read(&root).unwrap();
    let call = kelvin_engine::core::Call { command: "schematic.set_page_settings".into(), args: json!({ "paper": "A3", "title": "Plotted before saving" }) };
    s.engine.as_mut().unwrap().apply_batch(&[call]).unwrap();
    assert!(super::plot::unsaved(s.engine.as_ref().unwrap()), "the edit is not saved");
    s.plot();
    assert!(!matches!(s.palette.form.as_ref().unwrap().outcome, Outcome::Failed(_) | Outcome::Missing(_)), "unsaved changes no longer stop the plot");
    s.palette.form = None;
    let unsaved = plot_current_page_svg(&mut s, &directory);
    assert_ne!(saved, unsaved, "the plot shows the edit that is not saved");
    assert!(unsaved.contains("A3") || unsaved.contains("420"), "the plot has the new paper size");
    assert_eq!(std::fs::read(&root).unwrap(), on_disk, "the plot does not write the schematic");
    assert!(leftover_copies().is_empty(), "the copy of the sheets is removed: {:?}", leftover_copies());
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn open_file_after_plot_is_a_pdf_option_that_names_the_written_pdf() {
    let Some(mut s) = schematic() else { return };
    s.plot();
    let form = s.palette.form.as_ref().unwrap();
    assert!(form.fields.iter().any(|f| f.def.name == "open_file_after_plot"), "the form has the option");
    let files = vec!["C:/plots/pic_programmer.pdf".to_owned()];
    let on = json!({ "format": "pdf", "open_file_after_plot": true });
    assert_eq!(to_open(&on, &files), Some(PathBuf::from("C:/plots/pic_programmer.pdf")));
    assert_eq!(to_open(&json!({ "format": "pdf", "open_file_after_plot": false }), &files), None);
    assert_eq!(to_open(&json!({ "format": "svg", "open_file_after_plot": true }), &files), None);
    assert_eq!(to_open(&on, &[]), None);
}
