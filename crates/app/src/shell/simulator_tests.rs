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
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn a_run_that_cannot_plot_reports_its_cause_once_and_keeps_the_ngspice_log() {
    let Some((directory, mut s)) = demo_copy("bogus") else { return };
    s.open_simulator();
    sim(&mut s).command = rune::TextEdit::new(".bogus");
    s.simulator_run();
    let simulator = s.simulator.as_ref().unwrap();
    assert!(simulator.error.is_none() && simulator.missing.is_none());
    let run = simulator.run.as_ref().unwrap();
    assert_eq!(run.problems, vec!["A Custom analysis has no plot.".to_string()]);
    assert!(!run.log.is_empty() && run.traces.is_empty());
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn a_path_that_names_no_file_shows_the_missing_program_state_and_a_real_path_clears_it() {
    let Some((directory, mut s)) = demo_copy("missing") else { return };
    s.open_simulator();
    sim(&mut s).path_input = rune::TextEdit::new("D:/kelvin/tmp/no-such-ngspice.exe");
    s.simulator_use_path();
    s.simulator_run();
    let simulator = s.simulator.as_ref().unwrap();
    assert_eq!(simulator.missing.as_deref(), Some("'D:/kelvin/tmp/no-such-ngspice.exe' is not a file."));
    assert!(simulator.run.is_none());
    let real = kelvin_engine::sim::simulator::ngspice::Ngspice::locate().unwrap().executable().display().to_string();
    sim(&mut s).path_input = rune::TextEdit::new(&real);
    s.simulator_use_path();
    assert!(s.simulator.as_ref().unwrap().missing.is_none());
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn a_probe_click_on_a_wire_plots_its_voltage_and_a_click_on_nothing_plots_nothing() {
    let Some((directory, mut s)) = demo_copy("probe") else { return };
    s.open_simulator();
    s.simulator_run();
    let before = s.simulator.as_ref().unwrap().chosen.clone();
    let on_wire = s.engine.as_ref().unwrap().query("sim.probe", &serde_json::json!({ "x": 1_708_150, "y": 1_092_200, "threshold": 100 })).unwrap();
    let signal = on_wire["signal"].as_str().expect("the wire names a net").to_owned();
    assert!(signal.starts_with("V("), "{signal}");
    let nowhere = s.engine.as_ref().unwrap().query("sim.probe", &serde_json::json!({ "x": 1, "y": 1, "threshold": 100 })).unwrap();
    assert!(nowhere["signal"].is_null());
    let ends = [(1_727_200, 1_092_200), (1_803_400, 1_092_200), (1_663_700, 1_092_200), (1_739_900, 1_257_300), (1_816_100, 1_257_300), (1_917_700, 1_092_200), (1_917_700, 1_143_000), (2_120_900, 1_257_300)];
    let currents: Vec<String> = ends
        .iter()
        .filter_map(|(x, y)| s.engine.as_ref().unwrap().query("sim.probe", &serde_json::json!({ "x": x, "y": y, "threshold": 0 })).ok())
        .filter(|reply| reply["kind"] == "current")
        .filter_map(|reply| reply["signal"].as_str().map(str::to_owned))
        .collect();
    assert!(currents.iter().all(|name| name.starts_with("I(")), "{currents:?}");
    assert!(!currents.is_empty(), "a wire end that meets a pin probes its current");
    s.simulator_probe(&signal);
    let simulator = s.simulator.as_ref().unwrap();
    let wanted = simulator.run.as_ref().unwrap().signals.iter().filter(|name| name.starts_with(&signal)).count();
    assert!(wanted > 0 && simulator.chosen.len() >= before.len());
    assert!(simulator.chosen.iter().any(|name| name.starts_with(&signal)));
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn a_tuned_value_changes_the_plot_and_a_symbol_that_cannot_be_tuned_is_refused() {
    let Some((directory, mut s)) = demo_copy("tune") else { return };
    s.open_simulator();
    s.simulator_run();
    let first = s.simulator.as_ref().unwrap().run.as_ref().unwrap().traces[0].y.clone();
    s.simulator_tune("R1", None);
    let tuner = s.simulator.as_ref().unwrap().tuners[0].clone();
    assert!(tuner.min > 0.0 && tuner.max > tuner.min && (tuner.value - tuner.max / 2.0).abs() < 1e-6 * tuner.max, "{tuner:?}");
    s.simulator_tuner_set("R1", tuner.max);
    s.simulator_run();
    let tuned = s.simulator.as_ref().unwrap().run.as_ref().unwrap().traces[0].y.clone();
    assert_eq!(first.len(), tuned.len());
    assert!(first.iter().zip(&tuned).any(|(a, b)| (a - b).abs() > 0.5), "the doubled resistor moves the response");
    s.simulator_tune("U1", None);
    assert_eq!(s.simulator.as_ref().unwrap().tuners.len(), 1);
    s.simulator_tuner_remove("R1");
    assert!(s.simulator.as_ref().unwrap().tuners.is_empty());
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn a_long_run_stops_on_request_and_leaves_the_earlier_plot() {
    let Some((directory, mut s)) = demo_copy("stop") else { return };
    s.open_simulator();
    s.simulator_run();
    let before = s.simulator.as_ref().unwrap().run.clone();
    assert!(before.is_some());
    sim(&mut s).command = rune::TextEdit::new(".tran 1n 1000");
    s.simulator_start();
    assert!(s.simulator.as_ref().unwrap().running.is_some());
    std::thread::sleep(std::time::Duration::from_millis(300));
    s.simulator_stop();
    s.simulator_wait();
    let simulator = s.simulator.as_ref().unwrap();
    assert!(simulator.running.is_none() && simulator.stopped && simulator.error.is_none());
    assert_eq!(simulator.run, before);
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn analysis_tabs_keep_their_runs_and_the_workbook_brings_them_back() {
    let Some((directory, mut s)) = demo_copy("tabs") else { return };
    s.open_simulator();
    s.simulator_run();
    let first = sim(&mut s).run.as_ref().unwrap().command.clone();
    s.simulator_new_tab();
    assert!(sim(&mut s).run.is_none() && sim(&mut s).tabs.len() == 2 && sim(&mut s).active == 1);
    sim(&mut s).command = rune::TextEdit::new(".ac dec 10 1 1meg");
    s.simulator_run();
    assert_eq!(sim(&mut s).run.as_ref().unwrap().analysis, "Small-Signal Analysis");
    s.simulator_select_tab(0);
    assert_eq!(sim(&mut s).run.as_ref().unwrap().command, first);
    sim(&mut s).cursors = [Some(1.0e-3), None];
    s.simulator_save_workbook();
    let file = directory.join("sallen_key.wbk");
    let saved = std::fs::read_to_string(&file).unwrap();
    assert!(saved.contains(".ac dec 10 1 1meg") && saved.contains(&first));
    s.simulator_close_tab(1);
    assert_eq!((sim(&mut s).tabs.len(), sim(&mut s).active), (1, 0));
    s.simulator_open_workbook();
    let simulator = sim(&mut s);
    assert_eq!((simulator.tabs.len(), simulator.active), (2, 0));
    assert_eq!(simulator.tabs[1].command, ".ac dec 10 1 1meg");
    assert_eq!(simulator.run.as_ref().unwrap().command, first);
    assert_eq!(simulator.cursors, [Some(1.0e-3), None]);
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn an_operating_point_run_puts_the_values_on_the_schematic_until_the_simulator_closes() {
    let Some((directory, mut s)) = demo_copy("op") else { return };
    s.open_simulator();
    sim(&mut s).command = rune::TextEdit::new(".op");
    s.simulator_run();
    let sheets = s.sheets.as_ref().unwrap();
    assert!(sheets.op_values.keys().any(|key| key == "/lowpass"), "{:?}", sheets.op_values.keys().collect::<Vec<_>>());
    s.close_simulator();
    assert!(s.sheets.as_ref().unwrap().op_values.is_empty());
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn mark_sim_exclusions_is_a_checked_toggle_of_the_schematic_view() {
    use super::keymap::Action;
    let mut s = State::blank();
    let before = s.checked(Action::SchMarkSimExclusions).unwrap();
    assert!(s.toggle_appearance(Action::SchMarkSimExclusions));
    assert_eq!(s.checked(Action::SchMarkSimExclusions), Some(!before));
}

#[test]
fn legend_dotted_and_dark_plot_flip_the_look_of_the_plot() {
    use crate::simulator::Panel;
    let Some((directory, mut s)) = demo_copy("look") else { return };
    s.open_simulator();
    let before = sim(&mut s).shown_look();
    for panel in [Panel::Legend, Panel::Dotted, Panel::Dark] {
        s.simulator_flip(panel);
    }
    let flipped = sim(&mut s).shown_look();
    assert_eq!((flipped.legend, flipped.dotted, flipped.dark), (!before.legend, !before.dotted, !before.dark));
    for panel in [Panel::Legend, Panel::Dotted, Panel::Dark] {
        s.simulator_flip(panel);
    }
    assert_eq!(sim(&mut s).shown_look(), before);
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn the_plot_goes_to_a_png_the_clipboard_text_and_the_schematic_as_an_image_item() {
    use kelvin_engine::sch::screen::SchItem;
    let Some((directory, mut s)) = demo_copy("export") else { return };
    s.open_simulator();
    sim(&mut s).command = rune::TextEdit::new(".ac dec 20 10 10meg");
    s.simulator_run();
    let csv = s.simulator.as_ref().unwrap().run.as_ref().unwrap().csv.clone().expect("a plotted run has CSV text");
    let lines: Vec<&str> = csv.split_terminator("\r\n").collect();
    assert!(lines[0].starts_with("frequency;") && lines.iter().all(|line| line.ends_with(';') && line.matches(';').count() == 3), "{}", lines[0]);
    s.simulator_flip(crate::simulator::Panel::Legend);
    let png = s.simulator_plot_png().expect("a plotted run has an image");
    let decoder = png::Decoder::new(std::io::Cursor::new(&png));
    let mut reader = decoder.read_info().unwrap();
    let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut pixels).unwrap();
    assert_eq!((info.width, info.height), (1920, 1080));
    let first = &pixels[..3];
    assert!(pixels.chunks(3).filter(|pixel| *pixel != first).count() > 2_000, "the traces, the grid and the labels are drawn");
    std::fs::write(std::env::temp_dir().join("kelvin-plot-ac.png"), &png).unwrap();
    let images = |s: &State| {
        let screens = &s.engine.as_ref().unwrap().design().schematic.as_ref().unwrap().screens;
        screens.iter().flat_map(|loaded| loaded.screen.items.iter()).filter(|item| matches!(item, SchItem::Bitmap(_))).count()
    };
    let before = images(&s);
    s.simulator_export_schematic();
    assert_eq!(images(&s), before + 1, "To schematic pastes one image item");
    let _ = std::fs::remove_dir_all(&directory);
}
