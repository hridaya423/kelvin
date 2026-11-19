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

/// A private copy of the demo project pic_programmer, whose DRC and ERC report library warnings.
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

/// The window's cancel stops the DRC at its next phase and the ERC at its next test; a run with a reporter gives the
/// lists that the queries give, for each severity filter.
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
    let erc = run_erc(&erc_input(&engine).unwrap(), None, |netlist, settings, markers| ErcMarkers::new(netlist, settings, markers, Units::Mm)).unwrap();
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
    let partial = run_erc(&erc_input(&engine).unwrap(), Some(&cancelled), |_, _, markers| markers.len()).unwrap();
    let whole = run_erc(&erc_input(&engine).unwrap(), None, |_, _, markers| markers.len()).unwrap();
    assert!(partial < whole, "{partial} markers after the cancel, {whole} without it");
    let _ = fs::remove_dir_all(&dir);
}
