use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use super::*;
use crate::jobs::{Job, PcbDrc, RcFormat};

fn copy_dir(source: &Path, target: &Path) {
    fs::create_dir_all(target).unwrap();
    for entry in fs::read_dir(source).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            copy_dir(&path, &target.join(entry.file_name()));
        } else {
            fs::copy(&path, target.join(entry.file_name())).unwrap();
        }
    }
}

fn open(name: &str) -> (Engine, PathBuf) {
    let source = PathBuf::from(std::env::var("KELVIN_REF").expect("KELVIN_REF is set in .cargo/config.toml")).join("kicad/demos/pic_programmer");
    let dir = std::env::temp_dir().join(format!("kelvin-checks-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    copy_dir(&source, &dir);
    (Engine::open(&dir.join("pic_programmer.kicad_pro")).unwrap(), dir)
}

fn apply(engine: &mut Engine, command: &str, args: Value) {
    engine.apply_batch(&[Call { command: command.to_string(), args }]).unwrap_or_else(|error| panic!("{command}: {error:?}"));
}

fn without_date(text: &str) -> String {
    text.lines().filter(|line| !line.contains("\"date\"") && !line.contains("Created on")).collect::<Vec<_>>().join("\n")
}

fn first_marker(markers: &Value) -> &Value {
    &markers["pages"][0]["markers"][0]
}

#[test]
fn drc_report_equals_the_job_report() {
    let (engine, dir) = open("drc-report");
    let report = engine.query("drc.report", &json!({ "format": "json", "severities": ["error", "warning", "exclusion"] })).unwrap();
    let mut job = PcbDrc::default();
    job.rc.filename = dir.join("pic_programmer.kicad_pcb").to_string_lossy().into_owned();
    job.rc.format = RcFormat::Json;
    job.rc.severity = crate::jobs::RPT_SEVERITY_ERROR | crate::jobs::RPT_SEVERITY_WARNING | crate::jobs::RPT_SEVERITY_EXCLUSION;
    job.parity = false;
    job.base.output_path = dir.join("job.json").to_string_lossy().into_owned();
    crate::pcb::drc::job::run(&Job::PcbDrc(job)).expect("the DRC job runs");
    let written = fs::read_to_string(dir.join("job.json")).unwrap();
    assert_eq!(without_date(report["text"].as_str().unwrap()), without_date(&written));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn drc_exclusion_with_comment_undoes_and_saves() {
    let (mut engine, dir) = open("drc-exclude");
    let all = json!({ "severities": ["error", "warning", "exclusion"] });
    let before = engine.query("drc.markers", &all).unwrap();
    let marker = first_marker(&before).clone();
    assert!(marker["text"].as_str().unwrap().starts_with("Warning: "), "{marker}");
    assert!(before["pages"][0]["title"].as_str().unwrap().starts_with("Violations ("));
    let key = marker["key"].as_str().unwrap().to_string();

    apply(&mut engine, "drc.exclude", json!({ "marker": key, "comment": "checked by hand" }));
    let after = engine.query("drc.markers", &all).unwrap();
    let excluded = after["pages"][0]["markers"].as_array().unwrap().iter().find(|m| m["key"] == key.as_str()).unwrap().clone();
    assert_eq!(excluded["severity"], "exclusion");
    assert!(excluded["text"].as_str().unwrap().starts_with("Excluded warning: "));
    assert_eq!(excluded["comment"], "checked by hand");
    assert_eq!(after["exclusions"], json!(before["exclusions"].as_u64().unwrap() + 1));
    assert_eq!(after["warnings"], json!(before["warnings"].as_u64().unwrap() - 1));
    let shown = engine.query("drc.markers", &json!({})).unwrap();
    assert!(shown["pages"][0]["markers"].as_array().unwrap().iter().all(|m| m["key"] != key.as_str()));

    engine.undo();
    assert_eq!(engine.query("drc.markers", &all).unwrap(), before);
    engine.redo();
    engine.save().unwrap();
    let project: Value = serde_json::from_str(&fs::read_to_string(dir.join("pic_programmer.kicad_pro")).unwrap()).unwrap();
    assert_eq!(project["board"]["design_settings"]["drc_exclusions"], json!([[key, "checked by hand"]]));

    let reopened = Engine::open(&dir.join("pic_programmer.kicad_pro")).unwrap();
    assert_eq!(reopened.query("drc.markers", &all).unwrap(), after);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn drc_ignored_test_leaves_the_lists() {
    let (mut engine, dir) = open("drc-ignore");
    let before = engine.query("drc.markers", &json!({})).unwrap();
    let ignored = before["ignored"]["tests"].as_array().unwrap().len();
    apply(&mut engine, "drc.set_severity", json!({ "code": "lib_footprint_issues", "severity": "ignore" }));
    let after = engine.query("drc.markers", &json!({ "severities": ["error", "warning", "exclusion"] })).unwrap();
    assert!(after["pages"][0]["markers"].as_array().unwrap().iter().all(|m| !m["key"].as_str().unwrap().starts_with("lib_footprint_issues|")));
    let tests = after["ignored"]["tests"].as_array().unwrap();
    assert_eq!(tests.len(), ignored + 1);
    assert!(tests.iter().any(|t| t["code"] == "lib_footprint_issues" && t["text"].as_str().unwrap().starts_with(" \u{2022} ")));
    assert_eq!(after["ignored"]["title"], format!("Ignored Tests ({})", ignored + 1));
    engine.save().unwrap();
    let project: Value = serde_json::from_str(&fs::read_to_string(dir.join("pic_programmer.kicad_pro")).unwrap()).unwrap();
    assert_eq!(project["board"]["design_settings"]["rule_severities"]["lib_footprint_issues"], "ignore");
    let refused = engine.apply_batch(&[Call { command: "drc.set_severity".to_string(), args: json!({ "code": "no_such_test", "severity": "error" }) }]);
    assert!(refused.is_err());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn erc_markers_report_and_exclusion() {
    let (mut engine, dir) = open("erc");
    let all = json!({ "severities": ["error", "warning", "exclusion"] });
    let report = engine.query("erc.report", &json!({ "format": "json", "severities": ["error", "warning", "exclusion"] })).unwrap();
    let file = dir.join("pic_programmer.kicad_sch");
    let severities = crate::jobs::RPT_SEVERITY_ERROR | crate::jobs::RPT_SEVERITY_WARNING | crate::jobs::RPT_SEVERITY_EXCLUSION;
    let written = crate::sch::erc::json_report_file(&file, severities, crate::sch::erc::describe::Units::Mm).unwrap();
    assert_eq!(without_date(report["text"].as_str().unwrap()), without_date(&written));

    let before = engine.query("erc.markers", &all).unwrap();
    let marker = first_marker(&before).clone();
    let key = marker["key"].as_str().unwrap().to_string();
    assert!(!marker["items"].as_array().unwrap().is_empty());
    apply(&mut engine, "erc.exclude", json!({ "marker": key, "comment": "known" }));
    let after = engine.query("erc.markers", &all).unwrap();
    let excluded = after["pages"][0]["markers"].as_array().unwrap().iter().find(|m| m["key"] == key.as_str()).unwrap().clone();
    assert_eq!(excluded["severity"], "exclusion");
    assert_eq!(excluded["comment"], "known");
    assert_eq!(after["exclusions"], json!(before["exclusions"].as_u64().unwrap() + 1));
    apply(&mut engine, "erc.include", json!({ "marker": key }));
    assert_eq!(engine.query("erc.markers", &all).unwrap(), before);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn reporter_cancels_and_filters_after_the_run() {
    use super::checks::{DrcInput, erc_input, run_erc};
    use crate::jobs::{RPT_SEVERITY_ERROR, RPT_SEVERITY_EXCLUSION, RPT_SEVERITY_WARNING};
    use crate::libeval::units::EdaUnits;
    use crate::pcb::drc::marker_list::DrcMarkers;
    use crate::pcb::drc::provider::RunOptions;
    use crate::progress_reporter::ProgressReporter;
    use crate::sch::erc::describe::Units;
    use crate::sch::erc::marker_list::ErcMarkers;

    let (engine, dir) = open("progress");
    let options = RunOptions { units: EdaUnits::Mm, report_all_track_errors: false, test_footprints: false };
    let cancelled = ProgressReporter::new(crate::pcb::drc::run::phase_count());
    cancelled.cancel();
    let found = DrcInput::new(&engine).unwrap().run(options, Some(&cancelled), |_, _, violations, _| violations.len());
    assert_eq!((found, cancelled.message()), (0, "Gathering copper items...".to_string()));

    let reporter = ProgressReporter::new(crate::pcb::drc::run::phase_count());
    let markers = DrcInput::new(&engine).unwrap().run(options, Some(&reporter), |context, checker, violations, parity| DrcMarkers::new(context, checker, violations, parity));
    assert_eq!(reporter.message(), "Checking text mirroring...");
    let erc = run_erc(&erc_input(&engine).unwrap(), None, false, |netlist, settings, markers| ErcMarkers::new(netlist, settings, markers, Units::Mm)).unwrap();
    for names in [vec!["error"], vec!["warning"], vec!["error", "warning"], vec!["warning", "exclusion"], vec!["error", "warning", "exclusion"]] {
        let args = json!({ "severities": names });
        let bits = names.iter().fold(0, |bits, name| {
            bits | match *name {
                "error" => RPT_SEVERITY_ERROR,
                "warning" => RPT_SEVERITY_WARNING,
                _ => RPT_SEVERITY_EXCLUSION,
            }
        });
        let query = engine.query("drc.markers", &args).unwrap();
        let lists = markers.lists(bits);
        assert_eq!(query["pages"][0]["title"], lists.violations.title.as_str());
        assert_eq!(query["pages"][0]["markers"].as_array().unwrap().len(), lists.violations.markers.len());
        assert_eq!(query["pages"][1]["title"], lists.unconnected.title.as_str());
        assert_eq!(engine.query("erc.markers", &args).unwrap()["pages"][0]["title"], erc.lists(bits).violations.title.as_str());
    }

    let cancelled = ProgressReporter::new(0);
    cancelled.cancel();
    let partial = run_erc(&erc_input(&engine).unwrap(), Some(&cancelled), false, |_, _, markers| markers.len()).unwrap();
    let whole = run_erc(&erc_input(&engine).unwrap(), None, false, |_, _, markers| markers.len()).unwrap();
    assert!(partial < whole, "{partial} markers after the cancel, {whole} without it");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_rule_matches_the_items_of_its_constraint_that_its_condition_accepts() {
    let (engine, dir) = open("rule-matches");
    let board = engine.design().pcb();
    let gnd = board.nets.iter().position(|name| name == "GND").expect("pic_programmer has a GND net") as i32;
    let tracks = board.tracks.iter().filter(|track| match track {
        crate::pcb::track::BoardTrack::Track(track) => track.net == gnd,
        crate::pcb::track::BoardTrack::Via(via) => via.net == gnd,
    });
    let pads = board.footprints.iter().flat_map(|footprint| &footprint.pads).filter(|pad| pad.net == gnd);
    let routing = tracks.count() + pads.count();
    let rules = |constraint: &str| format!("(version 1)\n(rule \"gnd\"\n    (constraint {constraint})\n    (condition \"A.NetName == 'GND'\"))\n");
    let matches = |text: String, index: i64| engine.query("drc_rules.matches", &json!({ "text": text, "index": index }));
    let found = matches(rules("track_width (min 0.2mm)"), 0).unwrap();
    assert_eq!((found["rule"].clone(), found["count"].as_u64()), (json!("gnd"), Some(routing as u64)));
    assert_eq!(found["items"].as_array().unwrap().len(), routing);
    let vias = board.tracks.iter().filter(|track| matches!(track, crate::pcb::track::BoardTrack::Via(via) if via.net == gnd)).count();
    let pad_holes = board.footprints.iter().flat_map(|footprint| &footprint.pads).filter(|pad| pad.net == gnd && pad.padstack.drill.size.x > 0).count();
    let holes = matches(rules("hole_size (min 0.2mm)"), 0).unwrap();
    assert_eq!(holes["count"].as_u64(), Some((vias + pad_holes) as u64));
    assert!(matches(rules("track_width (min 0.2mm)"), 1).is_err());
    assert!(matches("(version 1)\n(rule \"broken\" (condition \"A.NetName ==\") (constraint track_width (min 1mm)))".to_string(), 0).is_err());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_cancel_during_the_clearance_provider_stops_it_and_the_run_before_the_next_phase() {
    use std::sync::atomic::{AtomicBool, Ordering};

    use super::checks::DrcInput;
    use crate::libeval::units::EdaUnits;
    use crate::pcb::drc::provider::RunOptions;
    use crate::progress_reporter::ProgressReporter;

    const CLEARANCES: &str = "Checking track & via clearances...";
    let (engine, dir) = open("progress-inside");
    let options = RunOptions { units: EdaUnits::Mm, report_all_track_errors: false, test_footprints: false };
    let reporter = ProgressReporter::new(crate::pcb::drc::run::phase_count());
    let done = AtomicBool::new(false);
    let found = std::thread::scope(|scope| {
        scope.spawn(|| {
            while reporter.message() != CLEARANCES && !done.load(Ordering::Relaxed) {
                std::thread::sleep(std::time::Duration::from_millis(1));
            }
            reporter.cancel();
        });
        let found = DrcInput::new(&engine).unwrap().run(options, Some(&reporter), |_, _, violations, _| violations.len());
        done.store(true, Ordering::Relaxed);
        found
    });
    let whole = DrcInput::new(&engine).unwrap().run(options, None, |_, _, violations, _| violations.len());
    assert_eq!(reporter.message(), CLEARANCES, "the run ends inside the provider that was running at the cancel");
    assert!(found < whole, "{found} violations after the cancel, {whole} without it");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn the_zone_refill_of_a_drc_run_reports_its_phases_and_a_cancelled_refill_leaves_the_board_unfilled() {
    use super::checks::DrcInput;
    use crate::pcb::zone_fill::REFILL_PHASES;
    use crate::progress_reporter::ProgressReporter;

    let (engine, dir) = open("refill-progress");
    let fills = |board: &crate::pcb::board::Board| board.zones.iter().map(|zone| zone.fills.len()).sum::<usize>();

    let cancelled = ProgressReporter::new(REFILL_PHASES);
    cancelled.cancel();
    let mut input = DrcInput::new(&engine).unwrap();
    let stored = fills(&input.board);
    assert!(stored > 0);
    assert!(input.refill_zones(&cancelled).is_none());
    assert_eq!(fills(&input.board), stored);
    assert_eq!(cancelled.message(), "Building zone fills...");

    let reporter = ProgressReporter::new(REFILL_PHASES);
    let filled = DrcInput::new(&engine).unwrap().refill_zones(&reporter).expect("an uncancelled refill returns the filled board");
    assert!(fills(&filled.0) > 0);
    assert_eq!(reporter.fraction(), Some(0.75));
    assert_eq!(reporter.message(), "Refilling overlapping zones...");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn the_check_input_shares_the_board_and_keeps_it_as_it_was() {
    let (mut engine, dir) = open("input-shares-the-board");
    let shown = |engine: &Engine| engine.design().board.as_ref().unwrap().1.clone();
    let input = crate::core::checks::DrcInput::new(&engine).unwrap();
    assert!(std::sync::Arc::ptr_eq(&input.board, &shown(&engine)), "taking the input copies no board");
    let footprint = input.board.footprints[0].uuid.to_string();
    let before = input.board.footprints[0].pos;
    engine.apply_batch(&[Call { command: "item.move".into(), args: serde_json::json!({ "ids": [footprint], "dx": 1_270_000 }) }]).unwrap();
    assert_eq!(input.board.footprints[0].pos, before);
    assert_ne!(shown(&engine).footprints[0].pos, before);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn kux_a_check_input_never_reaches_the_engine_board_and_edits_never_reach_the_input() {
    use super::checks::DrcInput;
    use crate::libeval::units::EdaUnits;
    use crate::pcb::drc::provider::RunOptions;
    use crate::progress_reporter::ProgressReporter;

    let (mut engine, dir) = open("kux-cow");
    let shown = |engine: &Engine| engine.design().board.as_ref().unwrap().1.clone();
    let options = RunOptions { units: EdaUnits::Mm, report_all_track_errors: false, test_footprints: false };
    let ids: Vec<_> = shown(&engine).footprints.iter().map(|footprint| footprint.uuid).collect();
    let before = format!("{:?}", *shown(&engine));
    let address = std::sync::Arc::as_ptr(&shown(&engine));

    let mut input = DrcInput::new(&engine).unwrap();
    input.refill_zones(&ProgressReporter::new(crate::pcb::zone_fill::REFILL_PHASES)).expect("filled");
    DrcInput::new(&engine).unwrap().footprint_move_conflicts(&ids, crate::geom::V2::new(1_000_000, 0));
    DrcInput::new(&engine).unwrap().report(options, 0xFF, true, None);
    DrcInput::new(&engine).unwrap().item_texts(EdaUnits::Mm, &ids);
    assert_eq!(std::sync::Arc::as_ptr(&shown(&engine)), address);
    assert!(before == format!("{:?}", *shown(&engine)), "a check changed the engine board");

    let shared = DrcInput::new(&engine).unwrap();
    let copied = DrcInput::with_board(&engine, (*shown(&engine)).clone()).unwrap();
    let running = DrcInput::new(&engine).unwrap();
    let other = DrcInput::new(&engine).unwrap();
    let during = std::thread::scope(|scope| {
        let run = scope.spawn(move || running.report(options, 0xFF, true, None));
        for k in 0..20 {
            apply(&mut engine, "item.move", json!({ "ids": [ids[k % ids.len()].to_string()], "dx": 1_270_000 }));
        }
        apply(&mut engine, "item.delete", json!({ "ids": [ids[0].to_string()] }));
        run.join().unwrap()
    });
    engine.undo().unwrap();
    engine.redo().unwrap();
    assert_ne!(before, format!("{:?}", *shown(&engine)));
    let expected = without_date(&copied.report(options, 0xFF, true, None));
    assert_eq!(without_date(&shared.report(options, 0xFF, true, None)), expected);
    assert_eq!(without_date(&during), expected);
    assert_eq!(without_date(&other.report(options, 0xFF, true, None)), expected);
    assert_ne!(without_date(&DrcInput::new(&engine).unwrap().report(options, 0xFF, true, None)), expected, "a new input sees the edits");
    let _ = fs::remove_dir_all(dir);
}
