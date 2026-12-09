use std::path::{Path, PathBuf};

use super::palette::form::{self, Input};
use super::{State, View, open, plot_board};

use crate::test_ref::pic_project as pic_path;
const ALL_LAYERS: &str = "layers_to_include_on_all_layers";

pub(crate) fn board_copy(tag: &str) -> (PathBuf, State) {
    let source = Path::new(pic_path()).parent().unwrap();
    let directory = crate::test_ref::scratch(&format!("plot-board-test-{tag}"));
    for entry in std::fs::read_dir(source).unwrap().filter_map(Result::ok).filter(|e| e.path().is_file()) {
        std::fs::copy(entry.path(), directory.join(entry.file_name())).unwrap();
    }
    let mut s = State::blank();
    s.install(open::open(&directory.join("pic_programmer.kicad_pro"), s.look(), None).unwrap());
    s.set_view(View::Board);
    (directory, s)
}

fn list_at(s: &State) -> usize {
    s.palette.form.as_ref().unwrap().fields.iter().position(|field| field.def.name == ALL_LAYERS).expect("the plot on all layers list")
}

fn order(s: &State) -> Vec<String> {
    s.palette.form.as_ref().unwrap().fields[list_at(s)].picks.iter().map(|pick| pick.value.clone()).collect()
}

fn tick(s: &mut State, layer: &str, on: bool) {
    let at = list_at(s);
    let field = &mut s.palette.form.as_mut().unwrap().fields[at];
    let pick = field.picks.iter().position(|pick| pick.value == layer).expect("the layer is in the list");
    if let Input::Many(ticked) = &mut field.input {
        ticked[pick] = on;
    }
}


#[test]
fn plotting_writes_the_plot_settings_into_the_board_and_undo_takes_them_back() {
    let (directory, mut s) = board_copy("remember");
    let out = directory.join("fab-out");
    s.plot_board();
    let form = s.palette.form.as_mut().unwrap();
    form.export.as_mut().unwrap().path = rune::TextEdit::new(out.to_string_lossy().as_ref());
    form.toggle("use_x2_format", false);
    form.toggle("plot_pad_numbers", true);
    form.choose("drill_shape", "full");
    tick(&mut s, "Edge.Cuts", true);
    form::check(&mut s);
    form::apply(&mut s);
    assert!(s.palette.form.is_none(), "the plot ran and closed the form");
    let plot = &s.engine.as_ref().unwrap().design().pcb().plot_params;
    assert!(!plot.use_gerber_x2_format && plot.plot_pad_numbers, "the options of the form are in the board");
    assert_eq!(plot.output_directory, "fab-out", "an output directory below the board file is written relative to it");
    assert!(plot.plot_on_all_layers.contains(kelvin_engine::pcb::layer::EDGE_CUTS) && plot.plot_on_all_layers_sequence == [kelvin_engine::pcb::layer::EDGE_CUTS]);
    s.plot_board();
    assert_eq!(s.palette.form.as_ref().unwrap().export.as_ref().unwrap().path.text, out.to_string_lossy(), "the next dialog starts in the last plot path of the project");
    form::close(&mut s);
    s.engine.as_mut().unwrap().undo().unwrap();
    let plot = &s.engine.as_ref().unwrap().design().pcb().plot_params;
    assert!(plot.use_gerber_x2_format && plot.output_directory.is_empty() && plot.plot_on_all_layers_sequence.is_empty(), "undo restores the plot settings");
    let _ = std::fs::remove_dir_all(&directory);
}


#[test]
#[ignore = "release: each case renders real plots/prints of a copied board and checks output pages, widths, variant text or metadata; release-tier cost"]
fn the_dxf_font_option_plots_single_line_text_as_editable_text_only_with_the_contour_option_off() {
    let (directory, mut s) = board_copy("dxf-font");
    let mut editable_texts = |polygon_mode: bool, kicad_font: bool| -> usize {
        s.plot_board();
        let out = directory.join(format!("dxf-{polygon_mode}-{kicad_font}"));
        let form = s.palette.form.as_mut().unwrap();
        form.export.as_mut().unwrap().path = rune::TextEdit::new(out.to_string_lossy().as_ref());
        form.choose("format", "dxf");
        form.tick_all("layers", true);
        form.toggle("polygon_mode", polygon_mode);
        form.toggle("dxf_stroke_font", kicad_font);
        let values = serde_json::Value::Object(form.values());
        assert_eq!(plot_board::shown(&values, "dxf_stroke_font"), !polygon_mode, "the option is off while the contours are plotted, as in KiCad");
        form::check(&mut s);
        form::apply(&mut s);
        assert!(s.palette.form.is_none(), "the plot ran and closed the form");
        std::fs::read_dir(&out).unwrap().filter_map(Result::ok).filter(|e| e.path().extension().is_some_and(|x| x == "dxf")).map(|e| String::from_utf8_lossy(&std::fs::read(e.path()).unwrap()).matches("AcDbText").count()).sum()
    };
    let stroke = editable_texts(false, true);
    assert_eq!(editable_texts(true, false), stroke, "with the contours on, the option does not apply");
    assert!(editable_texts(false, false) > stroke, "the DXF font writes the single-line texts as TEXT entities");
    let _ = std::fs::remove_dir_all(&directory);
}

fn pdf_pages(path: &Path) -> usize {
    let bytes = std::fs::read(path).expect("the PDF file is written");
    let text = String::from_utf8_lossy(&bytes);
    text.match_indices("/Type /Page").filter(|(at, _)| !text[at + "/Type /Page".len()..].starts_with('s')).count()
}

fn tick_layers(s: &mut State, wanted: &[&str]) {
    let form = s.palette.form.as_mut().unwrap();
    form.tick_all("layers", false);
    let at = form.fields.iter().position(|field| field.def.name == "layers").expect("the layer list");
    for name in wanted {
        let pick = form.fields[at].picks.iter().position(|pick| pick.value == *name).expect("the layer is in the list");
        if let Input::Many(ticked) = &mut form.fields[at].input {
            ticked[pick] = true;
        }
    }
}

#[test]
#[ignore = "release: each case renders real plots/prints of a copied board and checks output pages, widths, variant text or metadata; release-tier cost"]
fn the_board_print_dialog_lists_the_print_options_and_writes_one_page_per_layer_or_all_layers_on_one_page() {
    let (directory, mut s) = board_copy("print");
    s.print_board();
    s.palette.form.as_mut().unwrap().choose("black_and_white", "Color");
    let form = s.palette.form.as_ref().unwrap();
    let values = serde_json::Value::Object(form.values());
    let mut shown: Vec<&str> = form.fields.iter().filter(|field| super::print_board::shown(&values, field.def.name)).map(|field| field.label.as_str()).collect();
    shown.sort_unstable();
    assert_eq!(shown, ["Drill marks", "Include Layers", "Output mode", "Print according to objects tab of appearance manager", "Print background color", "Print board edges on all pages", "Print drawing sheet", "Print mirrored", "Print one page per layer", "Scale", "Send the PDF to the system printer", "Use a different color theme for printing"]);
    for (name, one_page_per_layer, pages) in [("one-page", false, 1), ("per-layer", true, 3)] {
        tick_layers(&mut s, &["F.Cu", "B.Cu", "Edge.Cuts"]);
        let out = directory.join(name);
        let form = s.palette.form.as_mut().unwrap();
        form.export.as_mut().unwrap().path = rune::TextEdit::new(out.to_string_lossy().as_ref());
        form.toggle("print_page_per_layer", one_page_per_layer);
        form::check(&mut s);
        form::apply(&mut s);
        assert!(s.palette.form.is_none(), "the print ran and closed the form");
        assert_eq!(pdf_pages(&out.join("pic_programmer.pdf")), pages, "{name}");
        s.print_board();
    }
    tick_layers(&mut s, &["F.Cu", "B.Cu", "Edge.Cuts"]);
    let themed = directory.join("themed");
    let form = s.palette.form.as_mut().unwrap();
    form.export.as_mut().unwrap().path = rune::TextEdit::new(themed.to_string_lossy().as_ref());
    form.toggle("print_page_per_layer", false);
    form.choose("color_theme", "KiCad Classic");
    form::check(&mut s);
    form::apply(&mut s);
    assert_ne!(std::fs::read(themed.join("pic_programmer.pdf")).unwrap(), std::fs::read(directory.join("one-page").join("pic_programmer.pdf")).unwrap(), "the color theme for printing changes the file");
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn the_board_print_scale_is_fit_to_page_one_to_one_or_a_custom_scale_inside_the_limits_of_kicad() {
    use serde_json::json;
    assert!(!super::print_board::shown(&json!({ "print_scale": "0" }), "custom_scale"));
    assert!(!super::print_board::shown(&json!({ "print_scale": "1" }), "custom_scale"));
    assert!(super::print_board::shown(&json!({ "print_scale": "custom" }), "custom_scale"));
    assert!(super::print_board::shown(&json!({}), "print_scale") && !super::print_board::shown(&json!({}), "scale"));
    let scale = |print_scale: &str, custom: f64| super::print_board::prepared(&json!({ "print_scale": print_scale, "custom_scale": custom }))["scale"].clone();
    assert_eq!(scale("custom", 0.5), "0.5");
    assert_eq!(scale("custom", 1000.0), "100");
    assert_eq!(scale("custom", 0.0001), "0.01");
    assert_eq!(scale("0", 3.0), "0");
    assert_eq!(scale("1", 3.0), "1");

    let (directory, mut s) = board_copy("print-scale");
    let mut bytes = Vec::new();
    for (name, scale, custom) in [("fit", "0", None), ("half", "custom", Some(0.5))] {
        s.print_board();
        tick_layers(&mut s, &["F.Cu", "Edge.Cuts"]);
        let out = directory.join(name);
        let form = s.palette.form.as_mut().unwrap();
        form.export.as_mut().unwrap().path = rune::TextEdit::new(out.to_string_lossy().as_ref());
        form.choose("print_scale", scale);
        if let Some(custom) = custom {
            form.fill_number("custom_scale", custom);
        }
        form::check(&mut s);
        form::apply(&mut s);
        bytes.push(std::fs::read(out.join("pic_programmer.pdf")).expect("the print wrote its pdf"));
    }
    assert_ne!(bytes[0], bytes[1], "the scale changes the pages");
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
#[ignore = "release: each case renders real plots/prints of a copied board and checks output pages, widths, variant text or metadata; release-tier cost"]
fn the_print_follows_the_objects_tab_of_the_appearance_manager_only_when_the_option_is_ticked() {
    use kelvin_engine::settings::layer_ids::LAYER_TRACKS;
    let (directory, mut s) = board_copy("print-objects");
    let mut print = |s: &mut State, name: &str, as_objects: bool| {
        s.print_board();
        tick_layers(s, &["F.Cu", "B.Cu"]);
        let out = directory.join(name);
        let form = s.palette.form.as_mut().unwrap();
        form.export.as_mut().unwrap().path = rune::TextEdit::new(out.to_string_lossy().as_ref());
        form.toggle("print_page_per_layer", false);
        form.toggle("as_item_checkboxes", as_objects);
        form::check(s);
        form::apply(s);
        std::fs::read(out.join("pic_programmer.pdf")).unwrap()
    };
    let everything = print(&mut s, "all", false);
    s.appearance.set_visible(LAYER_TRACKS, false);
    let ignored = print(&mut s, "ignored", false);
    let followed = print(&mut s, "followed", true);
    assert_eq!(ignored.len(), everything.len(), "without the option the hidden tracks are printed");
    assert!(followed.len() < everything.len(), "with the option the hidden tracks are left out");
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
#[ignore = "release: prints the board of pic_programmer on the printer Microsoft Print to PDF with an output file in the scratch folder: it runs the print job of the system, which needs the desktop session"]
fn interactive_print_hands_the_pdf_to_the_system_printer() {
    const PRINTER: &str = "Microsoft Print to PDF";
    let (printers, _) = kelvin_engine::print::printer_list::get_printer_list();
    assert!(printers.iter().any(|name| name == PRINTER), "the printer {PRINTER} does not exist; printers: {printers:?}");
    let (directory, mut s) = board_copy("print-system");
    s.print_board();
    tick_layers(&mut s, &["F.Cu", "B.Cu", "Edge.Cuts"]);
    let out = directory.join("system");
    let printed = directory.join("printed.pdf");
    let form = s.palette.form.as_mut().unwrap();
    form.export.as_mut().unwrap().path = rune::TextEdit::new(out.to_string_lossy().as_ref());
    form.toggle("print_page_per_layer", true);
    form.toggle("send_to_printer", true);
    assert!(form.fill("printer_name", PRINTER) && form.fill("print_output_file", printed.to_string_lossy().as_ref()), "the form names the printer and the output file of the job");
    form::check(&mut s);
    form::apply(&mut s);
    assert!(s.palette.form.is_none(), "the print ran and closed the form");
    assert_eq!(pdf_pages(&out.join("pic_programmer.pdf")), 3, "the PDF that the print job takes");
    assert_eq!(pdf_pages(&printed), 3, "the file that the printer wrote");
}

