use kelvin_engine::jobs::jobset::Jobset;

use super::{Pane, Prompt, jobset};
use crate::shell::State;

fn second_file(s: &State) -> std::path::PathBuf {
    s.manager.editor.as_ref().map(|editor| editor.path.with_file_name("assembly.kicad_jobset")).expect("open")
}

#[test]
fn opening_another_jobset_over_unsaved_changes_asks_first_and_cancel_keeps_the_edits() {
    let mut s = State::blank();
    jobset::scene_unsaved(&mut s);
    assert!(matches!(&s.manager.prompt, Some(Prompt::UnsavedJobset { file, next }) if file == "release.kicad_jobset" && next.ends_with("assembly.kicad_jobset")));
    assert!(s.manager.editor.as_ref().is_some_and(|editor| editor.dirty()));
    s.manager.prompt = None;
    assert!(s.manager.editor.as_ref().expect("still open").path.ends_with("release.kicad_jobset"));
}

#[test]
fn save_writes_the_open_file_then_opens_the_next_and_discard_opens_it_without_saving() {
    let mut s = State::blank();
    jobset::scene_unsaved(&mut s);
    let first = s.manager.editor.as_ref().unwrap().path.clone();
    let before = std::fs::read_to_string(&first).unwrap();
    jobset::open_after_unsaved(&mut s, false);
    assert!(s.manager.editor.as_ref().unwrap().path.ends_with("assembly.kicad_jobset") && s.manager.pane == Pane::Jobset);
    assert_eq!(std::fs::read_to_string(&first).unwrap(), before);
    jobset::scene_unsaved(&mut s);
    let first = s.manager.editor.as_ref().unwrap().path.clone();
    let count = Jobset::parse(&std::fs::read_to_string(&first).unwrap()).unwrap().jobs.len();
    jobset::open_after_unsaved(&mut s, true);
    assert!(s.manager.editor.as_ref().unwrap().path.ends_with("assembly.kicad_jobset"));
    assert_eq!(Jobset::parse(&std::fs::read_to_string(&first).unwrap()).unwrap().jobs.len(), count + 1);
}

#[test]
fn a_clean_jobset_is_replaced_at_once_and_the_open_file_only_shows_its_pane() {
    let mut s = State::blank();
    jobset::scene(&mut s);
    let other = second_file(&s);
    std::fs::write(&other, Jobset::new(Vec::new(), Vec::new()).to_text()).unwrap();
    s.manager.pane = Pane::Files;
    let open = s.manager.editor.as_ref().unwrap().path.clone();
    jobset::open(&mut s, &open);
    assert!(s.manager.pane == Pane::Jobset && s.manager.prompt.is_none());
    jobset::open(&mut s, &other);
    assert!(s.manager.prompt.is_none() && s.manager.editor.as_ref().unwrap().path == other);
}

fn gerber_options() -> State {
    let mut s = State::blank();
    jobset::scene(&mut s);
    s
}

#[test]
fn an_option_shows_the_label_of_the_dialog_and_the_control_that_its_kind_needs() {
    let s = gerber_options();
    let shape = |key: &str| jobset::option_shape(&s, key).expect("the gerber job has the option");
    assert_eq!(shape("crossout_dnp_footprints_on_fab_layers").0, "Cross-out DNP footprints on fabrication layers");
    assert_eq!(shape("hide_dnp_footprints_on_fab_layers").0, "Hide DNP footprints on fabrication layers");
    assert_eq!(shape("use_x2_format").1, "toggle");
    let (label, kind, choices) = shape("drill_shape");
    assert_eq!((label.as_str(), kind), ("Drill marks", "choice"));
    assert_eq!(choices, ["None", "Small", "Actual size"]);
    let (label, kind, names) = shape("layers");
    assert_eq!((label.as_str(), kind), ("Include layers", "layers"));
    assert!(names.iter().take(3).eq(["F.Cu", "In1.Cu", "In2.Cu"]) && names.iter().any(|name| name == "Edge.Cuts") && !names.iter().any(|name| name == "In7.Cu" || name == "User.10"), "{names:?}");
    assert_eq!(shape("precision").1, "text");
}

#[test]
fn a_choice_and_a_layer_are_written_into_the_job_and_a_layer_leaves_the_list_when_it_is_pressed_again() {
    let mut s = gerber_options();
    jobset::pick_option(&mut s, "drill_shape", serde_json::json!("none"));
    assert_eq!(jobset::job_setting(&s, 1, "drill_shape"), "none");
    jobset::toggle_option_layer(&mut s, "layers", "B.Cu");
    jobset::toggle_option_layer(&mut s, "layers", "F.Cu");
    jobset::toggle_option_layer(&mut s, "layers", "Edge.Cuts");
    assert_eq!(jobset::job_setting(&s, 1, "layers"), serde_json::json!(["F.Cu", "B.Cu", "Edge.Cuts"]));
    jobset::toggle_option_layer(&mut s, "layers", "B.Cu");
    assert_eq!(jobset::job_setting(&s, 1, "layers"), serde_json::json!(["F.Cu", "Edge.Cuts"]));
    assert!(s.manager.editor.as_ref().unwrap().dirty() && s.manager.editor.as_ref().unwrap().error.is_none());
}

#[test]
fn a_list_of_names_is_typed_as_words_between_commas_and_the_format_of_a_schematic_plot_is_fixed() {
    let mut s = State::blank();
    jobset::scene(&mut s);
    jobset::add(&mut s, "sch_export_bom");
    jobset::add(&mut s, "sch_export_plot_pdf");
    let (bom, plot) = (5, 6);
    jobset::select(&mut s, bom);
    jobset::type_option(&mut s, "fields_ordered", "Reference, Value ,,Footprint");
    assert_eq!(jobset::job_setting(&s, bom, "fields_ordered"), serde_json::json!(["Reference", "Value", "Footprint"]));
    assert_eq!(jobset::option_shape(&s, "fields_ordered").map(|shape| shape.1), Some("list"));
    jobset::select(&mut s, plot);
    assert_eq!(jobset::option_shape(&s, "format").map(|shape| shape.1), Some("fixed"));
}

#[test]
fn the_folder_of_the_jobset_scene_goes_with_the_state_that_holds_it() {
    let mut s = State::blank();
    jobset::scene(&mut s);
    let folder = s.manager.editor.as_ref().unwrap().path.parent().unwrap().to_path_buf();
    assert!(folder.is_dir());
    drop(s);
    assert!(!folder.exists(), "{} stays after the scene", folder.display());
}

#[test]
fn the_options_of_a_plot_job_follow_the_sections_of_the_plot_dialog() {
    let mut s = gerber_options();
    let order = jobset::option_order(&s);
    let section_of = |key: &str| order.iter().find(|(name, _)| name == key).map(|(_, section)| *section).expect("the gerber job has the option");
    assert_eq!(order[0].0, "description");
    assert_eq!(section_of("layers"), Some("Include Layers"));
    assert_eq!(section_of("mirror"), Some("General Options"));
    assert_eq!(section_of("use_x2_format"), Some("Gerber Options"));
    assert_eq!(section_of("plot_ref_des"), Some("Other options"));
    let position = |key: &str| order.iter().position(|(name, _)| name == key).unwrap();
    assert!(position("layers") < position("layers_to_include_on_all_layers") && position("layers_to_include_on_all_layers") < position("plot_drawing_sheet"));
    assert!(position("check_zones") < position("drill_shape") && position("drill_shape") < position("mirror"));
    assert!(position("negative") < position("use_protel_file_extension") && position("use_protel_file_extension") < position("plot_ref_des"));
    jobset::add(&mut s, "pcb_export_svg");
    jobset::select(&mut s, 5);
    let svg = jobset::option_order(&s);
    assert!(svg.iter().any(|(key, section)| key == "fit_page_to_board" && *section == Some("SVG Options")));
    jobset::add(&mut s, "pcb_export_ipcd356");
    jobset::select(&mut s, 6);
    assert!(jobset::option_order(&s).iter().all(|(_, section)| section.is_none()));
}

#[test]
fn the_options_of_the_drill_and_position_jobs_carry_the_labels_and_the_sections_of_their_dialogs() {
    let mut s = gerber_options();
    jobset::select(&mut s, 2);
    let order = jobset::option_order(&s);
    let section_of = |key: &str| order.iter().find(|(name, _)| name == key).map(|(_, section)| *section).expect("the drill job has the option");
    assert_eq!(section_of("format"), Some("Format"));
    assert_eq!(section_of("map_format"), Some("Generate map"));
    assert_eq!(section_of("zero_format"), Some("Options"));
    assert_eq!(section_of("report_filename"), Some("Report file"));
    let shape = |s: &State, key: &str| jobset::option_shape(s, key).expect("the job has the option");
    assert_eq!(shape(&s, "units").0, "Units");
    assert_eq!(shape(&s, "excellon.oval_drill_route").0, "Use alternate drill mode for oval holes");
    assert_eq!(shape(&s, "zero_format").2, ["Decimal format (recommended)", "Suppress leading zeros", "Suppress trailing zeros", "Keep zeros"]);
    assert_eq!(shape(&s, "format").2, ["Excellon", "Gerber X2"]);
    jobset::select(&mut s, 3);
    let (label, kind, choices) = shape(&s, "format");
    assert_eq!((label.as_str(), kind), ("Format", "choice"));
    assert_eq!(choices, ["ASCII", "CSV", "Gerber X3"]);
    assert_eq!(shape(&s, "negate_bottom_x").0, "Use negative X coordinates for footprints on bottom layer");
    let positions = jobset::option_order(&s);
    assert!(positions.iter().any(|(key, section)| key == "side" && *section == Some("Other options")));
    assert!(positions.iter().any(|(key, section)| key == "single_file" && *section == Some("")));
}

#[test]
fn the_options_of_the_other_pcb_export_jobs_carry_the_labels_and_the_sections_of_their_dialogs() {
    let mut s = gerber_options();
    for job_type in ["pcb_export_ipc2581", "pcb_export_odb", "pcb_export_gencad", "pcb_export_3d"] {
        jobset::add(&mut s, job_type);
    }
    let shape = |s: &State, key: &str| jobset::option_shape(s, key).expect("the job has the option");
    jobset::select(&mut s, 5);
    let order = jobset::option_order(&s);
    let section_of = |key: &str| order.iter().find(|(name, _)| name == key).map(|(_, section)| *section).expect("the IPC-2581 job has the option");
    assert_eq!((section_of("units"), section_of("bom_rev"), section_of("drawing_sheet")), (Some("File Format"), Some("BOM Columns"), Some("Other options")));
    assert_eq!(shape(&s, "compress").0, "Compress the output");
    assert_eq!(shape(&s, "field_bom_map.mfg_pn").0, "Manufacturer part number field");
    jobset::select(&mut s, 6);
    assert_eq!(shape(&s, "compression").2, ["None", "ZIP", "TGZ"]);
    assert_eq!(shape(&s, "check_zones").0, "Check zone fills before the export");
    jobset::select(&mut s, 7);
    assert_eq!(shape(&s, "use_individual_shapes").0, "Generate a new shape for each footprint instance (do not reuse shapes)");
    jobset::select(&mut s, 8);
    let order = jobset::option_order(&s);
    let section_of = |key: &str| order.iter().find(|(name, _)| name == key).map(|(_, section)| *section).expect("the 3D job has the option");
    assert_eq!((section_of("export_board_body"), section_of("export_tracks"), section_of("use_drill_origin"), section_of("subst_models")), (Some("Board Options"), Some("Conductor Options"), Some("Coordinates"), Some("Other Options")));
    assert_eq!(shape(&s, "export_inner_copper").0, "Export inner conductor layers");
}

#[test]
fn the_options_of_the_schematic_jobs_carry_the_labels_and_the_sections_of_their_dialogs() {
    let mut s = gerber_options();
    for job_type in ["sch_export_plot_pdf", "sch_export_plot_svg", "sch_export_bom", "sch_export_netlist"] {
        jobset::add(&mut s, job_type);
    }
    let shape = |s: &State, key: &str| jobset::option_shape(s, key).expect("the job has the option");
    let section_of = |s: &State, key: &str| jobset::option_order(s).iter().find(|(name, _)| name == key).map(|(_, section)| *section).expect("the job has the option");
    jobset::select(&mut s, 5);
    assert_eq!((section_of(&s, "format"), section_of(&s, "min_pen_width"), section_of(&s, "pdf_metadata")), (Some("Output Format"), Some("Options"), Some("PDF Options")));
    assert_eq!(shape(&s, "page_size").2, ["Schematic size", "A4", "A"]);
    assert_eq!(shape(&s, "use_background_color").0, "Plot background color");
    assert_eq!(shape(&s, "min_pen_width").0, "Minimum line width");
    jobset::select(&mut s, 6);
    assert_eq!(section_of(&s, "pdf_metadata"), Some("Other options"));
    jobset::select(&mut s, 7);
    assert_eq!((section_of(&s, "fields_ordered"), section_of(&s, "keep_tabs")), (Some("Edit"), Some("Export")));
    assert_eq!(shape(&s, "ref_range_delimiter").0, "Range delimiter");
    assert_eq!([shape(&s, "filter_string").0, shape(&s, "exclude_dnp").0, shape(&s, "sort_asc").0, shape(&s, "bom_preset_name").0], ["Filter", "Exclude 'DNP' symbols", "Sort ascending", "View presets"]);
    jobset::select(&mut s, 8);
    assert_eq!(shape(&s, "format").2, ["KiCad", "XML", "Allegro", "PADS", "CadStar", "OrcadPCB2", "SPICE", "SPICE Model"]);
    assert_eq!((section_of(&s, "spice.save_all_events"), shape(&s, "spice.save_all_dissipations").0), (Some("SPICE Options"), "Save all power dissipations".to_owned()));
}
