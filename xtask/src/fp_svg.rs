use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::{env, fs};

use crate::fab_export::{compare_file, files_under, oracle_root, run};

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

/// The library as a private copy under `D:/kelvin`, so that `kicad-cli` never opens the installed one.
fn private_library(name: &str) -> PathBuf {
    let source = PathBuf::from(env::var("KICAD_CLI").expect("KICAD_CLI is set in .cargo/config.toml"))
        .parent()
        .and_then(Path::parent)
        .expect("kicad-cli is in <install>/bin")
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

fn run_oracle(library: &Path, name: &str, case: &Case) -> PathBuf {
    let out = oracle_root().join("fp-svg").join(name).join(case.name);
    if out.join(".done").exists() {
        return out;
    }
    let _ = fs::remove_dir_all(&out);
    fs::create_dir_all(&out).expect("create oracle directory");
    let cli = env::var("KICAD_CLI").expect("KICAD_CLI is set in .cargo/config.toml");
    let mut command = Command::new(cli);
    command.args(arguments(case, library, &out)).stdout(Stdio::null()).stderr(Stdio::null()).stdin(Stdio::null());
    let code = run(&mut command).map_or("timeout".to_string(), |c| c.to_string());
    fs::write(out.join(".done"), format!("{code}\n")).expect("mark oracle run done");
    println!("oracle {name} {}: exit {code}", case.name);
    out
}

/// `cargo xtask fp-svg-compare [library]`: `fp export svg` against `kicad-cli` on copies of installed libraries.
pub fn compare(args: &[&str]) -> ExitCode {
    let (mut equal, mut different) = (0, 0);
    let kelvin_root = oracle_root().parent().expect("the oracle directory has a parent").join("fp-svg-kelvin");
    for name in LIBRARIES.iter().filter(|name| args.first().is_none_or(|filter| name.contains(filter))) {
        let library = private_library(name);
        for case in CASES {
            let expected = run_oracle(&library, name, case);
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
    println!("\nfp-svg: equal files {equal}, different files {different}");
    if different == 0 { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}
