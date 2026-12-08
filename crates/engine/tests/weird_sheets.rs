use std::path::PathBuf;

use kelvin_engine::jobs::{ExportSchPlot, SchNetlistFormat, SchPlotFormat};
use kelvin_engine::sch::load_schematic;
use kelvin_engine::sch::netlist::export_file;
use kelvin_engine::sch::plot::job::{open_session, run_export};

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/data/weird/sheet_recursion").join(name)
}

fn counts(name: &str) -> (usize, usize) {
    let file = fixture(name);
    let hierarchy = load_schematic(&file, "").unwrap().hierarchy.len();
    let mut job = ExportSchPlot::new(SchPlotFormat::Svg);
    job.plot.filename = file.to_string_lossy().into_owned();
    (hierarchy, open_session(&job).unwrap().plot_sheets().len())
}

#[test]
fn a_sheet_that_includes_itself_is_listed_once_and_not_plotted() {
    assert_eq!(counts("self.kicad_sch"), (2, 1));
}

#[test]
fn a_sheet_pair_loop_keeps_the_empty_sheet_and_does_not_plot_it() {
    assert_eq!(counts("pair.kicad_sch"), (4, 3));
}

#[test]
fn a_sheet_file_that_names_no_file_keeps_its_last_part() {
    let netlist = export_file(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/data/weird/sheet_files/folders.kicad_sch"), SchNetlistFormat::KicadSexpr, &[]).unwrap();
    let sources: Vec<&str> = netlist.lines().map(str::trim).filter(|line| line.starts_with("(source")).skip(1).collect();
    assert_eq!(sources, ["(source \"folders.kicad_sch\")", "(source)", "(source \".\")"]);
}

#[test]
fn a_removed_recursive_sheet_leaves_the_plot_order_that_the_item_tree_has_after_removal() {
    let out = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("self_first");
    std::fs::create_dir_all(&out).unwrap();
    let mut job = ExportSchPlot::new(SchPlotFormat::Svg);
    job.plot.filename = fixture("self_first.kicad_sch").to_string_lossy().into_owned();
    job.base.output_path = format!("{}/", out.display());
    run_export(&job).unwrap();
    let svg = std::fs::read_to_string(out.join("self_first.svg")).unwrap();
    let mut words = ["one", "two", "three"];
    words.sort_by_key(|word| svg.find(&format!("<desc>{word}</desc>")).unwrap());
    assert_eq!(words, ["three", "one", "two"]);
}

#[test]
fn a_project_from_before_netclass_patterns_keeps_its_net_classes_in_the_netlist() {
    let netlist = export_file(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/data/weird/old_net_classes/old.kicad_sch"), SchNetlistFormat::KicadSexpr, &[]).unwrap();
    let class: Vec<&str> = netlist.lines().map(str::trim).filter(|line| line.starts_with("(class ")).collect();
    assert_eq!(class, ["(class \"Power,Default\")"]);
}

#[test]
fn a_schematic_without_a_project_file_names_its_root_sheet_file_relative_to_the_working_directory() {
    let netlist = export_file(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/data/weird/no_project/alone.kicad_sch"), SchNetlistFormat::KicadSexpr, &[]).unwrap();
    let values: Vec<&str> = netlist.lines().map(str::trim).filter(|line| line.contains("alone.kicad_sch") && line.starts_with("(value")).collect();
    assert_eq!(values, ["(value \"tests/data/weird/no_project/alone.kicad_sch\")"]);
}
