use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;
use std::{env, fs};

use kelvin_engine::pcb::drc::job::DrcBoard;
use kelvin_engine::pcb::drc::registry::ported_codes;
use serde_json::Value;

use super::connectivity::{anchors, end_match, Match, Ours, Theirs};

const SECTIONS: [&str; 3] = ["violations", "unconnected_items", "schematic_parity"];

/// The types whose item order KiCad takes from a hash set of item pointers.
const HASH_ORDERED_ITEMS: [&str; 1] = ["connection_width"];

/// The types whose items depend on the order in which KiCad's thread pool reaches them: two runs of kicad-cli on one
/// board can name different items. Creepage picks among equal-length paths of a graph that the pool builds; a solder
/// mask bridge names the item that first claims an aperture or an item pair. The gate compares the number of items only.
const RACE_CHOSEN_ITEMS: [&str; 2] = ["creepage", "solder_mask_bridge"];

/// The types that name the first items of a `std::set<BOARD_CONNECTED_ITEM*>`: their order is the order of heap
/// addresses. Two runs of kicad-cli on demos/vme-wren named different items for four of six uncoupled diff pairs.
/// The gate compares the number of items only.
const POINTER_ORDERED_ITEMS: [&str; 4] =
    ["diff_pair_uncoupled_length_too_long", "length_out_of_range", "skew_out_of_range", "too_many_vias"];

/// The uuids that a board file stores. KiCad gives the board and any item without a stored uuid a random one at each
/// load; a board of KiCad 5 or older gets its uuids from time stamps.
pub(super) fn stored_uuids(source: &str) -> HashSet<&str> {
    let bytes = source.as_bytes();
    let is_uuid = |window: &[u8]| {
        window.iter().enumerate().all(|(i, &b)| if matches!(i, 8 | 13 | 18 | 23) { b == b'-' } else { b.is_ascii_hexdigit() })
    };
    (0..bytes.len().saturating_sub(35)).filter(|&i| is_uuid(&bytes[i..i + 36])).map(|i| &source[i..i + 36]).collect()
}

/// One marker of a report as the gate compares it: type, severity, description, excluded flag, and each item's
/// description, position and uuid. A uuid that is random per load is left out, and the items of its marker are
/// sorted: the clearance and silk providers order a pair by `m_Uuid`.
fn marker_key(marker: &Value, stored: &HashSet<&str>) -> (String, String) {
    let ty = marker["type"].as_str().unwrap_or_default().to_string();
    let mut items: Vec<Value> = marker["items"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|item| {
            let description = item["description"].clone();
            let uuid = match item["uuid"].as_str() {
                Some(uuid) if stored.contains(uuid) || uuid.starts_with("00000000-0000-0000-0000-0000") => item["uuid"].clone(),
                _ => Value::Null,
            };
            serde_json::json!([description, item["pos"]["x"], item["pos"]["y"], uuid])
        })
        .collect();
    let random_uuid = items.iter().any(|item| item[3].is_null());
    if HASH_ORDERED_ITEMS.contains(&ty.as_str()) || random_uuid {
        items.sort_by_key(Value::to_string);
    }
    if RACE_CHOSEN_ITEMS.contains(&ty.as_str()) || POINTER_ORDERED_ITEMS.contains(&ty.as_str()) {
        items = vec![Value::from(items.len())];
    }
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
pub(super) fn markers(report: &Value, types: &BTreeSet<String>, stored: &HashSet<&str>) -> BTreeMap<String, usize> {
    let mut set = BTreeMap::new();
    for section in SECTIONS {
        for marker in report[section].as_array().into_iter().flatten() {
            let (ty, key) = marker_key(marker, stored);
            if types.contains(&ty) {
                *set.entry(format!("{section} {key}")).or_insert(0) += 1;
            }
        }
    }
    set
}

pub(super) fn type_of(key: &str) -> String {
    let start = key.find("[\"").map_or(0, |i| i + 2);
    key[start..].split('"').next().unwrap_or_default().to_string()
}

struct Board {
    shown: String,
    differences: Vec<String>,
}

const UNCONNECTED: &str = "unconnected_items ";

fn nm(value: &Value) -> i64 {
    (value.as_f64().expect("a coordinate") * 1e6).round() as i64
}

/// The markers that only one side has, as (key, count) lists: ours, then KiCad's.
pub(super) fn one_sided(ours: &BTreeMap<String, usize>, theirs: &BTreeMap<String, usize>) -> (Vec<String>, Vec<String>) {
    let (mut extra, mut missing) = (Vec::new(), Vec::new());
    for key in ours.keys().chain(theirs.keys()).collect::<BTreeSet<_>>() {
        let (a, b) = (ours.get(key).copied().unwrap_or(0), theirs.get(key).copied().unwrap_or(0));
        extra.extend((b..a).map(|_| key.clone()));
        missing.extend((a..b).map(|_| key.clone()));
    }
    (extra, missing)
}

/// Pairs our one-sided unconnected-items markers with KiCad's by the tie rule of `connectivity-compare`: an end
/// matches when KiCad names another item with an anchor where our edge ends, because KiCad orders co-located anchors
/// by heap address. Returns the number of paired markers.
pub(super) fn pair_co_located_ties(path: &Path, extra: &mut Vec<String>, missing: &mut Vec<String>) -> usize {
    if !extra.iter().any(|k| k.starts_with(UNCONNECTED)) || !missing.iter().any(|k| k.starts_with(UNCONNECTED)) {
        return 0;
    }
    let Ok(mut drc) = DrcBoard::load(path) else { return 0 };
    drc.rebuild_connectivity();
    let anchors = anchors(&drc.board, &drc.connectivity);
    let parse = |key: &str| -> Value { serde_json::from_str(&key[UNCONNECTED.len()..]).expect("a marker key") };
    let head = |marker: &Value| marker.as_array().map(|parts| parts[..4].to_vec());
    let mut edges_used = vec![false; drc.state.unconnected.len()];
    let mut ours: Vec<(usize, Value, Vec<Ours>)> = Vec::new();
    for (index, key) in extra.iter().enumerate().filter(|(_, k)| k.starts_with(UNCONNECTED)) {
        let marker = parse(key);
        let items = marker[4].as_array().cloned().unwrap_or_default();
        let end = |item: &Value| ((nm(&item[1]), nm(&item[2])), item[3].as_str().unwrap_or_default().to_string());
        let wanted: Vec<_> = items.iter().map(end).collect();
        let found = (0..drc.state.unconnected.len()).find(|&e| {
            let edge = &drc.state.unconnected[e];
            !edges_used[e]
                && wanted.len() == 2
                && [edge.source, edge.target].iter().zip(&wanted).all(|(item, (pos, uuid))| {
                    let p = drc.board.item_position(*item);
                    (uuid.is_empty() || drc.board.item_uuid(*item).to_string() == *uuid) && (p.x as i64, p.y as i64) == *pos
                })
        });
        let Some(e) = found else { continue };
        edges_used[e] = true;
        let edge = &drc.state.unconnected[e];
        let ends = [(edge.source_pos, &wanted[0]), (edge.target_pos, &wanted[1])]
            .map(|(anchor, (pos, uuid))| Ours { pos: *pos, uuid: uuid.clone(), anchor: (anchor.x as i64, anchor.y as i64) });
        ours.push((index, marker, ends.into()));
    }
    let (mut paired_ours, mut paired_theirs) = (BTreeSet::new(), BTreeSet::new());
    for (index, key) in missing.iter().enumerate().filter(|(_, k)| k.starts_with(UNCONNECTED)) {
        let marker = parse(key);
        let items = marker[4].as_array().cloned().unwrap_or_default();
        let theirs: Vec<Theirs> = items
            .iter()
            .map(|item| Theirs { pos: (nm(&item[1]), nm(&item[2])), uuid: item[3].as_str().unwrap_or_default().to_string() })
            .collect();
        let matched = ours.iter().find(|(o, ours_marker, ends)| {
            !paired_ours.contains(o)
                && head(ours_marker) == head(&marker)
                && theirs.len() == 2
                && theirs.iter().zip(ends).all(|(t, o)| matches!(end_match(t, o, &anchors), Some(Match::Exact | Match::Tie)))
        });
        if let Some((o, _, _)) = matched {
            paired_ours.insert(*o);
            paired_theirs.insert(index);
        }
    }
    let unpaired = |list: &mut Vec<String>, paired: &BTreeSet<usize>| {
        *list = list.drain(..).enumerate().filter(|(i, _)| !paired.contains(i)).map(|(_, key)| key).collect();
    };
    unpaired(extra, &paired_ours);
    unpaired(missing, &paired_theirs);
    paired_theirs.len()
}

/// The markers of the other kicad-cli runs of a board, stored under `<oracle>/drc-runs/<board path>/` where KiCad's own
/// result changes between runs because it follows heap addresses.
fn other_runs(dir: &Path, types: &BTreeSet<String>, stored: &HashSet<&str>) -> Vec<BTreeMap<String, usize>> {
    let Ok(entries) = fs::read_dir(dir) else { return Vec::new() };
    entries
        .flatten()
        .filter_map(|entry| serde_json::from_str::<Value>(&fs::read_to_string(entry.path()).ok()?).ok())
        .map(|run| markers(&run, types, stored))
        .collect()
}

/// Pairs an extra marker of ours that another KiCad run holds with a missing marker of the same type that another
/// KiCad run lacks: both are outcomes of KiCad itself. Returns the number of pairs.
fn pair_run_variance(runs: &[BTreeMap<String, usize>], extra: &mut Vec<String>, missing: &mut Vec<String>) -> usize {
    let mut pairs = 0;
    extra.retain(|ours| {
        let paired = missing.iter().position(|theirs| {
            type_of(theirs) == type_of(ours)
                && runs.iter().any(|run| run.contains_key(ours))
                && runs.iter().any(|run| !run.contains_key(theirs))
        });
        let Some(at) = paired else { return true };
        missing.remove(at);
        pairs += 1;
        false
    });
    pairs
}

/// The types that KiCad reports from a thread pool, with their error limits. When both reports reach the limit,
/// KiCad's thread order chose which markers fill it, so the gate compares the count only.
const THREADED_LIMITS: [(&str, usize); 8] = [
    ("clearance", 499),
    ("hole_clearance", 199),
    ("shorting_items", 199),
    ("tracks_crossing", 199),
    ("zones_intersect", 199),
    ("silk_over_copper", 199),
    ("solder_mask_bridge", 199),
    ("starved_thermal", 199),
];

/// Leaves out the one-sided markers of each threaded type that both reports hold at its limit; returns the number
/// of types left out.
pub(super) fn drop_capped_threaded(
    ours: &BTreeMap<String, usize>,
    theirs: &BTreeMap<String, usize>,
    extra: &mut Vec<String>,
    missing: &mut Vec<String>,
) -> usize {
    let count = |set: &BTreeMap<String, usize>, ty: &str| set.iter().filter(|(key, _)| type_of(key) == ty).map(|(_, n)| n).sum::<usize>();
    let capped: Vec<&str> =
        THREADED_LIMITS.iter().filter(|(ty, limit)| count(ours, ty) == *limit && count(theirs, ty) == *limit).map(|(ty, _)| *ty).collect();
    for list in [extra, missing] {
        list.retain(|key| !capped.contains(&type_of(key).as_str()));
    }
    capped.len()
}

/// The files of the board's directory copied to `work`, as `xtask oracle` copied them for kicad-cli: subdirectories
/// such as footprint libraries and sub-sheet folders stay behind. The engine writes nothing there, so the copy of
/// the previous board serves while the directory stays the same. Returns the copied board.
fn private_copy(board: &Path, work: &Path, copied: &mut Option<PathBuf>) -> PathBuf {
    let project_dir = board.parent().expect("a file has a parent");
    if copied.as_deref() != Some(project_dir) {
        let _ = fs::remove_dir_all(work);
        fs::create_dir_all(work).expect("create the work directory");
        for entry in fs::read_dir(project_dir).expect("read the project directory").flatten() {
            let path = entry.path();
            if path.is_file() && !entry.file_name().to_string_lossy().starts_with('~') {
                fs::copy(&path, work.join(entry.file_name())).expect("copy a project file");
            }
        }
        *copied = Some(project_dir.to_path_buf());
    }
    work.join(board.file_name().expect("a board file has a name"))
}

/// Runs the engine's `pcb drc` on a private copy of every corpus board that has a stored kicad-cli report, and
/// compares the markers of the ported types as multisets.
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
    let runs_root = oracle_root.with_file_name("drc-runs");
    let (mut boards, mut missing, mut errors, mut ties, mut capped, mut variance) = (Vec::new(), 0, Vec::new(), 0, 0, 0);
    let (mut ours_by_type, mut theirs_by_type) = (BTreeMap::<String, usize>::new(), BTreeMap::<String, usize>::new());
    let mut copied = None;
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
        let out = out_dir.join(format!("report-{}.json", std::process::id()));
        let _ = fs::remove_file(&out);
        let board = private_copy(&path, &out_dir.join("work"), &mut copied);
        let argv: Vec<String> = ["kicad-cli", "pcb", "drc", "--format", "json", "--severity-all", "--schematic-parity", "--output"]
            .into_iter()
            .map(str::to_string)
            .chain([out.to_string_lossy().into_owned(), board.to_string_lossy().into_owned()])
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
            (Ok(outcome), Ok(text)) => match serde_json::from_str::<Value>(&text) {
                Ok(report) => report,
                Err(error) => {
                    errors.push(format!("{shown}: exit {}: report is not JSON ({error}): {}", outcome.code, outcome.stderr.trim_end()));
                    continue;
                }
            },
        };
        if filter.is_some() {
            println!("{shown}: {elapsed:.2} s");
        }
        let source = fs::read_to_string(&path).unwrap_or_default();
        let stored = stored_uuids(&source);
        let (ours, theirs) = (markers(&ours, &types, &stored), markers(&theirs, &types, &stored));
        for (set, totals) in [(&ours, &mut ours_by_type), (&theirs, &mut theirs_by_type)] {
            for (key, count) in set {
                *totals.entry(type_of(key)).or_insert(0) += count;
            }
        }
        let (mut extra, mut absent) = one_sided(&ours, &theirs);
        ties += pair_co_located_ties(&path, &mut extra, &mut absent);
        capped += drop_capped_threaded(&ours, &theirs, &mut extra, &mut absent);
        if !extra.is_empty() && !absent.is_empty() {
            let runs = other_runs(&runs_root.join(relative).with_extension(""), &types, &stored);
            variance += pair_run_variance(&runs, &mut extra, &mut absent);
        }
        let differences =
            extra.iter().map(|key| format!("extra   {key}")).chain(absent.iter().map(|key| format!("missing {key}"))).collect();
        boards.push(Board { shown, differences });
    }
    let different: Vec<&Board> = boards.iter().filter(|b| !b.differences.is_empty()).collect();
    println!("boards: equal {}, different {}, no oracle {missing}, errors {}", boards.len() - different.len(), different.len(), errors.len());
    println!("unconnected items paired as co-located ties: {ties}");
    println!("threaded types at their error limit, compared by count: {capped}");
    println!("markers paired with another stored KiCad run: {variance}");
    println!("{:<40} {:>8} {:>8}", "type", "ours", "kicad");
    for ty in &types {
        let (a, b) = (ours_by_type.get(ty).copied().unwrap_or(0), theirs_by_type.get(ty).copied().unwrap_or(0));
        println!("{ty:<40} {a:>8} {b:>8}");
    }
    let listing: String =
        different.iter().flat_map(|board| board.differences.iter().map(move |line| format!("{} {line}\n", board.shown))).collect();
    let listing_path = out_dir.join(format!("differences-{}.txt", std::process::id()));
    fs::write(&listing_path, listing).expect("write the differences file");
    println!("differences: {}", listing_path.display());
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
