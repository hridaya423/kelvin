use std::path::Path;

use kelvin_engine::core::{Call, Engine};
use serde_json::{Map, Value};

use crate::cli::Outcome;

const USAGE: &str = "usage: kelvin pcb update BOARD [--dry-run] [--relink-footprints] [--no-replace-footprints] \
                     [--delete-extra-footprints] [--override-locks] [--no-update-fields] [--remove-extra-fields] \
                     [--transfer-groups]";

/// The flags and the `board.update_from_schematic` options that they set.
const FLAGS: [(&str, &str, bool); 8] = [
    ("--dry-run", "dry_run", true),
    ("--relink-footprints", "relink_footprints", true),
    ("--no-replace-footprints", "replace_footprints", false),
    ("--delete-extra-footprints", "delete_extra_footprints", true),
    ("--override-locks", "override_locks", true),
    ("--no-update-fields", "update_fields", false),
    ("--remove-extra-fields", "remove_extra_fields", true),
    ("--transfer-groups", "transfer_groups", true),
];

fn failure(code: i32, message: String) -> Outcome {
    Outcome { code, stdout: String::new(), stderr: format!("{message}\n") }
}

/// `kelvin pcb update`: Update PCB from Schematic on the board's project, saved in place unless `--dry-run`.
pub fn run(args: &[String]) -> Outcome {
    let mut board = None;
    let mut options = Map::new();
    for arg in args {
        match FLAGS.iter().find(|(flag, _, _)| flag == arg) {
            Some(&(_, option, value)) => {
                options.insert(option.to_string(), Value::Bool(value));
            }
            None if arg.starts_with('-') || board.is_some() => return failure(1, format!("unknown argument {arg}\n{USAGE}")),
            None => board = Some(arg),
        }
    }
    let Some(board) = board else { return failure(1, USAGE.to_string()) };
    let dry_run = options.contains_key("dry_run");
    let mut engine = match Engine::open(Path::new(board)) {
        Ok(engine) => engine,
        Err(error) => return failure(3, format!("{board}: {error}")),
    };
    let call = Call { command: "board.update_from_schematic".to_string(), args: Value::Object(options) };
    let applied = match engine.apply_batch(&[call]) {
        Ok(applied) => applied,
        Err(error) => return failure(1, error.error.to_string()),
    };
    let mut stdout = String::new();
    let mut errors = false;
    for row in applied.output[0]["report"].as_array().into_iter().flatten() {
        let severity = row["severity"].as_str().unwrap_or_default();
        errors |= severity == "error";
        stdout.push_str(&format!("{severity}: {}\n", row["message"].as_str().unwrap_or_default()));
    }
    if !dry_run {
        match engine.save() {
            Ok(written) => written.iter().for_each(|path| stdout.push_str(&format!("Saved {}\n", path.display()))),
            Err(error) => return Outcome { code: 1, stdout, stderr: format!("{error}\n") },
        }
    }
    Outcome { code: i32::from(errors), stdout, stderr: String::new() }
}
