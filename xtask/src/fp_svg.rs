use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::fs;

use crate::fab_export::{compare_file, files_under, oracle_root, TIMEOUT};
use crate::oracle_run::{child_process_line, oracle_for};

const LIBRARIES: &[&str] = &["Resistor_SMD", "Package_TO_SOT_SMD", "MountingHole", "RF_Antenna", "Button_Switch_SMD", "TestPoint", "Connector_JST"];

struct Case {
    name: &'static str,
    args: &'static [&'static str],
}

const CASES: &[Case] = &[
    Case { name: "default", args: &[] },
    Case { name: "sketch-pads", args: &["--sp", "--layers", "F.Cu,F.Fab,F.SilkS"] },
    Case { name: "bw-hide-dnp", args: &["--black-and-white", "--hdnp", "--layers", "F.Cu,B.Cu,F.Fab,B.Fab,F.CrtYd"] },
];

fn private_library(name: &str) -> PathBuf {
    let source = crate::kicad_cli::install()
        .join("share/kicad/footprints")
        .join(format!("{name}.pretty"));
    let copy = oracle_root().parent().expect("the oracle directory has a parent").join("fp-svg-src").join(format!("{name}.pretty"));
    if !copy.exists() {
        fs::create_dir_all(&copy).expect("create the library copy");
        for entry in fs::read_dir(&source).expect("read the installed library").flatten() {
            fs::copy(entry.path(), copy.join(entry.file_name())).expect("copy a footprint");
        }
    }
    copy
}

fn arguments(case: &Case, library: &Path, out: &Path) -> Vec<String> {
    let mut argv: Vec<String> = ["fp", "export", "svg"].iter().map(|s| s.to_string()).collect();
    argv.extend(case.args.iter().map(|s| s.to_string()));
    argv.extend(["-o".to_string(), out.to_string_lossy().into_owned(), library.to_string_lossy().into_owned()]);
    argv
}

fn run_oracle(library: &Path, name: &str, case: &Case) -> Result<PathBuf, String> {
    let out = oracle_root().join("fp-svg").join(name).join(case.name);
    let mut command = crate::kicad_cli::command();
    command.args(arguments(case, library, &out));
    oracle_with(name, case, &mut command)
}

fn oracle_with(name: &str, case: &Case, command: &mut Command) -> Result<PathBuf, String> {
    oracle_for(&format!("{name} {}", case.name), &oracle_root().join("fp-svg").join(name).join(case.name), command, TIMEOUT, false)
}

pub fn compare(args: &[&str]) -> ExitCode {
    let (mut equal, mut different, mut kicad_failed) = (0, 0, 0);
    let kelvin_root = oracle_root().parent().expect("the oracle directory has a parent").join("fp-svg-kelvin");
    for name in LIBRARIES.iter().filter(|name| args.first().is_none_or(|filter| name.contains(filter))) {
        let library = private_library(name);
        for case in CASES {
            let expected = match run_oracle(&library, name, case) {
                Ok(expected) => expected,
                Err(reason) => {
                    kicad_failed += 1;
                    println!("KICAD-FAILED {reason}");
                    continue;
                }
            };
            let actual = kelvin_root.join(name).join(case.name);
            let _ = fs::remove_dir_all(&actual);
            fs::create_dir_all(&actual).expect("create kelvin output directory");
            let mut argv = vec!["kicad-cli".to_string()];
            argv.extend(arguments(case, &library, &actual));
            if let Ok(outcome) = std::panic::catch_unwind(|| kelvin_cli::cli::execute(&argv)) {
                if outcome.code != 0 {
                    println!("DIFF {name} {}: kelvin exit {}", case.name, outcome.code);
                }
            } else {
                println!("DIFF {name} {}: kelvin panicked", case.name);
            }
            let (mut left, mut right) = (BTreeSet::new(), BTreeSet::new());
            files_under(&expected, &expected, &mut left);
            files_under(&actual, &actual, &mut right);
            left.remove(".done");
            let paths = [&library, &expected, &actual];
            let mut case_different = 0;
            for file in left.union(&right) {
                let problem = match (left.contains(file), right.contains(file)) {
                    (true, false) => Some(format!("{file}: missing in kelvin output")),
                    (false, true) => Some(format!("{file}: only in kelvin output")),
                    _ => compare_file(file, &fs::read(expected.join(file)).unwrap_or_default(), &fs::read(actual.join(file)).unwrap_or_default(), &paths),
                };
                match problem {
                    Some(problem) => {
                        case_different += 1;
                        println!("DIFF {name} {}: {problem}", case.name);
                    }
                    None => equal += 1,
                }
            }
            different += case_different;
            if case_different == 0 {
                println!("ok   {name} {} ({} files)", case.name, left.len());
            }
        }
    }
    println!("\nfp-svg: equal files {equal}, different files {different}, kicad failed {kicad_failed}");
    println!("{}", child_process_line());
    if different == 0 && kicad_failed == 0 { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}

#[cfg(test)]
mod end_tests {
    use super::*;
    use crate::oracle_run::fakes;

    #[test]
    fn the_footprint_svg_gate_fails_when_the_oracle_run_ends_early() {
        let name = format!("end-test-{}", std::process::id());
        let case = &CASES[0];
        let error = oracle_with(&name, case, &mut fakes::exits_with(3)).expect_err("exit code 3 fails the case");
        assert!(error.contains("ended with exit code 3"), "{error}");
        let error = oracle_with(&name, case, &mut fakes::exits_with(0)).expect_err("the recorded failure is not run again");
        assert!(error.contains("ended early before"), "{error}");
        fs::remove_file(oracle_root().join("fp-svg").join(&name).join(case.name).join(".failed")).expect("delete the record");
        let error = oracle_with(&name, case, &mut fakes::exits_with(0)).expect_err("exit code 0 without a file fails");
        assert!(error.contains("wrote no file"), "{error}");
        let _ = fs::remove_dir_all(oracle_root().join("fp-svg").join(&name));
    }
}
