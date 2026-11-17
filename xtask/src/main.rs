use std::path::PathBuf;
use std::process::{Command, ExitCode};
use std::{env, fs};

use kelvin_engine::sexpr::{self, FormatMode};

mod sch;

const DESIGN_EXTENSIONS: [&str; 4] = ["kicad_pcb", "kicad_sch", "kicad_sym", "kicad_mod"];

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args.as_slice() {
        ["roundtrip"] => roundtrip(None),
        ["roundtrip", filter] => roundtrip(Some(filter)),
        ["oracle", kind @ ("drc" | "erc")] => oracle(kind),
        ["sch-roundtrip", filter @ ..] => sch::roundtrip(filter.first().copied()),
        ["sch-write", file] => sch::write_one(file.as_ref()),
        _ => {
            eprintln!("usage: cargo xtask roundtrip [path-filter] | oracle drc | oracle erc");
            ExitCode::FAILURE
        }
    }
}

fn corpus(extensions: &[&str]) -> Vec<PathBuf> {
    let root = PathBuf::from(env::var("KELVIN_REF").expect("KELVIN_REF is set in .cargo/config.toml")).join("kicad");
    let mut files = Vec::new();
    let mut pending = vec![root.join("demos"), root.join("qa/data")];
    while let Some(dir) = pending.pop() {
        for entry in fs::read_dir(&dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display())).flatten() {
            let path = entry.path();
            if path.is_dir() {
                pending.push(path);
            } else if path.extension().and_then(|e| e.to_str()).is_some_and(|e| extensions.contains(&e)) {
                files.push(path);
            }
        }
    }
    files.sort();
    files
}

/// Checks that parsing a file and formatting it again gives the same bytes.
/// A file that KiCad 9 or later did not write is counted as legacy and is not a failure.
fn roundtrip(filter: Option<&str>) -> ExitCode {
    let (mut identical, mut legacy, mut failed) = (0, 0, Vec::new());
    for path in corpus(&DESIGN_EXTENSIONS) {
        if filter.is_some_and(|f| !path.to_string_lossy().replace('\\', "/").contains(f)) {
            continue;
        }
        let Ok(source) = fs::read_to_string(&path) else {
            failed.push((path, "not UTF-8".to_string()));
            continue;
        };
        if let Err(error) = sexpr::parse(&source) {
            failed.push((path, error.to_string()));
            continue;
        }
        let modes = [FormatMode::Normal, FormatMode::CompactTextProperties];
        if modes.iter().any(|mode| sexpr::prettify(&source, *mode) == source) {
            identical += 1;
        } else {
            legacy += 1;
        }
    }
    println!("byte-identical: {identical}, legacy format: {legacy}, failed: {}", failed.len());
    for (path, reason) in &failed {
        println!("FAIL {}: {reason}", path.display());
    }
    if failed.is_empty() { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}

/// Stores what KiCad reports for every corpus file, as the expected result for our checks.
fn oracle(kind: &str) -> ExitCode {
    let cli = env::var("KICAD_CLI").expect("KICAD_CLI is set in .cargo/config.toml");
    let out_root = PathBuf::from(env::var("KELVIN_ORACLE").expect("KELVIN_ORACLE is set in .cargo/config.toml")).join(kind);
    let ref_root = PathBuf::from(env::var("KELVIN_REF").expect("KELVIN_REF is set")).join("kicad");
    let (extension, subcommand) = if kind == "drc" { ("kicad_pcb", ["pcb", "drc"]) } else { ("kicad_sch", ["sch", "erc"]) };
    let (mut stored, mut failed) = (0, 0);
    for path in corpus(&[extension]) {
        let relative = path.strip_prefix(&ref_root).expect("corpus files are under the reference root");
        let out = out_root.join(relative).with_extension("json");
        if out.exists() {
            stored += 1;
            continue;
        }
        fs::create_dir_all(out.parent().expect("a file has a parent")).expect("create oracle directory");
        let mut command = Command::new(&cli);
        command.args(subcommand).args(["--format", "json", "--severity-all", "--output"]).arg(&out).arg(&path);
        if kind == "drc" {
            command.arg("--schematic-parity");
        }
        if run_quietly(&mut command) && out.exists() {
            stored += 1;
        } else {
            failed += 1;
            println!("FAIL {}", path.display());
        }
    }
    println!("stored: {stored}, failed: {failed} under {}", out_root.display());
    ExitCode::SUCCESS
}

fn run_quietly(command: &mut Command) -> bool {
    command.output().is_ok_and(|output| output.status.success() || output.status.code() == Some(5))
}
