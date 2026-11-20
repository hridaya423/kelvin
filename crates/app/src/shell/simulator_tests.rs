use std::path::{Path, PathBuf};

use super::{State, View};
use crate::simulator::{DEFAULT_TRACES, sim};

const DEMO: &str = "D:/kelvin/ref/kicad/demos/simulation/sallen_key";

fn demo_copy(name: &str) -> Option<(PathBuf, State)> {
    let source = Path::new(DEMO);
    if !source.is_dir() || kelvin_engine::sim::simulator::ngspice::Ngspice::locate().is_err() {
        return None;
    }
    let directory = std::env::temp_dir().join(format!("kelvin-simulator-test-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(&directory).unwrap();
    for entry in std::fs::read_dir(source).unwrap().filter_map(Result::ok).filter(|e| e.path().is_file()) {
        std::fs::copy(entry.path(), directory.join(entry.file_name())).unwrap();
    }
    let mut s = State::blank();
    s.install(super::open::open(&directory.join("sallen_key.kicad_pro"), s.look(), None).unwrap());
    s.set_view(View::Schematic);
    Some((directory, s))
}

#[test]
fn running_the_schematic_plots_two_voltages_and_a_click_adds_and_removes_a_signal() {
    let Some((directory, mut s)) = demo_copy("run") else { return };
    s.open_simulator();
    s.simulator_run();
    let simulator = s.simulator.as_ref().unwrap();
    assert!(simulator.error.is_none(), "{:?}", simulator.error);
    let run = simulator.run.as_ref().unwrap();
    assert_eq!(run.traces.len(), DEFAULT_TRACES);
    assert!(run.traces.iter().all(|t| t.x.len() > 10 && t.x.len() == t.y.len()));
    let csv = run.csv.as_ref().unwrap();
    assert_eq!(csv.lines().count(), run.traces[0].x.len() + 1);
    assert_eq!(csv.lines().next().unwrap().matches(';').count(), DEFAULT_TRACES + 1);
    let offered = run.signals.iter().find(|signal| signal.starts_with("V(") && !simulator.chosen.contains(signal)).cloned().unwrap();
    s.simulator_toggle(&offered);
    assert_eq!(s.simulator.as_ref().unwrap().run.as_ref().unwrap().traces.len(), DEFAULT_TRACES + 1);
    s.simulator_toggle(&offered);
    assert_eq!(s.simulator.as_ref().unwrap().run.as_ref().unwrap().traces.len(), DEFAULT_TRACES);
    sim(&mut s).command = rune::TextEdit::new(".bogus");
    s.simulator_run();
    assert!(s.simulator.as_ref().unwrap().error.is_some());
    let _ = std::fs::remove_dir_all(&directory);
}
