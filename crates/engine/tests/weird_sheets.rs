use std::path::PathBuf;

use kelvin_engine::jobs::{ExportSchPlot, SchPlotFormat};
use kelvin_engine::sch::load_schematic;
use kelvin_engine::sch::plot::job::open_session;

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
