use std::path::Path;

use kelvin_engine::geom::V2;
use kelvin_engine::kiid::Kiid;
use kelvin_engine::libeval::units::EdaUnits;
use kelvin_engine::pcb::drc::describe::item_description;
use kelvin_engine::pcb::expr::item::ItemId;
use kelvin_engine::pcb::layer::B_CU;
use kelvin_engine::pcb::track::BoardTrack;
use kelvin_render::pcb::HighContrastMode;
use serde_json::json;

use super::super::model::LayerId;
use super::super::{BOARD, State, View};
use super::select::{ACCURACY_PIXELS, Modifiers};
use super::{board, per_point};

const PIC: &str = "D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro";

fn board_state() -> Option<State> {
    let path = Path::new(PIC);
    if !path.is_file() {
        return None;
    }
    let mut s = State::blank();
    s.install(crate::shell::open::open(path, s.look(), None).unwrap());
    s.set_view(View::Board);
    s.doc.active_layer = LayerId::F_CU;
    Some(s)
}

fn show_layers(s: &mut State) {
    let lod_scale = s.canvases[BOARD].scene.lod_scale;
    s.show_layers();
    s.canvases[BOARD].scene.lod_scale = lod_scale;
}

fn clicks(s: &State) -> Vec<V2> {
    let board = s.engine.as_ref().unwrap().design().pcb();
    let mut at: Vec<V2> = board
        .tracks
        .iter()
        .step_by(9)
        .map(|track| match track {
            BoardTrack::Track(track) => V2::new((track.start.x + track.end.x) / 2, (track.start.y + track.end.y) / 2),
            BoardTrack::Via(via) => via.pos,
        })
        .collect();
    at.extend(board.footprints.iter().flat_map(|footprint| footprint.pads.iter().step_by(3).map(|pad| pad.pos)));
    at.extend(board.footprints.iter().map(|footprint| V2::new(footprint.pos.x + 400_000, footprint.pos.y + 300_000)));
    at
}

fn engine_pick(s: &State, at: V2, extra: serde_json::Value) -> Vec<String> {
    let layer = if s.doc.active_layer == LayerId::F_CU { "F.Cu" } else { "B.Cu" };
    let canvas = &s.canvases[BOARD];
    let half = [canvas.viewport()[0] * per_point(s) / 2.0, canvas.viewport()[1] * per_point(s) / 2.0];
    let view = [canvas.center[0] - half[0], canvas.center[1] - half[1], canvas.center[0] + half[0], canvas.center[1] + half[1]].map(|v| v as i64);
    let mut args = json!({ "point": [at.x, at.y], "pixel": per_point(s), "layer": layer, "viewport": view });
    args.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
    let found = s.engine.as_ref().unwrap().query("board.select_point", &args).unwrap();
    found["ids"].as_array().unwrap().iter().map(|id| id.as_str().unwrap().to_string()).collect()
}

fn app_pick(s: &State, at: V2) -> Vec<String> {
    board::point(s, at, ACCURACY_PIXELS * per_point(s), Modifiers::default()).kept.iter().map(|c| c.id.to_string()).collect()
}

fn describe(s: &State, ids: &[String]) -> Vec<String> {
    let board = s.engine.as_ref().unwrap().design().pcb();
    let n = |i: usize| i as u32;
    let mut all: Vec<ItemId> = Vec::new();
    for (f, footprint) in board.footprints.iter().enumerate() {
        all.push(ItemId::Footprint(n(f)));
        all.extend((0..footprint.pads.len()).map(|pad| ItemId::Pad { footprint: n(f), pad: n(pad) }));
        all.extend((0..footprint.fields.len()).map(|field| ItemId::Field { footprint: n(f), field: n(field) }));
        all.extend((0..footprint.drawings.len()).map(|drawing| ItemId::FpDrawing { footprint: n(f), drawing: n(drawing) }));
    }
    all.extend((0..board.drawings.len()).map(|i| ItemId::Drawing(n(i))));
    all.extend((0..board.tracks.len()).map(|i| ItemId::Track(n(i))));
    all.extend((0..board.zones.len()).map(|i| ItemId::Zone(n(i))));
    ids.iter()
        .map(|id| all.iter().find(|item| item.uuid(board).to_string() == *id).map_or(id.clone(), |item| item_description(board, *item, EdaUnits::Mm)))
        .collect()
}

fn differing_clicks(s: &State, extra: serde_json::Value) -> (usize, Vec<(V2, Vec<String>, Vec<String>)>) {
    let at = clicks(s);
    let differing = at
        .iter()
        .filter_map(|&point| {
            let (app, engine) = (app_pick(s, point), engine_pick(s, point, extra.clone()));
            (app != engine).then(|| (point, describe(s, &app), describe(s, &engine)))
        })
        .collect();
    (at.len(), differing)
}

fn assert_same(s: &State, extra: serde_json::Value, what: &str) {
    let (count, differing) = differing_clicks(s, extra);
    assert!(count > 100, "the sample has many clicks: {count}");
    assert!(differing.is_empty(), "{} of {count} clicks differ {what}: {:?}", differing.len(), &differing[..differing.len().min(4)]);
}

#[test]
fn the_engine_query_and_the_app_scene_pick_the_same_items_on_the_same_click() {
    let Some(mut s) = board_state() else { return crate::test_skip::skipped() };
    assert_same(&s, json!({}), "with F.Cu active");
    s.doc.active_layer = LayerId::B_CU;
    assert_same(&s, json!({}), "with B.Cu active");
}

#[test]
fn a_hidden_layer_is_left_out_of_the_pick_of_the_app_and_of_the_engine() {
    let Some(mut s) = board_state() else { return crate::test_skip::skipped() };
    s.doc.layers.iter_mut().find(|row| row.id == LayerId::B_CU).unwrap().visible = false;
    show_layers(&mut s);
    let on_back = s.engine.as_ref().unwrap().design().pcb().tracks.iter().find_map(|track| match track {
        BoardTrack::Track(track) if track.layer == B_CU => Some(V2::new((track.start.x + track.end.x) / 2, (track.start.y + track.end.y) / 2)),
        _ => None,
    });
    let on_back = on_back.expect("the board has a track on B.Cu");
    let hidden = json!({ "hidden_layers": ["B.Cu"] });
    assert_eq!(app_pick(&s, on_back), engine_pick(&s, on_back, hidden.clone()), "a click on the hidden layer");
    assert_same(&s, hidden, "with B.Cu hidden");
}

#[test]
fn high_contrast_leaves_only_the_active_layer_to_the_pick_of_the_app_and_of_the_engine() {
    let Some(mut s) = board_state() else { return crate::test_skip::skipped() };
    for mode in [HighContrastMode::Dimmed, HighContrastMode::Hidden] {
        s.appearance.high_contrast = mode;
        show_layers(&mut s);
        assert_same(&s, json!({ "high_contrast": true }), &format!("in {mode:?} contrast"));
    }
}

fn replay(s: &State) -> Vec<String> {
    let design = s.engine.as_ref().unwrap().design();
    let board = design.pcb();
    let pcb = s.pcb.as_ref().unwrap();
    let mut at: Vec<V2> = board.footprints.iter().step_by(2).filter_map(|footprint| footprint.pads.first().map(|pad| pad.pos)).collect();
    at.extend(board.footprints.iter().skip(1).step_by(3).map(|footprint| footprint.pos));
    at.iter()
        .map(|&point| {
            let picked = board::point(s, point, ACCURACY_PIXELS * per_point(s), Modifiers::default());
            let ids = |list: &[super::select::Candidate]| list.iter().map(|c| c.id.to_string()).collect::<Vec<_>>().join(" ");
            let mut items = Vec::new();
            for f in (0..board.footprints.len()).filter(|&f| pcb.footprint_box(f, true).is_some_and(|(lo, hi)| point.x >= lo.x && point.x <= hi.x && point.y >= lo.y && point.y <= hi.y)) {
                items.push(ItemId::Footprint(f as u32));
                items.extend((0..board.footprints[f].fields.len()).filter(|&k| board.footprints[f].fields[k].text.base.visible).map(|k| ItemId::Field { footprint: f as u32, field: k as u32 }));
            }
            let flashes = kelvin_engine::core::pad_flashes(design, &items).expect("the design has connectivity");
            let measured = kelvin_engine::core::coverage(design.pcb(), &flashes, pcb.geometry(), &items, point, per_point(s), None, true);
            let footprints: Vec<usize> = items.iter().filter_map(|item| if let ItemId::Footprint(f) = item { Some(*f as usize) } else { None }).collect();
            let mut ratios = kelvin_engine::core::coverage_ratios(design.pcb(), pcb.geometry(), &items, &footprints, per_point(s)).into_iter();
            let mut ratio = |item: &ItemId| if matches!(item, ItemId::Footprint(_)) { ratios.next().flatten() } else { None };
            let bits = measured.iter().zip(&items).map(|(c, item)| format!("{:?}/{:x}/{:x}", c.distance, c.area.map_or(0, f64::to_bits), ratio(item).map_or(0, f64::to_bits))).collect::<Vec<_>>().join(" ");
            format!("{} {} | {} | {} | {} | {}", point.x, point.y, ids(&picked.kept), ids(&picked.more), engine_pick(s, point, json!({})).join(" "), bits)
        })
        .collect()
}

#[test]
fn clicks_on_fixed_points_choose_the_recorded_candidates_in_the_recorded_order() {
    let Some(mut s) = board_state() else { return crate::test_skip::skipped() };
    let mut lines = replay(&s);
    s.canvases[BOARD].points_per_nm *= 6.0;
    lines.extend(replay(&s));
    let recorded = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("src/shell/tools/board_pick_record.txt")).unwrap_or_default();
    let recorded: Vec<&str> = recorded.lines().collect();
    if lines != recorded {
        std::fs::write(std::env::temp_dir().join("board_pick_record.txt"), lines.join("\n") + "\n").unwrap();
    }
    assert!(lines.len() >= 40, "the replay has {} clicks", lines.len());
    assert_eq!(lines, recorded);
}

fn picked_at(s: &mut State, real: V2) -> Vec<String> {
    let seen = board::mirror(s, real);
    s.canvases[BOARD].jump_to(([f64::from(seen.x) - 11_000_000.0, f64::from(seen.y) + 7_000_000.0], 18e-6));
    let at = super::world(s, super::screen(s, seen));
    let mut kept: Vec<String> = board::point(s, at, f64::from(ACCURACY_PIXELS) * per_point(s), Modifiers::default()).kept.iter().map(|c| c.id.to_string()).collect();
    kept.sort();
    kept
}

#[test]
fn a_click_on_a_flipped_board_finds_what_the_same_click_finds_unflipped() {
    let Some(mut s) = super::smart_guides::tests::pic("flipped-pick") else { return crate::test_skip::skipped() };
    let board = s.engine.as_ref().unwrap().design().pcb();
    let mut points = clicks(&s);
    points.extend(board.footprints.iter().map(|footprint| V2::new(footprint.pos.x + 4_800_000, footprint.pos.y + 750_000)));
    let unflipped: Vec<Vec<String>> = points.iter().map(|&at| picked_at(&mut s, at)).collect();
    s.run(crate::shell::keymap::Action::FlipBoard);
    assert!(s.appearance.flipped);
    let flipped: Vec<Vec<String>> = points.iter().map(|&at| picked_at(&mut s, at)).collect();
    let differ: Vec<_> = points.iter().zip(unflipped.iter().zip(&flipped)).filter(|(_, (a, b))| a != b).collect();
    assert!(unflipped.iter().filter(|kept| !kept.is_empty()).count() > points.len() / 2, "most of the clicks find something");
    assert!(differ.is_empty(), "{} of {} clicks differ, first: {:?}", differ.len(), points.len(), differ.first());
}

fn looking_beside(s: &mut State, real: V2) {
    let seen = board::mirror(s, real);
    s.canvases[BOARD].jump_to(([f64::from(seen.x) - 11_000_000.0, f64::from(seen.y) + 7_000_000.0], 18e-6));
}

fn area_around(s: &State, real: V2, half: i32) -> super::select::Area {
    let corner = |dx: i32, dy: i32| super::world(s, super::screen(s, board::mirror(s, V2::new(real.x + dx, real.y + dy))));
    let (a, b) = (corner(-half, -half), corner(half, half));
    super::select::Area::Rect { lo: V2::new(a.x.min(b.x), a.y.min(b.y)), hi: V2::new(a.x.max(b.x), a.y.max(b.y)), touching: true }
}

fn lasso_around(s: &State, real: V2, half: i32) -> super::select::Area {
    let corner = |dx: i32, dy: i32| super::world(s, super::screen(s, board::mirror(s, V2::new(real.x + dx, real.y + dy))));
    let points = vec![corner(-half, -half), corner(half, -half), corner(half, half), corner(-half, half)];
    super::select::Area::Lasso { points, touching: true }
}

fn zone_corner(s: &State) -> (Kiid, V2) {
    let board = s.engine.as_ref().unwrap().design().pcb();
    let zone = board.zones.iter().find(|zone| !zone.is_rule_area).expect("pic_programmer has a zone");
    (zone.uuid, zone.outline[0].points[0])
}

#[test]
fn a_crossing_box_or_lasso_off_centre_takes_a_zone_on_a_flipped_board_as_it_does_unflipped() {
    let Some(mut s) = super::smart_guides::tests::pic("flipped-area") else { return crate::test_skip::skipped() };
    let (zone, corner) = zone_corner(&s);
    let taken = |s: &mut State| {
        looking_beside(s, corner);
        let boxed = super::editor(s).area(s, &area_around(s, corner, 1_500_000)).contains(&zone);
        let looped = super::editor(s).area(s, &lasso_around(s, corner, 1_500_000)).contains(&zone);
        let away = super::editor(s).area(s, &area_around(s, V2::new(corner.x - 12_000_000, corner.y - 12_000_000), 1_500_000)).contains(&zone);
        (boxed, looped, away)
    };
    assert_eq!(taken(&mut s), (true, true, false), "unflipped");
    s.run(crate::shell::keymap::Action::FlipBoard);
    assert_eq!(taken(&mut s), (true, true, false), "flipped");
}

#[test]
fn on_a_flipped_board_the_point_handles_and_the_grid_origin_stand_where_the_board_is_drawn() {
    let Some(mut s) = super::smart_guides::tests::pic("flipped-tools") else { return crate::test_skip::skipped() };
    s.run(crate::shell::keymap::Action::FlipBoard);
    let (zone, corner) = zone_corner(&s);
    looking_beside(&mut s, corner);
    s.set_selection(std::iter::once(zone).collect());
    let seen = board::mirror(&s, corner);
    assert!(super::point_edit::handles(&s).iter().any(|&(_, at)| at == seen), "a handle stands on the corner as drawn");
    let origin = V2::new(corner.x + 2_540_000, corner.y + 2_540_000);
    s.tools.active = None;
    let shown = board::mirror(&s, origin);
    crate::shell::tools::grid_origin_click(&mut s, shown);
    let set = s.engine.as_ref().unwrap().design().pcb().design.grid_origin;
    assert!((set.x - origin.x).abs() <= 1_270_000 && (set.y - origin.y).abs() <= 1_270_000, "the origin lands under the click: {set:?} for {origin:?}");
}
