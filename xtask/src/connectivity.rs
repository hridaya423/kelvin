use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::PathBuf;
use std::process::{Command, ExitCode, Stdio};
use std::time::{Duration, Instant};
use std::{env, fs};

use kelvin_engine::geom::util::ki_round;
use kelvin_engine::geom::V2;
use kelvin_engine::pcb::board::Board;
use kelvin_engine::pcb::board_connected_item::ItemRef;
use kelvin_engine::pcb::connectivity::{build_connectivity, ConnectivityData};
use kelvin_engine::pcb::layer::Lset;
use kelvin_engine::pcb::track::BoardTrack;
use kelvin_engine::pcb::{self};
use serde_json::Value;

const EXTENDED_ERROR_LIMIT: usize = 499;

pub(super) type Point = (i64, i64);
pub(super) type Anchors = HashMap<String, Vec<Point>>;

/// An item of a DRC report: its uuid and `GetPosition`.
pub(super) struct Theirs {
    pub pos: Point,
    pub uuid: String,
}

/// An end of our edge: the item's uuid and `GetPosition`, and the anchor where the edge ends.
pub(super) struct Ours {
    pub pos: Point,
    pub uuid: String,
    pub anchor: Point,
}

struct Report {
    shown: String,
    has_fills: bool,
    expected: usize,
    differences: Vec<String>,
    ties: usize,
}

/// Compares the missing connections of each corpus board with the `unconnected_items` of the stored kicad-cli DRC report.
/// It runs what kicad-cli runs: the load builds connectivity and propagates nets, then DRC builds it again. Neither refills zones.
pub fn compare(filter: Option<&str>) -> ExitCode {
    let ref_root = PathBuf::from(env::var("KELVIN_REF").expect("KELVIN_REF is set in .cargo/config.toml")).join("kicad");
    let oracle_root = PathBuf::from(env::var("KELVIN_ORACLE").expect("KELVIN_ORACLE is set in .cargo/config.toml")).join("drc");
    let (mut reports, mut missing, mut errors) = (Vec::new(), 0, Vec::new());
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
        let oracle: Value = serde_json::from_str(&oracle).expect("kicad-cli writes valid JSON");
        let source = match fs::read_to_string(&path) {
            Ok(source) => source,
            Err(e) => {
                errors.push(format!("{shown}: {e}"));
                continue;
            }
        };
        let mut board = match pcb::parse_board(&source) {
            Ok(board) => board,
            Err(e) => {
                errors.push(format!("{shown}: {e}"));
                continue;
            }
        };
        let started = Instant::now();
        let (ours, anchors) = unconnected(&mut board, &oracle);
        let elapsed = started.elapsed();
        if filter.is_some() {
            println!("{shown}: {} edges in {:.2} s", ours.len(), elapsed.as_secs_f64());
        }
        let expected = expected_edges(&oracle);
        let has_fills = board.zones.iter().any(|z| z.fills.values().any(|f| !f.outlines.is_empty()));
        let (differences, ties) = differences(&expected, &ours, &anchors);
        reports.push(Report { shown, has_fills, expected: expected.len(), differences, ties });
    }
    for zones in [false, true] {
        let group: Vec<&Report> = reports.iter().filter(|r| r.has_fills == zones).collect();
        let different: Vec<&&Report> = group.iter().filter(|r| !r.differences.is_empty()).collect();
        let label = if zones { "boards with zone fills" } else { "boards without zone fills" };
        let edges: usize = group.iter().map(|r| r.expected).sum();
        let ties: usize = group.iter().map(|r| r.ties).sum();
        println!(
            "{label}: equal {}, different {} ({edges} expected edges, {ties} co-located ties)",
            group.len() - different.len(),
            different.len()
        );
        for report in different {
            println!("DIFF {} ({} expected, {} differences)", report.shown, report.expected, report.differences.len());
            for line in report.differences.iter().take(3) {
                println!("    {line}");
            }
        }
    }
    println!("no oracle: {missing}, errors: {}", errors.len());
    for e in &errors {
        println!("ERROR {e}");
    }
    let all_equal = reports.iter().all(|r| r.differences.is_empty()) && errors.is_empty();
    if all_equal { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}

pub(crate) fn ignored(oracle: &Value) -> bool {
    oracle["ignored_checks"].as_array().is_some_and(|checks| checks.iter().any(|c| c["key"] == "unconnected_items"))
}

/// Our unconnected edges, and the anchor positions of every item in connectivity by uuid.
fn unconnected(board: &mut Board, oracle: &Value) -> (Vec<(Ours, Ours)>, Anchors) {
    build_connectivity(board);
    let data = ConnectivityData::build(board);
    let (edges, anchors) = edges_of(board, &data);
    if ignored(oracle) {
        return (Vec::new(), anchors);
    }
    (edges, anchors)
}

/// The unconnected edges of `data` as DRC reports them, and the anchor positions of every item by uuid.
pub(crate) fn edges_of(board: &Board, data: &ConnectivityData) -> (Vec<(Ours, Ours)>, Anchors) {
    let anchors = anchors(board, data);
    let end = |board: &Board, item: ItemRef, anchor: V2| {
        let pos = board.item_position(item);
        Ours { pos: (pos.x as i64, pos.y as i64), uuid: board.item_uuid(item).to_string(), anchor: (anchor.x as i64, anchor.y as i64) }
    };
    let edges = data
        .unconnected_edges()
        .into_iter()
        .take(EXTENDED_ERROR_LIMIT)
        .map(|e| (end(board, e.source, e.source_pos), end(board, e.target, e.target_pos)))
        .collect();
    (edges, anchors)
}

/// The anchor positions of every item in connectivity, by uuid.
pub(super) fn anchors(board: &Board, data: &ConnectivityData) -> Anchors {
    let mut anchors: Anchors = HashMap::new();
    for item in data.algo.list.items.iter().filter(|i| i.valid()) {
        let entry = anchors.entry(board.item_uuid(item.parent).to_string()).or_default();
        entry.extend(item.anchors().iter().map(|&a| {
            let p = data.algo.list.anchors[a].pos;
            (p.x as i64, p.y as i64)
        }));
    }
    anchors
}

pub(crate) fn expected_edges(oracle: &Value) -> Vec<(Theirs, Theirs)> {
    let end = |item: &Value| {
        let nm = |v: &Value| (v.as_f64().expect("a coordinate") * 1e6).round() as i64;
        Theirs { pos: (nm(&item["pos"]["x"]), nm(&item["pos"]["y"])), uuid: item["uuid"].as_str().unwrap_or_default().to_string() }
    };
    oracle["unconnected_items"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|v| {
            let items = v["items"].as_array().expect("an unconnected item names two items");
            (end(&items[0]), end(&items[1]))
        })
        .collect()
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Match {
    Exact,
    Tie,
}

/// How KiCad's end matches ours. A tie: KiCad names another item with an anchor where our edge ends. KiCad orders co-located
/// anchors by heap address. A uuid that the board does not have (a legacy board without stored uuids) matches by position.
pub(super) fn end_match(theirs: &Theirs, ours: &Ours, anchors: &Anchors) -> Option<Match> {
    if theirs.uuid == ours.uuid && theirs.pos == ours.pos {
        return Some(Match::Exact);
    }
    match anchors.get(&theirs.uuid) {
        Some(points) if points.contains(&ours.anchor) => Some(Match::Tie),
        None if theirs.pos == ours.pos => Some(Match::Exact),
        _ => None,
    }
}

/// The edges that only one side has, and the number of ties. Exact matches pair first, then ties.
pub(crate) fn differences(expected: &[(Theirs, Theirs)], ours: &[(Ours, Ours)], anchors: &Anchors) -> (Vec<String>, usize) {
    matched_differences(expected, ours, anchors, false)
}

/// `differences` where an edge may run either way: the edges that connectivity keeps between commits run in the
/// order of its incremental updates, and KiCad's DRC loads the board afresh.
pub(crate) fn differences_either_way(expected: &[(Theirs, Theirs)], ours: &[(Ours, Ours)], anchors: &Anchors) -> (Vec<String>, usize) {
    matched_differences(expected, ours, anchors, true)
}

fn matched_differences(expected: &[(Theirs, Theirs)], ours: &[(Ours, Ours)], anchors: &Anchors, either_way: bool) -> (Vec<String>, usize) {
    let mut used = vec![false; ours.len()];
    let mut unmatched: Vec<&(Theirs, Theirs)> = expected.iter().collect();
    let mut ties = 0;
    let edge_match = |t: &(Theirs, Theirs), o: &(Ours, Ours)| {
        let forward = || Some(end_match(&t.0, &o.0, anchors)?.max(end_match(&t.1, &o.1, anchors)?));
        let backward = || Some(end_match(&t.0, &o.1, anchors)?.max(end_match(&t.1, &o.0, anchors)?));
        if either_way { forward().into_iter().chain(backward()).min() } else { forward() }
    };
    for wanted in [Match::Exact, Match::Tie] {
        unmatched.retain(|t| match (0..ours.len()).find(|&j| !used[j] && edge_match(t, &ours[j]) == Some(wanted)) {
            Some(j) => {
                used[j] = true;
                ties += usize::from(wanted == Match::Tie);
                false
            }
            None => true,
        });
    }
    let mut out: Vec<String> = unmatched
        .iter()
        .map(|t| format!("only kicad: {} ({}, {}) - {} ({}, {})", t.0.uuid, t.0.pos.0, t.0.pos.1, t.1.uuid, t.1.pos.0, t.1.pos.1))
        .collect();
    out.extend(ours.iter().zip(&used).filter(|(_, u)| !**u).map(|(o, _)| {
        format!("only ours: {} ({}, {}) - {} ({}, {})", o.0.uuid, o.0.pos.0, o.0.pos.1, o.1.uuid, o.1.pos.0, o.1.pos.1)
    }));
    (out, ties)
}

const D356_TIMEOUT: Duration = Duration::from_secs(900);

/// Compares the net of each pad and via after the load with the IPC-D-356 netlist that `kicad-cli pcb export ipcd356`
/// writes. A record is its signal name, reference, pin and position, as KiCad formats them in columns 4-32 and 42-57.
pub fn ipc356_compare(filter: Option<&str>) -> ExitCode {
    let ref_root = PathBuf::from(env::var("KELVIN_REF").expect("KELVIN_REF is set in .cargo/config.toml")).join("kicad");
    let oracle_root = PathBuf::from(env::var("KELVIN_ORACLE").expect("KELVIN_ORACLE is set in .cargo/config.toml")).join("connectivity");
    let (mut equal, mut different, mut records, mut kicad_failed, mut errors) = (0, Vec::new(), 0, Vec::new(), Vec::new());
    for path in super::corpus(&["kicad_pcb"]) {
        let relative = path.strip_prefix(&ref_root).expect("corpus files are under the reference root");
        let shown = relative.to_string_lossy().replace('\\', "/");
        if filter.is_some_and(|f| !shown.contains(f)) {
            continue;
        }
        let theirs = match d356_oracle(&path, &oracle_root.join(relative)) {
            Ok(text) => d356_records(&text),
            Err(e) => {
                kicad_failed.push(format!("{shown}: {e}"));
                continue;
            }
        };
        let mut board = match fs::read_to_string(&path).map_err(|e| e.to_string()).and_then(|s| pcb::parse_board(&s).map_err(|e| e.to_string())) {
            Ok(board) => board,
            Err(e) => {
                errors.push(format!("{shown}: {e}"));
                continue;
            }
        };
        build_connectivity(&mut board);
        let ours = our_d356_records(&board);
        records += theirs.len();
        let count = theirs.len();
        let diff = multiset_difference(theirs, ours);
        println!("{shown}: {count} kicad records, {} differences", diff.len());
        if diff.is_empty() {
            equal += 1;
        } else {
            different.push((shown, diff));
        }
    }
    println!(
        "ipc-d-356: equal {equal}, different {} ({records} kicad records), kicad-cli failed {}, errors {}",
        different.len(),
        kicad_failed.len(),
        errors.len()
    );
    for (shown, diff) in &different {
        println!("DIFF {shown} ({} differences)", diff.len());
        for line in diff.iter().take(3) {
            println!("    {line}");
        }
    }
    for e in &kicad_failed {
        println!("KICAD-FAILED {e}");
    }
    for e in &errors {
        println!("ERROR {e}");
    }
    if different.is_empty() && errors.is_empty() { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}

/// The netlist that kicad-cli writes for a private copy of the board, cached next to the copy. A `.fail` file holds a failure.
fn d356_oracle(board: &std::path::Path, copy: &std::path::Path) -> Result<Vec<u8>, String> {
    let (out, fail) = (copy.with_extension("d356"), copy.with_extension("d356.fail"));
    if let Ok(text) = fs::read(&out) {
        return Ok(text);
    }
    if let Ok(failure) = fs::read_to_string(&fail) {
        return Err(failure);
    }
    let dir = copy.parent().expect("a board has a directory");
    fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let files: Vec<PathBuf> =
        std::iter::once(board.to_path_buf()).chain(["kicad_pro", "kicad_prl", "kicad_dru"].map(|e| board.with_extension(e)).into_iter().filter(|p| p.exists())).collect();
    for file in &files {
        fs::copy(file, dir.join(file.file_name().expect("a file name"))).map_err(|e| e.to_string())?;
    }
    let mut command = Command::new(env::var("KICAD_CLI").expect("KICAD_CLI is set in .cargo/config.toml"));
    command.args(["pcb", "export", "ipcd356", "--output"]).arg(&out).arg(copy).stdout(Stdio::null()).stderr(Stdio::null());
    let finished = super::run_with_timeout(&mut command, D356_TIMEOUT);
    for file in &files {
        let _ = fs::remove_file(dir.join(file.file_name().expect("a file name")));
    }
    match fs::read(&out) {
        Ok(text) if finished => Ok(text),
        _ => {
            let failure = if finished { "no output".to_string() } else { "timed out or failed to start".to_string() };
            let _ = fs::write(&fail, &failure);
            Err(failure)
        }
    }
}

/// The test records of a D-356 file. 027 continuation records repeat their parent and are skipped.
fn d356_records(text: &[u8]) -> Vec<String> {
    text.split(|&b| b == b'\n')
        .filter(|l| l.len() >= 57 && [b"317", b"327", b"307", b"367"].iter().any(|t| l.starts_with(*t)))
        .map(|l| format!("{}{}", String::from_utf8_lossy(&l[3..32]), String::from_utf8_lossy(&l[41..57])))
        .collect()
}

/// `printf( "%-W.Ws" )`: the first W bytes, padded with spaces to W bytes.
fn printf_field(text: &str, width: usize) -> String {
    let mut bytes = text.as_bytes()[..text.len().min(width)].to_vec();
    bytes.resize(width, b' ');
    String::from_utf8_lossy(&bytes).into_owned()
}

/// `sanitize_d356_name` in pcbnew/exporters/export_d356.cpp.
fn sanitize_d356_name(name: &str, upper: bool) -> String {
    name.chars()
        .map(|c| match c {
            c if c as u32 > 126 || !c.is_ascii_graphic() => '?',
            c if upper => c.to_ascii_uppercase(),
            c => c,
        })
        .collect()
}

/// The signal names of `IPC356D_WRITER::write_D356_records`: the sanitized net name, or an `M` alias for a long or
/// colliding one.
fn d356_signal_names(names: &BTreeSet<String>) -> HashMap<String, String> {
    const NC: &str = "N/C";
    let mut canon_count: BTreeMap<String, usize> = BTreeMap::new();
    for name in names {
        *canon_count.entry(sanitize_d356_name(name, true)).or_default() += 1;
    }
    let mut taken: BTreeSet<String> = canon_count.keys().cloned().chain([NC.to_string()]).collect();
    let mut signals = HashMap::new();
    let mut alias_index = 0;
    let digits = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ";
    let alias = |index: usize| -> String {
        std::iter::once('M').chain([36 * 36 * 36, 36 * 36, 36, 1].map(|div| digits[(index / div) % 36] as char)).collect()
    };
    for name in names {
        let candidate = sanitize_d356_name(name, true);
        if candidate.chars().count() <= 14 && candidate != NC && canon_count[&candidate] == 1 {
            signals.insert(name.clone(), candidate);
        }
    }
    for name in names {
        if signals.contains_key(name) {
            continue;
        }
        let mut canon = alias(alias_index);
        alias_index += 1;
        while !taken.insert(canon.clone()) {
            canon = alias(alias_index);
            alias_index += 1;
        }
        signals.insert(name.clone(), canon);
    }
    signals
}

/// Our D-356 test records: vias and the pads that have copper, from `build_via_testpoints` and `build_pad_testpoints`.
fn our_d356_records(board: &Board) -> Vec<String> {
    let net_name = |net: i32| usize::try_from(net).ok().and_then(|n| board.nets.get(n)).cloned().unwrap_or_default();
    let mut raw: Vec<(String, &str, &str, V2)> = Vec::new();
    for track in &board.tracks {
        if let BoardTrack::Via(via) = track {
            raw.push((net_name(via.net), "VIA", "", via.pos));
        }
    }
    for footprint in &board.footprints {
        for pad in footprint.pads.iter().filter(|p| p.padstack.layer_set.and(Lset::all_cu()).any()) {
            raw.push((net_name(pad.net), footprint.reference(), pad.number.as_str(), pad.pos));
        }
    }
    let names: BTreeSet<String> = raw.iter().filter(|r| !r.0.is_empty()).map(|r| r.0.clone()).collect();
    let signals = d356_signal_names(&names);
    let origin = board.design.aux_origin;
    let iu_to_d356 = |iu: i32| ki_round(iu as f64 / 2540.0).clamp(-999_999, 999_999);
    raw.iter()
        .map(|(net, refdes, pin, pos)| {
            let signal = if net.is_empty() { "N/C" } else { signals[net].as_str() };
            let (dash, midpoint) = if pin.is_empty() { (' ', 'M') } else { ('-', ' ') };
            format!(
                "{}   {}{dash}{}{midpoint}X{:+07}Y{:+07}",
                printf_field(signal, 14),
                printf_field(refdes, 6),
                printf_field(pin, 4),
                iu_to_d356(pos.x - origin.x),
                iu_to_d356(origin.y - pos.y)
            )
        })
        .collect()
}

fn multiset_difference(mut theirs: Vec<String>, mut ours: Vec<String>) -> Vec<String> {
    theirs.sort();
    ours.sort();
    let (mut i, mut j, mut out) = (0, 0, Vec::new());
    while i < theirs.len() || j < ours.len() {
        match (theirs.get(i), ours.get(j)) {
            (Some(t), Some(o)) if t == o => (i, j) = (i + 1, j + 1),
            (Some(t), Some(o)) if t > o => {
                out.push(format!("only ours:  {o}"));
                j += 1;
            }
            (Some(t), _) => {
                out.push(format!("only kicad: {t}"));
                i += 1;
            }
            (None, Some(o)) => {
                out.push(format!("only ours:  {o}"));
                j += 1;
            }
            (None, None) => unreachable!("the loop runs while one side has records"),
        }
    }
    out
}

