// Port of KiCad 10.0.8 pcbnew/tools/edit_tool_move_fct.cpp: EDIT_TOOL::doMoveSelection (the selection follows the
// snapped cursor from the drag origin of PCB_GRID_HELPER::BestDragOrigin; a click, or the release of the drag that
// started it, commits one move; cancel and undo put the items back), with the hover selection of RequestSelection and
// PCB_SELECTION_TOOL::selectionContains for a drag that starts on the selection.

use std::collections::HashSet;

use kelvin_app::canvas::guides::Guided;
use kelvin_engine::core::Call;
use kelvin_engine::geom::V2;
use kelvin_engine::geom::point_types::{PT_END, PT_ON_ELEMENT};
use kelvin_engine::kiid::Kiid;
use kelvin_render::Handle;
use rune::{Drag, El, LineCap, Mods, Phase, Shape, canvas};
use serde_json::json;

use super::super::engine_away::Preview;
use super::super::palette::form::sheet_of;
use super::super::{SHEET, State, View};
use super::grid::{self, Anchor, Snapper};
use super::select::{self, Modifiers};
use super::smart_guides;
use super::{Active, editor, per_point, pick, screen, world};

const GRIP_MARGIN: f64 = 20.0;

pub struct Move {
    pub(super) ids: Vec<Kiid>,
    moving: HashSet<Kiid>,
    handles: Vec<Handle>,
    origin: V2,
    grip: V2,
    shown: V2,
    eat_first_up: bool,
    patterned: bool,
    pub(super) pattern_preview: Option<super::meander::MovedPattern>,
    hover: bool,
    pub(super) snapper: Snapper,
    cursor: Option<(V2, Option<Anchor>)>,
    keep_connections: bool,
    wired_move: bool,
    placing: Option<Placing>,
    drop: Option<(Kiid, [V2; 2])>,
    individually: Option<Individually>,
    pub(super) shades: Vec<Vec<V2>>,
    pub(super) dynamic_ratsnest: super::inline_drag::Lines,
    axis: AxisLock,
    api_client: Option<String>,
    pub(super) net_collision: super::net_collision::NetCollision,
    pub(super) boxes: Option<grid::PartBoxes>,
    guides: Guides,
}

#[derive(Default)]
struct Guides {
    smart: Option<Box<smart_guides::Smart>>,
    shown: Guided,
}

#[derive(Clone, Copy, Default, PartialEq)]
enum Axis {
    #[default]
    Free,
    Horizontal,
    Vertical,
}

#[derive(Clone, Copy, Default)]
struct AxisLock {
    axis: Axis,
    last: Option<(i8, i8, bool)>,
}

impl AxisLock {
    fn arrow(&mut self, dx: i8, dy: i8, fast: bool) {
        let (wanted, opposite) = if dy == 0 { (Axis::Horizontal, (-dx, 0)) } else { (Axis::Vertical, (0, -dy)) };
        if !fast {
            self.axis = match (self.axis == wanted, self.last) {
                (true, Some((last_dx, last_dy, false))) if (last_dx, last_dy) == opposite => Axis::Free,
                _ => wanted,
            };
        }
        self.last = Some((dx, dy, fast));
    }
}

#[cfg(test)]
pub fn shown(s: &State) -> V2 {
    match &s.tools.active {
        Some(Active::Move(m)) => m.shown,
        _ => V2::ZERO,
    }
}

pub fn arrow(s: &mut State, dx: i8, dy: i8, fast: bool) {
    if s.ui.view != View::Schematic {
        return;
    }
    if let Some(Active::Move(m)) = &mut s.tools.active {
        m.axis.arrow(dx, dy, fast);
    }
}

enum Placing {
    Footprint(String),
    Command(Call),
    Paste(Call),
    Duplicate(Call, Vec<Kiid>),
    Symbol(Call),
    PinWire(Call),
}

struct Individually {
    items: Vec<Kiid>,
    index: usize,
    started: bool,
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

pub fn unselected_under(s: &State, point: [f32; 2]) -> Option<Kiid> {
    if s.shown_selection().is_empty() {
        return None;
    }
    let found = editor(s).point(s, world(s, point), select::ACCURACY_PIXELS * per_point(s), Modifiers::default());
    found.kept.iter().find(|c| drag_candidate(s, c)).map(|c| c.id).filter(|id| !s.selected.contains(id))
}

pub fn start(s: &mut State, point: [f32; 2], from_drag: bool) {
    begin(s, point, from_drag, None);
}

pub fn start_with_reference(s: &mut State, point: [f32; 2], reference: V2, hover: bool) {
    begin(s, point, false, Some(reference));
    if let Some(Active::Move(m)) = &mut s.tools.active {
        m.hover = hover;
    }
}

pub fn start_individually(s: &mut State, point: [f32; 2]) {
    let items = editor(s).moving(s).ids;
    if items.len() < 2 {
        return;
    }
    s.set_selection([items[0]].into_iter().collect());
    begin(s, point, false, None);
    if let Some(Active::Move(m)) = &mut s.tools.active {
        m.individually = Some(Individually { items, index: 0, started: false });
    }
}

fn begin(s: &mut State, point: [f32; 2], from_drag: bool, reference: Option<V2>) {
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
    let origin = reference.unwrap_or_else(|| drag_origin(s, &moving.handles, &set, mouse));
    s.tools.active = Some(Active::Move(Move {
        ids: moving.ids,
        moving: set,
        handles: moving.handles,
        origin,
        grip: if s.ui.view == View::Schematic { V2::ZERO } else { origin - mouse },
        shown: V2::ZERO,
        eat_first_up: !from_drag,
        patterned: false,
        pattern_preview: None,
        hover,
        snapper: Snapper::default(),
        cursor: None,
        keep_connections: from_drag && s.ui.view == View::Schematic && !s.ui.eeschema.input_drag_is_move,
        wired_move: false,
        placing: None,
        drop: None,
        individually: None,
        shades: Vec::new(),
        dynamic_ratsnest: Vec::new(),
        axis: AxisLock::default(),
        api_client: None,
        net_collision: Default::default(),
        boxes: None,
        guides: Guides::default(),
    }));
    if let Some(Active::Move(m)) = &s.tools.active {
        super::courtyard::init(s, &m.ids);
    }
    if s.ui.view == View::Board
        && let Some(engine) = &s.engine
    {
        engine.prepare_board_lookups();
    }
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
        patterned: false,
        pattern_preview: None,
        hover: false,
        snapper: Snapper::default(),
        cursor: None,
        keep_connections: false,
        wired_move: false,
        placing: Some(Placing::Footprint(lib_id)),
        drop: None,
        individually: None,
        shades: Vec::new(),
        dynamic_ratsnest: Vec::new(),
        axis: AxisLock::default(),
        api_client: None,
        net_collision: Default::default(),
        boxes: None,
        guides: Guides::default(),
    }));
    true
}

pub fn carry_placed(s: &mut State, call: Call) {
    let at = call.args["at"].as_array().and_then(|point| Some(V2::new(i32::try_from(point.first()?.as_i64()?).ok()?, i32::try_from(point.get(1)?.as_i64()?).ok()?))).unwrap_or(V2::ZERO);
    carry(s, Placing::Command(call), at);
}

pub fn carry_pasted(s: &mut State, call: Call, at: V2) {
    carry(s, Placing::Paste(call), at);
}

pub fn duplicate(s: &mut State) {
    if s.tools.active.is_some() || !matches!(s.ui.view, View::Board | View::Footprint | View::Schematic) {
        return;
    }
    let originals = s.shown_selection();
    if originals.is_empty() {
        return;
    }
    let command = match s.ui.view {
        View::Footprint => "footprint_item.duplicate",
        View::Schematic => "item.duplicate",
        _ => "board_item.duplicate",
    };
    let call = Call { command: command.into(), args: json!({ "ids": originals.iter().map(Kiid::to_string).collect::<Vec<_>>() }) };
    s.engine_send(call.clone(), Preview::None, move |s| {
        let added: HashSet<Kiid> = std::mem::take(&mut s.last_added).into_iter().collect();
        if added.is_empty() {
            return;
        }
        s.set_selection(added);
        if let Some(at) = super::pointer_snapped(s) {
            carry(s, if s.ui.view == View::Schematic { Placing::Paste(call) } else { Placing::Duplicate(call, originals) }, at);
        }
    });
}

pub fn carry_pin_wires(s: &mut State, call: Call, at: V2) {
    carry(s, Placing::PinWire(call), at);
    if let Some(Active::Move(m)) = &mut s.tools.active {
        m.keep_connections = true;
    }
    s.ui.pointer = Some(screen(s, at));
}

pub fn carry_symbol_item(s: &mut State, call: Call, at: V2) {
    carry(s, Placing::Symbol(call), at);
}

fn carry(s: &mut State, placing: Placing, at: V2) {
    let moving = editor(s).moving(s);
    if moving.ids.is_empty() {
        return;
    }
    let set: HashSet<Kiid> = moving.ids.iter().copied().collect();
    s.tools.active = Some(Active::Move(Move {
        ids: moving.ids,
        moving: set,
        handles: moving.handles,
        origin: at,
        grip: V2::ZERO,
        shown: V2::ZERO,
        eat_first_up: false,
        patterned: false,
        pattern_preview: None,
        hover: false,
        snapper: Snapper::default(),
        cursor: None,
        keep_connections: false,
        wired_move: false,
        placing: Some(placing),
        drop: None,
        individually: None,
        shades: Vec::new(),
        dynamic_ratsnest: Vec::new(),
        axis: AxisLock::default(),
        api_client: None,
        net_collision: Default::default(),
        boxes: None,
        guides: Guides::default(),
    }));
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

    pub fn placed_command(&self) -> Option<&str> {
        match &self.placing {
            Some(Placing::Command(call) | Placing::Symbol(call)) => Some(&call.command),
            _ => None,
        }
    }

    pub fn pasting(&self) -> bool {
        matches!(self.placing, Some(Placing::Paste(_)))
    }

    pub fn pin_wiring(&self) -> bool {
        matches!(self.placing, Some(Placing::PinWire(_)))
    }

    pub fn duplicating(&self) -> bool {
        matches!(self.placing, Some(Placing::Duplicate(..)))
    }

    pub fn keeps_connections(&self) -> bool {
        self.keep_connections
    }

    pub fn moves_with_wires(&self) -> bool {
        self.wired_move
    }

    pub fn restarts_as(&self, keep_connections: bool) -> bool {
        self.keep_connections != keep_connections && self.placing.is_none()
    }

    pub fn individually(&self) -> bool {
        self.individually.is_some()
    }
}

pub fn individual_status(s: &State, m: &Move) -> String {
    let Some(each) = &m.individually else { return String::new() };
    format!(
        "{} · item {} of {} · click to place it and take the next · {} skips it · Esc puts every item back",
        s.keymap.binding(crate::shell::keymap::Action::MoveIndividually).name,
        each.index + 1,
        each.items.len(),
        s.keymap.binding(crate::shell::keymap::Action::Skip).name,
    )
}

pub fn skip(s: &mut State) {
    if !matches!(&s.tools.active, Some(Active::Move(m)) if m.individually()) {
        return;
    }
    let Some(Active::Move(mut m)) = s.tools.active.take() else { return };
    m.boxes = None;
    restore(s, &m);
    next_item(s, m);
}

fn next_item(s: &mut State, m: Move) {
    let (cursor, Some(mut each)) = (m.cursor, m.individually) else { return };
    each.index += 1;
    let Some(&item) = each.items.get(each.index) else { return };
    s.set_selection([item].into_iter().collect());
    let moving = editor(s).moving(s);
    let set: HashSet<Kiid> = moving.ids.iter().copied().collect();
    let Some(origin) = pick::position_of(s, item).or(cursor.map(|(at, _)| at)) else { return };
    s.tools.active = Some(Active::Move(Move {
        ids: moving.ids,
        moving: set,
        handles: moving.handles,
        origin,
        grip: V2::ZERO,
        shown: V2::ZERO,
        eat_first_up: false,
        patterned: false,
        pattern_preview: None,
        hover: false,
        snapper: Snapper::default(),
        cursor: None,
        keep_connections: false,
        wired_move: false,
        placing: None,
        drop: None,
        individually: Some(each),
        shades: Vec::new(),
        dynamic_ratsnest: Vec::new(),
        axis: AxisLock::default(),
        api_client: None,
        net_collision: Default::default(),
        boxes: None,
        guides: Guides::default(),
    }));
    if let Some(point) = s.ui.pointer.or(cursor.map(|(at, _)| screen(s, at))) {
        moved(s, point, Mods::default());
    }
}

fn commit_individually(s: &mut State, mut m: Move) {
    if m.shown != V2::ZERO {
        let (dx, dy) = offset(s, &m);
        let ids: Vec<String> = m.ids.iter().map(Kiid::to_string).collect();
        let command = if s.ui.view == View::Footprint { "footprint_item.move" } else { "item.move" };
        let started = m.individually.as_ref().is_some_and(|each| each.started);
        match s.engine_apply_with(Call { command: command.into(), args: json!({ "ids": ids, "dx": dx, "dy": dy }) }, started) {
            Ok(Some(_)) => {
                if let Some(each) = &mut m.individually {
                    each.started = true;
                }
            }
            Ok(None) => {}
            Err(error) => s.toast("Not done", error, false),
        }
    }
    next_item(s, m);
}

#[cfg(test)]
pub fn keeps_connections(s: &State) -> Option<bool> {
    match &s.tools.active {
        Some(Active::Move(m)) => Some(m.keep_connections),
        _ => None,
    }
}

pub fn keep_connections(s: &mut State) {
    if let Some(Active::Move(m)) = &mut s.tools.active {
        m.keep_connections = true;
        m.wired_move = false;
    }
}

pub fn move_with_wires(s: &mut State) {
    if let Some(Active::Move(m)) = &mut s.tools.active {
        m.keep_connections = true;
        m.wired_move = true;
    }
}

fn sheet_snap(s: &State, at: V2, mods: Mods, moving: &HashSet<Kiid>) -> Option<(V2, Option<Anchor>)> {
    let (Some(engine), (Some(document), _)) = (s.engine.as_ref(), sheet_of(s)) else { return None };
    let skip: Vec<String> = moving.iter().map(Kiid::to_string).collect();
    let args = grid::with_sheet_grids(s, json!({ "document": document, "at": [i64::from(at.x) * 100, i64::from(at.y) * 100], "snap_to_grid": !mods.cmd && super::grid_snapping(s), "skip": skip }));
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
    let Some(Active::Move(m)) = &mut s.tools.active else { return false };
    let kept = m.boxes.take();
    let boxes = grid::PartBoxes::current(s, kept);
    let Some(Active::Move(m)) = &mut s.tools.active else { return false };
    m.boxes = boxes;
    let Some(Active::Move(m)) = &s.tools.active else { return false };
    let at = world(s, point) + m.grip;
    let mut snapper = m.snapper.clone();
    let moving = m.moving.clone();
    let kind = grid::selection_grid(s, &m.ids);
    if s.ui.view != View::Schematic {
        snapper.lines.set_directions(grid::snap_line_directions(s.angle_snap_mode()));
        if snapper.lines.get_snap_line_origin().is_none() {
            snapper.lines.set_snap_line_origin(m.origin);
        }
    }
    let sheet = if s.ui.view == View::Schematic { sheet_snap(s, at, mods, &moving) } else { None };
    let (cursor, anchor) = sheet.unwrap_or_else(|| grid::best_snap_on(s, at, mods, &mut snapper, &|id| !moving.contains(&id), kind));
    let Some(Active::Move(m)) = &mut s.tools.active else { return false };
    let previous = m.origin + m.shown;
    let locked = |free: V2| match m.axis.axis {
        Axis::Free => free,
        Axis::Horizontal => V2::new(free.x, previous.y),
        Axis::Vertical => V2::new(previous.x, free.y),
    };
    let (cursor, raw) = (locked(cursor), locked(at));
    let line_snapped = s.ui.view != View::Schematic && snapper.lines.get_snap_line_end().is_some();
    m.snapper = snapper;
    let (cursor, anchor) = guide(s, point, mods, raw, cursor, anchor, line_snapped);
    let Some(Active::Move(m)) = &mut s.tools.active else { return false };
    m.cursor = Some((cursor, anchor));
    m.eat_first_up = false;
    let movement = cursor - m.origin;
    let by = movement - m.shown;
    m.shown = movement;
    let (keep_connections, ids, handles) = (m.keep_connections, m.ids.clone(), m.handles.clone());
    if by != V2::ZERO && keep_connections {
        preview_drag(s);
    } else if by != V2::ZERO {
        match lone_pattern(s, &ids) {
            Some(generator) => preview_pattern(s, generator),
            None => {
                let index = editor(s).canvas();
                s.canvases[index].scene.translate_all(&handles, by);
            }
        }
    }
    if by != V2::ZERO {
        refresh_shades(s);
    }
    let drop = drop_target(s, mods.cmd);
    if let Some(Active::Move(m)) = &mut s.tools.active {
        m.drop = drop;
    }
    true
}

fn guide(s: &mut State, point: [f32; 2], mods: Mods, raw: V2, snapped: V2, anchor: Option<Anchor>, line_snapped: bool) -> (V2, Option<Anchor>) {
    let keyed = s.tools.keyed.is_some_and(|keyed| (keyed[0] - point[0]).abs() < 0.5 && (keyed[1] - point[1]).abs() < 0.5);
    let Some(Active::Move(m)) = &mut s.tools.active else { return (snapped, anchor) };
    m.guides.shown = Guided::default();
    if mods.shift || mods.cmd || m.keep_connections {
        return (snapped, anchor);
    }
    let kept = m.guides.smart.take();
    let (ids, origin, axis) = (m.ids.clone(), m.origin, m.axis.axis);
    let Some(smart) = smart_guides::prepare(s, &ids, kept) else { return (snapped, anchor) };
    let held_by_kicad = line_snapped || anchor.is_some_and(|anchor| anchor.types & PT_ON_ELEMENT == 0);
    let free = !keyed && !held_by_kicad;
    let magnet = [free && axis != Axis::Vertical, free && axis != Axis::Horizontal];
    let guided = smart_guides::solve(s, &smart, raw - origin, snapped - origin, magnet);
    let held = guided.held != [false; 2];
    let cursor = origin + guided.by;
    let Some(Active::Move(m)) = &mut s.tools.active else { return (snapped, anchor) };
    m.guides = Guides { smart: Some(smart), shown: guided };
    (cursor, anchor.filter(|_| !held))
}

fn drop_target(s: &State, ctrl: bool) -> Option<(Kiid, [V2; 2])> {
    let Some(Active::Move(m)) = &s.tools.active else { return None };
    let (View::Schematic, false, Some((cursor, _)), Some(engine)) = (s.ui.view, m.keep_connections, m.cursor, s.engine.as_ref()) else { return None };
    let (dx, dy) = offset(s, m);
    let ids: Vec<String> = m.ids.iter().map(Kiid::to_string).collect();
    let args = json!({ "ids": ids, "dx": dx, "dy": dy, "x": i64::from(cursor.x) * 100, "y": i64::from(cursor.y) * 100, "ctrl": ctrl });
    let reply = engine.query("sheet.drop_target", &args).ok()?;
    let sheet = Kiid::parse(reply["sheet"].as_str()?)?;
    let [left, top, right, bottom] = [0, 1, 2, 3].map(|k| reply["body"][k].as_i64().unwrap_or(0) as i32);
    Some((sheet, [V2::new(left, top), V2::new(right, bottom)]))
}

fn refresh_shades(s: &mut State) {
    let Some(Active::Move(m)) = &s.tools.active else { return };
    let shades = super::courtyard::shades(s, &m.ids, offset(s, m), true);
    let (ids, shown) = (m.ids.clone(), editor(s).mirror(s, m.shown));
    let ratsnest = super::inline_drag::move_lines(s, &ids, shown);
    let Some(Active::Move(m)) = &mut s.tools.active else { return };
    m.shades = shades;
    m.dynamic_ratsnest = ratsnest;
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

pub(in crate::shell) fn set_api_client(s: &mut State, client: String) {
    if let Some(Active::Move(m)) = &mut s.tools.active {
        m.api_client = Some(client);
    }
}

pub fn cancel(s: &mut State) {
    let Some(Active::Move(mut m)) = s.tools.active.take() else { return };
    m.boxes = None;
    if let Some(placing) = &m.placing {
        put_back(s);
        if let Placing::Duplicate(_, originals) = placing {
            s.set_selection(originals.iter().copied().collect());
        }
        if matches!(placing, Placing::Footprint(_)) {
            super::footprint_place::wait(s);
        }
        if matches!(placing, Placing::Symbol(call) if call.command == "lib_text.add") {
            super::symbol_draw::start(s, super::symbol_draw::Kind::Text);
        }
        return;
    }
    restore(s, &m);
    if m.individually.as_ref().is_some_and(|each| each.started) {
        let _ = s.history_apply(false);
    }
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
    let kiids = m.ids.clone();
    super::sheet_draw::show_preview(s, drag_call(&kiids, dx, dy, m.pin_wiring()));
    s.canvases[SHEET].scene.dim_normal = !s.selected.is_empty();
    let found = super::net_collision::find(s, &kiids, dx, dy);
    if let Some(Active::Move(m)) = &mut s.tools.active {
        m.net_collision = found;
    }
}

pub fn drag_call(ids: &[Kiid], dx: i64, dy: i64, ends_only: bool) -> Call {
    let ids: Vec<String> = ids.iter().map(Kiid::to_string).collect();
    let mut args = json!({ "ids": ids, "dx": dx, "dy": dy });
    if ends_only {
        args["end_only"] = args["ids"].clone();
    }
    Call { command: "item.drag".into(), args }
}

pub fn warns(s: &State) -> bool {
    matches!(&s.tools.active, Some(Active::Move(m)) if m.net_collision.warns())
}

fn preview_pattern(s: &mut State, generator: Kiid) {
    let Some(Active::Move(m)) = &s.tools.active else { return };
    let (dx, dy) = offset(s, m);
    let shown = s.engine.as_mut().and_then(|engine| super::meander::moved_pattern(engine, generator, dx, dy));
    if let Some(Active::Move(m)) = &mut s.tools.active {
        m.patterned = true;
        m.pattern_preview = shown;
    }
}

fn restore(s: &mut State, m: &Move) {
    if m.patterned {
        return;
    }
    if m.keep_connections {
        s.rebuild_sheet();
        return;
    }
    let index = editor(s).canvas();
    s.canvases[index].scene.translate_all(&m.handles, -m.shown);
}

fn lone_pattern(s: &State, ids: &[Kiid]) -> Option<Kiid> {
    if s.ui.view != View::Board || ids.is_empty() {
        return None;
    }
    let generators = &s.engine.as_ref()?.design().pcb().generators;
    generators.iter().find(|generator| ids.iter().all(|id| *id == generator.uuid || generator.members.contains(id))).map(|generator| generator.uuid)
}

pub(in crate::shell) fn commit(s: &mut State) {
    let Some(Active::Move(mut m)) = s.tools.active.take() else { return };
    m.boxes = None;
    if let Some(placing) = m.placing.take() {
        let at = m.origin + m.shown;
        let select_added = |s: &mut State| {
            let added = std::mem::take(&mut s.last_added).into_iter().collect();
            s.set_selection(added);
        };
        match placing {
            Placing::Footprint(lib_id) => s.engine_send_after_undo(Call { command: "board.place_footprint".into(), args: json!({ "footprint": lib_id, "at": [at.x, at.y] }) }, super::footprint_place::wait),
            Placing::Command(mut call) => {
                call.args["at"] = json!([at.x, at.y]);
                let command = call.command.clone();
                s.engine_send_after_undo(call, move |s| {
                    select_added(s);
                    s.ui.palette_open = true;
                    super::super::palette::open_form(s, &command);
                });
            }
            Placing::Symbol(mut call) => {
                put_back(s);
                call.args["at"] = json!([i64::from(at.x) * 100, i64::from(at.y) * 100]);
                let again = call.command == "lib_text.add";
                s.symbol_call(&call.command, call.args);
                s.set_selection(HashSet::new());
                if again {
                    super::symbol_draw::start(s, super::symbol_draw::Kind::Text);
                }
            }
            Placing::Duplicate(mut call, _) => {
                let (dx, dy) = offset(s, &m);
                call.args["dx"] = json!(dx);
                call.args["dy"] = json!(dy);
                s.engine_send_after_undo(call, select_added);
            }
            Placing::PinWire(mut call) => {
                let (dx, dy) = offset(s, &m);
                call.args["dx"] = json!(dx);
                call.args["dy"] = json!(dy);
                s.engine_send_after_undo(call, |s| {
                    let added: HashSet<Kiid> = s.last_output["added"].as_array().into_iter().flatten().filter_map(|id| Kiid::parse(id.as_str()?)).collect();
                    s.set_selection(added);
                });
            }
            Placing::Paste(mut call) => {
                let nm = editor(s).nm_per_iu();
                call.args["at"] = json!([(f64::from(at.x) * nm).round() as i64, (f64::from(at.y) * nm).round() as i64]);
                s.engine_send_after_undo(call, select_added);
            }
        }
        return;
    }
    let staged_for = m.api_client.clone().filter(|_| s.ui.view == View::Board && m.shown != V2::ZERO && m.drop.is_none() && m.individually.is_none());
    let away = m.shown != V2::ZERO && staged_for.is_none() && m.drop.is_none() && m.individually.is_none() && !m.keep_connections && !m.patterned && s.may_go_away() && lone_pattern(s, &m.ids).is_none();
    if away {
        let (dx, dy) = offset(s, &m);
        let ids: Vec<String> = m.ids.iter().map(Kiid::to_string).collect();
        let preview = Preview::Moved { canvas: editor(s).canvas(), handles: std::mem::take(&mut m.handles), by: m.shown };
        let hover = m.hover;
        s.engine_send(Call { command: "item.move".into(), args: json!({ "ids": ids, "dx": dx, "dy": dy }) }, preview, move |s| {
            if hover {
                s.set_selection(HashSet::new());
            }
            super::inline_drag::sync_block(s);
        });
        return;
    }
    if !m.keep_connections && staged_for.is_none() {
        restore(s, &m);
    }
    if m.individually.is_some() {
        commit_individually(s, m);
        return;
    }
    if m.shown != V2::ZERO {
        let (dx, dy) = offset(s, &m);
        if s.ui.view == View::Symbol {
            s.symbol_edit_parts("lib_item.move", &m.ids, json!({ "dx": dx, "dy": dy }));
        } else {
            let ids: Vec<String> = m.ids.iter().map(Kiid::to_string).collect();
            let pattern = lone_pattern(s, &m.ids);
            let command = match (s.ui.view, m.keep_connections) {
                _ if pattern.is_some() => "board.move_tuning_pattern",
                (View::Footprint, _) => "footprint_item.move",
                (View::Schematic, true) => "item.drag",
                _ => "item.move",
            };
            let move_args = match pattern {
                Some(id) => json!({ "id": id.to_string(), "dx": dx, "dy": dy }),
                None => json!({ "ids": ids, "dx": dx, "dy": dy }),
            };
            match m.drop {
                Some((sheet, _)) => {
                    s.engine_call(Call { command: "item.move_to_sheet".into(), args: json!({ "ids": ids, "sheet": sheet.to_string(), "dx": dx, "dy": dy }) });
                    s.set_selection(HashSet::new());
                }
                None => {
                    let call = Call { command: command.into(), args: move_args };
                    match staged_for {
                        Some(client) => s.stage_api_call(&client, call),
                        None => s.engine_call(call),
                    }
                }
            }
        }
    }
    if m.hover {
        s.set_selection(HashSet::new());
    }
}

pub fn overlay(s: &State, m: &Move) -> Vec<El> {
    let mut out = super::courtyard::overlay(s, &m.shades);
    out.extend(super::inline_drag::overlay(s, &m.dynamic_ratsnest));
    out.extend(m.pattern_preview.iter().map(|moved| super::meander::moved_overlay(s, moved)));
    out.extend(super::net_collision::overlay(s, &m.net_collision));
    out.extend(grid::guides(s, &m.snapper));
    out.extend(smart_guides::overlay(s, &m.guides.shown));
    if let Some((_, Some(anchor))) = m.cursor {
        out.push(grid::marker(s, anchor));
    }
    if let Some((_, [lo, hi])) = m.drop {
        let [a, b] = [lo, hi].map(|corner| screen(s, corner));
        let ring = vec![a, [b[0], a[1]], b, [a[0], b[1]]];
        let color = s.theme.c.accent;
        out.push(canvas(Shape::new().stroke_with(ring, true, 3.0, LineCap::Butt, color)).key("drop-sheet").pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)));
    }
    out
}

pub fn drop_scene(s: &mut State) {
    use kelvin_engine::sch::items::LineLayer;
    use kelvin_engine::sch::screen::SchItem;
    s.set_view(View::Schematic);
    let Some(document) = sheet_of(s).0 else { return };
    let Some(engine) = s.engine.as_ref() else { return };
    let design = engine.design();
    let Ok(doc) = design.document(&document) else { return };
    let items = &design.screen(doc).items;
    let Some(body) = items.iter().find_map(|item| match item {
        SchItem::Sheet(sheet) => Some([sheet.position, sheet.position + sheet.size]),
        _ => None,
    }) else { return };
    let Some(wire) = items.iter().filter_map(|item| match item {
        SchItem::Line(line) if line.layer == LineLayer::Wire => Some(line),
        _ => None,
    }).min_by_key(|line| (line.end.x - line.start.x).abs() + (line.end.y - line.start.y).abs()) else { return };
    let (id, start) = (wire.uuid, wire.start);
    s.set_selection([id].into_iter().collect());
    s.ui.pointer = Some(screen(s, start));
    s.run(crate::shell::keymap::Action::Move);
    moved(s, screen(s, V2::new((body[0].x + body[1].x) / 2, (body[0].y + body[1].y) / 2)), Mods::default());
}

pub fn free_pad_scene(s: &mut State) {
    s.set_view(View::Board);
    s.ui.pcbnew.editing_allow_free_pads = true;
    let Some((footprint, pad)) = s.engine.as_ref().and_then(|e| e.design().board.as_ref()).and_then(|(_, b)| b.footprints.iter().find(|f| f.pads.len() >= 6).map(|f| (f.pos, f.pads[0].clone()))) else { return };
    let viewport = s.canvases[crate::shell::BOARD].viewport();
    let zoom = if viewport[0] > 0.0 { viewport[0] / 12_000_000.0 } else { 1.2e-4 };
    s.canvases[crate::shell::BOARD].jump_to(([f64::from(footprint.x), f64::from(footprint.y)], zoom));
    s.set_selection([pad.uuid].into_iter().collect());
    let from = screen(s, pad.pos);
    s.ui.pointer = Some(from);
    s.run(crate::shell::keymap::Action::Move);
    moved(s, screen(s, V2::new(pad.pos.x + 4_000_000, pad.pos.y - 3_000_000)), Mods::default());
}

pub fn individually_scene(s: &mut State) {
    s.set_view(View::Board);
    let Some((mut footprints, pads)) = s.engine.as_ref().and_then(|e| e.design().board.as_ref()).map(|(_, b)| {
        (b.footprints.iter().filter(|f| f.pads.len() == 2).map(|f| (f.uuid, f.pos)).collect::<Vec<_>>(), b.footprints.iter().flat_map(|f| f.pads.iter().map(|pad| pad.pos)).collect::<Vec<_>>())
    }) else { return };
    footprints.truncate(3);
    let (low, high) = pads.iter().fold((V2::new(i32::MAX, i32::MAX), V2::new(i32::MIN, i32::MIN)), |(low, high), p| (V2::new(low.x.min(p.x), low.y.min(p.y)), V2::new(high.x.max(p.x), high.y.max(p.y))));
    let spots: Vec<V2> = (0..footprints.len() as i32).map(|row| V2::new(high.x + 12_000_000, low.y + 12_000_000 + row * 12_000_000)).collect();
    s.set_selection(footprints.iter().map(|&(id, _)| id).collect());
    let Some(&(_, at)) = footprints.first() else { return };
    start_individually(s, screen(s, at));
    for (index, spot) in spots.iter().enumerate().take(2) {
        moved(s, screen(s, *spot), Mods::default());
        if index == 0 {
            commit(s);
        }
    }
}

#[cfg(test)]
mod tests {
    use kelvin_engine::sch::items::LineLayer;
    use kelvin_engine::sch::screen::SchItem;

    use super::*;
    use crate::shell::keymap::Action;

    const PIC: &str = "D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro";

    fn items(s: &State) -> Vec<SchItem> {
        let design = s.engine.as_ref().unwrap().design();
        let document = sheet_of(s).0.unwrap();
        design.screen(design.document(&document).unwrap()).items.clone()
    }

    #[test]
    fn a_move_that_ends_over_a_sheet_drops_the_items_into_it_and_undo_brings_them_back() {
        let path = std::path::Path::new(PIC);
        if !path.is_file() {
            return;
        }
        let mut s = State::blank();
        s.install(crate::shell::open::open(path, s.look(), None).unwrap());
        s.set_view(View::Schematic);
        let (sheet, body) = items(&s)
            .into_iter()
            .find_map(|item| match item {
                SchItem::Sheet(sheet) => Some((sheet.uuid, [sheet.position, sheet.position + sheet.size])),
                _ => None,
            })
            .expect("the root sheet of the project holds a sheet");
        let wire = items(&s)
            .into_iter()
            .filter_map(|item| match item {
                SchItem::Line(line) if line.layer == LineLayer::Wire => Some(line),
                _ => None,
            })
            .min_by_key(|line| (line.end.x - line.start.x).abs() + (line.end.y - line.start.y).abs())
            .unwrap();
        let on_root = |s: &State, id: Kiid| items(s).iter().any(|item| item.uuid() == id);
        s.set_selection([wire.uuid].into_iter().collect());
        s.ui.pointer = Some(screen(&s, wire.start));
        s.run(Action::Move);
        assert!(matches!(&s.tools.active, Some(Active::Move(_))));
        let outside = screen(&s, V2::new(body[1].x + 200_000, body[1].y + 200_000));
        moved(&mut s, outside, Mods::default());
        let Some(Active::Move(m)) = &s.tools.active else { unreachable!() };
        assert!(m.drop.is_none(), "no sheet under the cursor");
        let plain = overlay(&s, m).len();
        let centre = screen(&s, V2::new((body[0].x + body[1].x) / 2, (body[0].y + body[1].y) / 2));
        moved(&mut s, centre, Mods::default());
        assert!(matches!(&s.tools.active, Some(Active::Move(m)) if m.drop.map(|(id, _)| id) == Some(sheet)), "the sheet under the cursor is the target");
        let Some(Active::Move(m)) = &s.tools.active else { unreachable!() };
        assert_eq!(overlay(&s, m).len(), plain + 1, "the sheet is outlined");
        commit(&mut s);
        assert!(!on_root(&s, wire.uuid), "the wire left the root sheet");
        let found = s.engine.as_ref().unwrap().design().find(wire.uuid);
        assert_eq!(found.len(), 1, "the wire is on the schematic of the sheet");
        assert!(s.shown_selection().is_empty());
        s.history_apply(false).unwrap();
        assert!(on_root(&s, wire.uuid));
    }

    #[test]
    fn the_move_of_the_board_snaps_to_the_lines_of_the_angle_snap_mode_from_the_origin_of_the_drag() {
        let path = std::path::Path::new(PIC);
        if !path.is_file() {
            return;
        }
        let mut s = State::blank();
        s.install(crate::shell::open::open(path, s.look(), None).unwrap());
        s.set_view(View::Board);
        let footprint = s.engine.as_ref().unwrap().design().pcb().footprints[0].clone();
        let shown = |s: &State| match &s.tools.active {
            Some(Active::Move(m)) => m.shown,
            _ => panic!("the move tool runs"),
        };
        let measure = |s: &mut State, mode: Action, pointer: [f32; 2], mods: Mods| {
            s.run(mode);
            s.set_selection([footprint.uuid].into_iter().collect());
            let from = screen(s, footprint.pos);
            s.ui.pointer = Some(from);
            s.run(Action::Move);
            moved(s, [from[0] + pointer[0], from[1] + pointer[1]], mods);
            let by = shown(s);
            cancel(s);
            by
        };
        let cell = screen(&s, V2::new(s.grid() as i32, 0))[0] - screen(&s, V2::ZERO)[0];
        let (near, far_off) = (0.9 * cell, 3.0 * cell);
        let free = measure(&mut s, Action::BoardLineModeFree, [200.0, near], Mods::default());
        assert_ne!(free.y, 0, "without a mode the footprint follows the pointer: {free:?}");
        let ninety = measure(&mut s, Action::BoardLineMode90, [200.0, near], Mods::default());
        assert_eq!(ninety.y, 0, "90 degrees keeps the footprint on the horizontal line through the origin of the drag: {ninety:?}");
        assert_ne!(ninety.x, 0);
        let vertical = measure(&mut s, Action::BoardLineMode90, [near, 200.0], Mods::default());
        assert_eq!(vertical.x, 0, "{vertical:?}");
        let horizontal = measure(&mut s, Action::BoardLineMode45, [200.0, near], Mods::default());
        assert_eq!(horizontal.y, 0, "45 degrees keeps the horizontal line too: {horizontal:?}");
        let off_diagonal = measure(&mut s, Action::BoardLineModeFree, [200.0, 200.0 - near], Mods::default());
        let diagonal = measure(&mut s, Action::BoardLineMode45, [200.0, 200.0 - near], Mods::default());
        assert!((diagonal.x - diagonal.y).abs() < (off_diagonal.x - off_diagonal.y).abs(), "45 degrees pulls the footprint onto the diagonal: {off_diagonal:?} to {diagonal:?}");
        let far = measure(&mut s, Action::BoardLineMode90, [200.0, far_off], Mods::default());
        assert_ne!(far.y, 0, "far from every line the footprint is free: {far:?}");
    }

    #[test]
    fn allow_free_pads_lets_the_move_tool_carry_one_pad_without_its_footprint() {
        let path = std::path::Path::new(PIC);
        if !path.is_file() {
            return;
        }
        let mut s = State::blank();
        s.install(crate::shell::open::open(path, s.look(), None).unwrap());
        s.set_view(View::Board);
        let first = |s: &State| s.engine.as_ref().unwrap().design().pcb().footprints[0].clone();
        let before = first(&s);
        let pad = before.pads[0].clone();
        let carry = |s: &mut State| {
            s.set_selection([pad.uuid].into_iter().collect());
            let from = screen(s, pad.pos);
            s.ui.pointer = Some(from);
            s.run(Action::Move);
            moved(s, [from[0] + 60.0, from[1]], Mods::default());
            commit(s);
        };
        carry(&mut s);
        let promoted = first(&s);
        assert_ne!(promoted.pos, before.pos, "the footprint moves when free pads are off");
        s.run(Action::Undo);
        assert_eq!(first(&s).pos, before.pos);
        s.ui.pcbnew.editing_allow_free_pads = true;
        carry(&mut s);
        let after = first(&s);
        assert_eq!(after.pos, before.pos, "the footprint stays when free pads are on");
        assert_ne!(after.pads[0].pos, before.pads[0].pos, "the pad moved");
        assert_eq!(after.pads[1].pos, before.pads[1].pos, "the other pads stay");
    }

    #[test]
    fn allow_free_pads_lets_position_x_of_a_pad_in_the_properties_move_the_pad_alone() {
        let path = std::path::Path::new(PIC);
        if !path.is_file() {
            return;
        }
        let mut s = State::blank();
        s.install(crate::shell::open::open(path, s.look(), None).unwrap());
        s.set_view(View::Board);
        let first = |s: &State| s.engine.as_ref().unwrap().design().pcb().footprints[0].clone();
        let before = first(&s);
        let pad = before.pads[0].clone();
        let type_x = |s: &mut State| {
            s.set_selection([pad.uuid].into_iter().collect());
            let mut tx = rune::Tx::default();
            s.begin_edit("Position X", &mut tx);
            s.ui.inspect.field = rune::TextEdit::new(format!("{}", f64::from(pad.pos.x) / 1e6 + 1.0));
            s.ui.inspect.field.focused = true;
            assert!(s.commit_edit(&mut tx), "{:?}", s.ui.inspect.error);
        };
        type_x(&mut s);
        assert_eq!(first(&s).pos.x, before.pos.x + 1_000_000, "the footprint moves when free pads are off");
        s.run(Action::Undo);
        s.ui.pcbnew.editing_allow_free_pads = true;
        type_x(&mut s);
        let after = first(&s);
        assert_eq!(after.pos, before.pos, "the footprint stays when free pads are on");
        assert_eq!(after.pads[0].pos.x, before.pads[0].pos.x + 1_000_000, "the pad moved");
        assert_eq!(after.pads[1].pos, before.pads[1].pos, "the other pads stay");
    }

    #[test]
    fn allow_free_pads_lets_the_orientation_of_a_pad_in_the_properties_turn_the_pad_alone() {
        let path = std::path::Path::new(PIC);
        if !path.is_file() {
            return;
        }
        let mut s = State::blank();
        s.install(crate::shell::open::open(path, s.look(), None).unwrap());
        s.set_view(View::Board);
        s.ui.pcbnew.editing_allow_free_pads = true;
        let first = |s: &State| s.engine.as_ref().unwrap().design().pcb().footprints[0].clone();
        let before = first(&s);
        let pad = before.pads[0].clone();
        s.set_selection([pad.uuid].into_iter().collect());
        let mut tx = rune::Tx::default();
        s.begin_edit("Orientation", &mut tx);
        s.ui.inspect.field = rune::TextEdit::new("37");
        s.ui.inspect.field.focused = true;
        assert!(s.commit_edit(&mut tx), "{:?}", s.ui.inspect.error);
        let after = first(&s);
        assert_eq!(after.pads[0].padstack.orientation.degrees(), 37.0, "the pad turned");
        assert_eq!((after.pos, after.orient.0), (before.pos, before.orient.0), "the footprint stays");
        assert_eq!((after.pads[0].pos, after.pads[1].padstack.orientation.degrees()), (before.pads[0].pos, before.pads[1].padstack.orientation.degrees()), "the pad keeps its place and the other pads keep their angles");
    }
}
