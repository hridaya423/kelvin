use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::time::{Duration, Instant};
use std::{env, fs};

use kelvin_engine::core::{Call, DocId, Engine};
use kelvin_engine::pcb::connectivity::ConnectivityData;
use serde_json::{Value, json};

use crate::connectivity::{differences, differences_either_way, edges_of, expected_edges, ignored};
use crate::core::{Rng, hash, random_calls};
use crate::pcb::{Outcome, check, mask_new_uuids, run_with_timeout, uuids};

/// The boards of `pcb-edit-oracle`: corpus boards that pcb-roundtrip saves identical or as KiCad re-saves them, from small test
/// boards with teardrops, zones, keepouts, backdrills and tuning patterns to the kitchen sink and two demos.
const BOARDS: [&str; 30] = [
    "qa/data/pcbnew/teardrop_close_via.kicad_pcb",
    "qa/data/pcbnew/issue24649.kicad_pcb",
    "qa/data/pcbnew/issue23418_diffnet/testing.kicad_pcb",
    "qa/data/pcbnew/issue24442.kicad_pcb",
    "qa/data/pcbnew/issue24853/issue24853.kicad_pcb",
    "qa/data/pcbnew/teardrop_arc_anchor.kicad_pcb",
    "qa/data/pcbnew/keepout_no_clearance/keepout_no_clearance.kicad_pcb",
    "qa/data/pcbnew/drc_arc_arc_edge_clearance/drc_arc_arc_edge_clearance.kicad_pcb",
    "qa/data/pcbnew/issue23790/touching_zones.kicad_pcb",
    "qa/data/pcbnew/issue25021/backdrill.kicad_pcb",
    "qa/data/pcbnew/teardrop_elongated_pad.kicad_pcb",
    "qa/data/pcbnew/issue24974.kicad_pcb",
    "qa/data/pcbnew/issue24340/issue24340.kicad_pcb",
    "qa/data/pcbnew/teardrop_custom_pad_anchor.kicad_pcb",
    "qa/data/pcbnew/tuning_path_through_pad.kicad_pcb",
    "qa/data/pcbnew/issue25521_zone_names.kicad_pcb",
    "qa/data/pcbnew/issue23690_via_in_pad.kicad_pcb",
    "qa/data/pcbnew/npth_mask_bridge_test.kicad_pcb",
    "qa/data/pcbnew/diff_pair_uncoupled_tuning_drc.kicad_pcb",
    "qa/data/pcbnew/via_off_center.kicad_pcb",
    "qa/data/pcbnew/issue24192/issue24192.kicad_pcb",
    "qa/data/pcbnew/issue24286/issue24286.kicad_pcb",
    "qa/data/pcbnew/issue24758/issue24758.kicad_pcb",
    "qa/data/pcbnew/drc_skew/drc_skew.kicad_pcb",
    "qa/data/pcbnew/length_calculations.kicad_pcb",
    "qa/data/pcbnew/issue24474/issue24474.kicad_pcb",
    "qa/data/pcbnew/creepage_slots/creepage_slots.kicad_pcb",
    "qa/data/pcbnew/api_kitchen_sink.kicad_pcb",
    "demos/pic_programmer/pic_programmer.kicad_pcb",
    "demos/microwave/microwave.kicad_pcb",
];

#[derive(Default)]
struct Tally {
    sequences: usize,
    equal: usize,
    reload_order: usize,
    reloaded: Vec<String>,
    mixed: Vec<String>,
    different: Vec<String>,
    unconnected_equal: usize,
    unconnected_different: Vec<String>,
    kicad_failed: Vec<String>,
    errors: Vec<String>,
}

fn kicad_cli() -> Command {
    Command::new(env::var("KICAD_CLI").expect("KICAD_CLI is set in .cargo/config.toml"))
}

/// KiCad opens its output in text mode, so the Windows build writes CRLF.
fn read(path: &Path) -> Result<String, String> {
    let bytes = fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(String::from_utf8_lossy(&bytes).replace("\r\n", "\n"))
}

fn first_line_difference(want: &str, got: &str) -> Option<String> {
    if want == got {
        return None;
    }
    let (want, got): (Vec<&str>, Vec<&str>) = (want.split('\n').collect(), got.split('\n').collect());
    let line = want.iter().zip(&got).position(|(a, b)| a != b).unwrap_or(want.len().min(got.len()));
    let shown = |lines: &[&str]| lines.get(line).map_or("<end>".to_string(), |l| format!("{l:?}"));
    Some(format!("line {}: kicad {} kelvin {}", line + 1, shown(&want), shown(&got)))
}

/// What `kicad-cli pcb upgrade --force` wrote for a saved board.
enum Resaved {
    Same,
    /// KiCad's re-save differs from the saved file only in line order, and equals what the port's own reader and
    /// writer make of the saved file: KiCad numbers nets in the order they first appear in the file and writes tracks
    /// sorted by net code, so a reload after a delete can reorder tracks. Or the two files differ only in where the
    /// zones that KiCad writes without a uuid (teardrops) stand: each load gives such a zone a new uuid, and zones are
    /// written sorted by uuid.
    ReloadOrder,
    /// KiCad's re-save equals what the port's own reader and writer make of the saved file, with other lines: a load
    /// normalizes what an edit left, such as a board rectangle whose corners a mirror swapped (`Normalize` in the
    /// parser) or a zone fill point that a rotation rounded onto its neighbour (`SHAPE_LINE_CHAIN::Append` skips it),
    /// up to where the zones without a uuid stand. Each case is listed with its first different line and the lines
    /// that differ beyond order, to be checked against KiCad's command: one that normalizes would hide a port
    /// difference here.
    Reloaded(String),
    /// The saved board has a tuning pattern whose track members are on more than one layer. KiCad's loader gives the
    /// pattern and every member the layer of one track member, the first of an `unordered_set` (`resolveGroups` and
    /// `PCB_TUNING_PATTERN::SetLayer`), so neither its re-save nor its DRC of the file is deterministic. KiCad's GUI
    /// cannot make the state: `FilterCollectorForHierarchy` promotes a member to its pattern before an edit.
    MixedPatternLayers,
    Different(String),
}

fn mixed_pattern_layers(text: &str) -> bool {
    let Ok(board) = kelvin_engine::pcb::parse_board(text) else { return false };
    let layers: HashMap<_, _> = board.tracks.iter().map(|track| (track.uuid(), track.layer())).collect();
    board.generators.iter().any(|generator| {
        let mut on: Vec<_> = generator.members.iter().filter_map(|member| layers.get(member).copied()).collect();
        on.sort();
        on.dedup();
        on.len() > 1
    })
}

fn sorted_lines(text: &str) -> Vec<&str> {
    let mut lines: Vec<&str> = text.split('\n').collect();
    lines.sort_unstable();
    lines
}

fn lines_apart(want: &str, got: &str) -> String {
    let (want, got) = (sorted_lines(want), sorted_lines(got));
    let (mut only_want, mut only_got) = (Vec::new(), Vec::new());
    let (mut i, mut j) = (0, 0);
    while i < want.len() || j < got.len() {
        match (want.get(i), got.get(j)) {
            (Some(a), Some(b)) if a == b => {
                i += 1;
                j += 1;
            }
            (Some(a), b) if b.is_none_or(|b| a < b) => {
                only_want.push(a.trim());
                i += 1;
            }
            (_, Some(b)) => {
                only_got.push(b.trim());
                j += 1;
            }
            (Some(_), None) | (None, None) => unreachable!(),
        }
    }
    let shown = |lines: &[&str]| format!("{} {:?}", lines.len(), &lines[..lines.len().min(6)]);
    format!("lines only in kicad {}, only in kelvin {}", shown(&only_want), shown(&only_got))
}

fn reload_order(saved: &str, theirs: &str) -> bool {
    sorted_lines(saved) == sorted_lines(theirs)
        && kelvin_engine::pcb::parse_board(saved).is_ok_and(|board| kelvin_engine::pcb::write_board(&board) == theirs)
}

/// The top-level blocks of a board file, each from a line that opens with one tab and a parenthesis, and the zones
/// without a uuid line apart, sorted.
fn uuidless_zones_apart(text: &str) -> (Vec<String>, Vec<String>) {
    let mut blocks: Vec<String> = Vec::new();
    for line in text.split('\n') {
        match blocks.last_mut() {
            Some(block) if !line.starts_with("\t(") => {
                block.push('\n');
                block.push_str(line);
            }
            _ => blocks.push(line.to_string()),
        }
    }
    let (mut loose, kept): (Vec<String>, Vec<String>) =
        blocks.into_iter().partition(|block| block.starts_with("\t(zone") && !block.contains("\n\t\t(uuid "));
    loose.sort_unstable();
    (kept, loose)
}

/// Writes the engine's board over `board`; with `drc`, the differences between the engine's unconnected edges and the
/// `unconnected_items` of `kicad-cli pcb drc` on that file; then how `kicad-cli pcb upgrade --force` writes the file.
fn check_saved(engine: &Engine, board: &Path, drc: bool) -> (Option<Result<(Vec<String>, usize), String>>, Result<Resaved, String>) {
    let text = engine.design().render(DocId::Board);
    if let Err(e) = fs::write(board, &text) {
        return (None, Err(e.to_string()));
    }
    if mixed_pattern_layers(&text) {
        return (None, Ok(Resaved::MixedPatternLayers));
    }
    let unconnected = drc.then(|| {
        let json = board.with_extension("drc.json");
        let _ = fs::remove_file(&json);
        let mut command = kicad_cli();
        command.args(["pcb", "drc", "--format", "json", "--severity-all", "--output"]).arg(&json).arg(board);
        run_with_timeout(command).map_err(|e| format!("kicad-cli pcb drc: {e}"))?;
        let oracle: Value = serde_json::from_str(&read(&json)?).map_err(|e| e.to_string())?;
        if ignored(&oracle) {
            return Ok((Vec::new(), 0));
        }
        let design = engine.design();
        let expected = expected_edges(&oracle);
        let (ours, anchors) = edges_of(design.pcb(), design.connectivity().expect("a board has connectivity"));
        let kept = differences_either_way(&expected, &ours, &anchors).0;
        if kept.is_empty() {
            return Ok((kept, 0));
        }
        let mut board = design.pcb().clone();
        let fresh = ConnectivityData::build(&mut board);
        let (fresh_ours, fresh_anchors) = edges_of(&board, &fresh);
        Ok((kept, differences(&expected, &fresh_ours, &fresh_anchors).0.len()))
    });
    let mut command = kicad_cli();
    command.args(["pcb", "upgrade", "--force"]).arg(board);
    let upgraded = run_with_timeout(command).map_err(|e| format!("kicad-cli pcb upgrade: {e}")).and_then(|()| read(board)).map(|theirs| {
        let known: HashSet<&str> = uuids(&text).collect();
        let theirs = mask_new_uuids(&theirs, &known);
        let Some(difference) = first_line_difference(&theirs, &text) else { return Resaved::Same };
        if reload_order(&text, &theirs) || uuidless_zones_apart(&text) == uuidless_zones_apart(&theirs) {
            return Resaved::ReloadOrder;
        }
        if kelvin_engine::pcb::parse_board(&text).is_ok_and(|board| {
            let reloaded = kelvin_engine::pcb::write_board(&board);
            reloaded == theirs || uuidless_zones_apart(&reloaded) == uuidless_zones_apart(&theirs)
        }) {
            return Resaved::Reloaded(format!("{difference}; {}", lines_apart(&theirs, &text)));
        }
        let _ = fs::write(board.with_extension("kicad"), &theirs);
        let _ = fs::write(board.with_extension("kelvin"), &text);
        Resaved::Different(difference)
    });
    (unconnected, upgraded)
}

/// A selection query on a random box, and a command on the ids it returns.
fn selection_calls(engine: &Engine, rng: &mut Rng) -> Option<Vec<Call>> {
    let corner = |rng: &mut Rng| rng.below(250_000_000) as i64 - 25_000_000;
    let (x, y) = (corner(rng), corner(rng));
    let size = 5_000_000 + rng.below(80_000_000) as i64;
    let mode = ["window", "crossing"][rng.below(2)];
    let selected = engine.query("board.select_box", &json!({ "box": [x, y, x + size, y + size], "mode": mode })).ok()?;
    let ids = selected["ids"].as_array().filter(|ids| !ids.is_empty())?.clone();
    let call = |command: &str, args: Value| Call { command: command.to_string(), args };
    Some(vec![match rng.below(3) {
        0 => call("item.move", json!({ "ids": ids, "dx": 1_270_000, "dy": -2_540_000 })),
        1 => call("board_item.rotate", json!({ "ids": ids, "angle": 90.0, "center": [x, y] })),
        _ => call("item.delete", json!({ "ids": ids })),
    }])
}

/// Applies one to five random batches that change the board; returns them in order.
fn random_sequence(engine: &mut Engine, rng: &mut Rng) -> Vec<Vec<Call>> {
    let length = 1 + rng.below(5);
    let mut done = Vec::new();
    for _ in 0..50 {
        if done.len() == length {
            break;
        }
        let calls = if rng.below(5) == 0 { selection_calls(engine, rng) } else { random_calls(engine, DocId::Board, rng) };
        let Some(calls) = calls else { continue };
        if engine.apply_batch(&calls).is_ok_and(|applied| !applied.diff.is_empty()) {
            done.push(calls);
        }
    }
    done
}

/// The first batch of the sequence after which KiCad writes the saved board differently, replayed from the start.
fn culprit(engine: &mut Engine, board: &Path, sequence: &[Vec<Call>]) -> String {
    while engine.undo().is_some() {}
    for (step, calls) in sequence.iter().enumerate() {
        if engine.apply_batch(calls).is_err() {
            return format!("step {} no longer applies: {calls:?}", step + 1);
        }
        if let (_, Ok(Resaved::Different(line))) = check_saved(engine, board, false) {
            return format!("step {}: {calls:?}: {line}", step + 1);
        }
    }
    "no single prefix differs".to_string()
}

/// `cargo xtask pcb-edit-oracle [seed] [count] [--drc-every n] [--board part]`: on private copies of `BOARDS`, random
/// sequences of valid commands, each saved and re-saved with `kicad-cli pcb upgrade --force`, which must write the same
/// bytes; and on every n-th saved file, the engine's unconnected edges against `kicad-cli pcb drc`. `--board` runs only
/// the boards whose path holds `part`, with the sequence numbers of the full run.
pub fn oracle(args: &[&str]) -> ExitCode {
    let mut numbers = Vec::new();
    let mut drc_every = 1;
    let mut board_part = None;
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        match *arg {
            "--drc-every" => drc_every = rest.next().and_then(|value| value.parse().ok()).expect("--drc-every takes a number"),
            "--board" => board_part = Some(*rest.next().expect("--board takes a part of a board path")),
            other => numbers.push(other.parse::<u64>().expect("seed and count are numbers")),
        }
    }
    let seed = numbers.first().copied().unwrap_or(1);
    let count = numbers.get(1).map_or(2000, |&count| count as usize);
    let ref_root = PathBuf::from(env::var("KELVIN_REF").expect("KELVIN_REF is set in .cargo/config.toml")).join("kicad");
    let oracle_root = PathBuf::from(env::var("KELVIN_ORACLE").expect("KELVIN_ORACLE is set in .cargo/config.toml"));
    let upgrade_root = oracle_root.join("upgrade/pcb-io");
    let work_root = oracle_root.join("pcb-edit");
    let per_board = count.div_ceil(BOARDS.len());
    let mut tally = Tally::default();
    let mut skipped = 0;
    let started = Instant::now();
    for (index, relative) in BOARDS.iter().enumerate() {
        let source = ref_root.join(relative);
        match check(&source, Path::new(relative), &upgrade_root) {
            Outcome::Identical | Outcome::Resaved => {}
            Outcome::PointerOrder => {
                tally.errors.push(format!("{relative}: pcb-roundtrip matches KiCad only up to its pointer order"));
                continue;
            }
            Outcome::Different(reason) | Outcome::Rejected(reason) | Outcome::Error(reason) => {
                tally.errors.push(format!("{relative}: pcb-roundtrip fails: {reason}"));
                continue;
            }
        }
        if board_part.is_some_and(|part| !relative.contains(part)) {
            let next = (tally.sequences + per_board).min(count);
            skipped += next - tally.sequences;
            tally.sequences = next;
            continue;
        }
        let dir = work_root.join(format!("{index:02}"));
        let _ = fs::remove_dir_all(&dir);
        if let Err(e) = fs::create_dir_all(&dir) {
            tally.errors.push(format!("{relative}: {e}"));
            continue;
        }
        let files = std::iter::once(source.clone()).chain(["kicad_pro", "kicad_prl", "kicad_dru"].map(|e| source.with_extension(e)));
        for file in files.filter(|file| file.exists()) {
            let _ = fs::copy(&file, dir.join(file.file_name().expect("a file name")));
        }
        let board = dir.join(source.file_name().expect("a file name"));
        let mut engine = match Engine::open(&board) {
            Ok(engine) => engine,
            Err(e) => {
                tally.errors.push(format!("{relative}: does not open: {e}"));
                continue;
            }
        };
        let original = engine.design().render(DocId::Board);
        for _ in 0..per_board {
            if tally.sequences == count {
                break;
            }
            let number = tally.sequences;
            let mut rng = Rng::new(seed ^ hash(relative) ^ ((number as u64) << 24));
            let sequence = random_sequence(&mut engine, &mut rng);
            tally.sequences += 1;
            let name = format!("{relative} #{number}");
            let (unconnected, upgraded) = check_saved(&engine, &board, number % drc_every == 0);
            match unconnected {
                Some(Ok((lines, _))) if lines.is_empty() => tally.unconnected_equal += 1,
                Some(Ok((lines, fresh))) => tally.unconnected_different.push(format!(
                    "{name}: {} differences ({fresh} for a fresh build of the saved board), the first {}; {sequence:?}",
                    lines.len(),
                    lines.iter().take(4).cloned().collect::<Vec<_>>().join(" | ")
                )),
                Some(Err(e)) => tally.kicad_failed.push(format!("{name}: {e}")),
                None => {}
            }
            match upgraded {
                Ok(Resaved::Same) => tally.equal += 1,
                Ok(Resaved::ReloadOrder) => tally.reload_order += 1,
                Ok(Resaved::Reloaded(line)) => tally.reloaded.push(format!("{name}: {line}; {sequence:?}")),
                Ok(Resaved::MixedPatternLayers) => tally.mixed.push(format!("{name}: {sequence:?}")),
                Ok(Resaved::Different(_)) => {
                    let cause = culprit(&mut engine, &board, &sequence);
                    tally.different.push(format!("{name}: {cause}"));
                }
                Err(e) => tally.kicad_failed.push(format!("{name}: {e}")),
            }
            while engine.undo().is_some() {}
            if engine.design().render(DocId::Board) != original {
                tally.errors.push(format!("{name}: undo of the sequence does not give back the board"));
                break;
            }
        }
        println!("{relative}: {} sequences so far, {:.0} s", tally.sequences - skipped, started.elapsed().as_secs_f64());
    }
    println!(
        "pcb-edit-oracle: sequences {}, files equal {}, equal after KiCad's reload order {}, equal after a reload {}, tuning patterns on mixed layers {}, different {}; unconnected equal {}, different {}; kicad-cli failures {}; errors {}",
        tally.sequences - skipped,
        tally.equal,
        tally.reload_order,
        tally.reloaded.len(),
        tally.mixed.len(),
        tally.different.len(),
        tally.unconnected_equal,
        tally.unconnected_different.len(),
        tally.kicad_failed.len(),
        tally.errors.len()
    );
    for line in &tally.reloaded {
        println!("RELOADED {line}");
    }
    for line in &tally.mixed {
        println!("MIXED {line}");
    }
    for line in &tally.different {
        println!("DIFF {line}");
    }
    for line in &tally.unconnected_different {
        println!("UNCONNECTED {line}");
    }
    for line in &tally.kicad_failed {
        println!("KICAD-FAILED {line}");
    }
    for line in &tally.errors {
        println!("ERROR {line}");
    }
    let clean = tally.different.is_empty() && tally.unconnected_different.is_empty() && tally.errors.is_empty();
    if clean { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}

type Edge = (i32, (i32, i32), (i32, i32));

/// The unconnected edges as a sorted list of net and end positions, the smaller end first, so that two builds that
/// order co-located anchors differently compare equal.
fn edge_set(data: &ConnectivityData) -> Vec<Edge> {
    let mut edges: Vec<Edge> = data
        .unconnected_edges()
        .into_iter()
        .map(|e| {
            let (a, b) = ((e.source_pos.x, e.source_pos.y), (e.target_pos.x, e.target_pos.y));
            (e.net, a.min(b), a.max(b))
        })
        .collect();
    edges.sort();
    edges
}

fn report(name: &str, times: &mut [Duration]) {
    times.sort();
    let ms = |d: Duration| d.as_secs_f64() * 1000.0;
    println!("{name}: {} runs, median {:.2} ms, max {:.2} ms", times.len(), ms(times[times.len() / 2]), ms(times[times.len() - 1]));
}

/// Opens a board through `Engine`, moves single footprints with undo after each, and checks that the connectivity
/// that the commits kept equals a fresh build of the board.
pub fn bench(path: &str) -> ExitCode {
    let started = Instant::now();
    let mut engine = match Engine::open(Path::new(path)) {
        Ok(engine) => engine,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::FAILURE;
        }
    };
    println!("open: {:.2} s", started.elapsed().as_secs_f64());
    let ids: Vec<String> = engine.design().pcb().footprints.iter().take(20).map(|f| f.uuid.to_string()).collect();
    let (mut moves, mut undos) = (Vec::new(), Vec::new());
    for id in &ids {
        let call = Call { command: "item.move".to_string(), args: json!({ "ids": [id], "dx": 1_000_000 }) };
        let at = Instant::now();
        engine.apply_batch(&[call]).expect("a footprint moves");
        moves.push(at.elapsed());
        let at = Instant::now();
        engine.undo().expect("the move undoes");
        undos.push(at.elapsed());
    }
    report("move one footprint", &mut moves);
    report("undo", &mut undos);
    let calls: Vec<Call> = ids.iter().map(|id| Call { command: "item.move".to_string(), args: json!({ "ids": [id], "dy": 2_000_000 }) }).collect();
    engine.apply_batch(&calls).expect("the footprints move");
    let kept = edge_set(engine.design().connectivity().expect("a board has connectivity"));
    let mut board = engine.design().pcb().clone();
    let at = Instant::now();
    let fresh = edge_set(&ConnectivityData::build(&mut board));
    println!("fresh build: {:.2} s", at.elapsed().as_secs_f64());
    println!("unconnected edges: kept {}, fresh {}", kept.len(), fresh.len());
    if kept == fresh {
        ExitCode::SUCCESS
    } else {
        for edge in kept.iter().filter(|e| !fresh.contains(e)).take(5) {
            println!("only kept: {edge:?}");
        }
        for edge in fresh.iter().filter(|e| !kept.contains(e)).take(5) {
            println!("only fresh: {edge:?}");
        }
        ExitCode::FAILURE
    }
}

/// The queries that answer a KiCad action: selection is a query that returns ids.
const QUERY_ACTIONS: &[(&str, &str)] = &[
    ("board.expand_connection", "pcbnew.InteractiveSelection.SelectConnection"),
    ("board.select_net", "pcbnew.InteractiveSelection.SelectNet"),
    ("board.select_sheet", "pcbnew.InteractiveSelection.SelectOnSheet"),
    ("board.select_sheet", "pcbnew.InteractiveSelection.SelectSameSheet"),
    ("board.statistics", "pcbnew.InspectionTool.ShowBoardStatistics"),
    ("board.measure", "common.Interactive.measureTool"),
];

const INTERACTIVE: &str = "a step of an interactive tool; the command takes the final points and values";
const SIZE_LISTS: &str = "the toolbar's track and via size lists are frame state; the commands take a size or the first entry";
const LATER: &str = "not ported yet";
const DRC: &str = "runs the DRC engine's rule resolution; the drc stream is not on dev";

/// Why a board action that pcb-edit owns, or is nearest to, has no command. The first entry whose name is a prefix
/// of the action's name gives the reason.
const REASONS: &[(&str, &str)] = &[
    ("pcbnew.InteractiveDrawing.incWidth", INTERACTIVE),
    ("pcbnew.InteractiveDrawing.decWidth", INTERACTIVE),
    ("pcbnew.InteractiveDrawing.arcPosture", INTERACTIVE),
    ("pcbnew.InteractiveDrawing.deleteLastPoint", INTERACTIVE),
    ("pcbnew.InteractiveDrawing.closeOutline", INTERACTIVE),
    ("pcbnew.InteractiveDrawing.changeDimensionArrows", INTERACTIVE),
    ("pcbnew.InteractiveEdit.skip", INTERACTIVE),
    ("pcbnew.EditorControl.lineMode", "the angle snap mode is frame state; the commands take the corners that the mode would give"),
    ("pcbnew.EditorControl.angleSnapModeChanged", "the angle snap mode is frame state; the commands take the corners that the mode would give"),
    ("pcbnew.EditorControl.trackWidth", SIZE_LISTS),
    ("pcbnew.EditorControl.viaSize", SIZE_LISTS),
    ("pcbnew.EditorControl.autoTrackWidth", SIZE_LISTS),
    ("pcbnew.EditorControl.trackViaSizeChanged", SIZE_LISTS),
    ("pcbnew.Picker.", "interactive picking; an agent names ids and points"),
    ("pcbnew.InteractiveMove.", "an interactive move with a reference point; item.move and board_item.duplicate take the final offset"),
    ("pcbnew.InteractiveEdit.FindMove", "finds a footprint and starts an interactive move; the select queries and item.move do both steps"),
    ("pcbnew.InteractiveSelection.DeselectNet", "selection is a query and holds no state to remove items from"),
    ("pcbnew.InteractiveSelection.FilterSelection", "the filter argument of the selection queries"),
    ("pcbnew.Control.changeTrackLayer", "steps the active layer, which is frame state; item.set Layer sets a track's layer"),
    ("pcbnew.InteractiveEdit.properties", "the properties dialog: the item.properties query and item.set"),
    ("pcbnew.InteractiveEdit.duplicateIncrementPads", "the footprint editor's pad duplicate"),
    ("pcbnew.InteractiveDrawing.textbox", "the dialog grows the box to PCB_TEXTBOX::GetMinSize, which needs KIFONT::FONT::LinebreakText"),
    ("pcbnew.InteractiveDrawing.leader", "KiCad sets the leader's text in the dimension dialog right after the commit; not ported yet"),
    ("pcbnew.InteractiveDrawing.placeCharacteristics", "builds a table from the board characteristics; not ported yet"),
    ("pcbnew.InteractiveDrawing.placeStackup", "builds a table from the stackup; not ported yet"),
    ("pcbnew.InteractiveDrawing.placeImportedGraphics", "the graphics importers (DXF, SVG) are not ported"),
    ("pcbnew.InteractiveDrawing.ddImportGraphics", "the graphics importers (DXF, SVG) are not ported"),
    ("pcbnew.InteractiveEdit.editVertices", "the point editor's vertex dialog; not ported yet"),
    ("common.Control.magneticSnap", "the magnetic snap settings are frame state; board.snap takes them as arguments"),
    ("pcbnew.InspectionTool.InspectClearance", DRC),
    ("pcbnew.InspectionTool.InspectConstraints", DRC),
    ("pcbnew.InspectionTool.DiffFootprint", "FOOTPRINT::FootprintNeedsUpdate belongs to the drc stream's library_parity provider, not on dev"),
    ("pcbnew.EditorControl.highlight", "net highlighting is view state; board.select_net gives the items"),
    ("pcbnew.EditorControl.toggleLastNetHighlight", "net highlighting is view state; board.select_net gives the items"),
    ("pcbnew.EditorControl.toggleNetHighlight", "net highlighting is view state; board.select_net gives the items"),
    ("pcbnew.EditorControl.clearHighlight", "net highlighting is view state"),
    ("pcbnew.Control.localRatsnestTool", "the local ratsnest is view state; board.ratsnest with footprint gives its edges"),
    ("pcbnew.Control.hideDynamicRatsnest", "the dynamic ratsnest is view state of a move"),
    ("pcbnew.Control.updateLocalRatsnest", "the local ratsnest is view state; board.ratsnest with footprint gives its edges"),
    ("pcbnew.Control.showRatsnest", "ratsnest display is view state"),
    ("pcbnew.Control.ratsnestLineMode", "ratsnest display is view state"),
    ("pcbnew.Control.ratsnestModeCycle", "ratsnest display is view state"),
    ("pcbnew.", LATER),
];

/// The reason column of `parity`: another stream's work, or the pcb-edit reason.
fn parity_reason(action: &str, owner: &str) -> String {
    if !matches!(owner, "pcb-edit" | "unassigned (nearest: pcb-edit)" | "not in docs/parity") {
        return format!("work of `{owner}`");
    }
    REASONS.iter().find(|(prefix, _)| action.starts_with(prefix)).map_or(LATER, |(_, reason)| reason).to_string()
}

/// `cargo xtask pcb-edit-parity`: the board editor's KiCad actions per tool, and which engine command or query
/// does each, as Markdown for `docs/progress/pcb-edit.md`.
pub fn parity() -> ExitCode {
    use kelvin_engine::action::table::ACTIONS;
    use kelvin_engine::action::tool_action::ActionSource;
    use std::collections::BTreeMap;

    let mut done: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for def in kelvin_engine::core::COMMANDS {
        for &action in def.kicad_actions {
            done.entry(action).or_default().push(def.name);
        }
    }
    for &(query, action) in QUERY_ACTIONS {
        done.entry(action).or_default().push(query);
    }
    let board = |name: &str| name.starts_with("pcbnew.") || done.contains_key(name);
    let mut tools: BTreeMap<String, (usize, usize)> = BTreeMap::new();
    let mut rows = Vec::new();
    for action in ACTIONS.iter().filter(|action| action.source == ActionSource::Pcbnew && board(action.name) || done.contains_key(action.name)) {
        let tool = action.name.rsplit_once('.').map_or(action.name, |(tool, _)| tool).to_string();
        let entry = tools.entry(tool).or_default();
        entry.0 += 1;
        if let Some(names) = done.get(action.name) {
            entry.1 += 1;
            rows.push(format!("| `{}` | {} | {} |", action.name, action.get_friendly_name(), names.iter().map(|n| format!("`{n}`")).collect::<Vec<_>>().join(", ")));
        }
    }
    let (all, with): (usize, usize) = tools.values().fold((0, 0), |(a, w), (t, c)| (a + t, w + c));
    println!("Board actions: {all}; with a command or query: {with}; without: {}.\n", all - with);
    println!("| Tool | Actions | With a command |\n| --- | --- | --- |");
    for (tool, (total, covered)) in &tools {
        println!("| `{tool}` | {total} | {covered} |");
    }
    println!("\n| KiCad action | Name | Engine |\n| --- | --- | --- |");
    for row in rows {
        println!("{row}");
    }
    let owners = parity_owners();
    println!("\n| KiCad action without a command | Name | Stream | Reason |\n| --- | --- | --- | --- |");
    for action in ACTIONS.iter().filter(|action| action.source == ActionSource::Pcbnew && !done.contains_key(action.name)) {
        let owner = owners.get(action.name).map_or("not in docs/parity", String::as_str);
        println!("| `{}` | {} | {owner} | {} |", action.name, action.get_friendly_name(), parity_reason(action.name, owner));
    }
    ExitCode::SUCCESS
}

/// The stream of each board action in `docs/parity/02-actions-pcb.md`; for an unassigned one, the nearest stream of
/// `docs/parity/14-unassigned.md`.
fn parity_owners() -> std::collections::BTreeMap<String, String> {
    let parity = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../docs/parity");
    let rows = |file: &str, column: usize| -> Vec<(String, String)> {
        let text = fs::read_to_string(parity.join(file)).unwrap_or_default();
        text.lines()
            .filter_map(|line| {
                let cells: Vec<&str> = line.split('|').map(str::trim).collect();
                let name = cells.get(1..)?.iter().find_map(|cell| cell.split('`').nth(1).filter(|n| n.starts_with("pcbnew.")))?;
                Some((name.to_string(), cells.get(column)?.to_string()))
            })
            .collect()
    };
    let nearest: std::collections::BTreeMap<String, String> = rows("14-unassigned.md", 5).into_iter().collect();
    rows("02-actions-pcb.md", 3)
        .into_iter()
        .map(|(name, stream)| {
            let owner = match (stream.as_str(), nearest.get(&name)) {
                ("unassigned", Some(near)) => format!("unassigned (nearest: {near})"),
                _ => stream,
            };
            (name, owner)
        })
        .collect()
}
