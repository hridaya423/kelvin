use std::path::{Path, PathBuf};

use kelvin_engine::core::{Call, DocId, Engine};
use serde_json::{json, Map, Value};

use crate::cli::Outcome;
use crate::fab::failure;

const USAGE: &str = "usage: kelvin pcb stitch BOARD --net NAME [--along edge|zone] [--zone UUID] [--spacing MM] [--offset MM]\n\
                                              [--via DIAMETER/DRILL] [-o FILE.kicad_pcb] [--dry-run]\n\
\n\
Places stitching vias for a net along the board edge or along a zone outline, 2 mm apart by default,\n\
with the via size of the net's class. A place that would break a design rule is skipped: the full DRC\n\
runs with refilled zones, and no new violation stays. Lengths are in millimetres. The board is saved\n\
in place unless -o names another file; --dry-run only reports.";

#[derive(Debug, PartialEq)]
struct Options {
    board: PathBuf,
    output: PathBuf,
    args: Map<String, Value>,
    dry_run: bool,
}

fn nanometres(flag: &str, text: &str) -> Result<i64, String> {
    let value: f64 = text.parse().map_err(|_| format!("{flag} takes a length in millimetres, not {text:?}"))?;
    if !(0.0..=1000.0).contains(&value) {
        return Err(format!("{flag} {text} is out of range"));
    }
    Ok((value * 1e6).round() as i64)
}

fn options(args: &[String]) -> Result<Options, String> {
    let (mut board, mut output, mut dry_run) = (None, None, false);
    let mut call = Map::new();
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        let mut value = || args.next().ok_or_else(|| format!("{arg} needs a value"));
        match arg.as_str() {
            "--net" => drop(call.insert("net".to_string(), json!(value()?))),
            "--along" => drop(call.insert("along".to_string(), json!(value()?))),
            "--zone" => drop(call.insert("zone".to_string(), json!(value()?))),
            "--spacing" => drop(call.insert("spacing".to_string(), json!(nanometres(arg, value()?)?))),
            "--offset" => drop(call.insert("offset".to_string(), json!(nanometres(arg, value()?)?))),
            "--via" => {
                let text = value()?;
                let (diameter, drill) = text.split_once('/').ok_or_else(|| format!("--via takes DIAMETER/DRILL, not {text:?}"))?;
                call.insert("diameter".to_string(), json!(nanometres(arg, diameter)?));
                call.insert("drill".to_string(), json!(nanometres(arg, drill)?));
            }
            "-o" | "--output" => output = Some(PathBuf::from(value()?)),
            "--dry-run" => dry_run = true,
            other if other.starts_with('-') || board.is_some() => return Err(format!("unknown argument {other}")),
            other => board = Some(PathBuf::from(other)),
        }
    }
    let board: PathBuf = board.ok_or("no board given")?;
    let output = output.unwrap_or_else(|| board.clone());
    Ok(Options { board, output, args: call, dry_run })
}

fn millimetres(value: &Value) -> f64 {
    value.as_f64().unwrap_or_default() / 1e6
}

fn summary(report: &Value) -> String {
    format!(
        "net {}: {} vias of {}/{} mm placed, {} mm apart, {} mm inside the outline\n\
         {} places tried, {} without room, {} taken out by DRC ({} rounds)\n\
         DRC violations: {} before, {} after\n",
        report["net"].as_str().unwrap_or_default(),
        report["placed"],
        millimetres(&report["diameter"]),
        millimetres(&report["drill"]),
        millimetres(&report["spacing"]),
        millimetres(&report["offset"]),
        report["places_tried"],
        report["skipped_without_room"],
        report["removed_by_drc"],
        report["drc_rounds"],
        report["violations_before"],
        report["violations_after"],
    )
}

pub(crate) fn save(path: &Path, text: String) -> Result<(), String> {
    kelvin_engine::fab::replace_file(path, kelvin_engine::richio::text_mode(&text).as_bytes()).map_err(|error| format!("{}: {error}", path.display()))
}

pub fn run(args: &[String]) -> Outcome {
    if args.iter().any(|arg| arg == "--help" || arg == "-h") {
        return Outcome { stdout: format!("{USAGE}\n"), ..Outcome::default() };
    }
    let options = match options(args) {
        Ok(options) => options,
        Err(message) => return failure(1, format!("{message}\n{USAGE}")),
    };
    let mut engine = match Engine::open(&options.board) {
        Ok(engine) => engine,
        Err(error) => return failure(3, format!("{}: {error}", options.board.display())),
    };
    let call = Call { command: "board.stitch_vias".to_string(), args: Value::Object(options.args) };
    let applied = match engine.apply_batch(&[call]) {
        Ok(applied) => applied,
        Err(error) => return failure(1, error.error.to_string()),
    };
    let report = &applied.output[0];
    let mut stdout = summary(report);
    if report["gave_up"] == true {
        stdout.push_str("The DRC still found a new violation after the last round: every via was taken out again\n");
    }
    if report["placed"] == 0 {
        stdout.push_str("Nothing placed: the board is unchanged\n");
    } else if !options.dry_run {
        if let Err(message) = save(&options.output, engine.design().render(DocId::Board)) {
            return Outcome { code: 1, stdout, stderr: format!("{message}\n"), ..Outcome::default() };
        }
        stdout.push_str(&format!("Saved {}\n", options.output.display()));
    }
    Outcome { stdout, ..Outcome::default() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saving_replaces_the_board_instead_of_truncating_it() {
        let directory = std::env::temp_dir().join(format!("kelvin-stitch-save-{}", std::process::id()));
        std::fs::create_dir_all(&directory).unwrap();
        let (board, other) = (directory.join("b.kicad_pcb"), directory.join("other-name.kicad_pcb"));
        let _ = std::fs::remove_file(&other);
        std::fs::write(&board, "old board").unwrap();
        std::fs::hard_link(&board, &other).unwrap();
        save(&board, "new board".to_string()).unwrap();
        assert_eq!(std::fs::read_to_string(&board).unwrap(), "new board");
        assert_eq!(std::fs::read_to_string(&other).unwrap(), "old board", "the old bytes were never written over");
        let mut left: Vec<_> = std::fs::read_dir(&directory).unwrap().map(|entry| entry.unwrap().file_name()).collect();
        left.sort();
        assert_eq!(left, ["b.kicad_pcb", "other-name.kicad_pcb"]);
        std::fs::remove_dir_all(&directory).unwrap();
    }

    #[test]
    fn lengths_are_read_in_millimetres() {
        let words: Vec<String> = ["a.kicad_pcb", "--net", "GND", "--spacing", "1.5", "--via", "0.45/0.2"].iter().map(|word| word.to_string()).collect();
        let options = options(&words).expect("options");
        assert_eq!(Value::Object(options.args), json!({"net": "GND", "spacing": 1_500_000, "diameter": 450_000, "drill": 200_000}));
        assert_eq!(options.output, options.board);
    }
}
