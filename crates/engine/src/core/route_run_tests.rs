use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use crate::geom::V2;
use crate::kiid::Kiid;
use crate::pcb::board::Board;
use crate::pcb::pad::PadAttrib;
use crate::pcb::track::BoardTrack;

use super::Engine;
use super::pcb_tests::call;
use super::route_critic_tests::{drc, on_disk};

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
}

fn uid(group: u32, index: u32) -> String {
    format!("cdcdcdcd-{group:04}-4000-8000-{index:012}")
}

fn pad(index: u32, at: (f64, f64), net: &str, tht: bool, w: f64, h: f64) -> String {
    let (kind, shape, drill, layers) = if tht { ("thru_hole", "circle", "(drill 0.5)", "*.Cu") } else { ("smd", "rect", "", "F.Cu") };
    let h = if tht { w } else { h };
    format!(
        "(footprint \"P\" (layer \"F.Cu\") (uuid \"{}\") (at {:.6} {:.6}) (pad \"1\" {kind} {shape} (at 0 0) (size {w:.6} {h:.6}) {drill} (layers \"{layers}\") (net \"{net}\") (uuid \"{}\"))) ",
        uid(1, index), at.0, at.1, uid(2, index)
    )
}

fn fuzz_board(seed: u64) -> String {
    scattered(seed, false)
}

fn scattered(seed: u64, dense: bool) -> String {
    let mut rng = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let mut items = format!("(gr_rect (start 96 96) (end 120 112) (stroke (width 0.05) (type default)) (fill no) (layer \"Edge.Cuts\") (uuid \"{}\")) ", uid(4, 1));
    let mut placed: Vec<(f64, f64, f64)> = Vec::new();
    let mut index = 0;
    let place = |rng: &mut Rng, placed: &mut Vec<(f64, f64, f64)>, r: f64| -> Option<(f64, f64)> {
        for _ in 0..200 {
            let at = (97.5 + rng.below(21_000) as f64 / 1000.0 + rng.below(999) as f64 / 1e6, 97.5 + rng.below(13_000) as f64 / 1000.0 + rng.below(999) as f64 / 1e6);
            if placed.iter().all(|&(x, y, other)| (x - at.0).hypot(y - at.1) > r + other + 0.21) {
                placed.push((at.0, at.1, r));
                return Some(at);
            }
        }
        None
    };
    let nets = if dense { 12 + rng.below(8) } else { 4 + rng.below(5) };
    for net in 0..nets {
        for _ in 0..2 {
            let tht = rng.below(4) == 0;
            let size = 0.4 + rng.below(8) as f64 / 10.0;
            if let Some(at) = place(&mut rng, &mut placed, size * 0.71) {
                items += &pad(index, at, &format!("N{net}"), tht, size, size);
                index += 1;
            }
        }
    }
    for wall in 0..(if dense { 160 + rng.below(100) } else { 20 + rng.below(50) }) {
        let tht = rng.below(3) == 0;
        let size = 0.3 + rng.below(18) as f64 / 10.0;
        if let Some(at) = place(&mut rng, &mut placed, size * 0.71) {
            let net = if dense { format!("W{wall}") } else { "WALL".to_string() };
            items += &pad(index, at, &net, tht, size, size);
            index += 1;
        }
    }
    items
}

fn run(engine: &mut Engine, args: Value) -> Value {
    engine.apply_batch(&[call("board.autoroute", args)]).unwrap().output.remove(0)
}

fn lines(board: &Board) -> Vec<String> {
    let mut found: Vec<String> = board
        .tracks
        .iter()
        .map(|track| match track {
            BoardTrack::Track(t) => format!("T {} {} {} {:?}-{:?}", t.net, t.layer.0, t.width, t.start, t.end),
            BoardTrack::Via(v) => format!("V {} {:?}", v.net, v.pos),
        })
        .collect();
    found.sort();
    found
}

fn vias_on_solder_pads(board: &Board, new: &dyn Fn(&Kiid) -> bool) -> Vec<String> {
    let mut found = Vec::new();
    for track in board.tracks.iter() {
        let BoardTrack::Via(via) = track else { continue };
        if !new(&via.uuid) {
            continue;
        }
        let radius = via.width(crate::pcb::layer::F_CU) / 2;
        for footprint in board.footprints.iter() {
            for pad in footprint.pads.iter().filter(|pad| matches!(pad.attribute, PadAttrib::Smd | PadAttrib::Conn)) {
                if pad.hit_test(via.pos, radius, 5_000) {
                    let (mut miss, mut hit) = (-1, radius);
                    while hit - miss > 1 {
                        let middle = (miss + hit) / 2;
                        if pad.hit_test(via.pos, middle, 5_000) { hit = middle } else { miss = middle }
                    }
                    found.push(format!("via {:?} of net {} overlaps pad at {:?} of net {} by {} um (hole {} um from the pad)", (via.pos.x, via.pos.y), via.net, (pad.pos.x, pad.pos.y), pad.net, (radius - hit) / 1000, (hit - via.padstack.drill.size.x / 2) / 1000));
                }
            }
        }
    }
    found
}

fn added(before: &BTreeMap<String, usize>, after: &BTreeMap<String, usize>) -> Vec<String> {
    after
        .iter()
        .filter(|&(code, &count)| code != "UnconnectedItems" && count > before.get(code).copied().unwrap_or(0))
        .map(|(code, &count)| format!("{code} +{}", count - before.get(code).copied().unwrap_or(0)))
        .collect()
}

fn range() -> std::ops::Range<u64> {
    let read = |name: &str, otherwise| std::env::var(name).ok().and_then(|value| value.parse().ok()).unwrap_or(otherwise);
    let first = read("ROUTE_SEED_FIRST", 1);
    first..first + read("ROUTE_SEEDS", 40)
}

#[test]
#[ignore = "release: same function as the other fuzz-autoroute cases, differs only in input and expected output"]
fn fuzz_autoroute_adds_no_violation_and_repeats() {
    let mut faults = Vec::new();
    let (mut routed, mut connections, mut necks) = (0u64, 0u64, 0u64);
    for seed in range() {
        let items = fuzz_board(seed);
        let (mut engine, path) = on_disk(&format!("run-fuzz-{seed}"), &items, "", "{}");
        let before = drc(&path);
        let had = lines(engine.design().pcb());
        let started = std::time::Instant::now();
        let output = run(&mut engine, json!({}));
        let took = started.elapsed();
        let first = lines(engine.design().pcb());
        let vias = vias_on_solder_pads(engine.design().pcb(), &|_| true);
        let total = output["connections"].as_u64().unwrap();
        let done = output["routed"].as_u64().unwrap();
        routed += done;
        connections += total;
        necks += output["failed"].as_array().unwrap().iter().filter(|failure| failure.get("neck").is_some()).count() as u64;
        engine.save().unwrap();
        let after = drc(&path);
        let new = added(&before, &after);
        if !new.is_empty() {
            faults.push(format!("seed {seed}: DRC added {new:?}"));
        }
        if !vias.is_empty() {
            faults.push(format!("seed {seed}: {vias:?}"));
        }
        let open = |found: &BTreeMap<String, usize>| found.get("UnconnectedItems").copied().unwrap_or(0) as u64;
        if open(&after) + done != open(&before) {
            faults.push(format!("seed {seed}: unconnected {} -> {} but routed {done}", open(&before), open(&after)));
        }
        if !had.iter().all(|line| first.contains(line)) {
            faults.push(format!("seed {seed}: existing copper changed"));
        }
        let (mut again, _) = on_disk(&format!("run-again-{seed}"), &items, "", "{}");
        run(&mut again, json!({}));
        if lines(again.design().pcb()) != first {
            faults.push(format!("seed {seed}: a second run gives other copper"));
        }
        if took.as_secs() > 60 {
            faults.push(format!("seed {seed}: took {took:?}"));
        }
        println!("seed {seed}: {done}/{total} in {took:?}");
    }
    println!("routed {routed}/{connections}, necks {necks}");
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

#[test]
#[ignore = "release: checks no new DRC violation and existing copper survives the autoroute"]
fn channels_near_the_exact_width_add_no_violation() {
    let mut faults = Vec::new();
    let rules = "(version 1)\n(rule w (constraint track_width (min 0.8mm) (opt 0.8mm)))\n(rule c (constraint clearance (min 0.4mm)))\n";
    let mut rng = Rng(77);
    for round in 0..40u32 {
        let gap = 1.6 + (rng.below(121) as f64 - 20.0) / 1000.0 / 4.0;
        let middle = 100.0 + rng.below(50_000) as f64 / 1e6;
        let skew = rng.below(2_000) as f64 / 1000.0 - 1.0;
        let items = [
            pad(1, (94.0, 100.0 + skew), "N", false, 0.8, 0.8),
            pad(2, (106.0, 100.0 - skew), "N", false, 0.8, 0.8),
            pad(3, (100.0, middle - 15.0 - gap / 2.0), "P", true, 30.0, 30.0),
            pad(4, (100.0, middle + 15.0 + gap / 2.0), "Q", true, 30.0, 30.0),
        ]
        .concat();
        let (mut engine, path) = on_disk(&format!("run-channel-{round}"), &items, rules, "{}");
        let before = drc(&path);
        let output = run(&mut engine, json!({ "nets": ["N"] }));
        engine.save().unwrap();
        let new = added(&before, &drc(&path));
        if !new.is_empty() {
            faults.push(format!("gap {gap:.6} middle {middle:.6} skew {skew}: DRC added {new:?}"));
        }
        if gap >= 1.601 && output["routed"] != 1 {
            faults.push(format!("gap {gap:.6} middle {middle:.6} skew {skew}: not routed: {}", output["failed"][0]["reason"]));
        }
        if gap < 1.599 && output["routed"] != 0 {
            faults.push(format!("gap {gap:.6}: routed through a channel that is too narrow"));
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

#[test]
#[ignore = "release: hang/liveness guard over 6000 segments with no assert; costly DRC build, release-tier"]
fn a_from_to_rule_on_an_open_connection_ends() {
    let named = |index: u32, reference: &str, at: (f64, f64), net: &str| {
        format!(
            "(footprint \"P\" (layer \"F.Cu\") (uuid \"{}\") (at {} {}) (property \"Reference\" \"{reference}\" (at 0 0 0) (layer \"F.SilkS\") (hide yes)) (pad \"1\" smd rect (at 0 0) (size 0.5 0.5) (layers \"F.Cu\") (net \"{net}\") (uuid \"{}\"))) ",
            uid(1, index), at.0, at.1, uid(2, index)
        )
    };
    let mut items = [named(1, "U1", (100.0, 100.0), "A"), named(2, "U2", (110.0, 100.0), "A")].concat();
    for k in 0..6000u32 {
        let x = 100.0 + f64::from(k % 100) * 0.6;
        let y = 105.0 + f64::from(k / 100) * 0.5;
        items += &format!("(segment (start {x:.3} {y:.3}) (end {:.3} {y:.3}) (width 0.2) (layer \"F.Cu\") (net \"B\") (uuid \"{}\")) ", x + 0.3, uid(3, k));
    }
    let rules = "(version 1)\n(rule ft (condition \"A.fromTo('U1', 'U2')\") (constraint length (max 5mm)))\n";
    let (_engine, path) = on_disk("run-fromto-open", &items, rules, "{}");
    let started = std::time::Instant::now();
    let found = drc(&path);
    println!("{:?} in {:?}", found, started.elapsed());
}

fn four_layers(name: &str, items: &str) -> (Engine, PathBuf) {
    let dir = crate::test_ref::scratch(&format!("route-run-{name}"));
    let file = dir.join("b.kicad_pcb");
    let text = format!(
        "(kicad_pcb (version 20260206) (generator \"pcbnew\") (generator_version \"10.0\") (general (thickness 1.6)) (paper \"A4\") (layers (0 \"F.Cu\" signal) (4 \"In1.Cu\" signal) (6 \"In2.Cu\" signal) (2 \"B.Cu\" signal) (25 \"Edge.Cuts\" user)) (setup) {items})"
    );
    std::fs::write(&file, text).unwrap();
    std::fs::write(dir.join("b.kicad_pro"), "{}").unwrap();
    (Engine::open(&file).unwrap(), file)
}

fn open_after_refill(path: &Path) -> usize {
    drc(path).get("UnconnectedItems").copied().unwrap_or(0)
}

#[test]
fn plane_pour_whole_cases() {
    let cases: [(&str, fn()); 2] = [("a_plane_layer_taken_as_second_choice_keeps_the_pour_whole", || {
                let plane = |layer: &str, index: u32| {
                    format!(
                        "(zone (net \"GND\") (layer \"{layer}\") (uuid \"{}\") (hatch edge 0.5) (connect_pads yes (clearance 0.2)) (min_thickness 0.2) (fill yes (thermal_gap 0.3) (thermal_bridge_width 0.3)) (polygon (pts (xy 96 96) (xy 120 96) (xy 120 112) (xy 96 112)))) ",
                        uid(5, index)
                    )
                };
                let mut items = format!("(gr_rect (start 96 96) (end 120 112) (stroke (width 0.05) (type default)) (fill no) (layer \"Edge.Cuts\") (uuid \"{}\")) ", uid(4, 1));
                items += &plane("In1.Cu", 1);
                items += &plane("In2.Cu", 2);
                items += &pad(1, (108.0, 97.0), "GND", true, 1.0, 1.0);
                items += &pad(2, (108.0, 111.0), "GND", true, 1.0, 1.0);
                items += &pad(3, (99.0, 104.0), "S", true, 1.0, 1.0);
                items += &pad(4, (117.0, 104.0), "S", true, 1.0, 1.0);
                for (index, layer) in [(1u32, "F.Cu"), (2, "B.Cu")] {
                    items += &format!("(segment (start 108 96.2) (end 108 111.8) (width 0.3) (locked yes) (layer \"{layer}\") (net \"W\") (uuid \"{}\")) ", uid(3, index));
                }
                let (mut engine, path) = four_layers("plane", &items);
                engine.apply_batch(&[call("zone.fill", json!({}))]).unwrap();
                engine.save().unwrap();
                let before = open_after_refill(&path);
                let output = run(&mut engine, json!({ "nets": ["S"] }));
                engine.save().unwrap();
                let after = open_after_refill(&path);
                let on: Vec<i32> = engine.design().pcb().tracks.iter().filter_map(|track| match track { BoardTrack::Track(t) if !t.locked => Some(t.layer.0), _ => None }).collect();
                println!("open {before} -> {after}; layers {on:?}; {output}");
                assert_eq!(after + output["routed"].as_u64().unwrap() as usize, before, "the pour lost a connection");
                        }),
        ("the_only_ground_plane_is_not_split_by_a_route_on_it", || {
                let mut items = format!("(gr_rect (start 96 96) (end 120 112) (stroke (width 0.05) (type default)) (fill no) (layer \"Edge.Cuts\") (uuid \"{}\")) ", uid(4, 1));
                items += &format!(
                    "(zone (net \"GND\") (layer \"In1.Cu\") (uuid \"{}\") (hatch edge 0.5) (connect_pads yes (clearance 0.2)) (min_thickness 0.2) (fill yes (thermal_gap 0.3) (thermal_bridge_width 0.3)) (polygon (pts (xy 96 96) (xy 120 96) (xy 120 112) (xy 96 112)))) ",
                    uid(5, 1)
                );
                items += &pad(1, (108.0, 97.0), "GND", true, 1.0, 1.0);
                items += &pad(2, (108.0, 111.0), "GND", true, 1.0, 1.0);
                items += &pad(3, (96.9, 104.0), "S", true, 0.8, 0.8);
                items += &pad(4, (119.1, 104.0), "S", true, 0.8, 0.8);
                for (index, layer) in [(1u32, "F.Cu"), (2, "B.Cu"), (3, "In2.Cu")] {
                    items += &format!("(segment (start 108 96.2) (end 108 111.8) (width 0.3) (locked yes) (layer \"{layer}\") (net \"W\") (uuid \"{}\")) ", uid(3, index));
                }
                let (mut engine, path) = four_layers("one-plane", &items);
                engine.apply_batch(&[call("zone.fill", json!({}))]).unwrap();
                engine.save().unwrap();
                let before = open_after_refill(&path);
                let output = run(&mut engine, json!({ "nets": ["S"] }));
                engine.save().unwrap();
                let after = open_after_refill(&path);
                println!("open {before} -> {after}; routed {}; failed {}", output["routed"], output["failed"]);
                assert_eq!(after + output["routed"].as_u64().unwrap() as usize, before, "the pour lost a connection: {output}");
                        }),
    ];
    for (label, case) in cases {
        if let Err(payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(case)) {
            panic!("case {label}: {}", payload.downcast_ref::<String>().map_or_else(|| payload.downcast_ref::<&str>().map_or("panic".to_owned(), |m| (*m).to_owned()), Clone::clone));
        }
    }
}

fn corpus_boards() -> Vec<PathBuf> {
    std::env::var("ROUTE_BOARDS").map(|list| list.split(',').map(PathBuf::from).collect()).unwrap_or_default()
}

fn copy_project(board: &Path, to: &Path) -> PathBuf {
    let _ = std::fs::remove_dir_all(to);
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(board.parent().unwrap()).unwrap().flatten() {
        if entry.path().is_file() {
            std::fs::copy(entry.path(), to.join(entry.file_name())).unwrap();
        }
    }
    to.join(board.file_name().unwrap())
}

#[test]
#[ignore = "sweep: ROUTE_BOARDS=<comma list of board files> cargo test -p kelvin-engine --lib corpus_runs_keep_existing_copper_and_print_a_digest -- --ignored"]
fn corpus_runs_keep_existing_copper_and_print_a_digest() {
    let count: usize = std::env::var("ROUTE_NETS").ok().and_then(|value| value.parse().ok()).unwrap_or(20);
    let mut faults = Vec::new();
    for source in corpus_boards() {
        let name = source.file_stem().unwrap().to_string_lossy().into_owned();
        let file = copy_project(&source, &crate::test_ref::scratch(&format!("route-corpus-{name}")));
        let mut engine = Engine::open(&file).unwrap();
        let board = engine.design().pcb().clone();
        let mut nets: Vec<i32> = board.tracks.iter().map(BoardTrack::net).filter(|&net| net > 0).collect();
        nets.sort_unstable();
        nets.dedup();
        let nets: Vec<i32> = nets.into_iter().step_by(3).take(count).collect();
        let gone: Vec<String> = board.tracks.iter().filter(|track| nets.contains(&track.net())).enumerate().filter(|(index, _)| index % 3 == 0).map(|(_, track)| track.uuid().to_string()).collect();
        engine.apply_batch(&[call("board_item.delete", json!({ "ids": gone }))]).unwrap();
        engine.save().unwrap();
        let before = drc(&file);
        let had: BTreeMap<Kiid, String> = engine.design().pcb().tracks.iter().map(|track| (track.uuid(), format!("{track:?}"))).collect();
        let names: Vec<String> = nets.iter().map(|&net| board.nets[net as usize].clone()).collect();
        let started = std::time::Instant::now();
        let output = run(&mut engine, json!({ "nets": names }));
        let took = started.elapsed();
        let now: BTreeMap<Kiid, String> = engine.design().pcb().tracks.iter().map(|track| (track.uuid(), format!("{track:?}"))).collect();
        let changed = had.iter().filter(|(id, line)| now.get(id) != Some(line)).count();
        let vias = vias_on_solder_pads(engine.design().pcb(), &|id| !had.contains_key(id));
        let copper = lines(engine.design().pcb());
        let digest = copper.iter().flat_map(|line| line.bytes()).fold(0xcbf2_9ce4_8422_2325u64, |hash, byte| (hash ^ u64::from(byte)).wrapping_mul(0x100_0000_01b3));
        engine.save().unwrap();
        let after = drc(&file);
        let new = added(&before, &after);
        let open = |found: &BTreeMap<String, usize>| found.get("UnconnectedItems").copied().unwrap_or(0);
        let done = output["routed"].as_u64().unwrap() as usize;
        println!("DIGEST {name} {digest:016x} routed {done}/{} in {took:?}; changed {changed}; added {new:?}; vias on solder pads {}; open {} -> {}", output["connections"], vias.len(), open(&before), open(&after));
        for via in &vias {
            println!("  {name}: {via}");
        }
        if changed > 0 || !new.is_empty() || !vias.is_empty() || open(&after) + done > open(&before) {
            faults.push(format!("{name}: changed {changed}, added {new:?}, vias on pads {}, open {} -> {} routed {done}", vias.len(), open(&before), open(&after)));
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

fn corridor(name: &str) -> (Engine, PathBuf) {
    let edge = format!("(gr_rect (start 90 90) (end 110 110) (stroke (width 0.05) (type default)) (fill no) (layer \"Edge.Cuts\") (uuid \"{}\")) ", uid(4, 1));
    let items = [
        edge,
        pad(1, (100.0, 96.495), "W", false, 8.0, 5.81),
        pad(7, (100.0, 91.5), "U", false, 8.0, 3.0),
        pad(2, (100.0, 105.0), "V", false, 8.0, 8.8),
        pad(3, (94.5, 100.0), "A", false, 0.4, 0.4),
        pad(4, (105.5, 100.0), "A", false, 0.4, 0.4),
        pad(5, (92.0, 100.3), "B", false, 0.4, 0.4),
        pad(6, (108.0, 100.3), "B", false, 0.4, 0.4),
    ]
    .concat();
    on_disk(name, &items, "(version 1)\n(rule short (condition \"A.NetName == 'A'\") (constraint length (max 5mm)))\n", "{}")
}

#[test]
fn a_refused_net_that_a_later_shove_moved_does_not_fail_the_run_or_stay_on_the_board() {
    let (mut control, _) = corridor("run-corridor-control");
    let walk = run(&mut control, json!({ "nets": ["B"], "vias": false }));
    println!("B alone: {walk}");
    let (mut both, _) = on_disk(
        "run-corridor-norule",
        &["(gr_rect (start 90 90) (end 110 110) (stroke (width 0.05) (type default)) (fill no) (layer \"Edge.Cuts\") (uuid \"cdcdcdcd-0004-4000-8000-000000000001\")) ".to_string(), pad(1, (100.0, 96.495), "W", false, 8.0, 5.81), pad(7, (100.0, 91.5), "U", false, 8.0, 3.0), pad(2, (100.0, 105.0), "V", false, 8.0, 8.8), pad(3, (94.5, 100.0), "A", false, 0.4, 0.4), pad(4, (105.5, 100.0), "A", false, 0.4, 0.4), pad(5, (92.0, 100.3), "B", false, 0.4, 0.4), pad(6, (108.0, 100.3), "B", false, 0.4, 0.4)].concat(),
        "",
        "{}",
    );
    let free = run(&mut both, json!({ "vias": false, "shove": true }));
    println!("both, no rule: {free}");
    let (mut engine, path) = corridor("run-corridor");
    let before = drc(&path);
    let outcome = engine.apply_batch(&[call("board.autoroute", json!({ "vias": false, "shove": true }))]);
    let mut output = outcome.map_err(|error| format!("the whole run failed: {error:?}")).unwrap().output.remove(0);
    let output = output.take();
    println!("both, A refused: {output}; copper {:?}", lines(engine.design().pcb()));
    engine.save().unwrap();
    let after = drc(&path);
    assert!(added(&before, &after).is_empty(), "{:?}", added(&before, &after));
    let board = engine.design().pcb();
    let stray = board.tracks.iter().filter(|track| board.nets[track.net() as usize] == "A").count();
    assert_eq!(stray, 0, "A is reported as failed but {stray} tracks of it are on the board: {output}");
}


#[test]
#[ignore = "release: same function as the other fuzz-autoroute cases, differs only in input and expected output"]
fn dense_fuzz_adds_no_violation_and_repeats() {
    let mut faults = Vec::new();
    let (mut routed, mut connections, mut necks) = (0u64, 0u64, 0u64);
    for seed in range() {
        let items = scattered(seed, true);
        let (mut engine, path) = on_disk(&format!("run-dense-{seed}"), &items, "", "{}");
        let before = drc(&path);
        let started = std::time::Instant::now();
        let output = run(&mut engine, json!({}));
        let took = started.elapsed();
        let first = lines(engine.design().pcb());
        let vias = vias_on_solder_pads(engine.design().pcb(), &|_| true);
        let (done, total) = (output["routed"].as_u64().unwrap(), output["connections"].as_u64().unwrap());
        routed += done;
        connections += total;
        necks += output["failed"].as_array().unwrap().iter().filter(|failure| failure.get("neck").is_some()).count() as u64;
        engine.save().unwrap();
        let after = drc(&path);
        let new = added(&before, &after);
        if !new.is_empty() {
            faults.push(format!("seed {seed}: DRC added {new:?}"));
        }
        if !vias.is_empty() {
            faults.push(format!("seed {seed}: {vias:?}"));
        }
        let open = |found: &BTreeMap<String, usize>| found.get("UnconnectedItems").copied().unwrap_or(0) as u64;
        if open(&after) + done != open(&before) {
            faults.push(format!("seed {seed}: unconnected {} -> {} but routed {done}", open(&before), open(&after)));
        }
        let (mut again, _) = on_disk(&format!("run-denseagain-{seed}"), &items, "", "{}");
        run(&mut again, json!({}));
        if lines(again.design().pcb()) != first {
            faults.push(format!("seed {seed}: a second run gives other copper"));
        }
        if took.as_secs() > 60 {
            faults.push(format!("seed {seed}: took {took:?}"));
        }
        println!("dense seed {seed}: {done}/{total} in {took:?}");
    }
    println!("dense routed {routed}/{connections}, necks {necks}");
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

#[test]
#[ignore = "release: checks no new DRC violation and existing copper survives the autoroute"]
fn a_proven_neck_stands_on_the_board_that_the_run_left() {
    let mut faults = Vec::new();
    let mut proven = 0;
    for seed in range() {
        let (mut engine, path) = on_disk(&format!("run-proven-{seed}"), &scattered(seed, true), "", "{}");
        let output = run(&mut engine, json!({}));
        for failure in output["failed"].as_array().unwrap().iter().filter(|failure| failure["neck"]["proven"] == true) {
            proven += 1;
            let net = failure["net"].as_str().unwrap();
            engine.save().unwrap();
            let before = drc(&path);
            let single = run(&mut engine, json!({ "nets": [net], "field": false }));
            engine.save().unwrap();
            if single["routed"].as_u64().unwrap() > 0 && added(&before, &drc(&path)).is_empty() {
                faults.push(format!("seed {seed} net {net}: 'proven' {} um short, but the fixed variants then route it with a clean DRC", failure["neck"]["short_nm"].as_i64().unwrap() / 1000));
            }
        }
    }
    println!("{proven} proven necks asked again");
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

#[test]
fn the_via_ban_refuses_every_point_that_overlaps_a_solder_pad() {
    let (engine, _) = on_disk("run-ban", &fuzz_board(28), "", "{}");
    let board = engine.design().pcb();
    let ban = super::pcb_route_limits::ViaBan::of(board, &[], 600_000, 300_000, 250_000);
    let at = V2::new(111_978_596, 97_815_393);
    let hit = board.footprints.iter().flat_map(|footprint| footprint.pads.iter()).filter(|pad| matches!(pad.attribute, PadAttrib::Smd | PadAttrib::Conn)).find(|pad| pad.hit_test(at, 300_000, 5_000));
    let pad = hit.expect("the position overlaps a solder pad");
    println!("pad at {:?}, radius {}, ban says clear: {}", pad.pos, pad.bounding_radius(5_000), ban.clear(at));
    assert!(!ban.clear(at), "the ban accepts a via that hit_test puts on the pad at {:?}", pad.pos);
}

#[test]
fn a_route_refused_for_a_rule_does_not_keep_the_neck_of_an_earlier_pass() {
    let (mut engine, _) = corridor("run-stale-neck");
    let output = run(&mut engine, json!({ "vias": false, "shove": true }));
    let stale: Vec<String> = output["failed"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|failure| failure["reason"].as_str().unwrap().starts_with("the route would break a design rule") && failure.get("neck").is_some())
        .map(|failure| format!("{} failed for '{}' and shows a neck {}", failure["net"], failure["reason"], failure["neck"]))
        .collect();
    assert!(stale.is_empty(), "{}", stale.join("\n"));
}


#[test]
fn no_via_below_the_board_minimum_is_added() {
    let items = [
        format!("(gr_rect (start 96 96) (end 120 112) (stroke (width 0.05) (type default)) (fill no) (layer \"Edge.Cuts\") (uuid \"{}\")) ", uid(4, 1)),
        pad(1, (100.0, 104.0), "A", false, 1.0, 1.0),
        pad(2, (114.0, 104.0), "A", false, 1.0, 1.0).replace("(layers \"F.Cu\")", "(layers \"B.Cu\")"),
    ]
    .concat();
    let project = r#"{"meta":{"filename":"b.kicad_pro","version":3},"board":{"design_settings":{"rules":{"min_via_diameter":1.5,"min_via_annular_width":0.3}}},"net_settings":{"classes":[{"name":"Default","clearance":0.2,"track_width":0.2,"via_diameter":0.6,"via_drill":0.3,"priority":2147483647}],"meta":{"version":4}}}"#;
    let (mut engine, path) = on_disk("run-minvia", &items, "", project);
    let before = drc(&path);
    let output = run(&mut engine, json!({}));
    engine.save().unwrap();
    let new = added(&before, &drc(&path));
    println!("file {}; routed {}; vias {}; added {new:?}", path.display(), output["routed"], output["vias"]);
    assert!(new.is_empty(), "the autorouter added {new:?} and reports {} routed", output["routed"]);
}

#[test]
#[ignore = "release: checks no new DRC violation and existing copper survives the autoroute"]
fn cancel_midway_then_undo_then_the_full_run_repeats() {
    let mut faults = Vec::new();
    for seed in 1..13u64 {
        let items = scattered(seed, true);
        let (mut engine, path) = on_disk(&format!("run-cancel-{seed}"), &items, "", "{}");
        let before = drc(&path);
        let text = crate::pcb::write_board(engine.design().pcb());
        run(&mut engine, json!({}));
        let full = lines(engine.design().pcb());
        engine.undo().unwrap();
        if crate::pcb::write_board(engine.design().pcb()) != text {
            faults.push(format!("seed {seed}: undo does not give the board text back"));
        }
        let input = engine.autoroute_input(&json!({})).unwrap();
        let job = std::sync::Arc::new(super::job::Job::default());
        let watched = job.clone();
        let stop_after = 1 + seed as usize % 6;
        let watcher = std::thread::spawn(move || loop {
            let (done, total) = watched.progress();
            if total > 0 && (done >= stop_after || done >= total) {
                watched.cancel();
                return;
            }
            std::hint::spin_loop();
        });
        let done = input.run(&job).unwrap();
        watcher.join().unwrap();
        assert!(engine.hand_over_autorouted(done));
        let output = engine.apply_batch(&[call("board.merge_autorouted", json!({}))]).unwrap().output.remove(0);
        engine.save().unwrap();
        let after = drc(&path);
        let new = added(&before, &after);
        let open = |found: &BTreeMap<String, usize>| found.get("UnconnectedItems").copied().unwrap_or(0) as u64;
        if !new.is_empty() || open(&after) + output["routed"].as_u64().unwrap() != open(&before) {
            faults.push(format!("seed {seed}: cancelled run added {new:?}, open {} -> {}, routed {}", open(&before), open(&after), output["routed"]));
        }
        if output["routed"].as_u64().unwrap() > 0 {
            engine.undo().unwrap();
        }
        run(&mut engine, json!({}));
        if lines(engine.design().pcb()) != full {
            faults.push(format!("seed {seed}: the full run after a cancelled run and its undo gives other copper"));
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

#[test]
fn a_via_that_no_size_makes_legal_is_not_placed_and_the_rule_is_named() {
    let items = [pad(1, (100.0, 104.0), "A", false, 1.0, 1.0), pad(2, (114.0, 104.0), "A", false, 1.0, 1.0).replace("(layers \"F.Cu\")", "(layers \"B.Cu\")")].concat();
    let project = r#"{"meta":{"filename":"b.kicad_pro","version":3},"board":{"design_settings":{"rules":{"min_via_annular_width":0.2}}},"net_settings":{"classes":[{"name":"Default","clearance":0.2,"track_width":0.2,"via_diameter":0.6,"via_drill":0.3,"priority":2147483647}],"meta":{"version":4}}}"#;
    let (mut engine, path) = on_disk("run-annular", &items, "", project);
    let before = drc(&path);
    let output = run(&mut engine, json!({}));
    engine.save().unwrap();
    assert!(added(&before, &drc(&path)).is_empty(), "{output}");
    assert_eq!(output["routed"], 0, "{output}");
    assert!(output["failed"][0]["reason"].as_str().unwrap().to_lowercase().contains("annular"), "{output}");
}

#[test]
fn a_neck_beside_a_via_names_the_layer_that_has_no_room() {
    let mut index = 0;
    let mut wall = |layer: &str, a: (f64, f64), b: (f64, f64)| {
        index += 1;
        format!("(segment (start {} {}) (end {} {}) (width 0.2) (locked yes) (layer \"{layer}\") (net \"W\") (uuid \"{}\")) ", a.0, a.1, b.0, b.1, uid(3, index))
    };
    let mut items = String::new();
    for (layer, half) in [("F.Cu", 0.8), ("B.Cu", 0.78)] {
        for side in [-half, half] {
            items += &wall(layer, (98.0, 100.0 + side), (108.0, 100.0 + side));
        }
        for x in [98.0, 108.0] {
            items += &wall(layer, (x, 100.0 - half), (x, 100.0 + half));
        }
    }
    items += &pad(1, (99.0, 100.0), "A", false, 0.7, 0.7);
    items += &pad(2, (107.0, 100.0), "A", false, 0.7, 0.7).replace("(layers \"F.Cu\")", "(layers \"B.Cu\")");
    let rules = "(version 1)\n(rule wide (constraint track_width (min 1mm) (opt 1mm)))\n";
    let (mut engine, _) = on_disk("run-far-layer", &items, rules, "{}");
    let output = run(&mut engine, json!({ "nets": ["A"] }));
    assert_eq!(output["routed"], 0, "{output}");
    assert_eq!(output["failed"][0]["neck"]["layer"], "B.Cu", "{output}");
}

#[test]
fn a_class_drill_under_the_board_minimum_gives_a_via_with_the_minimum_drill() {
    let items = [pad(1, (100.0, 104.0), "A", false, 1.0, 1.0), pad(2, (114.0, 104.0), "A", false, 1.0, 1.0).replace("(layers \"F.Cu\")", "(layers \"B.Cu\")")].concat();
    let project = r#"{"meta":{"filename":"b.kicad_pro","version":3},"board":{"design_settings":{"rules":{"min_through_hole_diameter":0.508}}},"net_settings":{"classes":[{"name":"Default","clearance":0.2,"track_width":0.2,"via_diameter":0.8,"via_drill":0.4,"priority":2147483647}],"meta":{"version":4}}}"#;
    let (mut engine, path) = on_disk("run-drill", &items, "", project);
    let before = drc(&path);
    let output = run(&mut engine, json!({}));
    engine.save().unwrap();
    assert!(added(&before, &drc(&path)).is_empty(), "{output}");
    assert_eq!(output["routed"], 1, "{output}");
    let drills: Vec<i32> = engine.design().pcb().tracks.iter().filter_map(|track| match track { BoardTrack::Via(via) => Some(via.padstack.drill.size.x), BoardTrack::Track(_) => None }).collect();
    assert_eq!(drills, [508_000], "{output}");
}

#[test]
fn seed_28_puts_no_via_on_a_solder_pad() {
    let mut by_default = Vec::new();
    for (name, args) in [("run-s28a", json!({})), ("run-s28b", json!({ "variants": false })), ("run-s28c", json!({ "field": false }))] {
        let (mut engine, _) = on_disk(name, &fuzz_board(28), "", "{}");
        let output = run(&mut engine, args.clone());
        let found = vias_on_solder_pads(engine.design().pcb(), &|_| true);
        println!("{args}: routed {} of {}, {found:?}", output["routed"], output["connections"]);
        if name == "run-s28a" {
            by_default = found;
        }
    }
    assert!(by_default.is_empty(), "{by_default:?}");
}
