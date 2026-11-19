use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;
use std::{env, fs};

use kelvin_engine::core::{Call, Engine};
use kelvin_engine::pcb::board::Board;
use kelvin_engine::pcb::generator::TuningPattern;
use kelvin_engine::pcb::track::BoardTrack;
use serde_json::json;

fn boards(dir: &Path, found: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    let mut paths: Vec<PathBuf> = entries.flatten().map(|entry| entry.path()).collect();
    paths.sort();
    for path in paths {
        if path.is_dir() {
            boards(&path, found);
        } else if path.extension().is_some_and(|e| e == "kicad_pcb") && fs::read_to_string(&path).is_ok_and(|text| text.contains("(generated")) {
            found.push(path);
        }
    }
}

/// Each track by what a rebuild must give back, with its count: the identifier is left out, since `createBoardItem`
/// makes a new one.
fn tracks(board: &Board) -> BTreeMap<String, usize> {
    let mut counts = BTreeMap::new();
    for track in &board.tracks {
        let key = match track {
            BoardTrack::Track(t) => format!("track {} {} {} {:?} {:?} {:?} {}", t.layer.0, t.net, t.width, t.start, t.mid, t.end, t.locked),
            BoardTrack::Via(v) => format!("via {} {:?}", v.net, v.pos),
        };
        *counts.entry(key).or_insert(0) += 1;
    }
    counts
}

fn surplus(a: &BTreeMap<String, usize>, b: &BTreeMap<String, usize>) -> usize {
    a.iter().map(|(key, count)| count.saturating_sub(b.get(key).copied().unwrap_or(0))).sum()
}

/// The properties of the pattern that differ after the rebuild.
fn differences(before: &TuningPattern, after: &TuningPattern) -> Vec<&'static str> {
    let fields: [(&'static str, bool); 16] = [
        ("origin", before.origin == after.origin),
        ("end", before.end == after.end),
        ("initial_side", before.initial_side == after.initial_side),
        ("last_status", before.status == after.status),
        ("max_amplitude", before.max_amplitude == after.max_amplitude),
        ("min_amplitude", before.min_amplitude == after.min_amplitude),
        ("min_spacing", before.spacing == after.spacing),
        ("target_length", before.target_length == after.target_length),
        ("target_delay", before.target_delay == after.target_delay),
        ("target_skew", before.target_skew == after.target_skew),
        ("last_track_width", before.track_width == after.track_width),
        ("last_diff_pair_gap", before.diff_pair_gap == after.diff_pair_gap),
        ("last_tuning_length", before.tuning_length == after.tuning_length),
        ("last_netname", before.last_net_name == after.last_net_name),
        ("base_line", before.base_line.as_ref().map(|c| &c.points) == after.base_line.as_ref().map(|c| &c.points)),
        ("base_line_coupled", before.base_line_coupled.as_ref().map(|c| &c.points) == after.base_line_coupled.as_ref().map(|c| &c.points)),
    ];
    fields.into_iter().filter(|(_, same)| !same).map(|(name, _)| name).collect()
}

/// The generators gate: `board.regenerate_generators` on each corpus board that holds a generator must give back the
/// tracks and the pattern properties that KiCad saved after its own last rebuild of each pattern. Argument: a part of
/// the board path, to run fewer boards.
pub fn compare(args: &[&str]) -> ExitCode {
    let root = PathBuf::from(env::var("KELVIN_REF").expect("KELVIN_REF is set in .cargo/config.toml")).join("kicad");
    let mut found = Vec::new();
    boards(&root.join("demos"), &mut found);
    boards(&root.join("qa/data"), &mut found);
    found.retain(|path| args.first().is_none_or(|filter| path.to_string_lossy().contains(filter)));

    let started = Instant::now();
    let (mut equal_boards, mut different_boards, mut failed_boards) = (0, 0, 0);
    let (mut generators, mut equal_patterns) = (0, 0);
    let mut fields: BTreeMap<&'static str, usize> = BTreeMap::new();

    for path in &found {
        let shown = path.strip_prefix(&root).unwrap_or(path).display().to_string();
        let board_started = Instant::now();
        let mut engine = match Engine::open(path) {
            Ok(engine) => engine,
            Err(error) => {
                failed_boards += 1;
                println!("{shown}: does not open: {error}");
                continue;
            }
        };
        let before = engine.design().pcb().clone();
        let call = Call { command: "board.regenerate_generators".into(), args: json!({}) };
        if let Err(error) = engine.apply_batch(&[call]) {
            failed_boards += 1;
            println!("{shown}: refused: {}", error.error);
            continue;
        }
        let after = engine.design().pcb();

        let mut equal = 0;
        for generator in &before.generators {
            let Some(rebuilt) = after.generators.iter().find(|g| g.uuid == generator.uuid) else { continue };
            let differing = differences(&generator.pattern, &rebuilt.pattern);
            if differing.is_empty() && rebuilt.members.len() == generator.members.len() {
                equal += 1;
            }
            for field in differing {
                *fields.entry(field).or_insert(0) += 1;
            }
            if rebuilt.members.len() != generator.members.len() {
                *fields.entry("member count").or_insert(0) += 1;
            }
        }
        generators += before.generators.len();
        equal_patterns += equal;

        let (old, new) = (tracks(&before), tracks(after));
        let (missing, extra) = (surplus(&old, &new), surplus(&new, &old));
        if args.first().is_some() {
            for generator in &before.generators {
                let Some(rebuilt) = after.generators.iter().find(|g| g.uuid == generator.uuid) else { continue };
                let (a, b) = (&generator.pattern, &rebuilt.pattern);
                println!(
                    "  {}: length {} -> {}, status {:?} -> {:?}, members {} -> {}, differs {:?}",
                    generator.uuid,
                    a.tuning_length,
                    b.tuning_length,
                    a.status,
                    b.status,
                    generator.members.len(),
                    rebuilt.members.len(),
                    differences(a, b)
                );
            }
            for (key, count) in &old {
                if *count > new.get(key).copied().unwrap_or(0) {
                    println!("  missing {key}");
                }
            }
            for (key, count) in &new {
                if *count > old.get(key).copied().unwrap_or(0) {
                    println!("  extra {key}");
                }
            }
        }
        if missing == 0 && extra == 0 && equal == before.generators.len() {
            equal_boards += 1;
        } else {
            different_boards += 1;
        }
        println!(
            "{shown}: generators {}, equal {equal}; tracks {} before, {} after, missing {missing}, extra {extra}; {:.1} s",
            before.generators.len(),
            before.tracks.len(),
            after.tracks.len(),
            board_started.elapsed().as_secs_f64()
        );
    }

    for (field, count) in &fields {
        println!("differs {count}: {field}");
    }
    println!(
        "generators-compare: boards {} (equal {equal_boards}, different {different_boards}, failed {failed_boards}); generators {generators}, equal {equal_patterns}; {:.1} s",
        found.len(),
        started.elapsed().as_secs_f64()
    );
    if different_boards == 0 && failed_boards == 0 { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}
