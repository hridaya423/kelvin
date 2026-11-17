// Port of KiCad 10.0.8 qa/tools/pns/qa_pns_regressions_main.cpp.

mod pns_log_file;
mod pns_log_player;

use std::path::PathBuf;
use std::process::ExitCode;
use std::{env, fs};

use kelvin_engine::router::pns_kicad_iface::{BoardRules, KicadIface};

use pns_log_file::PnsLogFile;

fn replay_and_compare(log: &PnsLogFile) -> Result<(), String> {
    let rules = BoardRules::new(&log.board, Some(&log.project), None);
    let iface = KicadIface::new(&log.board, &rules, Some(&log.project), true).map_err(|e| e.to_string())?;
    let mut router = pns_log_player::replay_log(log, &iface);
    pns_log_player::compare_results(&mut router, log)
}

fn run_test(path: &PathBuf) -> Result<(), String> {
    let mut log = PnsLogFile::load(path)?;
    let result = replay_and_compare(&log);

    if result.is_err() && log.reinterpret_legacy_events() {
        println!("  diagnostic replay with the events read as the older single-uuid format:");
        match replay_and_compare(&log) {
            Ok(()) => println!("  diagnostic replay: PASS"),
            Err(difference) => println!("  diagnostic replay: FAIL: {difference}"),
        }
    }

    result
}

pub fn regressions() -> ExitCode {
    let root = PathBuf::from(env::var("KELVIN_REF").expect("KELVIN_REF is set in .cargo/config.toml"))
        .join("kicad/qa/data/pcbnew/pns_regressions");
    let list = root.join("tests.lst");
    let Ok(text) = fs::read_to_string(&list) else {
        eprintln!("Failed to load test list from '{}'.", list.display());
        return ExitCode::FAILURE;
    };

    let mut lines = text.lines();
    let mut names: Vec<&str> = lines.next().into_iter().collect();
    names.extend(lines.filter(|l| !l.is_empty()));
    println!("Loaded {} test cases from '{}'.", names.len(), list.display());

    let mut passed = 0;
    for name in &names {
        println!("{name}:");
        match run_test(&root.join(name).join("pns")) {
            Ok(()) => {
                passed += 1;
                println!("{name}: PASS");
            }
            Err(difference) => println!("{name}: FAIL: {difference}"),
        }
    }

    println!("SUMMARY: {passed}/{} tests cases PASSED", names.len());
    if passed == names.len() { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}
