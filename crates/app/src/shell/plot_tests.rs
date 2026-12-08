use std::path::{Path, PathBuf};

use serde_json::json;

use super::palette::form::{self, Form, Outcome};
use super::plot::to_open;
use super::{State, View, open};

pub(super) static ONE_PLOT_AT_A_TIME: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn pic_path() -> &'static str {
    crate::test_ref::demo("pic_programmer/pic_programmer.kicad_pro")
}

fn schematic() -> State {
    let path = Path::new(pic_path());
    let mut s = State::blank();
    s.install(open::open(path, s.look(), None).unwrap());
    s.set_view(View::Schematic);
    s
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
    let _one = ONE_PLOT_AT_A_TIME.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let mut s = schematic();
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
    let _one = ONE_PLOT_AT_A_TIME.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let mut s = schematic();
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

fn plot_with(s: &mut State, tag: &str, format: &str, set: impl Fn(&mut Form)) -> Vec<u8> {
    let directory = std::env::temp_dir().join(format!("kelvin-plot-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&directory);
    s.plot();
    let form = s.palette.form.as_mut().expect("File > Plot opens its form on the schematic view");
    form.export.as_mut().unwrap().path = rune::TextEdit::new(directory.to_string_lossy().as_ref());
    form.choose("format", format);
    form.toggle("plot_all", false);
    set(form);
    form::check(s);
    form::apply(s);
    assert!(s.palette.form.is_none(), "the plot ran and closed the form");
    let extension = if format == "post" { "ps" } else { format };
    let file = std::fs::read_dir(&directory).unwrap().filter_map(Result::ok).map(|e| e.path()).find(|p| p.extension().is_some_and(|x| x == extension)).expect("the plot wrote a file");
    let bytes = std::fs::read(file).unwrap();
    let _ = std::fs::remove_dir_all(&directory);
    bytes
}

fn svg_of(s: &mut State, tag: &str, set: impl Fn(&mut Form)) -> String {
    String::from_utf8_lossy(&plot_with(s, tag, "svg", set)).into_owned()
}

fn choices_of(s: &mut State, name: &str) -> Vec<String> {
    s.plot();
    let choices = s.palette.form.as_ref().unwrap().fields.iter().find(|f| f.def.name == name).map(|f| f.choices().iter().filter_map(|c| c.as_str().map(str::to_owned)).collect()).unwrap_or_default();
    s.palette.form = None;
    choices
}

fn colours(svg: &str) -> std::collections::BTreeSet<String> {
    ["stroke:", "fill:"].iter().flat_map(|key| svg.split(key).skip(1).map(|rest| rest.split([';', '"', ' ']).next().unwrap_or_default().to_owned())).filter(|colour| colour != "none").collect()
}

#[test]
fn the_output_mode_writes_a_pdf_an_svg_a_dxf_and_a_postscript_file() {
    let _one = ONE_PLOT_AT_A_TIME.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let mut s = schematic();
    assert!(plot_with(&mut s, "mode-pdf", "pdf", |_| {}).starts_with(b"%PDF"));
    assert!(svg_of(&mut s, "mode-svg", |_| {}).contains("<svg"));
    assert!(String::from_utf8_lossy(&plot_with(&mut s, "mode-dxf", "dxf", |_| {})).contains("SECTION"));
    assert!(plot_with(&mut s, "mode-post", "post", |_| {}).starts_with(b"%!PS-Adobe"));
}

#[test]
fn the_page_size_plots_the_size_of_each_sheet_or_one_chosen_size_and_the_drawing_sheet_can_be_left_out() {
    let _one = ONE_PLOT_AT_A_TIME.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let mut s = schematic();
    let sheet = svg_of(&mut s, "size-auto", |_| {});
    let ansi_a = svg_of(&mut s, "size-a", |form| form.choose("page_size", "A"));
    assert_ne!(sheet, ansi_a, "a chosen size changes the page");
    assert!(ansi_a.contains("279.4000mm") && ansi_a.contains("215.9000mm"), "{}", ansi_a.lines().filter(|l| l.contains("width") || l.contains("viewBox")).collect::<Vec<_>>().join("|"));
    let without = svg_of(&mut s, "size-no-sheet", |form| form.toggle("plot_drawing_sheet", false));
    assert!(without.len() < sheet.len(), "the frame and the title block are left out");
}

#[test]
fn the_color_theme_the_black_and_white_mode_and_the_background_colour_change_the_colours_of_the_plot() {
    let _one = ONE_PLOT_AT_A_TIME.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let mut s = schematic();
    let themes = choices_of(&mut s, "color_theme");
    if themes.len() >= 2 {
        let first = svg_of(&mut s, "theme-first", |form| form.choose("color_theme", &themes[0]));
        let last = svg_of(&mut s, "theme-last", |form| form.choose("color_theme", themes.last().unwrap()));
        assert_ne!(colours(&first), colours(&last), "another theme paints other colours");
    }
    let colour = svg_of(&mut s, "colour", |_| {});
    let black_and_white = svg_of(&mut s, "bw", |form| form.toggle("black_and_white", true));
    assert!(colours(&black_and_white).len() < colours(&colour).len(), "{:?} against {:?}", colours(&black_and_white), colours(&colour));
    let no_background = svg_of(&mut s, "no-background", |form| form.toggle("use_background_color", false));
    assert_ne!(colour, no_background, "the page background is left out");
}

#[test]
fn the_minimum_line_width_widens_the_thin_lines_of_the_plot() {
    let _one = ONE_PLOT_AT_A_TIME.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let mut s = schematic();
    let thin = svg_of(&mut s, "width-default", |_| {});
    let wide = svg_of(&mut s, "width-wide", |form| form.fill_number("min_pen_width", 1.0));
    assert_ne!(thin, wide);
    let widest = |svg: &str| svg.split("stroke-width:").skip(1).filter_map(|rest| rest.split([';', '"', ' ']).next().and_then(|n| n.parse::<f64>().ok())).fold(0.0_f64, f64::max);
    assert!(widest(&wide) >= 1.0 && widest(&thin) < 1.0, "{} then {}", widest(&thin), widest(&wide));
}

#[test]
fn a_design_variant_plots_the_value_that_the_variant_sets() {
    let _one = ONE_PLOT_AT_A_TIME.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let mut s = schematic();
    let base = svg_of(&mut s, "variant-base", |_| {});
    let id = {
        let schematic = s.engine.as_ref().unwrap().design().schematic();
        schematic.screens[0].screen.items.iter().find_map(|item| match item {
            kelvin_engine::sch::screen::SchItem::Symbol(symbol) if !symbol.instances.is_empty() => Some(symbol.uuid.to_string()),
            _ => None,
        }).expect("the first sheet holds a symbol")
    };
    let calls = [
        kelvin_engine::core::Call { command: "variant.add".into(), args: json!({ "editor": "schematic", "name": "Shop" }) },
        kelvin_engine::core::Call { command: "variant.set_field".into(), args: json!({ "id": id, "variant": "Shop", "field": "Value", "text": "VARIANT-VALUE" }) },
    ];
    s.engine.as_mut().unwrap().apply_batch(&calls).unwrap();
    let listed = choices_of(&mut s, "variant_name");
    assert!(listed.contains(&"Shop".to_owned()), "the form offers the variants of the schematic: {listed:?}");
    let shop = svg_of(&mut s, "variant-shop", |form| form.choose("variant_name", "Shop"));
    assert_ne!(shop, base, "the variant changes the plot");
}

#[test]
fn the_pdf_options_switch_the_property_popups_the_links_and_the_metadata_of_the_pdf() {
    let _one = ONE_PLOT_AT_A_TIME.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let mut s = schematic();
    let on = plot_with(&mut s, "pdf-on", "pdf", |_| {});
    let popups = plot_with(&mut s, "pdf-popups", "pdf", |form| form.toggle("pdf_property_popups", false));
    assert!(popups.len() < on.len(), "{} against {}", popups.len(), on.len());
    let links = plot_with(&mut s, "pdf-links", "pdf", |form| form.toggle("pdf_hierarchical_links", false));
    assert_ne!(links, on, "the links of the hierarchical elements are left out");
    let directory = std::env::temp_dir().join(format!("kelvin-plot-metadata-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(&directory).unwrap();
    for entry in std::fs::read_dir(Path::new(pic_path()).parent().unwrap()).unwrap().filter_map(Result::ok).filter(|e| e.path().is_file()) {
        std::fs::copy(entry.path(), directory.join(entry.file_name())).unwrap();
    }
    let project = directory.join("pic_programmer.kicad_pro");
    let mut settings: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&project).unwrap()).unwrap();
    settings["text_variables"] = json!({ "AUTHOR": "Test Author", "SUBJECT": "Test Subject" });
    std::fs::write(&project, serde_json::to_string_pretty(&settings).unwrap()).unwrap();
    let mut copy = State::blank();
    copy.install(open::open(&project, copy.look(), None).unwrap());
    copy.set_view(View::Schematic);
    let with = String::from_utf8_lossy(&plot_with(&mut copy, "meta-on", "pdf", |_| {})).into_owned();
    let without = String::from_utf8_lossy(&plot_with(&mut copy, "meta-off", "pdf", |form| form.toggle("pdf_metadata", false))).into_owned();
    assert!(with.contains("Test Author") && with.contains("Test Subject"), "the PDF carries AUTHOR and SUBJECT");
    assert!(!without.contains("Test Author"), "the PDF without metadata does not");
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn the_schematic_print_dialog_lists_the_print_options_and_writes_a_pdf_in_color_or_black_and_white() {
    let _one = ONE_PLOT_AT_A_TIME.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let mut s = schematic();
    s.print_schematic();
    let form = s.palette.form.as_mut().expect("Print opens its form on the schematic view");
    form.choose("black_and_white", "Color");
    let values = serde_json::Value::Object(form.values());
    let mut shown: Vec<&str> = form.fields.iter().filter(|field| super::print_sch::shown(&values, field.def.name)).map(|field| field.label.as_str()).collect();
    shown.sort_unstable();
    assert_eq!(shown, ["Output mode", "Print background color", "Print drawing sheet", "Use a different color theme for printing"]);
    form.choose("black_and_white", "Black and white");
    let values = serde_json::Value::Object(form.values());
    assert!(!super::print_sch::shown(&values, "use_background_color"), "the background color is a color option");
    let mut written = Vec::new();
    for mode in ["Color", "Black and white"] {
        let directory = std::env::temp_dir().join(format!("kelvin-print-sch-{}-{}", mode.len(), std::process::id()));
        let _ = std::fs::remove_dir_all(&directory);
        s.print_schematic();
        let form = s.palette.form.as_mut().unwrap();
        form.export.as_mut().unwrap().path = rune::TextEdit::new(directory.to_string_lossy().as_ref());
        form.choose("black_and_white", mode);
        form::check(&mut s);
        form::apply(&mut s);
        assert!(s.palette.form.is_none(), "the print ran and closed the form");
        let file = std::fs::read_dir(&directory).unwrap().filter_map(Result::ok).map(|e| e.path()).find(|p| p.extension().is_some_and(|x| x == "pdf")).expect("the print wrote a PDF file");
        written.push(std::fs::read(file).unwrap());
        let _ = std::fs::remove_dir_all(&directory);
    }
    assert!(written.iter().all(|bytes| bytes.starts_with(b"%PDF")));
    assert_ne!(written[0], written[1], "the output mode changes the file");
}

#[test]
fn an_export_that_ends_after_its_form_closed_still_says_whether_the_file_was_written() {
    let mut s = schematic();
    let results = [
        (Ok((vec!["plot.svg".to_owned()], Vec::new())), "Wrote "),
        (Err("Failed to create file 'plot.svg': Access is denied.".to_owned()), "Failed to create file 'plot.svg'"),
    ];
    for (result, said) in results {
        s.ui.toasts.clear();
        s.plot();
        let (send, done) = std::sync::mpsc::channel();
        super::palette::form_export::follow(&mut s, done);
        form::close(&mut s);
        assert!(s.palette.form.is_none());
        send.send(result).unwrap();
        super::palette::form_export::poll(&mut s);
        assert!(s.ui.toasts.iter().any(|toast| toast.detail.starts_with(said)), "no toast says {said}");
    }
}
