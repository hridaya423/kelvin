use super::*;

pub fn unrouted_pad(s: &mut State) -> (Kiid, usize) {
    let track = {
        let board = s.engine.as_ref().and_then(|e| e.design().board.as_ref()).map(|(_, board)| &**board).unwrap();
        board.tracks.iter().find_map(|t| match t {
            BoardTrack::Track(t) if t.mid.is_none() && t.start.y == t.end.y && (t.end.x - t.start.x).abs() > 3_000_000 => Some(t.uuid),
            _ => None,
        })
    }
    .expect("the board has a horizontal track");
    s.engine_apply(Call { command: "board_item.delete".into(), args: json!({ "ids": [track.to_string()] }) }).unwrap();
    let design = s.engine.as_ref().unwrap().design();
    let edge = design.connectivity().unwrap().unconnected_edges().into_iter().next().expect("the deleted track left an unrouted connection");
    let board = design.board.as_ref().map(|(_, board)| &**board).unwrap();
    (board.item_uuid(edge.source), board.tracks.len())
}

pub fn scene(s: &mut State, kind: &str) {
    s.ui.view = super::super::super::View::Board;
    s.tools.router_mode = match kind {
        "shove" => Mode::Shove,
        "highlight" => Mode::MarkObstacles,
        _ => Mode::Walkaround,
    };
    s.tools.active = Some(Active::Route(Route { dragging: kind.starts_with("drag"), free_angle: kind == "drag-free", diff_pair: kind == "pair", ..Route::default() }));
    let Some(layer) = s.doc.layer(s.doc.active_layer).map(|l| l.name.clone()) else { return };
    let mode = s.tools.router_mode.name();
    match kind {
        "idle" => {}
        "selected" => scene_selected(s),
        "autoroute" => scene_autoroute(s),
        "autoroute-running" => scene_autoroute_running(s),
        "pair" => scene_pair(s, &layer, mode),
        "drag" | "drag-free" => scene_drag(s, kind == "drag-free", mode),
        "drag-footprint" => scene_drag_footprint(s, &layer, mode),
        _ => {
            let pairs = scene_pairs(s, kind == "highlight");
            let chosen = if kind == "shove" { pairs.iter().position(|&(a, b)| scene_shoves(s, a, b, &layer)) } else { Some(0).filter(|_| !pairs.is_empty()) };
            if let Some(&(start, head)) = chosen.and_then(|i| pairs.get(i)) {
                if step(s, "route.start", json!({ "at": [start.x, start.y], "layer": layer, "mode": mode })) {
                    step(s, "route.move", json!({ "at": [head.x, head.y] }));
                    if let Some(r) = route(s) {
                        r.cursor = Some((head, None));
                        r.start = Some(start);
                    }
                }
            }
        }
    }
}

fn scene_autoroute(s: &mut State) {
    s.tools.active = None;
    let (id, _) = unrouted_pad(s);
    let anchor = s.engine.as_ref().and_then(|engine| engine.query("board.route_selected_anchors", &json!({ "items": [id.to_string()] })).ok());
    let Some(anchor) = anchor else { return };
    let (at, other) = (anchor["anchors"][0]["at"].clone(), anchor["anchors"][0]["other"].clone());
    let net = s.engine.as_ref().and_then(|engine| {
        let design = engine.design();
        let edge = design.connectivity()?.unconnected_edges().into_iter().next()?;
        design.pcb().nets.get(edge.net as usize).cloned()
    });
    let middle = |axis: usize| (at[axis].as_i64().unwrap_or(0) + other[axis].as_i64().unwrap_or(0)) / 2;
    let net = net.unwrap_or_default();
    let neck = json!({ "at": [middle(0), middle(1)], "layer": null, "via": true, "short_nm": 48_000, "proven": true, "blocker_net": "GND", "gap_nm": 351_000, "needed_nm": 399_000 });
    let failed = json!([
        { "net": net, "at": at, "reason": "no path: the widest way to the end is 48 um too narrow", "neck": neck },
        { "net": net, "at": at, "reason": "the track cannot reach the pad" },
    ]);
    s.last_output = json!({ "routed": 3, "failed": failed });
    super::super::autoroute_card::report(s, 3, failed.as_array().map_or(&[], Vec::as_slice));
    super::super::autoroute_card::offer_again(s, vec![id], false);
    finish_by_hand(s);
    if other.is_array() {
        step(s, "route.move", json!({ "at": other }));
    }
}

fn scene_autoroute_running(s: &mut State) {
    s.tools.active = None;
    let (id, _) = unrouted_pad(s);
    s.set_selection(std::collections::HashSet::from([id]));
    let job = std::sync::Arc::new(kelvin_engine::core::job::Job::default());
    job.begin(12);
    for _ in 0..5 {
        job.step();
    }
    s.tools.autoroute_run = Some(super::AutorouteRun::shown(job));
}

fn scene_selected(s: &mut State) {
    s.tools.active = None;
    let (id, _) = unrouted_pad(s);
    s.set_selection(std::collections::HashSet::from([id]));
    route_selected(s, false);
    let head = s.engine.as_ref().and_then(|engine| engine.query("board.route_selected_anchors", &json!({ "items": [id.to_string()] })).ok()).and_then(|answer| {
        let other = &answer["anchors"][0]["other"];
        Some([other[0].as_i64()?, other[1].as_i64()?])
    });
    if let Some(head) = head {
        step(s, "route.move", json!({ "at": head }));
    }
}

fn scene_pairs(s: &State, across: bool) -> Vec<(V2, V2)> {
    let Some(board) = s.engine.as_ref().and_then(|e| e.design().board.as_ref()).map(|(_, b)| b) else { return Vec::new() };
    let pads = || board.footprints.iter().flat_map(|f| f.pads.iter().map(move |p| (f.reference() == "P1", p))).filter(|(_, p)| p.net > 0);
    let squared = |a: V2, b: V2| i64::from(a.x - b.x) * i64::from(a.x - b.x) + i64::from(a.y - b.y) * i64::from(a.y - b.y);
    let mut out: Vec<(bool, i64, V2, V2)> = Vec::new();
    for (from_p1, from) in pads() {
        for (_, to) in pads() {
            let distance = squared(from.pos, to.pos);
            if (across && to.net == from.net) || (!across && (to.net != from.net || to.uuid == from.uuid)) {
                continue;
            }
            if (3_000_000i64 * 3_000_000..40_000_000i64 * 40_000_000).contains(&distance) {
                out.push((!from_p1, distance, from.pos, to.pos));
            }
        }
    }
    out.sort_by_key(|&(not_p1, distance, ..)| (not_p1, distance));
    out.into_iter().take(60).map(|(_, _, a, b)| (a, b)).collect()
}

fn scene_pair(s: &mut State, layer: &str, mode: &str) {
    let Some(start) = super::super::pair_fixture::add_pads(s) else { return };
    if step(s, "route.start", json!({ "at": [start.x, start.y], "layer": layer, "mode": mode, "diff_pair": true })) {
        step(s, "route.move", json!({ "at": [start.x + 14_000_000, start.y + 400_000] }));
    }
}

fn scene_shoves(s: &mut State, a: V2, b: V2, layer: &str) -> bool {
    let Some(engine) = s.engine.as_mut() else { return false };
    let started = engine.route_step("route.start", &json!({ "at": [a.x, a.y], "layer": layer, "mode": "shove" })).is_ok()
        && engine.route_step("route.move", &json!({ "at": [b.x, b.y] })).is_ok();
    let pushed = started && engine.route_preview().is_some_and(|p| !p.hidden.is_empty() && p.items.iter().any(|i| !i.head));
    engine.route_step("route.cancel", &json!({})).expect("scene route shove: route.cancel");
    pushed
}

fn scene_drag(s: &mut State, free_angle: bool, mode: &str) {
    let Some((id, layer, at, to)) = s.engine.as_ref().and_then(|e| e.design().board.as_ref()).and_then(|(_, board)| {
        board.tracks.iter().find_map(|t| match t {
            BoardTrack::Track(t) if t.mid.is_none() && V2::new(t.end.x - t.start.x, t.end.y - t.start.y).squared_euclidean_norm() > 8_000_000i64 * 8_000_000 => {
                let fraction = if free_angle { 0.0 } else { 0.5 };
                let at = V2::new(t.start.x + ((t.end.x - t.start.x) as f64 * fraction) as i32, t.start.y + ((t.end.y - t.start.y) as f64 * fraction) as i32);
                Some((t.uuid, board.layer_name(t.layer).to_string(), at, V2::new(at.x, at.y + 2_500_000)))
            }
            _ => None,
        })
    }) else {
        return;
    };
    if step(s, "route.drag", json!({ "at": [at.x, at.y], "items": [id.to_string()], "layer": layer, "free_angle": free_angle, "mode": mode })) {
        step(s, "route.move", json!({ "at": [to.x, to.y] }));
    }
}

fn scene_drag_footprint(s: &mut State, layer: &str, mode: &str) {
    let Some((id, at)) = s.engine.as_ref().and_then(|e| e.design().board.as_ref()).and_then(|(_, board)| {
        board.footprints.iter().find_map(|footprint| {
            let joined = footprint.pads.iter().any(|pad| {
                board.tracks.iter().any(|t| matches!(t, BoardTrack::Track(t) if t.start == pad.pos || t.end == pad.pos))
            });
            joined.then_some((footprint.uuid, footprint.pos))
        })
    }) else {
        return;
    };
    s.set_selection(std::iter::once(id).collect());
    if step(s, "route.drag", json!({ "at": [at.x, at.y], "items": [id.to_string()], "layer": layer, "free_angle": false, "mode": mode })) {
        step(s, "route.move", json!({ "at": [at.x + 2_000_000, at.y + 1_500_000] }));
    }
}

pub fn settings_scene(s: &mut State, mode: &str) {
    s.ui.view = super::super::super::View::Board;
    open_settings(s);
    if let Some(form) = s.palette.form.as_mut() {
        form.choose("mode", mode);
    }
    crate::shell::palette::form::check(s);
}

pub fn pair_dimensions_scene(s: &mut State) {
    s.ui.view = super::super::super::View::Board;
    open_pair_dimensions(s);
}
