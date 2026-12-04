use std::path::{Path, PathBuf};

use super::keymap::Action;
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
    let Some((directory, mut s)) = demo_copy("run") else { return crate::test_skip::skipped() };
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
    let Some((directory, mut s)) = demo_copy("bogus") else { return crate::test_skip::skipped() };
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
    let Some((directory, mut s)) = demo_copy("missing") else { return crate::test_skip::skipped() };
    s.open_simulator();
    sim(&mut s).path_input = rune::TextEdit::new("D:/kelvin/tmp/no-such-ngspice.dll");
    s.simulator_use_path();
    s.simulator_run();
    let simulator = s.simulator.as_ref().unwrap();
    assert_eq!(simulator.missing.as_deref(), Some("'D:/kelvin/tmp/no-such-ngspice.dll' is not a file."));
    assert!(simulator.run.is_none());
    let real = kelvin_engine::sim::simulator::ngspice::Ngspice::locate().unwrap().library().display().to_string();
    sim(&mut s).path_input = rune::TextEdit::new(&real);
    s.simulator_use_path();
    assert!(s.simulator.as_ref().unwrap().missing.is_none());
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn a_probe_click_on_a_wire_plots_its_voltage_and_a_click_on_nothing_plots_nothing() {
    let Some((directory, mut s)) = demo_copy("probe") else { return crate::test_skip::skipped() };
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
    let Some((directory, mut s)) = demo_copy("tune") else { return crate::test_skip::skipped() };
    s.open_simulator();
    s.simulator_run();
    let first = s.simulator.as_ref().unwrap().run.as_ref().unwrap().traces[0].y.clone();
    s.simulator_tune("R1", None);
    let tuner = s.simulator.as_ref().unwrap().tuners[0].clone();
    assert!(tuner.min > 0.0 && tuner.max > tuner.min && (tuner.value - tuner.max / 2.0).abs() < 1e-6 * tuner.max, "{} {} {}", tuner.min, tuner.value, tuner.max);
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
fn a_multi_run_tuner_plots_one_trace_for_each_step_and_the_single_run_mode_brings_back_one() {
    let Some((directory, mut s)) = demo_copy("multi-run") else { return crate::test_skip::skipped() };
    s.open_simulator();
    s.simulator_run();
    let signals = s.simulator.as_ref().unwrap().run.as_ref().unwrap().traces.len();
    s.simulator_tune("R1", None);
    sim(&mut s).tuners[0].steps_edit = rune::TextEdit::new("3");
    s.simulator_tuner_edit("R1", crate::simulator::tuner::TunerField::Steps);
    s.simulator_tuner_mode("R1", true);
    let run = s.simulator.as_ref().unwrap().run.as_ref().unwrap();
    assert_eq!(run.traces.len(), 3 * signals);
    let first = &run.traces[0];
    assert!(first.run.starts_with("R1="), "{}", first.run);
    let labels: Vec<&str> = run.traces.iter().filter(|trace| trace.signal == first.signal).map(|trace| trace.run.as_str()).collect();
    assert_eq!(labels.len(), 3);
    assert!(labels[0] != labels[1] && labels[1] != labels[2], "{labels:?}");
    let ends: Vec<f64> = run.traces.iter().filter(|trace| trace.signal == first.signal).map(|trace| *trace.y.last().unwrap()).collect();
    assert!(ends.windows(2).any(|pair| (pair[0] - pair[1]).abs() > 1e-6), "{ends:?}");
    assert_eq!(first.name(), format!("{} ({})", first.signal, first.run));
    s.simulator_tuner_mode("R1", false);
    assert_eq!(s.simulator.as_ref().unwrap().run.as_ref().unwrap().traces.len(), signals);
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn the_steps_arrows_change_the_steps_by_one_and_never_go_below_two() {
    let Some((directory, mut s)) = demo_copy("steps-arrows") else { return crate::test_skip::skipped() };
    s.open_simulator();
    s.simulator_run();
    s.simulator_tune("R1", None);
    s.simulator_tuner_mode("R1", true);
    s.simulator_tuner_steps("R1", 1);
    assert_eq!((sim(&mut s).tuners[0].steps, sim(&mut s).tuners[0].steps_edit.text.clone()), (6, "6".to_owned()));
    for _ in 0..8 {
        s.simulator_tuner_steps("R1", -1);
    }
    assert_eq!((sim(&mut s).tuners[0].steps, sim(&mut s).tuners[0].steps_edit.text.clone()), (2, "2".to_owned()));
    let run = s.simulator.as_ref().unwrap().run.as_ref().unwrap();
    let first = &run.traces[0];
    assert_eq!(run.traces.iter().filter(|trace| trace.signal == first.signal).count(), 2);
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn a_tuner_field_takes_its_text_when_it_loses_focus() {
    let Some((directory, mut s)) = demo_copy("tuner-blur") else { return crate::test_skip::skipped() };
    s.open_simulator();
    s.simulator_run();
    s.simulator_tune("R1", None);
    sim(&mut s).tuners[0].max_edit = rune::TextEdit::new("20k");
    sim(&mut s).tuners[0].max_edit.focused = true;
    assert!(!s.simulator_commit_blurred());
    let before = sim(&mut s).tuners[0].max;
    assert_ne!(before, 20_000.0);
    sim(&mut s).tuners[0].max_edit.focused = false;
    assert!(s.simulator_commit_blurred());
    let after = sim(&mut s).tuners[0].max;
    assert_eq!(after, 20_000.0, "the maximum was {before} before the field lost focus");
    assert!(!s.simulator_commit_blurred());
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn a_long_run_stops_on_request_and_keeps_the_plot_that_the_run_had_reached() {
    let Some((directory, mut s)) = demo_copy("stop") else { return crate::test_skip::skipped() };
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
    assert!(simulator.run == before || simulator.run.as_ref().is_some_and(|run| run.command == ".tran 1n 1000"), "the plot is the earlier one or the part of the stopped run");
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn analysis_tabs_keep_their_runs_and_the_workbook_brings_them_back() {
    let Some((directory, mut s)) = demo_copy("tabs") else { return crate::test_skip::skipped() };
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
    sim(&mut s).cursors = vec![Some(1.0e-3), None];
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
    assert_eq!(simulator.cursors, vec![Some(1.0e-3), None]);
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn an_operating_point_run_puts_the_values_on_the_schematic_until_the_simulator_closes() {
    let Some((directory, mut s)) = demo_copy("op") else { return crate::test_skip::skipped() };
    s.open_simulator();
    sim(&mut s).command = rune::TextEdit::new(".op");
    s.simulator_run();
    let sheets = s.sheets.as_ref().unwrap();
    assert!(sheets.op_values.keys().any(|key| key == "/lowpass"), "{:?}", sheets.op_values.keys().collect::<Vec<_>>());
    assert_eq!(sheets.operating_currents(), vec![12], "seven two-pin symbols and the five model pins of the op amp");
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
    let Some((directory, mut s)) = demo_copy("look") else { return crate::test_skip::skipped() };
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
    let Some((directory, mut s)) = demo_copy("export") else { return crate::test_skip::skipped() };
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

#[test]
fn a_measurement_shows_its_value_and_a_user_signal_plots_and_both_survive_the_workbook() {
    let Some((directory, mut s)) = demo_copy("measure") else { return crate::test_skip::skipped() };
    s.open_simulator();
    sim(&mut s).command = rune::TextEdit::new(".tran 10u 2m");
    s.simulator_run();
    let signal = s.simulator.as_ref().unwrap().chosen[0].clone();
    s.simulator_bottom(crate::simulator::Bottom::Measurements);
    s.simulator_suggest_measurement("MAX");
    assert_eq!(sim(&mut s).measure_input.text, format!("MAX {signal}"));
    s.simulator_add_measurement();
    let run = s.simulator.as_ref().unwrap().run.as_ref().unwrap();
    let (expression, text, _) = &run.measured[0];
    assert_eq!(expression, &format!("MAX {signal}"));
    assert!(text.ends_with('V') && text != "?", "{text}");
    let peak = run.traces[0].y.iter().cloned().fold(f64::MIN, f64::max);
    let body = text.trim_end_matches('V');
    let (digits, scale) = match body.chars().last() {
        Some('m') => (&body[..body.len() - 1], 1e-3),
        Some('u') => (&body[..body.len() - 1], 1e-6),
        Some('k') => (&body[..body.len() - 1], 1e3),
        _ => (body, 1.0),
    };
    let shown: f64 = digits.trim().parse::<f64>().unwrap() * scale;
    assert!((shown - peak).abs() < peak.abs() * 0.05 + 1e-3, "{text} against {peak}");
    sim(&mut s).signal_input = rune::TextEdit::new(&format!("{signal} * 2"));
    s.simulator_add_user_signal();
    let run = s.simulator.as_ref().unwrap().run.as_ref().unwrap();
    let doubled = run.traces.iter().find(|trace| trace.signal == format!("{signal} * 2")).expect("the user signal is plotted");
    assert!((doubled.y[10] - 2.0 * run.traces[0].y[10]).abs() < 1e-6 + doubled.y[10].abs() * 1e-3, "{} against {}", doubled.y[10], run.traces[0].y[10]);
    s.simulator_save_workbook();
    s.simulator_new_tab();
    s.simulator_open_workbook();
    let simulator = s.simulator.as_ref().unwrap();
    assert_eq!(simulator.measurements.iter().map(|m| m.expr.clone()).collect::<Vec<_>>(), vec![format!("MAX {signal}")]);
    assert_eq!(simulator.user_signals, vec![format!("{signal} * 2")]);
    s.simulator_remove_measurement(0);
    s.simulator_remove_user_signal(0);
    let simulator = s.simulator.as_ref().unwrap();
    assert!(simulator.measurements.is_empty() && simulator.user_signals.is_empty());
    assert!(simulator.run.as_ref().unwrap().measured.is_empty() && simulator.run.as_ref().unwrap().traces.iter().all(|trace| !trace.signal.ends_with("* 2")));
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn the_signal_menu_adds_measurements_and_a_fourier_analysis_and_the_format_changes_the_digits() {
    use crate::shell::palette::menu::{Pick, Row};
    use crate::simulator::menu::SimPick;
    let Some((directory, mut s)) = demo_copy("signal-menu") else { return crate::test_skip::skipped() };
    s.open_simulator();
    sim(&mut s).command = rune::TextEdit::new(".tran 10u 2m");
    s.simulator_run();
    let signal = s.simulator.as_ref().unwrap().chosen[0].clone();
    s.simulator_signal_menu(&signal, [10.0, 10.0]);
    let labels: Vec<String> = s.palette.menu.as_ref().unwrap().rows.iter().filter_map(|row| if let Row::Item { label, .. } = row { Some(label.clone()) } else { None }).collect();
    assert_eq!(labels, ["Cursor 1", "Cursor 2", "Measure Min", "Measure Max", "Measure Average", "Measure RMS", "Measure Peak-to-peak", "Measure Time of Min", "Measure Time of Max", "Measure Integral", "Perform Fourier Analysis…", "Copy Signal Name"]);
    let rms = s.palette.menu.as_ref().unwrap().rows.iter().find_map(|row| match row {
        Row::Item { label, pick: Pick::Simulator(pick), .. } if label == "Measure RMS" => Some(pick.clone()),
        _ => None,
    });
    let mut tx = rune::Tx::default();
    s.simulator_pick(&rms.unwrap(), &mut tx);
    assert_eq!(s.simulator.as_ref().unwrap().measurements[0].expr, format!("RMS {signal}"));
    s.simulator_pick(&SimPick::Fourier(signal.clone()), &mut tx);
    assert_eq!(sim(&mut s).measure_input.text, format!("FOURIER {signal} 1K"));
    s.simulator_add_measurement();
    let simulator = s.simulator.as_ref().unwrap();
    assert_eq!(simulator.fourier, vec![(signal.clone(), "1K".to_string())]);
    assert!(simulator.run.as_ref().unwrap().log.iter().any(|line| line.contains("Fourier analysis")), "ngspice prints the analysis in the log");
    let before = simulator.run.as_ref().unwrap().measured[0].1.clone();
    assert!(before.chars().filter(char::is_ascii_digit).count() <= 3, "{before}");
    s.simulator_format_open(0);
    sim(&mut s).format_form.as_mut().unwrap().digits = rune::TextEdit::new("6");
    s.simulator_format_apply();
    let after = s.simulator.as_ref().unwrap().run.as_ref().unwrap().measured[0].1.clone();
    assert!(after.chars().filter(char::is_ascii_digit).count() > before.chars().filter(char::is_ascii_digit).count(), "{before} then {after}");
    assert!(s.simulator.as_ref().unwrap().measurements[0].format.starts_with('6'));
    s.simulator_remove_fourier(0);
    assert!(s.simulator.as_ref().unwrap().fourier.is_empty());
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn a_menu_measurement_covers_every_selected_signal_row_and_a_plain_click_plots_and_clears_the_selection() {
    use crate::shell::palette::menu::{Pick, Row};
    let Some((directory, mut s)) = demo_copy("signal-selection") else { return crate::test_skip::skipped() };
    s.open_simulator();
    sim(&mut s).command = rune::TextEdit::new(".tran 10u 2m");
    s.simulator_run();
    let signals: Vec<String> = s.simulator.as_ref().unwrap().run.as_ref().unwrap().signals.iter().filter(|signal| signal.starts_with("V(")).take(3).cloned().collect();
    let ctrl = rune::Mods { ctrl: true, ..Default::default() };
    let shift = rune::Mods { shift: true, ..Default::default() };
    s.simulator_signal_press(&signals[0], ctrl);
    s.simulator_signal_press(&signals[2], ctrl);
    assert_eq!(s.simulator.as_ref().unwrap().selected_signals, [signals[0].clone(), signals[2].clone()]);
    s.simulator_signal_menu(&signals[0], [10.0, 10.0]);
    let max = s.palette.menu.as_ref().unwrap().rows.iter().find_map(|row| match row {
        Row::Item { label, pick: Pick::Simulator(pick), .. } if label == "Measure Max" => Some(pick.clone()),
        _ => None,
    });
    let mut tx = rune::Tx::default();
    s.simulator_pick(&max.unwrap(), &mut tx);
    let expressions: Vec<String> = s.simulator.as_ref().unwrap().measurements.iter().map(|measurement| measurement.expr.clone()).collect();
    assert_eq!(expressions, [format!("MAX {}", signals[0]), format!("MAX {}", signals[2])]);
    s.simulator_signal_press(&signals[0], shift);
    let range = s.simulator.as_ref().unwrap().selected_signals.clone();
    assert!(range.first() == Some(&signals[0]) && range.last() == Some(&signals[2]) && range.contains(&signals[1]), "shift selects the rows from the anchor to the click");
    s.simulator_signal_press(&signals[2], shift);
    assert_eq!(s.simulator.as_ref().unwrap().selected_signals, [signals[2].clone()]);
    let chosen_before = s.simulator.as_ref().unwrap().chosen.contains(&signals[1]);
    s.simulator_signal_press(&signals[1], rune::Mods::default());
    let simulator = s.simulator.as_ref().unwrap();
    assert!(simulator.selected_signals.is_empty(), "a plain click clears the selection");
    assert_ne!(simulator.chosen.contains(&signals[1]), chosen_before, "a plain click plots or removes the trace");
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn cursors_beyond_two_read_the_traces_in_their_format_and_survive_the_workbook() {
    let Some((directory, mut s)) = demo_copy("cursors-three") else { return crate::test_skip::skipped() };
    s.open_simulator();
    s.simulator_run();
    let at = sim(&mut s).run.as_ref().unwrap().traces[0].x[10];
    s.simulator_cursor_add();
    s.simulator_cursor_set(at);
    let texts = |s: &mut State| {
        let simulator = sim(s);
        crate::simulator::view::cursor_rows(simulator.run.as_ref().unwrap(), &simulator.cursors, &simulator.cursor_signals, &simulator.cursor_formats).into_iter().map(|line| (line.label, line.value)).collect::<Vec<_>>()
    };
    let before = texts(&mut s);
    assert_eq!(sim(&mut s).cursors.len(), 3);
    assert_eq!(before[0].0, "Cursor 3");
    s.simulator_format_open_cursor(0);
    sim(&mut s).format_form.as_mut().unwrap().digits = rune::TextEdit::new("6");
    s.simulator_format_apply();
    let after = texts(&mut s);
    assert!(after[0].1.chars().filter(char::is_ascii_digit).count() > before[0].1.chars().filter(char::is_ascii_digit).count(), "{} then {}", before[0].1, after[0].1);
    assert_eq!(after[1].1, before[1].1, "the format of the time axis leaves the values of the signal as they were");
    assert!(sim(&mut s).cursor_formats.iter().all(|slot| slot[0].starts_with('6')));
    s.simulator_save_workbook();
    s.simulator_cursor_remove_last();
    assert_eq!((sim(&mut s).cursors.len(), sim(&mut s).cursor_formats.len()), (2, 3));
    s.simulator_open_workbook();
    let simulator = sim(&mut s);
    assert_eq!(simulator.cursors, vec![None, None, Some(at)]);
    assert!(simulator.cursor_formats.len() == 4 && simulator.cursor_formats[3][0].starts_with('6'));
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn a_cursor_sits_on_one_signal_and_the_workbook_keeps_its_signal_and_the_units_of_its_formats() {
    use crate::simulator::menu::SimPick;
    let Some((directory, mut s)) = demo_copy("cursor-signal") else { return crate::test_skip::skipped() };
    s.open_simulator();
    s.simulator_run();
    let signals: Vec<String> = sim(&mut s).run.as_ref().unwrap().traces.iter().map(|trace| trace.signal.clone()).collect();
    assert!(signals.len() >= 2, "{signals:?}");
    let mut tx = rune::Tx::default();
    s.simulator_pick(&SimPick::CursorOn(0, signals[1].clone()), &mut tx);
    let simulator = sim(&mut s);
    assert_eq!(simulator.cursor_signals[0].as_deref(), Some(signals[1].as_str()));
    let x = simulator.cursors[0].expect("the cursor takes its place on the plot");
    let rows = crate::simulator::view::cursor_rows(simulator.run.as_ref().unwrap(), &simulator.cursors, &simulator.cursor_signals, &simulator.cursor_formats);
    assert_eq!(rows.len(), 2, "one line for the position and one for the one signal that it sits on");
    assert!(rows[1].label.contains(signals[1].as_str()) && !rows.iter().any(|row| row.label.contains(signals[0].as_str())));
    s.simulator_pick(&SimPick::CursorOn(1, signals[0].clone()), &mut tx);
    let simulator = sim(&mut s);
    let units_differ = crate::simulator::view::cursor_rows(simulator.run.as_ref().unwrap(), &simulator.cursors, &simulator.cursor_signals, &simulator.cursor_formats);
    assert!(!units_differ.iter().any(|row| row.label == "Difference"), "a gain and a phase have no difference");
    s.simulator_pick(&SimPick::CursorOn(1, signals[1].clone()), &mut tx);
    let simulator = sim(&mut s);
    let rows = crate::simulator::view::cursor_rows(simulator.run.as_ref().unwrap(), &simulator.cursors, &simulator.cursor_signals, &simulator.cursor_formats);
    assert!(rows.iter().any(|row| row.label == "Difference"), "two cursors on signals of one unit have a difference");
    s.simulator_save_workbook();
    let text = std::fs::read_to_string(directory.join("sallen_key.wbk")).unwrap();
    assert_eq!(text.matches("\"cursor1\"").count(), 1, "cursor 1 is saved on its one trace");
    assert!(text.contains("\"x_format\": \"3~Hz\"") || text.contains("\"x_format\":\"3~Hz\""), "the saved format of the x axis carries the unit of the axis: {text}");
    s.simulator_pick(&SimPick::CursorOn(0, signals[1].clone()), &mut tx);
    assert_eq!((sim(&mut s).cursors[0], sim(&mut s).cursor_signals[0].clone()), (None, None), "choosing the signal again removes the cursor");
    sim(&mut s).cursors[1] = None;
    s.simulator_open_workbook();
    let simulator = sim(&mut s);
    assert_eq!(simulator.cursor_signals[0].as_deref(), Some(signals[1].as_str()));
    assert_eq!(simulator.cursor_signals[1].as_deref(), Some(signals[1].as_str()));
    assert_eq!(simulator.cursors[0].map(|loaded| (loaded - x).abs() < x.abs() * 1e-6 + 1e-12), Some(true));
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn the_wheel_zooms_and_pans_the_plot_as_the_preferences_say_and_fit_resets_the_view() {
    let Some((directory, mut s)) = demo_copy("wheel") else { return crate::test_skip::skipped() };
    s.open_simulator();
    s.simulator_run();
    let wheel = |s: &mut State, dy: f32, ctrl: bool| {
        let mut event = rune::WheelEvent::new(0.0, dy).at(500.0, 300.0);
        event.mods.ctrl = ctrl;
        s.simulator_plot_wheel(&event, 1000.0, 600.0);
    };
    let span = |s: &mut State| sim(s).look.view_x.map(|(lo, hi)| (lo, hi));
    assert_eq!(span(&mut s), None);
    wheel(&mut s, 1.0, false);
    let zoomed = span(&mut s).expect("the wheel zooms the x axis");
    assert!(sim(&mut s).look.view_y[0].is_some(), "the unmodified wheel zooms both axes");
    wheel(&mut s, -1.0, false);
    let back = span(&mut s).unwrap();
    wheel(&mut s, 1.0, false);
    assert_ne!(zoomed, back);
    wheel(&mut s, -1.0, false);
    assert_eq!(span(&mut s), Some(back));
    let before = span(&mut s).unwrap();
    wheel(&mut s, 1.0, true);
    let panned = span(&mut s).unwrap();
    assert_ne!(panned, before, "Ctrl and the wheel pan left and right");
    s.ui.eeschema.simulator_mouse_wheel_actions_vertical_with_ctrl = 0;
    wheel(&mut s, 1.0, true);
    assert_eq!(span(&mut s), Some(panned), "the action None leaves the view");
    s.simulator_plot_fit();
    assert_eq!((span(&mut s), sim(&mut s).look.view_y), (None, [None; 3]));
    s.ui.eeschema.simulator_mouse_wheel_actions_vertical_unmodified = 6;
    wheel(&mut s, 1.0, false);
    assert!(span(&mut s).is_none() && sim(&mut s).look.view_y[0].is_some(), "the action Zoom vertically zooms y only");
    s.simulator_plot_fit();
    sim(&mut s).look.fixed[0] = Some((-1.0, 1.0));
    wheel(&mut s, 1.0, false);
    assert_eq!(sim(&mut s).look.view_y, [None; 3], "a fixed y scale blocks the vertical zoom");
    s.ui.eeschema.simulator_mouse_wheel_actions_vertical_unmodified = 4;
    wheel(&mut s, 1.0, false);
    assert!(span(&mut s).is_some() && sim(&mut s).look.view_y == [None; 3], "Zoom is horizontal only when y is fixed");
    s.simulator_run_now();
    assert_eq!(span(&mut s), None, "a new run fits the plot again");
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn the_plot_zoom_actions_zoom_one_axis_about_the_centre_and_undo_and_redo_walk_the_zoom_stack() {
    let Some((directory, mut s)) = demo_copy("plot-zoom") else { return crate::test_skip::skipped() };
    s.open_simulator();
    s.run(Action::ZoomInHorizontally);
    assert!(sim(&mut s).look.view_x.is_none(), "without a plot nothing zooms");
    s.simulator_run();
    let x = |s: &mut State| sim(s).look.view_x;
    let y = |s: &mut State| sim(s).look.view_y[0];
    assert_eq!((x(&mut s), y(&mut s)), (None, None));
    s.run(Action::ZoomInHorizontally);
    let (lo, hi) = x(&mut s).expect("the x axis zooms");
    assert!(y(&mut s).is_none(), "zooming horizontally leaves the y axis");
    s.run(Action::ZoomInHorizontally);
    let (lo2, hi2) = x(&mut s).unwrap();
    let span = |lo: f64, hi: f64| (hi / lo).log10();
    assert!(span(lo2, hi2) < span(lo, hi) && ((lo2 * hi2).log10() - (lo * hi).log10()).abs() < 1e-9, "each step narrows the span of the frequency axis about the same centre");
    s.run(Action::ZoomInVertically);
    assert!(y(&mut s).is_some(), "zooming vertically sets the y axis");
    assert_eq!(x(&mut s), Some((lo2, hi2)));
    s.run(Action::ZoomOutHorizontally);
    let (lo3, hi3) = x(&mut s).unwrap();
    assert!((span(lo3, hi3) - span(lo2, hi2) * 1.1).abs() < 1e-9, "zooming out undoes one step of zooming in");

    for _ in 0..4 {
        s.run(Action::ZoomUndo);
    }
    assert_eq!((x(&mut s), y(&mut s)), (None, None), "four undos give the first view back");
    s.run(Action::ZoomUndo);
    assert_eq!(sim(&mut s).zoom_redo.len(), 4, "an undo with nothing left changes nothing");
    s.run(Action::ZoomRedo);
    s.run(Action::ZoomRedo);
    assert_eq!(x(&mut s), Some((lo2, hi2)));
    s.run(Action::ZoomInHorizontally);
    assert!(sim(&mut s).zoom_redo.is_empty(), "a new zoom drops the redo stack");

    s.simulator_plot_fit();
    assert_eq!(x(&mut s), None);
    s.run(Action::ZoomUndo);
    assert!(x(&mut s).is_some(), "fitting the plot is one undo step");
    sim(&mut s).look.fixed[0] = Some((-1.0, 1.0));
    let steps = sim(&mut s).zoom_undo.len();
    s.run(Action::ZoomInVertically);
    assert_eq!(sim(&mut s).zoom_undo.len(), steps, "a fixed y scale blocks the vertical zoom without a step");
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn the_analysis_form_writes_the_command_of_each_page_and_reads_it_back() {
    let Some((directory, mut s)) = demo_copy("analysis") else { return crate::test_skip::skipped() };
    s.open_simulator();
    s.simulator_run();
    s.simulator_analysis_open(false);
    let form = sim(&mut s).analysis.as_mut().unwrap();
    assert_eq!((form.page.as_str(), form.text("ac.points")), ("ac", "10"));
    form.texts.insert("ac.points".to_owned(), rune::TextEdit::new("5"));
    s.simulator_analysis_apply();
    assert!(sim(&mut s).command.text.starts_with(".ac dec 5 "), "{}", sim(&mut s).command.text);
    s.simulator_analysis_open(true);
    s.simulator_analysis_page("dc");
    s.simulator_analysis_apply();
    assert_eq!(sim(&mut s).analysis.as_ref().unwrap().error.as_deref(), Some("A DC source must be specified."));
    s.simulator_analysis_choose("dc.source1", "V1");
    for (key, value) in [("dc.start1", "0"), ("dc.stop1", "5"), ("dc.incr1", "0.5")] {
        sim(&mut s).analysis.as_mut().unwrap().texts.insert(key.to_owned(), rune::TextEdit::new(value));
    }
    s.simulator_analysis_flip("dc.enable2");
    s.simulator_analysis_choose("dc.source2", "V1");
    for (key, value) in [("dc.start2", "0"), ("dc.stop2", "1"), ("dc.incr2", "1")] {
        sim(&mut s).analysis.as_mut().unwrap().texts.insert(key.to_owned(), rune::TextEdit::new(value));
    }
    s.simulator_analysis_apply();
    assert_eq!(sim(&mut s).analysis.as_ref().unwrap().error.as_deref(), Some("Source 1 and Source 2 must be different."));
    s.simulator_analysis_flip("dc.enable2");
    s.simulator_analysis_apply();
    assert!(sim(&mut s).analysis.is_none() && sim(&mut s).tabs.len() == 2);
    assert_eq!(sim(&mut s).command.text, ".dc V1 0 5 500m");
    s.simulator_analysis_open(true);
    s.simulator_analysis_page("tran");
    for (key, value) in [("tran.step", "1u"), ("tran.final", "10m")] {
        sim(&mut s).analysis.as_mut().unwrap().texts.insert(key.to_owned(), rune::TextEdit::new(value));
    }
    s.simulator_analysis_flip("tran.uic");
    s.simulator_analysis_apply();
    assert_eq!(sim(&mut s).command.text, ".tran 1u 10m 0 1u uic");
    s.simulator_analysis_open(false);
    let form = sim(&mut s).analysis.as_ref().unwrap();
    assert_eq!((form.page.as_str(), form.text("tran.initial"), form.text("tran.max_step"), form.flag("tran.uic")), ("tran", "0", "1u", true));
    s.simulator_analysis_cancel();
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn the_analysis_form_writes_the_noise_pole_zero_fft_and_sparameter_commands() {
    let Some((directory, mut s)) = demo_copy("analysis-pages") else { return crate::test_skip::skipped() };
    s.open_simulator();
    s.simulator_run();
    s.simulator_analysis_open(true);
    let nets = sim(&mut s).analysis.as_ref().unwrap().nets.clone();
    assert!(nets.len() >= 2, "{nets:?}");
    let fill = |s: &mut State, values: &[(&str, &str)]| {
        for (key, value) in values {
            sim(s).analysis.as_mut().unwrap().texts.insert((*key).to_owned(), rune::TextEdit::new(*value));
        }
    };
    let command = |s: &mut State| {
        s.simulator_analysis_apply();
        sim(s).command.text.clone()
    };
    s.simulator_analysis_page("noise");
    fill(&mut s, &[("noise.points", "10"), ("noise.start", "10"), ("noise.stop", "100k")]);
    s.simulator_analysis_choose("noise.measured", &nets[0]);
    s.simulator_analysis_choose("noise.source", "V1");
    assert_eq!(command(&mut s), format!(".noise v({}) V1 dec 10 10 100k 1", nets[0]));
    s.simulator_analysis_open(true);
    s.simulator_analysis_page("pz");
    s.simulator_analysis_choose("pz.input", &nets[0]);
    s.simulator_analysis_choose("pz.input_ref", &nets[1]);
    s.simulator_analysis_choose("pz.output", &nets[0]);
    s.simulator_analysis_choose("pz.output_ref", &nets[1]);
    s.simulator_analysis_choose("pz.find", "poles");
    assert_eq!(command(&mut s), format!(".pz {} {} {} {} vol pol", nets[0], nets[1], nets[0], nets[1]));
    s.simulator_analysis_open(true);
    s.simulator_analysis_page("sp");
    fill(&mut s, &[("sp.points", "20"), ("sp.start", "1k"), ("sp.stop", "1Meg")]);
    s.simulator_analysis_choose("sp.scale", "oct");
    assert_eq!(command(&mut s), ".sp oct 20 1k 1Meg");
    s.simulator_analysis_open(true);
    s.simulator_analysis_page("fft");
    let signal = sim(&mut s).analysis.as_ref().unwrap().signals.first().cloned();
    if let Some(signal) = signal {
        s.simulator_analysis_signal(&signal);
        assert_eq!(command(&mut s), format!("linearize {signal}\nfft {signal}"));
    }
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn the_analysis_form_sets_the_netlist_options_and_the_fixed_scale_of_the_plot() {
    let Some((directory, mut s)) = demo_copy("analysis-settings") else { return crate::test_skip::skipped() };
    s.open_simulator();
    s.simulator_run();
    assert!(sim(&mut s).run.as_ref().unwrap().signals.iter().any(|signal| signal.starts_with("I(")));
    s.simulator_analysis_open(false);
    s.simulator_analysis_flip("options.currents");
    s.simulator_analysis_flip("plot.grid");
    s.simulator_analysis_flip("plot.lock0");
    for (key, value) in [("plot.min0", "-40"), ("plot.max0", "10")] {
        sim(&mut s).analysis.as_mut().unwrap().texts.insert(key.to_owned(), rune::TextEdit::new(value));
    }
    s.simulator_analysis_apply();
    let simulator = sim(&mut s);
    assert_eq!(simulator.options, 2544 & !0x80);
    assert!(simulator.look.hide_grid);
    assert_eq!(simulator.look.fixed, [Some((-40.0, 10.0)), None, None]);
    assert!(!simulator.run.as_ref().unwrap().signals.iter().any(|signal| signal.starts_with("I(")), "the run leaves out the currents");
    s.simulator_analysis_open(false);
    let form = sim(&mut s).analysis.as_ref().unwrap();
    assert!(!form.flag("options.currents") && form.flag("plot.lock0") && form.text("plot.min0") == "-40");
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn the_fft_signal_filter_uses_the_pattern_matcher_of_kicad_on_upper_case_names() {
    let Some((directory, mut s)) = demo_copy("fft-filter") else { return crate::test_skip::skipped() };
    s.open_simulator();
    s.simulator_run();
    s.simulator_analysis_open(true);
    s.simulator_analysis_page("fft");
    let shown = |s: &mut State, filter: &str| {
        sim(s).analysis.as_mut().unwrap().filter = rune::TextEdit::new(filter);
        sim(s).analysis.as_ref().unwrap().matching_signals().cloned().collect::<Vec<_>>()
    };
    let all = sim(&mut s).analysis.as_ref().unwrap().signals.clone();
    let voltages: Vec<String> = all.iter().filter(|signal| signal.starts_with("V(")).cloned().collect();
    let currents: Vec<String> = all.iter().filter(|signal| signal.starts_with("I(")).cloned().collect();
    assert!(!voltages.is_empty() && !currents.is_empty() && voltages.len() + currents.len() <= all.len());
    assert_eq!(shown(&mut s, ""), all, "an empty filter matches every signal like the pattern `*`");
    assert_eq!(shown(&mut s, "v("), voltages, "a substring matches in either case");
    assert_eq!(shown(&mut s, "I(*"), currents, "a wildcard pattern");
    assert_eq!(shown(&mut s, "^V[(].*[)]$"), voltages, "a regular expression between ^ and $");
    assert_eq!(shown(&mut s, "/^i[(]/"), currents, "a regular expression between slashes");
    assert!(shown(&mut s, "zzz").is_empty());
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn the_compatibility_mode_of_the_form_is_kept_and_reaches_the_run() {
    let Some((directory, mut s)) = demo_copy("compat") else { return crate::test_skip::skipped() };
    s.open_simulator();
    s.simulator_run();
    s.simulator_analysis_open(false);
    assert_eq!(sim(&mut s).analysis.as_ref().unwrap().choice("options.compat"), "4", "PSpice and LTSpice is the default of KiCad");
    s.simulator_analysis_choose("options.compat", "5");
    s.simulator_analysis_apply();
    assert_eq!(sim(&mut s).compat, 5);
    let simulator = s.simulator.as_ref().unwrap();
    assert!(simulator.error.is_none(), "{:?}", simulator.error);
    assert!(simulator.run.as_ref().unwrap().log.iter().any(|line| line == "Note: Compatibility modes selected: hs a"), "{:?}", simulator.run.as_ref().unwrap().log);
    s.simulator_analysis_open(false);
    assert_eq!(sim(&mut s).analysis.as_ref().unwrap().choice("options.compat"), "5");
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn the_margins_of_the_form_move_the_frame_of_the_plot() {
    use crate::simulator::plot::{self, Margins};
    let Some((directory, mut s)) = demo_copy("margins") else { return crate::test_skip::skipped() };
    s.open_simulator();
    s.simulator_run();
    s.simulator_analysis_open(false);
    for (key, value) in [("plot.margin_top", "10"), ("plot.margin_right", "20"), ("plot.margin_bottom", "30"), ("plot.margin_left", "100")] {
        sim(&mut s).analysis.as_mut().unwrap().texts.insert(key.to_owned(), rune::TextEdit::new(value));
    }
    s.simulator_analysis_apply();
    assert_eq!(sim(&mut s).look.margins, Margins { top: 10.0, right: 20.0, bottom: 30.0, left: 100.0 });
    let simulator = s.simulator.as_ref().unwrap();
    let drawing = plot::drawing(&s.theme.c, simulator.run.as_ref().unwrap(), simulator.shown_look(), &simulator.cursors, 800.0, 600.0);
    let points = || drawing.strokes.iter().flat_map(|stroke| stroke.points.iter().copied());
    let extent = |lane: usize| (points().map(|point| point[lane]).fold(f32::INFINITY, f32::min), points().map(|point| point[lane]).fold(f32::NEG_INFINITY, f32::max));
    assert_eq!(extent(0), (100.0, 780.0));
    assert_eq!(extent(1), (10.0, 570.0));
    s.simulator_analysis_open(false);
    sim(&mut s).analysis.as_mut().unwrap().texts.insert("plot.margin_left".to_owned(), rune::TextEdit::new("not a number"));
    s.simulator_analysis_apply();
    assert_eq!(sim(&mut s).look.margins.left, 0.0, "a text that is no number is the margin 0");
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn each_tab_keeps_its_own_plot_setup_and_the_workbook_brings_it_back() {
    use crate::simulator::plot::Margins;
    let Some((directory, mut s)) = demo_copy("tab-setup") else { return crate::test_skip::skipped() };
    s.open_simulator();
    s.simulator_run();
    s.simulator_analysis_open(false);
    s.simulator_analysis_flip("plot.grid");
    s.simulator_analysis_flip("plot.dotted");
    sim(&mut s).analysis.as_mut().unwrap().texts.insert("plot.margin_left".to_owned(), rune::TextEdit::new("90"));
    s.simulator_analysis_apply();
    assert!(sim(&mut s).look.hide_grid && sim(&mut s).look.dotted);
    s.simulator_new_tab();
    let fresh = sim(&mut s).look;
    assert!(!fresh.hide_grid && !fresh.dotted && fresh.margins == Margins::default(), "a new tab starts with the default setup");
    sim(&mut s).command = rune::TextEdit::new(".ac dec 10 1 1meg");
    s.simulator_run();
    s.simulator_select_tab(0);
    assert!(sim(&mut s).look.hide_grid && sim(&mut s).look.margins.left == 90.0);
    s.simulator_select_tab(1);
    assert!(!sim(&mut s).look.hide_grid && sim(&mut s).look.margins.left == 70.0);
    s.simulator_select_tab(0);
    s.simulator_save_workbook();
    let saved = std::fs::read_to_string(directory.join("sallen_key.wbk")).unwrap();
    assert!(saved.contains("\"left\": 90") && saved.contains("dottedSecondary"), "{saved}");
    let hex = crate::simulator::plot::trace_hex(0);
    let channel = |at: usize| u8::from_str_radix(&hex[at..at + 2], 16).unwrap();
    let rgb = format!("rgb({}, {}, {})", channel(1), channel(3), channel(5));
    assert!(saved.contains(&rgb), "the trace colour {rgb} is saved with the tab: {saved}");
    s.simulator_close_tab(1);
    s.simulator_open_workbook();
    let simulator = sim(&mut s);
    assert!(simulator.look.hide_grid && simulator.look.dotted && simulator.look.margins.left == 90.0);
    assert!(!simulator.tabs[1].look.hide_grid && !simulator.tabs[1].look.dotted && simulator.tabs[1].look.margins.left == 70.0);
    let _ = std::fs::remove_dir_all(&directory);
}

fn schematic_copy(name: &str) -> Option<(PathBuf, State)> {
    let source = Path::new(DEMO);
    if !source.is_dir() {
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
fn the_signal_menu_and_the_user_signal_scenes_do_not_panic_when_ngspice_is_not_found() {
    let Some((directory, mut s)) = schematic_copy("nongspice") else { return crate::test_skip::skipped() };
    s.open_simulator();
    sim(&mut s).path_input = rune::TextEdit::new("D:/kelvin/tmp/no-such-ngspice.dll");
    s.simulator_use_path();
    sim(&mut s).command = rune::TextEdit::new(".tran 1u 10m");
    s.simulator_run();
    assert!(s.simulator.as_ref().unwrap().missing.is_some() && s.simulator.as_ref().unwrap().chosen.is_empty());
    crate::simulator::scenes::add_user_signal(&mut s);
    crate::simulator::scenes::open_signal_menu(&mut s);
    assert!(s.simulator.as_ref().unwrap().missing.is_some(), "the simulator keeps the not found state");
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn save_workbook_as_asks_for_a_file_and_save_workbook_then_writes_that_file() {
    use super::keymap::Action;
    let Some((directory, mut s)) = schematic_copy("saveas") else { return crate::test_skip::skipped() };
    s.open_simulator();
    s.run(Action::SimSaveWorkbookAs);
    assert!(s.take_workbook_save_as(&mut rune::Tx::default()), "the file dialog is requested");
    assert!(!s.take_workbook_save_as(&mut rune::Tx::default()), "the request is taken once");
    s.simulator_workbook_to(directory.join("other"));
    let file = directory.join("other.wbk");
    assert!(file.is_file(), "Save As writes the chosen file with the extension");
    std::fs::remove_file(&file).unwrap();
    s.run(Action::SimSaveWorkbook);
    assert!(file.is_file(), "Save writes the file that Save As chose");
    assert!(!directory.join("sallen_key.wbk").exists());
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn a_user_signal_is_edited_in_place_and_the_syntax_help_lists_the_functions_of_spice() {
    let Some((directory, mut s)) = schematic_copy("usersignal") else { return crate::test_skip::skipped() };
    s.open_simulator();
    let signals = |s: &mut State| sim(s).user_signals.clone();
    sim(&mut s).signal_input = rune::TextEdit::new("V(/out) * 2");
    s.simulator_add_user_signal();
    assert_eq!(signals(&mut s), ["V(/out) * 2"]);
    s.simulator_edit_user_signal(0);
    assert_eq!((sim(&mut s).signal_input.text.clone(), sim(&mut s).editing_signal), ("V(/out) * 2".to_owned(), Some(0)));
    sim(&mut s).signal_input = rune::TextEdit::new("V(/out) * 3");
    s.simulator_add_user_signal();
    assert_eq!((signals(&mut s), sim(&mut s).editing_signal), (vec!["V(/out) * 3".to_owned()], None), "the row is replaced, not added");
    assert!(sim(&mut s).chosen.contains(&"V(/out) * 3".to_owned()) && !sim(&mut s).chosen.contains(&"V(/out) * 2".to_owned()));
    s.simulator_edit_user_signal(0);
    sim(&mut s).signal_input = rune::TextEdit::new("  ");
    s.simulator_add_user_signal();
    assert!(signals(&mut s).is_empty(), "an empty text takes the signal away, as the grid of KiCad drops an empty row");
    assert!(!sim(&mut s).syntax_help);
    s.simulator_toggle_syntax_help();
    assert!(sim(&mut s).syntax_help);
    let functions = crate::simulator::view::SPICE_FUNCTIONS;
    assert_eq!((functions.len(), functions[0], functions[32]), (33, "sqrt(x)", "limit(nom, avar)"));
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn the_user_signals_are_written_into_the_workbook_and_come_back_with_open_workbook() {
    let Some((directory, mut s)) = schematic_copy("usersignal-file") else { return crate::test_skip::skipped() };
    s.open_simulator();
    for expression in ["V(/out) * 2", "abs(V(/out))"] {
        sim(&mut s).signal_input = rune::TextEdit::new(expression);
        s.simulator_add_user_signal();
    }
    s.simulator_remove_user_signal(1);
    sim(&mut s).signal_input = rune::TextEdit::new("sqrt(V(/out))");
    s.simulator_add_user_signal();
    s.simulator_save_workbook();
    let saved = std::fs::read_to_string(directory.join("sallen_key.wbk")).unwrap();
    let at = saved.find("\"user_defined_signals\"").expect("the workbook holds the signals");
    let list = &saved[at..at + saved[at..].find(']').unwrap()];
    assert!(list.contains("V(/out) * 2") && list.contains("sqrt(V(/out))") && !list.contains("abs("), "{list}");
    sim(&mut s).user_signals.clear();
    s.simulator_open_workbook();
    assert_eq!(sim(&mut s).user_signals, ["V(/out) * 2", "sqrt(V(/out))"]);
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn the_plot_fills_while_the_run_goes_and_the_end_of_the_run_gives_the_final_traces() {
    let Some((directory, mut s)) = demo_copy("live") else { return crate::test_skip::skipped() };
    s.open_simulator();
    s.simulator_run();
    assert!(!s.simulator.as_ref().unwrap().chosen.is_empty());
    sim(&mut s).command = rune::TextEdit::new(".tran 50n 20m");
    s.simulator_start();
    let mut tx = rune::Tx::default();
    let mut shown: Vec<usize> = Vec::new();
    while s.simulator.as_ref().unwrap().running.is_some() {
        s.take_simulation(&mut tx);
        let simulator = s.simulator.as_ref().unwrap();
        if let (Some(_), Some(run)) = (&simulator.running, &simulator.run) {
            shown.push(run.traces.first().map_or(0, |trace| trace.x.len()));
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    let simulator = s.simulator.as_ref().unwrap();
    assert!(simulator.error.is_none(), "{:?}", simulator.error);
    let last = simulator.run.as_ref().unwrap().traces.first().map_or(0, |trace| trace.x.len());
    assert!(last > 100_000, "the run is long: {last}");
    let growing: Vec<usize> = shown.iter().copied().filter(|points| *points > 0 && *points < last).collect();
    assert!(growing.len() >= 2 && growing.windows(2).all(|pair| pair[0] <= pair[1]), "the plot shows the partial run while it goes: {shown:?} then {last}");
    let _ = std::fs::remove_dir_all(&directory);
}
