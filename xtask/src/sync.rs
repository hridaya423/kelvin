use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;
use std::{env, fs};

use kelvin_engine::core::{Call, DocId, Engine};
use serde_json::{Value, json};

fn reports(dir: &Path, found: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            reports(&path, found);
        } else if path.extension().is_some_and(|e| e == "json") {
            found.push(path);
        }
    }
}

enum Outcome {
    NoOp,
    Changed(String),
    Failed(String),
}

/// `board.update_from_schematic` with the dialog's defaults on the project of `board`, which the engine only reads.
fn no_op(board: &Path) -> Outcome {
    let mut engine = match Engine::open(board) {
        Ok(engine) => engine,
        Err(error) => return Outcome::Failed(format!("does not open: {error}")),
    };
    if engine.design().schematic.is_none() {
        return Outcome::Failed("the schematic does not load".to_string());
    }
    let before = engine.design().render(DocId::Board);
    let call = Call { command: "board.update_from_schematic".to_string(), args: json!({}) };
    let applied = match engine.apply_batch(&[call]) {
        Ok(applied) => applied,
        Err(error) => return Outcome::Failed(format!("the update fails: {error:?}")),
    };
    let actions: Vec<String> = applied.output[0]["report"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|row| row["severity"] == "action")
        .map(|row| row["message"].as_str().unwrap_or_default().to_string())
        .collect();
    let after = engine.design().render(DocId::Board);
    if applied.diff.is_empty() && after == before {
        return Outcome::NoOp;
    }
    let first_line = before.lines().zip(after.lines()).position(|(a, b)| a != b).map_or(0, |line| line + 1);
    Outcome::Changed(format!(
        "{} added, {} removed, {} modified; {} action rows, first {:?}; first different line {first_line}",
        applied.diff.added.len(),
        applied.diff.removed.len(),
        applied.diff.modified.len(),
        actions.len(),
        actions.first()
    ))
}

/// The no-op part of `docs/briefs/sync.md`'s gate: every corpus project with a schematic and a board, whose report
/// from `kicad-cli pcb drc --schematic-parity` (the store under `KELVIN_ORACLE/drc`) holds no parity violation, must
/// come out of Update PCB from Schematic unchanged.
pub fn compare(args: &[&str]) -> ExitCode {
    let filter = args.first().copied();
    let ref_root = PathBuf::from(env::var("KELVIN_REF").expect("KELVIN_REF is set in .cargo/config.toml")).join("kicad");
    let store = PathBuf::from(env::var("KELVIN_ORACLE").expect("KELVIN_ORACLE is set in .cargo/config.toml")).join("drc");
    let mut found = Vec::new();
    reports(&store, &mut found);
    found.sort();
    let (mut no_op_count, mut with_parity, mut without_schematic) = (0, 0, 0);
    let (mut changed, mut failed) = (Vec::new(), Vec::new());
    let started = Instant::now();
    for report in found {
        let relative = report.strip_prefix(&store).expect("a report under the store").with_extension("kicad_pcb");
        let name = relative.to_string_lossy().replace('\\', "/");
        if filter.is_some_and(|filter| !name.contains(filter)) {
            continue;
        }
        let board = ref_root.join(&relative);
        if !board.with_extension("kicad_pro").is_file() || !board.with_extension("kicad_sch").is_file() {
            without_schematic += 1;
            continue;
        }
        let parity = fs::read_to_string(&report)
            .ok()
            .and_then(|text| serde_json::from_str::<Value>(&text).ok())
            .and_then(|json| json["schematic_parity"].as_array().map(Vec::len));
        match parity {
            Some(0) => {}
            Some(_) => {
                with_parity += 1;
                continue;
            }
            None => {
                failed.push(format!("{name}: the report has no schematic_parity list"));
                continue;
            }
        }
        match no_op(&board) {
            Outcome::NoOp => no_op_count += 1,
            Outcome::Changed(reason) => changed.push(format!("{name}: {reason}")),
            Outcome::Failed(reason) => failed.push(format!("{name}: {reason}")),
        }
    }
    for line in changed.iter().chain(&failed) {
        println!("{line}");
    }
    println!(
        "sync-compare no-op: {no_op_count} unchanged, {} changed, {} failed; {with_parity} with parity violations and \
         {without_schematic} without a schematic skipped; {:.1} s",
        changed.len(),
        failed.len(),
        started.elapsed().as_secs_f64()
    );
    if changed.is_empty() && failed.is_empty() { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}
