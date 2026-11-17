use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Instant;
use std::{env, fs};

use kelvin_engine::pcb::drc::registry::ported_codes;
use serde_json::Value;

const SECTIONS: [&str; 3] = ["violations", "unconnected_items", "schematic_parity"];

/// One marker of a report as the gate compares it: type, severity, description, excluded flag, and each item's
/// description, position and uuid. The uuid of the board itself is random per load, so it is left out.
fn marker_key(marker: &Value) -> (String, String) {
    let ty = marker["type"].as_str().unwrap_or_default().to_string();
    let items: Vec<Value> = marker["items"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|item| {
            let description = item["description"].clone();
            let uuid = if description == "PCB" { Value::Null } else { item["uuid"].clone() };
            serde_json::json!([description, item["pos"]["x"], item["pos"]["y"], uuid])
        })
        .collect();
    let key = serde_json::json!([
        ty,
        marker["severity"],
        marker["description"],
        marker.get("excluded").and_then(Value::as_bool).unwrap_or(false),
        items
    ]);
    (ty, key.to_string())
}

/// The markers of the compared types in a report, as a multiset by section.
fn markers(report: &Value, types: &BTreeSet<String>) -> BTreeMap<String, usize> {
    let mut set = BTreeMap::new();
    for section in SECTIONS {
        for marker in report[section].as_array().into_iter().flatten() {
            let (ty, key) = marker_key(marker);
            if types.contains(&ty) {
                *set.entry(format!("{section} {key}")).or_insert(0) += 1;
            }
        }
    }
    set
}

fn type_of(key: &str) -> String {
    let start = key.find("[\"").map_or(0, |i| i + 2);
    key[start..].split('"').next().unwrap_or_default().to_string()
}

struct Board {
    shown: String,
    differences: Vec<String>,
}

/// Runs the engine's `pcb drc` on every corpus board that has a stored kicad-cli report, and compares the markers
/// of the ported types as multisets.
pub fn compare(args: &[&str]) -> ExitCode {
    let ref_root = PathBuf::from(env::var("KELVIN_REF").expect("KELVIN_REF is set in .cargo/config.toml")).join("kicad");
    let oracle_root = PathBuf::from(env::var("KELVIN_ORACLE").expect("KELVIN_ORACLE is set in .cargo/config.toml")).join("drc");
    let out_dir = PathBuf::from(env::var("TMP").unwrap_or_else(|_| "D:/kelvin/tmp".to_string())).join("drc-compare");
    fs::create_dir_all(&out_dir).expect("create the output directory");
    let mut filter = None;
    let mut types: BTreeSet<String> = ported_codes().into_iter().map(|code| code.settings_key().to_string()).collect();
    let mut rest = args.iter();
    while let Some(&arg) = rest.next() {
        if arg == "--types" {
            let wanted: BTreeSet<String> = rest.next().expect("--types takes a list").split(',').map(str::to_string).collect();
            types.retain(|ty| wanted.contains(ty));
        } else {
            filter = Some(arg);
        }
    }
    let (mut boards, mut missing, mut errors) = (Vec::new(), 0, Vec::new());
    let (mut ours_by_type, mut theirs_by_type) = (BTreeMap::<String, usize>::new(), BTreeMap::<String, usize>::new());
    for path in super::corpus(&["kicad_pcb"]) {
        let relative = path.strip_prefix(&ref_root).expect("corpus files are under the reference root");
        let shown = relative.to_string_lossy().replace('\\', "/");
        if filter.is_some_and(|f| !shown.contains(f)) {
            continue;
        }
        let Ok(oracle) = fs::read_to_string(oracle_root.join(relative).with_extension("json")) else {
            missing += 1;
            continue;
        };
        let theirs: Value = serde_json::from_str(&oracle).expect("kicad-cli writes valid JSON");
        let out = out_dir.join("report.json");
        let _ = fs::remove_file(&out);
        let argv: Vec<String> = ["kicad-cli", "pcb", "drc", "--format", "json", "--severity-all", "--schematic-parity", "--output"]
            .into_iter()
            .map(str::to_string)
            .chain([out.to_string_lossy().into_owned(), path.to_string_lossy().into_owned()])
            .collect();
        let started = Instant::now();
        let outcome = std::panic::catch_unwind(|| kelvin_cli::cli::execute(&argv));
        let elapsed = started.elapsed().as_secs_f64();
        let ours = match (outcome, fs::read_to_string(&out)) {
            (Err(_), _) => {
                errors.push(format!("{shown}: panicked"));
                continue;
            }
            (Ok(outcome), Err(_)) => {
                errors.push(format!("{shown}: exit {}: {}", outcome.code, outcome.stderr.trim_end()));
                continue;
            }
            (Ok(_), Ok(text)) => serde_json::from_str::<Value>(&text).expect("the engine writes valid JSON"),
        };
        if filter.is_some() {
            println!("{shown}: {elapsed:.2} s");
        }
        let (ours, theirs) = (markers(&ours, &types), markers(&theirs, &types));
        for (set, totals) in [(&ours, &mut ours_by_type), (&theirs, &mut theirs_by_type)] {
            for (key, count) in set {
                *totals.entry(type_of(key)).or_insert(0) += count;
            }
        }
        let mut differences = Vec::new();
        for key in ours.keys().chain(theirs.keys()).collect::<BTreeSet<_>>() {
            let (a, b) = (ours.get(key).copied().unwrap_or(0), theirs.get(key).copied().unwrap_or(0));
            if a > b {
                differences.push(format!("extra   x{} {key}", a - b));
            } else if b > a {
                differences.push(format!("missing x{} {key}", b - a));
            }
        }
        boards.push(Board { shown, differences });
    }
    let different: Vec<&Board> = boards.iter().filter(|b| !b.differences.is_empty()).collect();
    println!("boards: equal {}, different {}, no oracle {missing}, errors {}", boards.len() - different.len(), different.len(), errors.len());
    println!("{:<40} {:>8} {:>8}", "type", "ours", "kicad");
    for ty in &types {
        let (a, b) = (ours_by_type.get(ty).copied().unwrap_or(0), theirs_by_type.get(ty).copied().unwrap_or(0));
        println!("{ty:<40} {a:>8} {b:>8}");
    }
    for board in &different {
        println!("DIFF {} ({} differences)", board.shown, board.differences.len());
        for line in board.differences.iter().take(3) {
            println!("    {line}");
        }
    }
    for error in &errors {
        println!("ERROR {error}");
    }
    if different.is_empty() && errors.is_empty() { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}
