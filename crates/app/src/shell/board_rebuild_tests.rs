use std::path::Path;
use std::sync::Arc;

use kelvin_engine::core::Call;
use serde_json::json;

use super::{BOARD, State, View, open};

fn pic_path() -> &'static str {
    crate::test_ref::demo("pic_programmer/pic_programmer.kicad_pro")
}

fn board(in_background: bool) -> State {
    let mut s = State::blank();
    s.install(open::open(Path::new(pic_path()), s.look(), None).unwrap());
    s.set_view(View::Board);
    connect(&mut s);
    if in_background {
        s.waker = Some(Arc::new(|| {}));
        s.first_frame = true;
    }
    s
}

fn connect(s: &mut State) {
    while s.connecting.is_some() {
        s.take_connected();
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
}

fn drawn(s: &mut State) -> (Vec<u64>, usize, usize) {
    let scene = &mut s.canvases[BOARD].scene;
    s.pcb.as_mut().unwrap().drawn_digest(scene)
}

fn settled(s: &mut State) -> Vec<u64> {
    s.finish_board_rebuild();
    connect(s);
    s.canvases[BOARD].scene.digest_drawn()
}

#[test]
fn a_board_rebuilt_on_a_thread_after_an_edit_draws_the_scene_of_a_rebuild_on_the_frame() {
    let (mut shown, mut background) = (board(false), board(true));
    let footprint = shown.engine.as_ref().unwrap().design().pcb().footprints.iter().max_by_key(|f| f.pads.len()).unwrap().uuid.to_string();
    let track = shown.engine.as_ref().unwrap().design().pcb().tracks[0].uuid().to_string();
    let edits = [
        Call { command: "item.move".into(), args: json!({ "ids": [footprint], "dx": 1_270_000, "dy": -635_000 }) },
        Call { command: "board_item.rotate".into(), args: json!({ "ids": [footprint] }) },
        Call { command: "item.delete".into(), args: json!({ "ids": [track] }) },
    ];
    for call in edits {
        shown.engine_apply(call.clone()).unwrap();
        background.engine_apply(call.clone()).unwrap();
        assert!(background.rebuilding.is_some(), "{} rebuilds the board on a thread", call.command);
        assert_eq!(background.pcb.is_some(), call.command != "item.delete", "{} updates the changed items of the shown scene", call.command);
        assert_eq!(settled(&mut background), settled(&mut shown), "{} draws the same scene", call.command);
        assert!(background.pcb.as_ref().unwrap().holds_board(background.engine.as_ref().unwrap().design().pcb()));
    }
    for _ in 0..3 {
        shown.history_apply(false).unwrap();
        background.history_apply(false).unwrap();
        assert_eq!(settled(&mut background), settled(&mut shown), "an undo draws the same scene");
    }
}

#[test]
fn a_footprint_value_edited_on_the_board_updates_its_row_of_the_kept_component_list() {
    use super::model::{Document, kept_components};
    let mut s = board(false);
    let paths = s.sheet_paths();
    let engine = s.engine.as_mut().unwrap();
    let old = engine.design().board_snapshot().unwrap();
    let kept = Document::from_engine(engine, &paths).components;
    let id = old.footprints[3].uuid.to_string();
    let mut rows = engine.query("board.footprint_field_table", &json!({ "footprint": id })).unwrap()["fields"].as_array().unwrap().clone();
    rows[1]["text"] = json!("4k7 edited");
    engine.apply_batch(&[Call { command: "board.edit_footprint_fields".into(), args: json!({ "footprint": id, "rows": rows }) }]).unwrap();
    let new = engine.design().board_snapshot().unwrap();
    let whole = Document::from_engine(engine, &paths).components;
    assert_ne!(kept, whole, "the edit changes the component list");
    assert_eq!(kept_components(&old, &new, kept), Some(whole));
}

#[test]
fn the_net_list_is_kept_across_a_track_edit_and_rebuilt_when_a_net_or_a_pad_net_changes() {
    use super::model::{Document, kept_nets};
    let mut s = board(false);
    let paths = s.sheet_paths();
    let engine = s.engine.as_mut().unwrap();
    let old = engine.design().board_snapshot().unwrap();
    let kept = Document::from_engine(engine, &paths).nets;
    let track = engine.design().pcb().tracks[0].uuid().to_string();
    engine.apply_batch(&[Call { command: "item.delete".into(), args: json!({ "ids": [track] }) }]).unwrap();
    let new = engine.design().board_snapshot().unwrap();
    assert_eq!(kept_nets(&old, &new, kept.clone()).as_ref(), Some(&Document::from_engine(engine, &paths).nets));
    let mut renamed = (*new).clone();
    renamed.nets.push("NEW_NET".into());
    assert_eq!(kept_nets(&old, &renamed, kept.clone()), None);
    let mut moved = (*new).clone();
    let pad = moved.footprints.iter_mut().flat_map(|footprint| &mut footprint.pads).find(|pad| pad.net > 0).unwrap();
    pad.net = 0;
    assert_eq!(kept_nets(&old, &moved, kept.clone()), None);
    let footprint = engine.design().pcb().footprints.iter().max_by_key(|f| f.pads.len()).unwrap().uuid.to_string();
    engine.apply_batch(&[Call { command: "item.delete".into(), args: json!({ "ids": [footprint] }) }]).unwrap();
    let gone = engine.design().board_snapshot().unwrap();
    assert_eq!(kept_nets(&new, &gone, kept), None);
}

#[test]
fn the_document_kept_across_edits_after_an_open_equals_a_fresh_one() {
    use super::model::Document;
    let mut s = board(false);
    assert!(s.doc_board.is_some() && s.net_classes.is_some(), "the open hands over the board and the class cache of its document");
    let paths = s.sheet_paths();
    let track = s.engine.as_ref().unwrap().design().pcb().tracks[0].uuid().to_string();
    let footprint = s.engine.as_ref().unwrap().design().pcb().footprints.iter().max_by_key(|f| f.pads.len()).unwrap().uuid.to_string();
    for ids in [track, footprint] {
        s.engine_apply(Call { command: "item.delete".into(), args: json!({ "ids": [ids] }) }).unwrap();
        let fresh = Document::from_engine(s.engine.as_ref().unwrap(), &paths);
        assert_eq!(s.doc.nets, fresh.nets);
        assert_eq!(s.doc.components, fresh.components);
    }
}

#[test]
fn edits_made_while_a_rebuild_runs_wait_beside_it_and_end_on_the_scene_of_a_rebuild() {
    let (mut shown, mut background) = (board(false), board(true));
    let footprints: Vec<String> = {
        let board = shown.engine.as_ref().unwrap().design().pcb();
        let mut by_pads: Vec<_> = board.footprints.iter().map(|f| (f.pads.len(), f.uuid.to_string())).collect();
        by_pads.sort();
        by_pads.into_iter().rev().take(2).map(|(_, uuid)| uuid).collect()
    };
    let delete = Call { command: "item.delete".into(), args: json!({ "ids": [footprints[0]] }) };
    let moved = Call { command: "item.move".into(), args: json!({ "ids": [footprints[1]], "dx": 1_270_000, "dy": -635_000 }) };
    let rotate = Call { command: "board_item.rotate".into(), args: json!({ "ids": [footprints[1]] }) };
    enum Step {
        Apply(Call),
        Undo,
        Redo,
    }
    let runs = [
        vec![Step::Apply(delete.clone()), Step::Undo],
        vec![Step::Redo, Step::Undo, Step::Apply(moved.clone())],
        vec![Step::Apply(rotate.clone()), Step::Apply(delete.clone()), Step::Undo, Step::Undo, Step::Redo],
    ];
    for (k, run) in runs.into_iter().enumerate() {
        for (n, step) in run.iter().enumerate() {
            for s in [&mut shown, &mut background] {
                match step {
                    Step::Apply(call) => drop(s.engine_apply(call.clone()).unwrap()),
                    Step::Undo => drop(s.history_apply(false).unwrap()),
                    Step::Redo => drop(s.history_apply(true).unwrap()),
                }
            }
            shown.finish_board_rebuild();
            assert!(background.rebuilding.is_some(), "run {k}, step {n} rebuilds on a thread");
            assert_eq!(background.board_waiting.is_some(), n > 0, "run {k}, step {n} waits beside the running rebuild without blocking");
        }
        settled(&mut background);
        settled(&mut shown);
        assert_eq!(drawn(&mut background), drawn(&mut shown), "run {k} ends on the drawn scene of edits run one at a time");
        assert!(background.rebuilding.is_none() && background.board_waiting.is_none());
        assert!(background.pcb.as_ref().unwrap().holds_board(background.engine.as_ref().unwrap().design().pcb()), "run {k} ends on the board of the engine");
    }
}

#[test]
fn a_selected_footprint_deleted_while_a_rebuild_runs_is_described_from_the_shown_board_without_a_panic() {
    let mut s = board(true);
    let (largest, id) = {
        let board = s.engine.as_ref().unwrap().design().pcb();
        let f = (0..board.footprints.len()).max_by_key(|&f| board.footprints[f].pads.len()).unwrap();
        (f, board.footprints[f].uuid)
    };
    s.set_selection(std::collections::HashSet::from([id]));
    s.engine_apply(Call { command: "board_item.rotate".into(), args: json!({ "ids": [id.to_string()] }) }).unwrap();
    assert!(s.rebuilding.is_some() && s.pcb.is_some(), "the rotate keeps the shown board while it rebuilds");
    s.engine_apply(Call { command: "item.delete".into(), args: json!({ "ids": [id.to_string()] }) }).unwrap();
    assert!(s.board_waiting.is_some(), "the delete waits beside the running rebuild");
    assert!(s.engine.as_ref().unwrap().design().pcb().footprints.iter().all(|f| f.uuid != id));
    assert!(largest < s.engine.as_ref().unwrap().design().pcb().footprints.len());
    let (lo, hi) = s.pcb.as_ref().unwrap().footprint_box(largest, false).unwrap();
    let at = kelvin_engine::geom::V2::new((lo.x + hi.x) / 2, (lo.y + hi.y) / 2);
    let picked = super::tools::board::point(&s, at, 1000.0, super::tools::Modifiers::default());
    assert!(picked.kept.iter().chain(&picked.more).any(|c| c.id == id), "a click picks from the drawn board");
    s.finish_board_rebuild();
    assert!(s.pcb.as_ref().unwrap().holds_board(s.engine.as_ref().unwrap().design().pcb()));
}

#[test]
fn a_connectivity_result_for_an_older_board_is_dropped_and_not_applied_by_index() {
    let mut s = board(false);
    let old = s.engine.as_ref().unwrap().design().board_snapshot().unwrap();
    let largest = old.footprints.iter().max_by_key(|f| f.pads.len()).unwrap().uuid.to_string();
    s.engine_apply(Call { command: "item.delete".into(), args: json!({ "ids": [largest] }) }).unwrap();
    connect(&mut s);
    let drawn_before = drawn(&mut s);
    s.connecting = Some(super::pcb::spawn_connectivity(old, None));
    let mut applied = false;
    while s.connecting.is_some() {
        applied |= s.take_connected();
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(!applied, "the result of the board before the delete is dropped");
    assert_eq!(drawn(&mut s), drawn_before);
}

fn picks_at(s: &State, points: &[kelvin_engine::geom::V2]) -> Vec<String> {
    let listed = |c: &[super::tools::select::Candidate]| c.iter().map(|c| format!("{} {}", c.id, c.label)).collect::<Vec<_>>();
    points
        .iter()
        .map(|&at| {
            let picked = super::tools::board::point(s, at, 1000.0, super::tools::Modifiers::default());
            format!("{at:?}: {:?} / {:?}", listed(&picked.kept), listed(&picked.more))
        })
        .collect()
}

fn filled(s: &State) {
    let pcb = s.pcb.as_ref().unwrap();
    pcb.geometry().fill(pcb.board(), || true);
}

fn probe_points(s: &State, largest: usize, old_box: (kelvin_engine::geom::V2, kelvin_engine::geom::V2)) -> Vec<kelvin_engine::geom::V2> {
    use kelvin_engine::geom::V2;
    let pcb = s.pcb.as_ref().unwrap();
    let grid = |(lo, hi): (V2, V2)| (0..=6).flat_map(move |i| (0..=6).map(move |j| V2::new(lo.x + (hi.x - lo.x) / 6 * i, lo.y + (hi.y - lo.y) / 6 * j)));
    let centers = (0..pcb.board().footprints.len()).filter_map(|f| pcb.footprint_box(f, false)).map(|(lo, hi)| V2::new((lo.x + hi.x) / 2, (lo.y + hi.y) / 2));
    let pads = pcb.board().footprints[largest].pads.iter().map(|pad| pad.pos).collect::<Vec<_>>();
    centers.chain(grid(old_box)).chain(grid(pcb.footprint_box(largest, false).unwrap())).chain(pads).collect()
}

fn picks_as_complete_pick_data(s: &mut State, points: &[kelvin_engine::geom::V2], state: &str) {
    let shown = picks_at(s, points);
    s.pcb.as_mut().unwrap().complete_pick_data();
    assert_eq!(shown, picks_at(s, points), "{state}");
}

#[test]
fn a_click_picks_as_a_complete_pick_fill_does_before_the_fill_while_it_runs_after_an_edit_stops_it_and_after_the_rebuild_installs() {
    let mut reference = board(false);
    let (largest, id) = {
        let board = reference.engine.as_ref().unwrap().design().pcb();
        let f = (0..board.footprints.len()).max_by_key(|&f| board.footprints[f].pads.len()).unwrap();
        (f, board.footprints[f].uuid)
    };
    let old_box = reference.pcb.as_ref().unwrap().footprint_box(largest, false).unwrap();
    let opened = probe_points(&reference, largest, old_box);
    let rotate = Call { command: "board_item.rotate".into(), args: json!({ "ids": [id.to_string()] }) };
    reference.engine_apply(rotate.clone()).unwrap();
    reference.finish_board_rebuild();
    let rotated = probe_points(&reference, largest, old_box);
    assert!(picks_at(&reference, &rotated).iter().any(|picked| picked.contains(&id.to_string())), "the probe points reach the rotated footprint");

    picks_as_complete_pick_data(&mut board(true), &opened, "a click before the pick fill starts");
    let mut running = board(true);
    super::frame_drawn(&mut running, 0);
    picks_as_complete_pick_data(&mut running, &opened, "a click while the pick fill runs");

    for fill in ["not started", "running", "complete"] {
        let mut s = board(true);
        match fill {
            "running" => super::frame_drawn(&mut s, 0),
            "complete" => filled(&s),
            _ => {}
        }
        s.engine_apply(rotate.clone()).unwrap();
        assert!(s.rebuilding.is_some() && s.pcb.is_some(), "the rotate keeps the shown board while it rebuilds");
        picks_as_complete_pick_data(&mut s, &rotated, &format!("a click after the rotate stops a fill that was {fill}"));
        let mut s = board(true);
        match fill {
            "running" => super::frame_drawn(&mut s, 0),
            "complete" => filled(&s),
            _ => {}
        }
        s.engine_apply(rotate.clone()).unwrap();
        s.finish_board_rebuild();
        connect(&mut s);
        picks_as_complete_pick_data(&mut s, &rotated, &format!("a click after the rebuild installs, the fill {fill} before the rotate"));
    }
}

#[test]
fn a_stepped_layer_opacity_stays_through_display_changes_edits_and_undo_in_the_drawing_and_the_layer_list() {
    use super::keymap::Action;
    for in_background in [false, true] {
        let mut s = board(in_background);
        let layer = s.doc.active_layer;
        let alpha = |s: &State| s.pcb.as_ref().unwrap().layer_color(i32::from(layer.0)).a;
        let listed = |s: &State| s.doc.layers.iter().find(|row| row.id == layer).unwrap().opacity;
        let start = alpha(&s);
        s.run(Action::OpacityDown);
        s.run(Action::OpacityDown);
        let stepped = alpha(&s);
        assert!((stepped - (start - 0.1)).abs() < 1e-9, "two steps take 0.1 off");
        let footprint = s.engine.as_ref().unwrap().design().pcb().footprints[0].uuid.to_string();
        let steps = [
            ("sketch pads", Some(Action::SketchPads), None),
            ("a rotate", None, Some(Call { command: "board_item.rotate".into(), args: json!({ "ids": [footprint] }) })),
            ("sketch pads back", Some(Action::SketchPads), None),
        ];
        for (name, action, call) in steps {
            if let Some(action) = action {
                s.run(action);
            }
            if let Some(call) = call {
                s.engine_apply(call).unwrap();
            }
            settled(&mut s);
            assert!((alpha(&s) - stepped).abs() < 1e-9, "{name} keeps the drawn opacity, in background {in_background}: {}", alpha(&s));
            assert_eq!(listed(&s), (stepped * 100.0).round() as u8, "{name} keeps the layer list on the drawn opacity, in background {in_background}");
        }
        s.history_apply(false).unwrap();
        settled(&mut s);
        assert!((alpha(&s) - stepped).abs() < 1e-9, "an undo keeps the drawn opacity, in background {in_background}");
        assert_eq!(listed(&s), (stepped * 100.0).round() as u8, "an undo keeps the layer list on the drawn opacity, in background {in_background}");
    }
}

fn pick_points(s: &State) -> Vec<kelvin_engine::geom::V2> {
    use kelvin_engine::geom::V2;
    use kelvin_engine::pcb::track::BoardTrack;
    let board = s.engine.as_ref().unwrap().design().pcb();
    let mut points: Vec<V2> = Vec::new();
    for fp in board.footprints.iter() {
        points.push(fp.pos);
        points.extend(fp.pads.iter().map(|pad| pad.pos));
    }
    for item in board.tracks.iter() {
        match item {
            BoardTrack::Via(via) => points.push(via.pos),
            BoardTrack::Track(track) => points.push(V2::new((track.start.x + track.end.x) / 2, (track.start.y + track.end.y) / 2)),
            _ => {}
        }
    }
    points
}

#[test]
fn a_click_picks_the_same_on_a_board_after_open_after_a_rebuild_and_after_an_edit_once_the_frame_has_set_the_zoom() {
    let (mut opened, mut rebuilt) = (board(false), board(false));
    rebuilt.rebuild_board(super::BoardChange::Whole);
    rebuilt.finish_board_rebuild();
    connect(&mut rebuilt);
    let points = pick_points(&opened);
    let lod = |s: &State| s.canvases[BOARD].scene.lod_scale;
    assert_ne!(lod(&opened), lod(&rebuilt), "before a frame each scene draws the detail of the zoom that it was built at");
    for s in [&mut opened, &mut rebuilt] {
        assert!(s.repaint_board_detail(), "the frame sets the zoom of the canvas on the scene");
    }
    assert_eq!(lod(&opened), lod(&rebuilt), "after it both draw the detail of the zoom of the canvas");
    let differing: Vec<usize> = picks_at(&opened, &points).iter().zip(picks_at(&rebuilt, &points)).enumerate().filter(|(_, (a, b))| *a != b).map(|(i, _)| i).collect();
    assert!(differing.is_empty(), "{} of {} points pick differently, the first at {:?}", differing.len(), points.len(), differing.first().map(|&i| points[i]));

    let footprint = opened.engine.as_ref().unwrap().design().pcb().footprints.iter().max_by_key(|f| f.pads.len()).unwrap().uuid.to_string();
    let rotate = Call { command: "board_item.rotate".into(), args: json!({ "ids": [footprint] }) };
    let (mut shown, mut foreground) = (board(true), board(false));
    shown.engine_apply(rotate.clone()).unwrap();
    foreground.engine_apply(rotate).unwrap();
    foreground.finish_board_rebuild();
    connect(&mut foreground);
    assert!(shown.rebuilding.is_some(), "the rotate keeps the shown board while it rebuilds");
    shown.pcb.as_mut().unwrap().complete_pick_data();
    for s in [&mut shown, &mut foreground] {
        s.repaint_board_detail();
    }
    let differing: Vec<usize> = picks_at(&shown, &points).iter().zip(picks_at(&foreground, &points)).enumerate().filter(|(_, (a, b))| *a != b).map(|(i, _)| i).collect();
    assert!(differing.is_empty(), "after a rotate {} of {} points pick differently, the first at {:?}", differing.len(), points.len(), differing.first().map(|&i| points[i]));
}

fn drawn_digest_of(s: &State) -> Vec<u64> {
    s.canvases[BOARD].scene.digest_drawn()
}

fn corpus_board(name: &str) -> State {
    let project = crate::test_ref::demo_for(&format!("pick-tables-{name}"), "pic_programmer/pic_programmer.kicad_pro");
    let mut s = State::blank();
    s.install(open::open(Path::new(project), s.look(), None).unwrap());
    s.set_view(View::Board);
    connect(&mut s);
    s
}

#[test]
fn a_click_while_the_pick_tables_of_an_edit_are_made_waits_for_them_and_picks_as_a_later_click() {
    let (mut early, mut late) = (corpus_board("early"), corpus_board("late"));
    let track = early.engine.as_ref().unwrap().design().pcb().tracks[0].uuid().to_string();
    let delete = Call { command: "board_item.delete".into(), args: json!({ "ids": [track] }) };
    for s in [&mut early, &mut late] {
        s.engine_apply(delete.clone()).unwrap();
        assert!(s.rebuilding.is_none(), "with no window the edit rebuilds the board on the frame");
    }
    while !late.pcb.as_ref().unwrap().pick_tables_ready() {
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    let points = pick_points(&late);
    assert_eq!(picks_at(&early, &points), picks_at(&late, &points));
    assert!(early.pcb.as_ref().unwrap().pick_tables_ready());
}

#[test]
fn the_net_rows_stay_fresh_across_net_and_class_edits_undo_redo_and_unrefreshed_engine_edits() {
    use super::model::Document;
    let mut s = board(false);
    let paths = s.sheet_paths();
    let check = |s: &State, what: &str| {
        let fresh = Document::from_engine(s.engine.as_ref().unwrap(), &paths).nets;
        assert_eq!(s.doc.nets, fresh, "{what}");
    };
    let first_track = |s: &State| s.engine.as_ref().unwrap().design().pcb().tracks[0].uuid().to_string();
    let (pad, own, other) = {
        let board = s.engine.as_ref().unwrap().design().pcb();
        let pad = board.footprints.iter().flat_map(|footprint| &footprint.pads).find(|pad| pad.net > 0).unwrap();
        let other = board.nets.iter().enumerate().find(|&(code, name)| code as i32 != pad.net && code > 0 && !name.is_empty()).unwrap().1.clone();
        (pad.uuid.to_string(), board.nets[pad.net as usize].clone(), other)
    };
    let track = first_track(&s);
    s.engine_apply(Call { command: "item.delete".into(), args: json!({ "ids": [track] }) }).unwrap();
    check(&s, "a track deleted");
    s.engine_apply(Call { command: "item.set".into(), args: json!({ "id": pad, "property": "Net", "value": other }) }).expect("a pad takes another net");
    check(&s, "a pad moved to another net");
    s.history(false);
    check(&s, "undo of the pad net");
    s.history(true);
    check(&s, "redo of the pad net");
    s.history(false);
    s.history(false);
    check(&s, "undo of the track delete");
    s.engine_apply(Call { command: "net_classes.set".into(), args: json!({ "classes": [{ "name": "Default" }, { "name": "Power" }], "patterns": [{ "pattern": "*", "netclass": "Power" }] }) }).unwrap();
    check(&s, "a net class assigned by pattern");
    assert!(s.doc.nets.iter().any(|net| net.class.contains("Power")), "the class shows: {:?} {:?}", s.doc.nets.iter().map(|net| net.class.clone()).collect::<std::collections::BTreeSet<_>>(), s.engine.as_ref().unwrap().project.as_ref().map(|project| project.file.net_settings().netclass_patterns.len()));
    s.history(false);
    check(&s, "undo of the class assignment");
    s.history(true);
    check(&s, "redo of the class assignment");
    s.engine.as_mut().unwrap().apply_batch(&[Call { command: "net_classes.set".into(), args: json!({ "classes": [{ "name": "Default" }], "patterns": [] }) }]).unwrap();
    let track = first_track(&s);
    s.engine_apply(Call { command: "item.delete".into(), args: json!({ "ids": [track] }) }).unwrap();
    check(&s, "a track edit after a class change that skipped the refresh");
    s.engine.as_mut().unwrap().apply_batch(&[Call { command: "item.set".into(), args: json!({ "id": pad, "property": "Net", "value": other }) }]).unwrap();
    let track = first_track(&s);
    s.engine_apply(Call { command: "item.delete".into(), args: json!({ "ids": [track] }) }).unwrap();
    check(&s, "a track edit after a pad net change that skipped the refresh");
    s.engine.as_mut().unwrap().apply_batch(&[Call { command: "item.set".into(), args: json!({ "id": pad, "property": "Net", "value": own }) }]).unwrap();
    s.engine_apply(Call { command: "item.set".into(), args: json!({ "id": pad, "property": "Net", "value": other }) }).unwrap();
    check(&s, "an edit that returns the pad to the net the kept rows were built on");
}
