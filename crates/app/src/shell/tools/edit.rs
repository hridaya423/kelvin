// Port of KiCad 10.0.8 pcbnew/tools/edit_tool_move_fct.cpp: EDIT_TOOL::doMoveSelection (the selection follows the
// snapped cursor from the drag origin of PCB_GRID_HELPER::BestDragOrigin; a click, or the release of the drag that
// started it, commits one move; cancel and undo put the items back), with the hover selection of RequestSelection and
// PCB_SELECTION_TOOL::selectionContains for a drag that starts on the selection.

use std::collections::HashSet;

use kelvin_engine::core::Call;
use kelvin_engine::geom::V2;
use kelvin_engine::geom::point_types::PT_END;
use kelvin_engine::kiid::Kiid;
use kelvin_render::Handle;
use rune::{Drag, El, Mods, Phase};
use serde_json::json;

use super::super::palette::form::sheet_of;
use super::super::{State, View};
use super::grid::{self, Anchor, Snapper};
use super::select::{self, Modifiers};
use super::{Active, editor, per_point, world};

const GRIP_MARGIN: f64 = 20.0;

pub struct Move {
    ids: Vec<Kiid>,
    moving: HashSet<Kiid>,
    handles: Vec<Handle>,
    origin: V2,
    grip: V2,
    shown: V2,
    eat_first_up: bool,
    hover: bool,
    snapper: Snapper,
    cursor: Option<(V2, Option<Anchor>)>,
    keep_connections: bool,
    placing: Option<String>,
    pub(super) shades: Vec<Vec<V2>>,
}

pub fn grips(s: &State, point: [f32; 2]) -> bool {
    let moving: HashSet<Handle> = editor(s).moving(s).handles.into_iter().collect();
    let margin = (GRIP_MARGIN * per_point(s)).round() as i32;
    s.canvases[editor(s).canvas()].scene.hit_test(world(s, point), margin).iter().any(|(h, _)| moving.contains(h))
}

const TRACK_DRAG_MOVE: i32 = 0;
const TRACK_DRAG_FREE_ANGLE: i32 = 2;

pub fn drag_candidate(s: &State, c: &select::Candidate) -> bool {
    !s.engine.as_ref().and_then(|e| e.design().board.as_ref()).is_some_and(|(_, b)| b.zones.iter().any(|z| z.uuid == c.id))
}

pub fn hovers(s: &State, point: [f32; 2]) -> bool {
    s.shown_selection().is_empty()
        && editor(s)
            .point(s, world(s, point), select::ACCURACY_PIXELS * per_point(s), Modifiers::default())
            .kept
            .iter()
            .any(|c| drag_candidate(s, c))
}

pub fn start(s: &mut State, point: [f32; 2], from_drag: bool) {
    let hover = s.shown_selection().is_empty();
    if hover {
        select::select_point_where(s, point, Modifiers::default(), |s, c| !from_drag || drag_candidate(s, c));
        if s.tools.select.clarify.is_some() {
            return;
        }
    }
    let ed = editor(s);
    let moving = ed.moving(s);
    let drag_action = s.ui.pcbnew.editing_track_drag_action;
    if from_drag && s.ui.view == View::Board && drag_action != TRACK_DRAG_MOVE && super::route::routable(s, &moving.ids) {
        if hover {
            s.set_selection(HashSet::new());
        }
        super::route::drag(s, point, drag_action == TRACK_DRAG_FREE_ANGLE);
        return;
    }
    if moving.locked > 0 {
        s.toast("Locked items", "Selection contains locked items.", false);
    }
    if moving.ids.is_empty() {
        return;
    }
    s.set_selection(moving.ids.iter().copied().collect());
    let mouse = world(s, point);
    let set: HashSet<Kiid> = moving.ids.iter().copied().collect();
    let origin = drag_origin(s, &moving.handles, &set, mouse);
    s.tools.active = Some(Active::Move(Move {
        ids: moving.ids,
        moving: set,
        handles: moving.handles,
        origin,
        grip: if s.ui.view == View::Schematic { V2::ZERO } else { origin - mouse },
        shown: V2::ZERO,
        eat_first_up: !from_drag,
        hover,
        snapper: Snapper::default(),
        cursor: None,
        keep_connections: false,
        placing: None,
        shades: Vec::new(),
    }));
}

pub fn start_placing(s: &mut State, lib_id: String, at: V2) -> bool {
    let call = Call { command: "board.place_footprint".into(), args: json!({ "footprint": lib_id, "at": [at.x, at.y] }) };
    if let Err(error) = s.engine_apply(call) {
        s.toast("Not done", error, false);
        return false;
    }
    let added: HashSet<Kiid> = std::mem::take(&mut s.last_added).into_iter().collect();
    if added.is_empty() {
        return false;
    }
    s.set_selection(added);
    let moving = editor(s).moving(s);
    let set: HashSet<Kiid> = moving.ids.iter().copied().collect();
    s.tools.active = Some(Active::Move(Move {
        ids: moving.ids,
        moving: set,
        handles: moving.handles,
        origin: at,
        grip: V2::ZERO,
        shown: V2::ZERO,
        eat_first_up: false,
        hover: false,
        snapper: Snapper::default(),
        cursor: None,
        keep_connections: false,
        placing: Some(lib_id),
        shades: Vec::new(),
    }));
    true
}

fn put_back(s: &mut State) {
    let _ = s.history_apply(false);
    s.set_selection(HashSet::new());
}

pub fn carry_by_origin(s: &mut State) {
    if let Some(Active::Move(m)) = &mut s.tools.active {
        m.grip = V2::ZERO;
    }
}

impl Move {
    pub fn placing(&self) -> bool {
        self.placing.is_some()
    }

    pub fn keeps_connections(&self) -> bool {
        self.keep_connections
    }
}

pub fn keep_connections(s: &mut State) {
    if let Some(Active::Move(m)) = &mut s.tools.active {
        m.keep_connections = true;
    }
}

fn sheet_snap(s: &State, at: V2, mods: Mods, moving: &HashSet<Kiid>) -> Option<(V2, Option<Anchor>)> {
    let (Some(engine), (Some(document), _)) = (s.engine.as_ref(), sheet_of(s)) else { return None };
    let skip: Vec<String> = moving.iter().map(Kiid::to_string).collect();
    let args = json!({ "document": document, "at": [i64::from(at.x) * 100, i64::from(at.y) * 100], "snap_to_grid": !mods.cmd, "skip": skip });
    let reply = engine.query("grid.snap", &args).ok()?;
    let [x, y] = [0, 1].map(|k| reply["at"][k].as_i64().unwrap_or(0) as i32 / 100);
    let pos = V2::new(x, y);
    Some((pos, (reply["snapped_to"] == "anchor").then_some(Anchor { pos, types: PT_END })))
}

fn drag_origin(s: &State, handles: &[Handle], moving: &HashSet<Kiid>, mouse: V2) -> V2 {
    if s.ui.view == View::Schematic {
        return sheet_snap(s, mouse, Mods::default(), moving).map_or(mouse, |(pos, _)| pos);
    }
    let scene = &s.canvases[editor(s).canvas()].scene;
    let Some((lo, hi)) = super::super::sheets::box_of(scene, handles) else { return mouse };
    let anchors = editor(s).anchors(s, lo, hi, &|id| moving.contains(&id));
    let distance = |a: &Anchor| f64::from(a.pos.x - mouse.x).hypot(f64::from(a.pos.y - mouse.y));
    anchors.iter().min_by(|a, b| distance(a).total_cmp(&distance(b))).map_or(mouse, |a| a.pos)
}

pub fn moved(s: &mut State, point: [f32; 2], mods: Mods) -> bool {
    let Some(Active::Move(m)) = &s.tools.active else { return false };
    let at = world(s, point) + m.grip;
    let mut snapper = m.snapper;
    let moving = m.moving.clone();
    let sheet = if s.ui.view == View::Schematic { sheet_snap(s, at, mods, &moving) } else { None };
    let (cursor, anchor) = sheet.unwrap_or_else(|| grid::best_snap(s, at, mods, &mut snapper, &|id| !moving.contains(&id)));
    let Some(Active::Move(m)) = &mut s.tools.active else { return false };
    m.snapper = snapper;
    m.cursor = Some((cursor, anchor));
    m.eat_first_up = false;
    let movement = cursor - m.origin;
    let by = movement - m.shown;
    m.shown = movement;
    if by != V2::ZERO && m.keep_connections {
        preview_drag(s);
    } else if by != V2::ZERO {
        let handles = m.handles.clone();
        let index = editor(s).canvas();
        let scene = &mut s.canvases[index].scene;
        for h in handles {
            scene.translate(h, by);
        }
    }
    if by != V2::ZERO {
        refresh_shades(s);
    }
    true
}

fn refresh_shades(s: &mut State) {
    let Some(Active::Move(m)) = &s.tools.active else { return };
    let shades = super::courtyard::shades(s, &m.ids, offset(s, m), true);
    let Some(Active::Move(m)) = &mut s.tools.active else { return };
    m.shades = shades;
}

pub fn primary(s: &mut State, d: &Drag, mods: Mods) {
    match d.phase {
        Phase::Down => {}
        Phase::Move => {
            moved(s, [d.x, d.y], mods);
        }
        Phase::Up if d.cancelled() => {}
        Phase::Up => {
            let Some(Active::Move(m)) = &mut s.tools.active else { return };
            if m.eat_first_up {
                m.eat_first_up = false;
                return;
            }
            commit(s);
        }
    }
}

pub fn cancel(s: &mut State) {
    let Some(Active::Move(m)) = s.tools.active.take() else { return };
    if m.placing.is_some() {
        put_back(s);
        super::footprint_place::wait(s);
        return;
    }
    restore(s, &m);
    if m.hover {
        s.set_selection(HashSet::new());
    }
}

fn offset(s: &State, m: &Move) -> (i64, i64) {
    let moved = editor(s).mirror(s, m.shown);
    let nm = editor(s).nm_per_iu();
    ((f64::from(moved.x) * nm).round() as i64, (f64::from(moved.y) * nm).round() as i64)
}

fn preview_drag(s: &mut State) {
    let Some(Active::Move(m)) = &s.tools.active else { return };
    let (dx, dy) = offset(s, m);
    let ids: Vec<String> = m.ids.iter().map(Kiid::to_string).collect();
    super::sheet_draw::show_preview(s, Call { command: "item.drag".into(), args: json!({ "ids": ids, "dx": dx, "dy": dy }) });
}

fn restore(s: &mut State, m: &Move) {
    if m.keep_connections {
        s.rebuild_sheet();
        return;
    }
    let index = editor(s).canvas();
    let scene = &mut s.canvases[index].scene;
    for &h in &m.handles {
        scene.translate(h, -m.shown);
    }
}

pub(super) fn commit(s: &mut State) {
    let Some(Active::Move(m)) = s.tools.active.take() else { return };
    if let Some(lib_id) = &m.placing {
        put_back(s);
        let at = m.origin + m.shown;
        s.engine_call(Call { command: "board.place_footprint".into(), args: json!({ "footprint": lib_id, "at": [at.x, at.y] }) });
        super::footprint_place::wait(s);
        return;
    }
    if !m.keep_connections {
        restore(s, &m);
    }
    if m.shown != V2::ZERO {
        let (dx, dy) = offset(s, &m);
        if s.ui.view == View::Symbol {
            s.symbol_edit_parts("lib_item.move", &m.ids, json!({ "dx": dx, "dy": dy }));
        } else {
            let ids: Vec<String> = m.ids.iter().map(Kiid::to_string).collect();
            let command = match (s.ui.view, m.keep_connections) {
                (View::Footprint, _) => "footprint_item.move",
                (View::Schematic, true) => "item.drag",
                _ => "item.move",
            };
            s.engine_call(Call { command: command.into(), args: json!({ "ids": ids, "dx": dx, "dy": dy }) });
        }
    }
    if m.hover {
        s.set_selection(HashSet::new());
    }
}

pub fn overlay(s: &State, m: &Move) -> Vec<El> {
    let mut out = super::courtyard::overlay(s, &m.shades);
    if let Some((_, Some(anchor))) = m.cursor {
        out.push(grid::marker(s, anchor));
    }
    out
}
