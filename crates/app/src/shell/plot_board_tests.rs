use std::path::{Path, PathBuf};

use super::palette::form::{self, Input};
use super::palette::form_many;
use super::{State, View, open, plot_board};

const PIC: &str = "D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro";
const ALL_LAYERS: &str = "layers_to_include_on_all_layers";

pub(crate) fn board_copy(tag: &str) -> Option<(PathBuf, State)> {
    let source = Path::new(PIC).parent()?;
    if !source.is_dir() {
        return None;
    }
    let directory = std::env::temp_dir().join(format!("kelvin-plot-board-test-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(&directory).unwrap();
    for entry in std::fs::read_dir(source).unwrap().filter_map(Result::ok).filter(|e| e.path().is_file()) {
        std::fs::copy(entry.path(), directory.join(entry.file_name())).unwrap();
    }
    let mut s = State::blank();
    s.install(open::open(&directory.join("pic_programmer.kicad_pro"), s.look(), None).unwrap());
    s.set_view(View::Board);
    Some((directory, s))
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
fn the_plot_on_all_layers_list_starts_in_stackup_order_and_the_arrows_and_the_stackup_button_move_layers() {
    let Some((directory, mut s)) = board_copy("order") else { return crate::test_skip::skipped() };
    s.plot_board();
    let at = list_at(&s);
    let stackup = order(&s);
    assert_eq!(stackup.first().map(String::as_str), Some("B.Cu"), "KiCad lists the enabled layers in plotting stackup order: {stackup:?}");
    assert!(s.palette.form.as_ref().unwrap().fields[at].movable);
    form_many::shift(&mut s, at, ALL_LAYERS, 0, true);
    assert_eq!(order(&s), stackup, "the first row cannot move up");
    tick(&mut s, "B.Cu", true);
    form_many::shift(&mut s, at, ALL_LAYERS, 0, false);
    let moved = order(&s);
    assert_eq!((moved[0].as_str(), moved[1].as_str()), (stackup[1].as_str(), "B.Cu"));
    let ticked = match &s.palette.form.as_ref().unwrap().fields[at].input {
        Input::Many(ticked) => ticked.clone(),
        _ => panic!("the list holds ticks"),
    };
    assert_eq!(ticked.iter().position(|on| *on), Some(1), "the tick moves with its layer");
    assert_eq!(s.palette.form.as_ref().unwrap().values()[ALL_LAYERS], serde_json::json!(["B.Cu"]));
    form::close(&mut s);
    s.plot_board();
    assert_eq!(order(&s), moved, "the order of the last plot dialog of the session returns");
    let at = list_at(&s);
    form_many::stackup_order(&mut s, at, ALL_LAYERS);
    assert_eq!(order(&s), stackup, "Stackup order restores the plotting order");
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn plotting_writes_the_plot_settings_into_the_board_and_undo_takes_them_back() {
    let Some((directory, mut s)) = board_copy("remember") else { return crate::test_skip::skipped() };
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
fn run_drc_in_the_plot_form_reports_the_known_violations_and_exclusions() {
    let Some((directory, mut s)) = board_copy("drc") else { return crate::test_skip::skipped() };
    s.plot_board();
    assert_eq!(plot_board::drc_summary(&s), None, "no result of a run: no line");
    s.run_drc();
    assert!(s.checks.running.is_some(), "the button starts the design rules check");
    s.wait_for_check();
    let markers = &s.checks.drc.as_ref().expect("the run finished").markers;
    let (known, exclusions) = (markers.errors + markers.warnings, markers.exclusions);
    assert_eq!(plot_board::drc_summary(&s), (known > 0 || exclusions > 0).then(|| format!("({known} known DRC violations; {exclusions} exclusions)")));
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn the_solder_mask_alert_shows_for_gerber_when_the_mask_expansion_or_minimum_width_is_not_zero() {
    let Some((directory, mut s)) = board_copy("alert") else { return crate::test_skip::skipped() };
    s.plot_board();
    assert!(!plot_board::mask_alert_shown(&s), "the board has no mask expansion and no minimum width");
    let call = kelvin_engine::core::Call { command: "mask_paste.set".into(), args: serde_json::json!({ "solder_mask_min_width": 100_000 }) };
    s.engine_apply(call).unwrap();
    assert!(plot_board::mask_alert_shown(&s));
    s.palette.form.as_mut().unwrap().choose("format", "svg");
    assert!(!plot_board::mask_alert_shown(&s), "only the Gerber format shows the alert");
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn generate_drill_files_writes_the_plot_settings_first_and_opens_the_drill_form_in_the_same_directory() {
    let Some((directory, mut s)) = board_copy("drill") else { return crate::test_skip::skipped() };
    s.plot_board();
    s.palette.form.as_mut().unwrap().export.as_mut().unwrap().path = rune::TextEdit::new(directory.join("gen").to_string_lossy().as_ref());
    plot_board::generate_drill_files(&mut s);
    assert_eq!(s.engine.as_ref().unwrap().design().pcb().plot_params.output_directory, "gen", "the drill files follow the plot directory");
    let form = s.palette.form.as_ref().expect("the drill form opens");
    assert_ne!(form.name, "pcb.plot");
    assert_eq!(form.export.as_ref().unwrap().path.text, directory.join("gen").to_string_lossy());
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn the_pdf_background_colour_shows_for_a_colour_pdf_only_and_goes_to_the_plot() {
    let Some((directory, mut s)) = board_copy("background") else { return crate::test_skip::skipped() };
    s.plot_board();
    let values = |s: &State| s.palette.form.as_ref().unwrap().values();
    let shown = |s: &State| plot_board::shown(&serde_json::Value::Object(values(s)), "background_color");
    assert!(!shown(&s), "the Gerber format has no background colour");
    let form = s.palette.form.as_mut().unwrap();
    form.choose("format", "pdf");
    form.choose("black_and_white", "Color");
    assert!(shown(&s));
    s.palette.form.as_mut().unwrap().choose("black_and_white", "Black and white");
    assert!(!shown(&s), "a black and white plot has no background");
    let out = directory.join("pdf-out");
    let form = s.palette.form.as_mut().unwrap();
    form.choose("black_and_white", "Color");
    form.fill("background_color", "rgba(255,255,255,1)");
    form.export.as_mut().unwrap().path = rune::TextEdit::new(out.to_string_lossy().as_ref());
    assert_eq!(values(&s)["background_color"], "rgba(255,255,255,1)");
    form::check(&mut s);
    form::apply(&mut s);
    assert!(s.palette.form.is_none(), "the plot ran and closed the form");
    assert!(std::fs::read_dir(&out).unwrap().filter_map(Result::ok).any(|e| e.path().extension().is_some_and(|x| x == "pdf")), "the PDF files are written");
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn the_dxf_font_option_plots_single_line_text_as_editable_text_only_with_the_contour_option_off() {
    let Some((directory, mut s)) = board_copy("dxf-font") else { return crate::test_skip::skipped() };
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
fn the_board_print_dialog_lists_the_print_options_and_writes_one_page_per_layer_or_all_layers_on_one_page() {
    let Some((directory, mut s)) = board_copy("print") else { return crate::test_skip::skipped() };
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

    let Some((directory, mut s)) = board_copy("print-scale") else { return crate::test_skip::skipped() };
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
fn the_print_follows_the_objects_tab_of_the_appearance_manager_only_when_the_option_is_ticked() {
    use kelvin_engine::settings::layer_ids::LAYER_TRACKS;
    let Some((directory, mut s)) = board_copy("print-objects") else { return };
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
#[ignore = "prints the board of pic_programmer on the printer Microsoft Print to PDF with an output file in the scratch folder: it runs the print job of the system, which needs the desktop session"]
fn interactive_print_hands_the_pdf_to_the_system_printer() {
    const PRINTER: &str = "Microsoft Print to PDF";
    let (printers, _) = kelvin_engine::print::printer_list::get_printer_list();
    assert!(printers.iter().any(|name| name == PRINTER), "the printer {PRINTER} does not exist; printers: {printers:?}");
    let Some((directory, mut s)) = board_copy("print-system") else { return crate::test_skip::skipped() };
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

#[test]
fn the_print_dialog_has_the_five_layer_commands_of_kicad_and_enables_the_edges_only_with_a_page_for_each_layer() {
    use super::palette::form_many::{select_fab_layers, set_copper};
    let Some((directory, mut s)) = board_copy("print-commands") else { return crate::test_skip::skipped() };
    s.print_board();
    let at = s.palette.form.as_ref().unwrap().fields.iter().position(|field| field.def.name == "layers").unwrap();
    assert!(s.palette.form.as_ref().unwrap().fields[at].layer_commands);
    let ticked = |s: &State| -> Vec<String> {
        let field = &s.palette.form.as_ref().unwrap().fields[at];
        let Input::Many(on) = &field.input else { panic!("a list") };
        field.picks.iter().zip(on).filter(|(_, on)| **on).map(|(pick, _)| pick.value.clone()).collect()
    };
    select_fab_layers(&mut s, at, "layers");
    let fab = ticked(&s);
    for wanted in ["F.Cu", "B.Cu", "F.SilkS", "B.Mask", "F.Paste", "B.Adhes", "F.Fab"] {
        assert!(fab.iter().any(|name| name == wanted), "{wanted} is a fabrication layer: {fab:?}");
    }
    for refused in ["F.CrtYd", "B.CrtYd", "Edge.Cuts", "Dwgs.User", "Margin"] {
        assert!(!fab.iter().any(|name| name == refused), "{refused} is not: {fab:?}");
    }
    set_copper(&mut s, at, "layers", false);
    let without = ticked(&s);
    assert!(!without.iter().any(|name| name.ends_with(".Cu")) && without.len() + 2 == fab.len());
    set_copper(&mut s, at, "layers", true);
    assert_eq!(ticked(&s).len(), fab.len());
    let values = |s: &State| serde_json::Value::Object(s.palette.form.as_ref().unwrap().values());
    s.palette.form.as_mut().unwrap().toggle("print_page_per_layer", false);
    assert!(!super::print_board::shown(&values(&s), "print_edges_on_all_pages"));
    s.palette.form.as_mut().unwrap().toggle("print_page_per_layer", true);
    assert!(super::print_board::shown(&values(&s), "print_edges_on_all_pages"));
    let _ = std::fs::remove_dir_all(&directory);
}
