use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;
use std::{env, fs};

use kelvin_engine::core::{Call, DocId, Engine};
use kelvin_engine::pcb::board::Board;
use kelvin_engine::pcb::text::FieldId;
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

/// The kinds of report rows whose changes `DRC_TEST_PROVIDER_SCHEMATIC_PARITY` does not check: it compares
/// references, values, footprint links, the DNP and BOM attributes, the fields and the pad nets, and nothing else.
/// An added net, or a removed unused one, changes no pad. Each kind here was seen on a corpus board without parity violations.
const UNCHECKED: [&str; 7] =
    ["update_sheetname", "update_sheetfile", "update_units", "exclude_from_pos_files", "blank", "add_net", "remove_net"];

enum Outcome {
    NoOp,
    /// Changes of kinds that the parity test does not check, with the count of each kind.
    Unchecked(BTreeMap<String, usize>),
    Changed(String),
    Failed(String),
}

/// The fields that the parity test compares, with a blank datasheet left out: the test reads `~` and an empty text
/// as equal (`isBlank`), while `BOARD_NETLIST_UPDATER::updateFootprintParameters` writes the symbol's text.
fn compared_fields(board: &Board, uuid: &str) -> Option<BTreeMap<String, String>> {
    let footprint = board.footprints.iter().find(|footprint| footprint.uuid.to_string() == uuid)?;
    Some(
        footprint
            .fields
            .iter()
            .filter(|field| !matches!(field.id, FieldId::Reference | FieldId::Value))
            .map(|field| (field.name(), field.text.base.text.clone()))
            .filter(|(name, text)| !(name == "Datasheet" && (text.is_empty() || text == "~")))
            .collect(),
    )
}

/// `board.update_from_schematic` with the dialog's defaults on the project of `board`, which the engine only reads.
fn update(board: &Path) -> Outcome {
    let mut engine = match Engine::open(board) {
        Ok(engine) => engine,
        Err(error) => return Outcome::Failed(format!("does not open: {error}")),
    };
    if engine.design().schematic.is_none() {
        return Outcome::Failed("the schematic does not load".to_string());
    }
    let before = engine.design().pcb().clone();
    let text_before = engine.design().render(DocId::Board);
    let call = Call { command: "board.update_from_schematic".to_string(), args: json!({}) };
    let applied = match engine.apply_batch(&[call]) {
        Ok(applied) => applied,
        Err(error) => return Outcome::Failed(format!("the update fails: {error:?}")),
    };
    if applied.diff.is_empty() && engine.design().render(DocId::Board) == text_before {
        return Outcome::NoOp;
    }
    let after = engine.design().pcb();
    let mut kinds: BTreeMap<String, usize> = BTreeMap::new();
    for row in applied.output[0]["report"].as_array().into_iter().flatten().filter(|row| row["severity"] == "action") {
        let kind = row["kind"].as_str().unwrap_or_default();
        let uuid = row["uuid"].as_str().unwrap_or_default();
        let blank_datasheet = kind == "update_fields" && compared_fields(&before, uuid).is_some_and(|old| Some(old) == compared_fields(after, uuid));
        let unconnected = |side: &str| row[side].as_str().is_some_and(|net| net.starts_with("unconnected-"));
        let renamed_unconnected = kind == "reconnect_pad" && unconnected("old") && unconnected("new");
        if !UNCHECKED.contains(&kind) && !blank_datasheet && !renamed_unconnected {
            return Outcome::Changed(format!("{kind} {:?}: {}", row["reference"].as_str().unwrap_or_default(), row["message"].as_str().unwrap_or_default()));
        }
        let shown = if blank_datasheet {
            "update_fields (a blank datasheet)"
        } else if renamed_unconnected {
            "reconnect_pad (an unconnected- name)"
        } else {
            kind
        };
        *kinds.entry(shown.to_string()).or_default() += 1;
    }
    if !applied.diff.added.is_empty() || !applied.diff.removed.is_empty() {
        return Outcome::Changed(format!("{} added, {} removed without a report row", applied.diff.added.len(), applied.diff.removed.len()));
    }
    Outcome::Unchecked(kinds)
}

/// The no-op part of `docs/briefs/sync.md`'s gate: every corpus project with a schematic and a board, whose report
/// from `kicad-cli pcb drc --schematic-parity` (the store under `KELVIN_ORACLE/drc`) holds no parity violation, must
/// come out of Update PCB from Schematic without a change that the parity test checks.
pub fn compare(args: &[&str]) -> ExitCode {
    let filter = args.first().copied();
    let ref_root = PathBuf::from(env::var("KELVIN_REF").expect("KELVIN_REF is set in .cargo/config.toml")).join("kicad");
    let store = PathBuf::from(env::var("KELVIN_ORACLE").expect("KELVIN_ORACLE is set in .cargo/config.toml")).join("drc");
    let mut found = Vec::new();
    reports(&store, &mut found);
    found.sort();
    let (mut no_op_count, mut unchecked_count, mut with_parity, mut without_schematic) = (0, 0, 0, 0);
    let mut unchecked_kinds: BTreeMap<String, usize> = BTreeMap::new();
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
        match update(&board) {
            Outcome::NoOp => no_op_count += 1,
            Outcome::Unchecked(kinds) => {
                unchecked_count += 1;
                for (kind, count) in kinds {
                    *unchecked_kinds.entry(kind).or_default() += count;
                }
            }
            Outcome::Changed(reason) => changed.push(format!("{name}: {reason}")),
            Outcome::Failed(reason) => failed.push(format!("{name}: {reason}")),
        }
    }
    for line in changed.iter().chain(&failed) {
        println!("{line}");
    }
    let kinds: Vec<String> = unchecked_kinds.iter().map(|(kind, count)| format!("{kind} {count}")).collect();
    println!(
        "sync-compare no-op: {no_op_count} unchanged, {unchecked_count} changed only where parity does not check ({}), \
         {} changed where it checks, {} failed; {with_parity} with parity violations and {without_schematic} without a \
         schematic skipped; {:.1} s",
        kinds.join(", "),
        changed.len(),
        failed.len(),
        started.elapsed().as_secs_f64()
    );
    if changed.is_empty() && failed.is_empty() { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}
