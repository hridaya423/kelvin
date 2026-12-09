use serde_json::json;

use super::pcb_tests::call;
use super::{CourtyardFacts, DocId, Engine};
use crate::pcb::board::Board;

fn courtyard_texts(facts: &CourtyardFacts) -> Vec<String> {
    facts.courtyards().map(|courtyard| format!("{courtyard:?}")).collect()
}

fn assert_equals_fresh(label: &str, facts: &CourtyardFacts, board: &Board) {
    let fresh = CourtyardFacts::build(board, facts.max_error());
    assert_eq!(facts.courtyards().len(), board.footprints.len(), "{label}: one entry for each footprint");
    assert_eq!(courtyard_texts(facts), courtyard_texts(&fresh), "{label}: the patched courtyards equal a fresh build");
}

struct Walk(u64);

impl Walk {
    fn next(&mut self, below: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % below as u64) as usize
    }
}

fn paste_a_copy(engine: &mut Engine, footprint: &str, step: usize) {
    let text = engine.query("clipboard.copy", &json!({ "ids": [footprint] })).unwrap()["text"].clone();
    let document = engine.design().name(DocId::Board).to_string();
    engine.apply_batch(&[call("clipboard.paste", json!({ "document": document, "text": text, "at": [20_000_000 + step as i64 * 1_000_000, 20_000_000] }))]).unwrap();
}

fn walk(relative: &str, seed: u64, gap: usize) -> (usize, usize) {
    let path = crate::test_ref::reference("kicad/demos").join(relative);
    let mut engine = Engine::open(&path).unwrap();
    let mut random = Walk(seed);
    let (mut checked, mut rebuilt_by_edits, mut edits) = (0, 0, 0);
    engine.courtyard_facts();
    let mut done = std::collections::BTreeSet::new();
    for step in 0..60 {
        let footprints: Vec<String> = engine.design().pcb().footprints.iter().map(|footprint| footprint.uuid.to_string()).collect();
        let track = engine.design().pcb().tracks.first().map(|track| track.uuid().to_string());
        let revision = engine.revision();
        let pick = random.next(footprints.len());
        let (kind, limit) = match random.next(10) {
            8 => ("paste", 1),
            9 => ("edit after undo", 2),
            0 | 1 => ("move", 1),
            2 => ("rotate", 1),
            3 => ("flip", 1),
            4 => ("delete", 0),
            5 => ("move a track", 0),
            6 => ("undo", 1),
            _ => ("undo and redo", 1),
        };
        match kind {
            "move" => drop(engine.apply_batch(&[call("item.move", json!({ "ids": [footprints[pick]], "dx": 1_000_000 + step as i64 * 10_000, "dy": -500_000 }))])),
            "rotate" => drop(engine.apply_batch(&[call("board_item.rotate", json!({ "ids": [footprints[pick]], "angle": 90 }))])),
            "flip" => drop(engine.apply_batch(&[call("board_item.flip", json!({ "ids": [footprints[pick]], "direction": "top_bottom" }))])),
            "delete" => drop(engine.apply_batch(&[call("item.delete", json!({ "ids": [footprints[pick]] }))])),
            "move a track" => drop(track.map(|id| engine.apply_batch(&[call("item.move", json!({ "ids": [id], "dx": 200_000, "dy": 0 }))]))),
            "paste" => paste_a_copy(&mut engine, &footprints[pick], step),
            "edit after undo" => {
                drop(engine.undo());
                let ids: Vec<String> = engine.design().pcb().footprints.iter().map(|footprint| footprint.uuid.to_string()).collect();
                let moved = ids.iter().any(|id| engine.apply_batch(&[call("item.move", json!({ "ids": [id], "dx": 300_000, "dy": 300_000 }))]).is_ok());
                assert!(moved, "{relative} step {step}: a footprint moves after the undo");
            }
            "undo" => drop(engine.undo()),
            _ => {
                if engine.undo().is_some() {
                    if gap == 1 {
                        assert_equals_fresh(&format!("{relative} step {step} undone"), &engine.courtyard_facts(), engine.design().pcb());
                    }
                    drop(engine.redo());
                }
            }
        }
        if engine.revision() != revision {
            edits += 1;
            done.insert(kind);
        }
        if step % gap != 0 {
            continue;
        }
        let facts = engine.courtyard_facts();
        assert_equals_fresh(&format!("{relative} seed {seed} gap {gap} step {step} {kind}"), &facts, engine.design().pcb());
        if gap == 1 && engine.revision() != revision {
            assert!(facts.rebuilt <= limit.max(1), "{relative} step {step} {kind}: {} courtyards rebuilt", facts.rebuilt);
            if kind == "delete" || kind == "move a track" {
                assert_eq!(facts.rebuilt, 0, "{relative} step {step} {kind}: nothing is rebuilt");
            }
        }
        if engine.revision() != revision {
            rebuilt_by_edits += facts.rebuilt;
        }
        checked += 1;
    }
    assert!(edits >= 20, "{relative}: only {edits} steps changed the board");
    assert_eq!(done.len(), 9, "{relative} seed {seed} gap {gap}: every kind of step changed the board: {done:?}");
    (checked, rebuilt_by_edits)
}

#[test]
#[ignore = "release: corpus boards plus 60-step walks; real cache-correctness value but expensive per run"]
fn the_courtyard_facts_equal_a_fresh_build_after_every_step_of_a_walk_with_undo_and_redo() {
    for (relative, seed) in [("pic_programmer/pic_programmer.kicad_pcb", 0x9e37_79b9_7f4a_7c15), ("video/video.kicad_pcb", 0x1234_5678_9abc_def1)] {
        let (checked, rebuilt) = walk(relative, seed, 1);
        assert_eq!(checked, 60);
        assert!(rebuilt <= 80, "{relative}: {rebuilt} courtyards rebuilt in 60 steps");
    }
}

#[test]
#[ignore = "release: corpus boards plus 60-step walks; real cache-correctness value but expensive per run"]
fn the_courtyard_facts_of_a_revision_equal_a_fresh_build_after_several_edits_that_nobody_asked_about() {
    for gap in [3, 7] {
        walk("pic_programmer/pic_programmer.kicad_pcb", 0xdead_beef_cafe_f00d, gap);
    }
}

#[test]
fn courtyard_facts_of_one_board_patched_against_another_board_and_another_max_error_equal_a_fresh_build() {
    let demos = crate::test_ref::reference("kicad/demos");
    let load = |relative: &str| crate::pcb::parse_board(&std::fs::read_to_string(demos.join(relative)).unwrap()).unwrap();
    let (pic, video) = (load("pic_programmer/pic_programmer.kicad_pcb"), load("video/video.kicad_pcb"));
    let first = CourtyardFacts::build(&pic, 5_000);
    let reloaded = first.patched(&video, 5_000);
    assert_equals_fresh("another board", &reloaded, &video);
    let back = reloaded.patched(&pic, 5_000);
    assert_equals_fresh("the first board again", &back, &pic);
    assert_eq!(back.rebuilt, pic.footprints.len(), "a pointer of another board's footprint is never taken for this one");
    let finer = back.patched(&pic, 1_000);
    assert_eq!(finer.rebuilt, pic.footprints.len(), "a changed max_error rebuilds every entry");
    assert_equals_fresh("a smaller max_error", &finer, &pic);
    let same = finer.patched(&pic, 1_000);
    assert_eq!(same.rebuilt, 0);
}
