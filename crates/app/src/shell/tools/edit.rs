// Port of KiCad 10.0.8 pcbnew/tools/edit_tool_move_fct.cpp: EDIT_TOOL::doMoveSelection (the selection follows the
// snapped cursor from the drag origin of PCB_GRID_HELPER::BestDragOrigin; a click, or the release of the drag that
// started it, commits one move; cancel and undo put the items back), with the hover selection of RequestSelection and
// PCB_SELECTION_TOOL::selectionContains for a drag that starts on the selection.

use std::collections::HashSet;

use kelvin_engine::core::Call;
use kelvin_engine::geom::V2;
use kelvin_engine::kiid::Kiid;
use kelvin_render::Handle;
use rune::{Drag, El, Mods, Phase};
use serde_json::json;

use super::super::{State, View};
use super::grid::{self, Anchor, Snapper};
use super::select::{self, Modifiers};
use super::{Active, editor, per_point, world};

/// `selectionContains`'s `GRIP_MARGIN`, in pixels.
const GRIP_MARGIN: f64 = 20.0;

pub struct Move {
    ids: Vec<Kiid>,
    moving: HashSet<Kiid>,
    handles: Vec<Handle>,
    /// The drag origin: the anchor of the moved items nearest the pointer at the start.
    origin: V2,
    /// From the pointer to the drag origin. KiCad warps the pointer onto the drag origin
    /// (`input.warp_mouse_on_move`); Rune cannot move the pointer, so the cursor keeps this offset from it.
    grip: V2,
    /// The movement that the scene shows.
    shown: V2,
    eat_first_up: bool,
    /// The selection was empty, and the move took the item under the pointer.
    hover: bool,
    snapper: Snapper,
    cursor: Option<(V2, Option<Anchor>)>,
}

/// `selectionContains`: whether a drag that starts at `point` grips the selection.
pub fn grips(s: &State, point: [f32; 2]) -> bool {
    let moving: HashSet<Handle> = editor(s).moving(s).handles.into_iter().collect();
    let margin = (GRIP_MARGIN * per_point(s)).round() as i32;
    s.canvases[editor(s).canvas()].scene.hit_test(world(s, point), margin).iter().any(|(h, _)| moving.contains(h))
}

/// `zoneFilledAreaFilter`: a drag does not start on the filled area of a zone that is not selected.
pub fn drag_candidate(s: &State, c: &select::Candidate) -> bool {
    !s.engine.as_ref().and_then(|e| e.design().board.as_ref()).is_some_and(|(_, b)| b.zones.iter().any(|z| z.uuid == c.id))
}

/// `PCB_SELECTION_TOOL::Main`: a drag that starts on an item while nothing is selected takes that item.
pub fn hovers(s: &State, point: [f32; 2]) -> bool {
    s.shown_selection().is_empty()
        && editor(s)
            .point(s, world(s, point), select::ACCURACY_PIXELS * per_point(s), Modifiers::default())
            .kept
            .iter()
            .any(|c| drag_candidate(s, c))
}

/// Starts the move tool: `RequestSelection` takes the item under the pointer when nothing is selected, and drops what
/// the move cannot take.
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
    if from_drag && s.ui.view == View::Board && super::route::routable(s, &moving.ids) {
        if hover {
            s.set_selection(HashSet::new());
        }
        super::route::drag(s, point, false);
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
        grip: origin - mouse,
        shown: V2::ZERO,
        eat_first_up: !from_drag,
        hover,
        snapper: Snapper::default(),
        cursor: None,
    }));
}

/// `BestDragOrigin`: the anchor of the moved items nearest the pointer, else the pointer.
fn drag_origin(s: &State, handles: &[Handle], moving: &HashSet<Kiid>, mouse: V2) -> V2 {
    let scene = &s.canvases[editor(s).canvas()].scene;
    let Some((lo, hi)) = super::super::sheets::box_of(scene, handles) else { return mouse };
    let anchors = editor(s).anchors(s, lo, hi, &|id| moving.contains(&id));
    let distance = |a: &Anchor| f64::from(a.pos.x - mouse.x).hypot(f64::from(a.pos.y - mouse.y));
    anchors.iter().min_by(|a, b| distance(a).total_cmp(&distance(b))).map_or(mouse, |a| a.pos)
}

/// The motion: the cursor snaps with the moved items left out of the anchors, and the items follow it.
pub fn moved(s: &mut State, point: [f32; 2], mods: Mods) -> bool {
    let Some(Active::Move(m)) = &s.tools.active else { return false };
    let at = world(s, point) + m.grip;
    let mut snapper = m.snapper;
    let moving = m.moving.clone();
    let (cursor, anchor) = grid::best_snap(s, at, mods, &mut snapper, &|id| !moving.contains(&id));
    let Some(Active::Move(m)) = &mut s.tools.active else { return false };
    m.snapper = snapper;
    m.cursor = Some((cursor, anchor));
    m.eat_first_up = false;
    let movement = cursor - m.origin;
    let by = movement - m.shown;
    m.shown = movement;
    if by != V2::ZERO {
        let handles = m.handles.clone();
        let index = editor(s).canvas();
        let scene = &mut s.canvases[index].scene;
        for h in handles {
            scene.translate(h, by);
        }
    }
    true
}

/// A click commits; the release of the drag that started the move commits; the first release after a move started
/// from a key is eaten, as `eatFirstMouseUp` does.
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

/// Puts the shown items back and leaves the tool.
pub fn cancel(s: &mut State) {
    let Some(Active::Move(m)) = s.tools.active.take() else { return };
    restore(s, &m);
    if m.hover {
        s.set_selection(HashSet::new());
    }
}

fn restore(s: &mut State, m: &Move) {
    let index = editor(s).canvas();
    let scene = &mut s.canvases[index].scene;
    for &h in &m.handles {
        scene.translate(h, -m.shown);
    }
}

/// `aCommit->Push( _( "Move" ) )`: one `item.move` of the top-level items by the shown movement.
pub(super) fn commit(s: &mut State) {
    let Some(Active::Move(m)) = s.tools.active.take() else { return };
    restore(s, &m);
    let nm = editor(s).nm_per_iu();
    if m.shown != V2::ZERO {
        let moved = editor(s).mirror(s, m.shown);
        let (dx, dy) = ((f64::from(moved.x) * nm).round() as i64, (f64::from(moved.y) * nm).round() as i64);
        if s.ui.view == View::Symbol {
            s.symbol_edit_parts("lib_item.move", &m.ids, json!({ "dx": dx, "dy": dy }));
        } else {
            let ids: Vec<String> = m.ids.iter().map(Kiid::to_string).collect();
            let command = if s.ui.view == View::Footprint { "footprint_item.move" } else { "item.move" };
            s.engine_call(Call { command: command.into(), args: json!({ "ids": ids, "dx": dx, "dy": dy }) });
        }
    }
    if m.hover {
        s.set_selection(HashSet::new());
    }
}

/// The snap marker at the cursor.
pub fn overlay(s: &State, m: &Move) -> Vec<El> {
    match m.cursor {
        Some((_, Some(anchor))) => vec![grid::marker(s, anchor)],
        _ => Vec::new(),
    }
}
