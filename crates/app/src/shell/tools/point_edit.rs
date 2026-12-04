// Port of KiCad 10.0.8 pcbnew/tools/pcb_point_editor.cpp and eeschema/tools/sch_point_editor.cpp: Main (the handles of the one selected shape or zone follow the selection; a press on a handle drags it, snapped to the grid, and the release ends one edit; cancel puts the shape back) and changeArcEditMode (the cycle of the arc editing mode).

use kelvin_engine::action::grid_helper::GridHelperGrids;
use kelvin_engine::core::Call;
use kelvin_engine::geom::V2;
use kelvin_engine::kiid::Kiid;
use kelvin_engine::pcb::edit_constraints::EditConstraint;
use rune::{Cursor, CursorImage, Drag, El, LineCap, Mods, Phase, Shape, canvas};
use serde_json::{Value, json};

use super::grid::{self, Snapper};
use super::{Active, per_point, screen, world};
use super::board;
use crate::shell::{State, View};

mod polygon;

const HANDLE_MARGIN: f64 = 8.0;
const HANDLE_HALF: f32 = 4.0;
const HANDLE_HOVER_HALF: f32 = 5.0;
const NWSE: CursorImage = CursorImage::png(include_bytes!("../../../assets/cursors/resize_nwse.png"), [16.0, 16.0]);
const NESW: CursorImage = CursorImage::png(include_bytes!("../../../assets/cursors/resize_nesw.png"), [16.0, 16.0]);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Point(usize),
    Line(usize),
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Source {
    Board,
    Sheet,
    Symbol { library: String, symbol: String },
}

impl Source {
    fn edit_points(&self) -> &'static str {
        match self {
            Source::Board => "board_item.edit_points",
            Source::Sheet => "sch_item.edit_points",
            Source::Symbol { .. } => "lib_shape.edit_points",
        }
    }

    fn move_point(&self) -> &'static str {
        match self {
            Source::Board => "board_item.move_point",
            Source::Sheet => "sch_item.move_point",
            Source::Symbol { .. } => "lib_shape.move_point",
        }
    }

    fn args(&self, id: Kiid) -> Value {
        let mut args = json!({ "id": id.to_string() });
        if let Source::Symbol { library, symbol } = self {
            args["library"] = json!(library);
            args["symbol"] = json!(symbol);
        }
        args
    }
}

impl PointEdit {
    pub fn target(&self) -> Target {
        self.target
    }
}

pub struct PointEdit {
    id: Kiid,
    source: Source,
    target: Target,
    steps: usize,
    pub(super) snapper: Snapper,
    cursor: Option<grid::Anchor>,
    constrainer: V2,
    polygon: Option<Box<polygon::PolygonLine>>,
}

fn source(s: &State) -> Option<Source> {
    match s.ui.view {
        View::Board if board::host(s).is_some_and(|host| !host.footprint_editor) => Some(Source::Board),
        View::Footprint if board::host(s).is_some() => Some(Source::Board),
        View::Schematic => Some(Source::Sheet),
        View::Symbol => {
            let (library, symbol) = s.symbol_editor.open.as_deref()?.split_once(':')?;
            Some(Source::Symbol { library: library.to_owned(), symbol: symbol.to_owned() })
        }
        _ => None,
    }
}

fn editable_item(s: &State) -> Option<(Kiid, Source)> {
    let source = source(s)?;
    let mut ids = s.selected.iter();
    let id = *ids.next()?;
    ids.next().is_none().then_some((id, source))
}

fn nm_per_iu(s: &State) -> f64 {
    super::editor(s).nm_per_iu()
}

fn position(value: &Value, nm_per_iu: f64) -> Option<V2> {
    let pair = value.as_array()?;
    let iu = |value: &Value| i32::try_from((value.as_i64()? as f64 / nm_per_iu).round() as i64).ok();
    Some(V2::new(iu(pair.first()?)?, iu(pair.get(1)?)?))
}

pub fn handles(s: &State) -> Vec<(Target, V2)> {
    let Some((id, source)) = editable_item(s) else { return Vec::new() };
    handles_of(s, id, &source)
}

fn handles_of(s: &State, id: Kiid, source: &Source) -> Vec<(Target, V2)> {
    let Some(engine) = s.engine.as_ref() else { return Vec::new() };
    let Ok(found) = engine.query(source.edit_points(), &source.args(id)) else { return Vec::new() };
    let nm = nm_per_iu(s);
    let points = found["points"].as_array().into_iter().flatten().filter_map(|point| position(point, nm)).enumerate().map(|(index, at)| (Target::Point(index), at));
    let lines = found["lines"].as_array().into_iter().flatten().enumerate().filter_map(|(index, line)| Some((Target::Line(index), position(&line["center"], nm)?)));
    points.chain(lines).map(|(target, at)| (target, super::editor(s).mirror(s, at))).collect()
}

fn get_45_degree_constrainer(s: &State, id: Kiid, source: &Source, target: Target) -> Option<V2> {
    let Target::Point(index) = target else { return None };
    let found = s.engine.as_ref()?.query(source.edit_points(), &source.args(id)).ok()?;
    position(found["constrainers"].as_array()?.get(index)?, nm_per_iu(s)).map(|at| super::editor(s).mirror(s, at))
}

fn hit(s: &State, point: [f32; 2]) -> Option<(Kiid, Source, Target)> {
    let (id, source) = editable_item(s)?;
    let margin = HANDLE_MARGIN;
    handles_of(s, id, &source)
        .into_iter()
        .map(|(target, at)| {
            let shown = screen(s, at);
            (target, f64::from(shown[0] - point[0]).hypot(f64::from(shown[1] - point[1])))
        })
        .filter(|(_, distance)| *distance <= margin)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(target, _)| (id, source, target))
}

pub fn corner_under_pointer(s: &State) -> Option<V2> {
    let (id, source, target) = hit(s, s.ui.pointer?)?;
    handles_of(s, id, &source).into_iter().find_map(|(found, at)| (found == target && matches!(target, Target::Point(_))).then_some(at))
}

pub fn handle_under_pointer(s: &State, midpoint: bool) -> Option<(Kiid, usize, V2)> {
    let (id, source, target) = hit(s, s.ui.pointer?)?;
    if source != Source::Board {
        return None;
    }
    let at = handles_of(s, id, &source).into_iter().find_map(|(found, at)| (found == target).then_some(at))?;
    let at = super::editor(s).mirror(s, at);
    let nm = nm_per_iu(s);
    let at = V2::new((f64::from(at.x) * nm).round() as i32, (f64::from(at.y) * nm).round() as i32);
    match (target, midpoint) {
        (Target::Point(index), false) | (Target::Line(index), true) => Some((id, index, at)),
        _ => None,
    }
}

pub fn begin(s: &mut State, press: [f32; 2]) -> bool {
    let Some((id, source, target)) = hit(s, press) else { return false };
    let original = handles_of(s, id, &source).into_iter().find(|(handle, _)| *handle == target).map_or(V2::ZERO, |(_, at)| at);
    let constrainer = get_45_degree_constrainer(s, id, &source, target).unwrap_or(original);
    let mut snapper = Snapper::default();
    if source == Source::Board {
        crate::shell::tools::construction::propose_clone(s, id, &mut snapper);
    }
    let polygon = match target {
        Target::Line(line) if source == Source::Board => polygon::start(s, id, line),
        _ => None,
    };
    s.tools.active = Some(Active::PointEdit(PointEdit { id, source, target, steps: 0, snapper, cursor: None, constrainer, polygon }));
    true
}

pub fn moved(s: &mut State, point: [f32; 2], mods: Mods) -> bool {
    let Some(Active::PointEdit(edit)) = &s.tools.active else { return false };
    if edit.polygon.is_some() {
        return polygon::moved(s, point, mods);
    }
    let (id, source, target, steps, constrainer) = (edit.id, edit.source.clone(), edit.target, edit.steps, edit.constrainer);
    let mut snapper = edit.snapper.clone();
    let kind = if source == Source::Board { grid::selection_grid(s, &[id]) } else { GridHelperGrids::Graphics };
    let constraint = angle_constraint(s, &source, constrainer, mods);
    match constraint {
        Some(constraint) => {
            snapper.lines.set_directions(&constraint.directions());
            snapper.lines.set_snap_line_origin(constrainer);
        }
        None => {
            snapper.lines.set_directions(&[]);
            snapper.lines.set_snap_line_end(None);
        }
    }
    let (mut to, cursor) = grid::best_snap_on(s, world(s, point), mods, &mut snapper, &|other| other != id, kind);
    if let Some(constraint) = constraint {
        to = constrained(s, constraint, to, kind, mods);
        snapper.lines.set_snap_line_end(Some(to));
    }
    let nm = nm_per_iu(s);
    let real = super::editor(s).mirror(s, to);
    let mut args = source.args(id);
    args["to"] = json!([(f64::from(real.x) * nm).round() as i64, (f64::from(real.y) * nm).round() as i64]);
    args["arc_mode"] = json!(arc_mode_name(arc_edit_mode(s)));
    if matches!(source, Source::Symbol { .. }) {
        args["drag_pins"] = json!(s.ui.symbol_editor.drag_pins_along_with_edges);
    }
    match target {
        Target::Point(index) => args["point"] = json!(index),
        Target::Line(index) => args["line"] = json!(index),
    }
    let call = Call { command: source.move_point().into(), args };
    let applied = if steps == 0 { s.engine_apply(call) } else { s.engine_apply_with(call, true) };
    match applied {
        Ok(_) => {
            if let Some(Active::PointEdit(edit)) = &mut s.tools.active {
                edit.snapper = snapper;
                edit.cursor = cursor;
                edit.steps = steps + 1;
            }
            true
        }
        Err(message) => {
            s.tools.active = None;
            s.toast("Point editor", message, false);
            false
        }
    }
}

fn angle_constraint(s: &State, source: &Source, constrainer: V2, mods: Mods) -> Option<EditConstraint> {
    if *source != Source::Board || mods.cmd {
        return None;
    }
    match s.angle_snap_mode() {
        1 => Some(EditConstraint::Deg45 { constrainer }),
        2 => Some(EditConstraint::Deg90 { constrainer }),
        _ => None,
    }
}

fn constrained(s: &State, constraint: EditConstraint, to: V2, kind: GridHelperGrids, mods: Mods) -> V2 {
    let step = grid::grid_size(s, kind) as f64;
    let origin = super::editor(s).grid_origin(s);
    let align = |at: V2| grid::align(at, step, origin);
    let snap_to_grid = true;
    let constrained = constraint.apply(to, snap_to_grid, &align);
    let mut probe = Snapper::default();
    let (anchor, _) = grid::best_snap_on(s, constrained, mods, &mut probe, &|_| true, kind);
    if anchor == constrained {
        return constrained;
    }
    let projected = constraint.apply(anchor, snap_to_grid, &align);
    let tolerance = 5.0 * super::per_point(s);
    if f64::from(projected.x - anchor.x).hypot(f64::from(projected.y - anchor.y)) > tolerance { constrained } else { projected }
}

pub fn primary(s: &mut State, d: &Drag, mods: Mods) {
    match d.phase {
        Phase::Down => {}
        Phase::Move => {
            moved(s, [d.x, d.y], mods);
        }
        Phase::Up if d.cancelled() => cancel(s),
        Phase::Up => s.tools.active = None,
    }
}

pub fn arc_edit_mode(s: &State) -> i32 {
    match s.ui.view {
        View::Schematic => s.ui.eeschema.editing_arc_edit_mode,
        View::Symbol => s.ui.symbol_editor.editing_arc_edit_mode,
        View::Footprint => s.footprint_editor.arc_edit_mode,
        _ => s.ui.pcbnew.editing_arc_edit_mode,
    }
}

fn arc_mode_name(mode: i32) -> &'static str {
    match mode {
        1 => "keep_endpoints_or_start_direction",
        2 => "keep_center_ends_adjust_angle",
        _ => "keep_center_adjust_angle_radius",
    }
}

fn arc_mode_label(mode: i32) -> &'static str {
    match mode {
        1 => "Keep endpoints or direction of starting point",
        2 => "Keep center and radius, adjust endpoints",
        _ => "Keep center, adjust radius",
    }
}

pub fn cycle_arc_edit_mode(s: &mut State) {
    let next = match arc_edit_mode(s) {
        0 => 2,
        2 => 1,
        _ => 0,
    };
    set_arc_edit_mode(s, next);
}

pub fn set_arc_edit_mode(s: &mut State, next: i32) {
    match s.ui.view {
        View::Schematic => s.ui.eeschema.editing_arc_edit_mode = next,
        View::Symbol => s.ui.symbol_editor.editing_arc_edit_mode = next,
        View::Board => s.ui.pcbnew.editing_arc_edit_mode = next,
        View::Footprint => s.footprint_editor.arc_edit_mode = next,
        _ => return,
    }
    super::grid_view::save_window(s);
    s.toast("Arc editing mode", arc_mode_label(next), false);
}

pub fn cancel(s: &mut State) {
    let Some(Active::PointEdit(edit)) = s.tools.active.take() else { return };
    if edit.steps > 0 {
        let _ = s.history_apply(false);
    }
}

fn outline(s: &State, id: Kiid) -> Option<(Vec<V2>, Vec<(usize, usize)>)> {
    let found = s.engine.as_ref()?.query(Source::Board.edit_points(), &Source::Board.args(id)).ok()?;
    if found["outline"] != json!(true) {
        return None;
    }
    let nm = nm_per_iu(s);
    let points: Vec<V2> = found["points"].as_array()?.iter().filter_map(|point| position(point, nm)).map(|at| super::editor(s).mirror(s, at)).collect();
    let links = found["lines"].as_array()?.iter().filter_map(|line| Some((usize::try_from(line["origin"].as_u64()?).ok()?, usize::try_from(line["end"].as_u64()?).ok()?))).collect();
    Some((points, links))
}

fn angle_overlay(s: &State) -> Vec<El> {
    let Some((id, Source::Board)) = editable_item(s) else { return Vec::new() };
    let Some((points, links)) = outline(s, id) else { return Vec::new() };
    let active = match &s.tools.active {
        Some(Active::PointEdit(edit)) => Some(edit.target),
        _ => None,
    };
    let hovered = s.ui.pointer.filter(|_| active.is_none()).and_then(|pointer| hit(s, pointer)).map(|(_, _, target)| target);
    let marked: Vec<usize> = [active, hovered].into_iter().flatten().filter_map(|target| if let Target::Point(index) = target { Some(index) } else { None }).collect();
    super::angle_item::overlay(s, &points, &links, &marked)
}

pub fn hovered(s: &State) -> Option<Target> {
    let point = s.ui.pointer.filter(|_| s.selected.len() == 1)?;
    let (lo, hi) = s.selection_bounds()?;
    let reach = (HANDLE_MARGIN * per_point(s)).ceil() as i32;
    let at = world(s, point);
    let near = (lo.x - reach..=hi.x + reach).contains(&at.x) && (lo.y - reach..=hi.y + reach).contains(&at.y);
    near.then(|| hit(s, point)).flatten().map(|(_, _, target)| target)
}

pub fn grip_cursor(s: &State, target: Target) -> Cursor {
    let found = handles(s);
    let corners: Vec<[f32; 2]> = found.iter().filter(|(t, _)| matches!(t, Target::Point(_))).map(|&(_, at)| screen(s, at)).collect();
    let Some(&(_, at)) = found.iter().find(|(t, _)| *t == target) else { return Cursor::Move };
    if corners.len() != 4 || found.len() != 8 {
        return Cursor::Move;
    }
    let centre = corners.iter().fold([0.0, 0.0], |sum, p| [sum[0] + p[0] / 4.0, sum[1] + p[1] / 4.0]);
    let at = screen(s, at);
    let (dx, dy) = (at[0] - centre[0], at[1] - centre[1]);
    if dx.abs() > 2.0 * dy.abs() {
        Cursor::ResizeColumn
    } else if dy.abs() > 2.0 * dx.abs() {
        Cursor::ResizeRow
    } else if (dx > 0.0) == (dy > 0.0) {
        Cursor::Image(NWSE)
    } else {
        Cursor::Image(NESW)
    }
}

pub fn pressed(s: &State) -> Option<Target> {
    match &s.tools.active {
        Some(Active::PointEdit(edit)) => Some(edit.target),
        _ => None,
    }
}

pub fn overlay(s: &State) -> Vec<El> {
    let handles = handles(s);
    if handles.is_empty() {
        return Vec::new();
    }
    let c = &s.theme.c;
    let (hover, pressed) = (hovered(s), pressed(s));
    let mut shape = Shape::new();
    for (target, at) in handles {
        let [x, y] = screen(s, at);
        let half = if hover == Some(target) || pressed == Some(target) { HANDLE_HOVER_HALF } else { HANDLE_HALF };
        let fill = if pressed == Some(target) { c.accent } else if hover == Some(target) { c.accent.alpha(0.55) } else { c.overlay };
        let square = vec![[x - half, y - half], [x + half, y - half], [x + half, y + half], [x - half, y + half]];
        shape = shape.fill(square.clone(), fill).stroke_with(square, true, 1.5, LineCap::Butt, c.accent);
    }
    let mut out = vec![canvas(shape).key("point-handles").pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))];
    if let Some(Active::PointEdit(edit)) = &s.tools.active {
        out.extend(grid::guides(s, &edit.snapper));
        out.extend(edit.cursor.map(|anchor| grid::marker(s, anchor)));
    }
    out.extend(angle_overlay(s));
    out
}

pub fn move_corner_scene(s: &mut State) {
    let Some(corner) = rectangle_scene(s) else { return };
    s.ui.pointer = Some(screen(s, corner));
    s.run_kicad_action("pcbnew.InteractiveEdit.moveCorner");
}

pub fn scene(s: &mut State) {
    let Some(corner) = rectangle_scene(s) else { return };
    if begin(s, screen(s, corner)) {
        moved(s, screen(s, V2::new(corner.x + 6_000_000, corner.y + 4_000_000)), Mods::default());
    }
}

fn rectangle_scene(s: &mut State) -> Option<V2> {
    s.set_view(View::Board);
    let middle = s.engine.as_ref().and_then(|engine| engine.design().board.as_ref()).and_then(|(_, board)| board.footprints.first().map(|footprint| footprint.pos))?;
    let viewport = s.canvases[crate::shell::BOARD].viewport();
    let zoom = if viewport[0] > 0.0 { viewport[0] / 60_000_000.0 } else { 2e-5 };
    s.canvases[crate::shell::BOARD].jump_to(([f64::from(middle.x), f64::from(middle.y)], zoom));
    let call = Call { command: "board.add_rectangle".into(), args: json!({ "layer": "F.SilkS", "start": [middle.x - 8_000_000, middle.y - 5_000_000], "end": [middle.x + 8_000_000, middle.y + 5_000_000] }) };
    if s.engine_apply(call).is_err() {
        return None;
    }
    s.set_selection(std::collections::HashSet::from([s.last_added[0]]));
    Some(V2::new(middle.x + 8_000_000, middle.y + 5_000_000))
}

pub fn anchors_debug_scene(s: &mut State) {
    s.set_view(View::Board);
    s.ui.advanced.enable_snap_anchors_debug = true;
    let Some(track) = s.engine.as_ref().and_then(|engine| engine.design().board.as_ref()).and_then(|(_, board)| board.tracks.iter().find_map(|item| match item {
        kelvin_engine::pcb::track::BoardTrack::Track(track) => Some(track.start),
        _ => None,
    })) else { return };
    let Some(layer) = s.doc.layer(s.doc.active_layer).map(|row| row.name.clone()) else { return };
    let viewport = s.canvases[crate::shell::BOARD].viewport();
    let zoom = if viewport[0] > 0.0 { viewport[0] / 30_000_000.0 } else { 2e-5 };
    s.canvases[crate::shell::BOARD].jump_to(([f64::from(track.x), f64::from(track.y)], zoom));
    let at = |x: i32, y: i32| json!([track.x + x, track.y + y]);
    let rectangle = Call { command: "board.add_rectangle".into(), args: json!({ "layer": layer, "start": [track.x, track.y], "end": [track.x + 6_000_000, track.y + 5_000_000] }) };
    let polygon = Call { command: "board.add_polygon".into(), args: json!({ "layer": "F.SilkS", "points": [at(-8_000_000, -6_000_000), at(-2_000_000, -6_000_000), at(-2_000_000, -1_000_000), at(-8_000_000, -1_000_000)] }) };
    if s.engine_apply(rectangle).is_err() || s.engine_apply(polygon).is_err() {
        return;
    }
    s.set_selection(std::collections::HashSet::from([s.last_added[0]]));
    let Some((_, corner)) = handles(s).into_iter().find(|(target, _)| *target == Target::Point(2)) else { return };
    if begin(s, screen(s, corner)) {
        moved(s, screen(s, V2::new(track.x - 150_000, track.y - 100_000)), Mods { cmd: true, ..Mods::default() });
    }
}

pub fn snap_lines_scene(s: &mut State) {
    polygon_scene(s);
    s.ui.pcbnew.editing_pcb_angle_snap_mode = 1;
    let Some((_, corner)) = handles(s).into_iter().find(|(target, _)| *target == Target::Point(2)) else { return };
    if begin(s, screen(s, corner)) {
        moved(s, screen(s, V2::new(corner.x - 7_000_000, corner.y + 5_500_000)), Mods::default());
    }
}

pub fn extension_snap_scene(s: &mut State) {
    polygon_scene(s);
    let polygon = s.selected.clone();
    let Some(middle) = s.engine.as_ref().and_then(|engine| engine.design().board.as_ref()).and_then(|(_, board)| board.footprints.first().map(|footprint| footprint.pos)) else { return };
    let Some(layer) = s.doc.layer(s.doc.active_layer).map(|row| row.name.clone()) else { return };
    let at = |x: i32, y: i32| V2::new(middle.x + x, middle.y + y);
    for (from, to) in [(at(-20_000_000, 14_000_000), at(-10_000_000, 14_000_000)), (at(-24_000_000, 9_000_000), at(-24_000_000, 16_000_000))] {
        let call = Call { command: "board.add_line".into(), args: json!({ "layer": layer, "start": [from.x, from.y], "end": [to.x, to.y] }) };
        if s.engine_apply(call).is_err() {
            return;
        }
    }
    s.set_selection(polygon);
    let Some((_, corner)) = handles(s).into_iter().find(|(target, _)| *target == Target::Point(2)) else { return };
    if begin(s, screen(s, corner)) {
        for to in [at(-18_000_000, 14_000_000), at(-24_000_000, 10_800_000), at(-23_900_000, 13_900_000)] {
            moved(s, screen(s, to), Mods::default());
        }
    }
}

pub fn arc_scene(s: &mut State, mode: i32) {
    s.set_view(View::Board);
    let Some(middle) = s.engine.as_ref().and_then(|engine| engine.design().board.as_ref()).and_then(|(_, board)| board.footprints.first().map(|footprint| footprint.pos)) else { return };
    let viewport = s.canvases[crate::shell::BOARD].viewport();
    let zoom = if viewport[0] > 0.0 { viewport[0] / 60_000_000.0 } else { 2e-5 };
    s.canvases[crate::shell::BOARD].jump_to(([f64::from(middle.x), f64::from(middle.y)], zoom));
    let at = |x: i32, y: i32| json!([middle.x + x, middle.y + y]);
    let call = Call { command: "board.add_arc".into(), args: json!({ "layer": "F.SilkS", "center": at(0, 0), "start": at(12_000_000, 0), "end": at(0, 12_000_000), "clockwise": false }) };
    if s.engine_apply(call).is_err() {
        return;
    }
    s.ui.pcbnew.editing_arc_edit_mode = mode;
    let id = s.last_added[0];
    s.set_selection(std::collections::HashSet::from([id]));
    let Some(source) = source(s) else { return };
    let Some((_, start)) = handles_of(s, id, &source).into_iter().find(|(target, _)| matches!(target, Target::Point(0))) else { return };
    if begin(s, screen(s, start)) {
        moved(s, screen(s, V2::new(start.x + 4_000_000, start.y - 5_000_000)), Mods::default());
    }
}

pub fn polygon_scene(s: &mut State) {
    s.set_view(View::Board);
    let Some(middle) = s.engine.as_ref().and_then(|engine| engine.design().board.as_ref()).and_then(|(_, board)| board.footprints.first().map(|footprint| footprint.pos)) else { return };
    let viewport = s.canvases[crate::shell::BOARD].viewport();
    let zoom = if viewport[0] > 0.0 { viewport[0] / 60_000_000.0 } else { 2e-5 };
    s.canvases[crate::shell::BOARD].jump_to(([f64::from(middle.x), f64::from(middle.y)], zoom));
    let at = |x: i32, y: i32| json!([middle.x + x, middle.y + y]);
    let call = Call { command: "board.add_polygon".into(), args: json!({ "layer": "F.SilkS", "points": [at(-12_000_000, -8_000_000), at(10_000_000, -8_000_000), at(10_000_000, 6_000_000), at(-2_000_000, 8_000_000), at(-12_000_000, 6_000_000)] }) };
    if s.engine_apply(call).is_err() {
        return;
    }
    s.set_selection(std::collections::HashSet::from([s.last_added[0]]));
    s.ui.pointer = Some(screen(s, V2::new(middle.x + 10_000_000, middle.y - 8_000_000)));
}

pub fn fixed_length_scene(s: &mut State) {
    s.set_view(View::Board);
    let Some(middle) = s.engine.as_ref().and_then(|engine| engine.design().board.as_ref()).and_then(|(_, board)| board.footprints.first().map(|footprint| footprint.pos)) else { return };
    let viewport = s.canvases[crate::shell::BOARD].viewport();
    let zoom = if viewport[0] > 0.0 { viewport[0] / 60_000_000.0 } else { 2e-5 };
    s.canvases[crate::shell::BOARD].jump_to(([f64::from(middle.x), f64::from(middle.y)], zoom));
    let at = |x: i32, y: i32| json!([middle.x + x, middle.y + y]);
    let call = Call { command: "board.add_polygon".into(), args: json!({ "layer": "F.SilkS", "points": [at(-14_000_000, -8_000_000), at(14_000_000, -8_000_000), at(10_000_000, 8_000_000), at(-10_000_000, 8_000_000)] }) };
    if s.engine_apply(call).is_err() {
        return;
    }
    let id = s.last_added[0];
    s.set_selection(std::collections::HashSet::from([id]));
    let Some(side) = handles_of(s, id, &Source::Board).into_iter().find_map(|(target, at)| (target == Target::Line(2)).then_some(at)) else { return };
    if begin(s, screen(s, side)) {
        moved(s, screen(s, V2::new(side.x, side.y - 9_000_000)), Mods { cmd: true, ..Mods::default() });
    }
}

pub fn sheet_scene(s: &mut State) {
    s.set_view(View::Schematic);
    let Some(document) = super::super::palette::form::sheet_of(s).0 else { return };
    let (centre, half) = (V2::new(1_905_000, 1_270_000), V2::new(300_000, 180_000));
    let nm = |p: V2| json!([i64::from(p.x) * 100, i64::from(p.y) * 100]);
    let corners = json!([nm(V2::new(centre.x - half.x, centre.y - half.y)), nm(V2::new(centre.x + half.x, centre.y + half.y))]);
    let arc = json!([nm(V2::new(centre.x + half.x, centre.y - half.y)), nm(V2::new(centre.x, centre.y + 2 * half.y)), nm(V2::new(centre.x - half.x, centre.y - half.y))]);
    for (kind, points) in [("arc", arc), ("rectangle", corners)] {
        if s.engine_apply(Call { command: "shape.add".into(), args: json!({ "document": document, "kind": kind, "points": points }) }).is_err() {
            return;
        }
    }
    let index = super::super::SHEET;
    let viewport = s.canvases[index].viewport();
    s.canvases[index].jump_to(([f64::from(centre.x), f64::from(centre.y)], f64::from(viewport[0].max(1.0)) / 1_300_000.0));
    s.set_selection(std::collections::HashSet::from([s.last_added[0]]));
    let corner = V2::new(centre.x + half.x, centre.y + half.y);
    let (press, target) = (screen(s, corner), screen(s, V2::new(corner.x + 120_000, corner.y + 90_000)));
    if begin(s, press) {
        moved(s, target, Mods::default());
    }
}

fn gradient_png() -> Option<std::path::PathBuf> {
    let (width, height) = (160u32, 100u32);
    let path = std::env::temp_dir().join(format!("kelvin-point-editor-image-{}.png", std::process::id()));
    let mut pixels = Vec::with_capacity((width * height * 3) as usize);
    for y in 0..height {
        for x in 0..width {
            pixels.extend([(x * 255 / width) as u8, (y * 255 / height) as u8, 160]);
        }
    }
    let mut encoder = png::Encoder::new(std::io::BufWriter::new(std::fs::File::create(&path).ok()?), width, height);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.write_header().ok()?.write_image_data(&pixels).ok()?;
    Some(path)
}

fn sheet_item_scene(s: &mut State, image: bool) {
    s.set_view(View::Schematic);
    let Some(document) = super::super::palette::form::sheet_of(s).0 else { return };
    let centre = V2::new(1_905_000, 1_270_000);
    let nm = |p: V2| json!([i64::from(p.x) * 100, i64::from(p.y) * 100]);
    let call = if image {
        let Some(file) = gradient_png() else { return };
        Call { command: "image.add".into(), args: json!({ "document": document, "file": file.to_string_lossy(), "at": nm(centre) }) }
    } else {
        let points = json!([nm(V2::new(centre.x - 300_000, centre.y + 100_000)), nm(V2::new(centre.x, centre.y - 100_000)), nm(V2::new(centre.x + 300_000, centre.y + 100_000))]);
        Call { command: "line.add".into(), args: json!({ "document": document, "points": points }) }
    };
    if s.engine_apply(call).is_err() {
        return;
    }
    let index = super::super::SHEET;
    let viewport = s.canvases[index].viewport();
    s.canvases[index].jump_to(([f64::from(centre.x), f64::from(centre.y)], f64::from(viewport[0].max(1.0)) / 1_300_000.0));
    let ids: Vec<Kiid> = s.last_added.clone();
    let picked = if image { ids.first() } else { ids.get(1).or(ids.first()) };
    let Some(&id) = picked else { return };
    s.set_selection(std::collections::HashSet::from([id]));
    let handles = handles(s);
    let Some(&(_, grabbed)) = handles.get(if image { 3 } else { 1 }) else { return };
    let (press, target) = (screen(s, grabbed), screen(s, V2::new(grabbed.x + 90_000, grabbed.y + 60_000)));
    if begin(s, press) {
        moved(s, target, Mods::default());
    }
}

pub fn sheet_image_scene(s: &mut State) {
    sheet_item_scene(s, true);
}

pub fn sheet_line_scene(s: &mut State) {
    sheet_item_scene(s, false);
}

pub fn hierarchical_sheet_scene(s: &mut State) {
    s.set_view(View::Schematic);
    let Some(document) = super::super::palette::form::sheet_of(s).0 else { return };
    let centre = V2::new(1_905_000, 1_270_000);
    let call = Call { command: "sheet.add".into(), args: json!({ "document": document, "name": "Filter", "file": "filter_stage.kicad_sch", "at": [(centre.x - 200_000) * 100, (centre.y - 120_000) * 100], "size": [40_000_000, 24_000_000] }) };
    if s.engine_apply(call).is_err() {
        return;
    }
    let pin = Call { command: "sheet_pin.add".into(), args: json!({ "sheet": s.last_added[0].to_string(), "name": "OUT", "side": "right" }) };
    let _ = s.engine_apply(pin);
    let index = super::super::SHEET;
    let viewport = s.canvases[index].viewport();
    s.canvases[index].jump_to(([f64::from(centre.x), f64::from(centre.y)], f64::from(viewport[0].max(1.0)) / 1_300_000.0));
    let id = s.engine.as_ref().and_then(|engine| {
        let design = engine.design();
        let doc = design.document(&document).ok()?;
        design.screen(doc).items.iter().find_map(|item| match item {
            kelvin_engine::sch::screen::SchItem::Sheet(sheet) if sheet.name() == "Filter" => Some(sheet.uuid),
            _ => None,
        })
    });
    let Some(id) = id else { return };
    s.set_selection(std::collections::HashSet::from([id]));
    let corner = V2::new(centre.x + 200_000, centre.y + 120_000);
    let (press, target) = (screen(s, corner), screen(s, V2::new(corner.x + 100_000, corner.y + 60_000)));
    if begin(s, press) {
        moved(s, target, Mods::default());
    }
}

pub fn symbol_scene(s: &mut State) {
    s.show_symbol_editor();
    s.open_library_symbol("Device:R".into(), true);
    let Some(id) = s.symbol_editor.parts.iter().find(|part| part.label == "Rectangle").map(|part| part.id) else { return };
    s.set_selection(std::collections::HashSet::from([id]));
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    const PIC: &str = "D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro";

    fn board_state() -> Option<State> {
        let path = std::path::Path::new(PIC);
        if !path.is_file() {
            return None;
        }
        let mut s = State::blank();
        s.install(crate::shell::open::open(path, s.look(), None).unwrap());
        s.set_view(View::Board);
        s.canvases[crate::shell::BOARD].set_viewport([1200.0, 800.0]);
        Some(s)
    }

    fn drawn(s: &mut State, command: &str, args: Value) -> Kiid {
        let mut args = args;
        if args.get("layer").is_none() {
            args["layer"] = json!("F.SilkS");
        }
        s.engine_apply(Call { command: command.into(), args }).expect("the shape is added");
        let id = s.last_added[0];
        s.set_selection(HashSet::from([id]));
        id
    }

    fn points(s: &State, id: Kiid) -> Vec<V2> {
        handles_of(s, id, &Source::Board).into_iter().filter_map(|(target, at)| matches!(target, Target::Point(_)).then_some(at)).collect()
    }

    fn center_view(s: &mut State, at: V2) {
        let index = crate::shell::BOARD;
        let (_, zoom) = s.canvases[index].destination();
        s.canvases[index].jump_to(([f64::from(at.x), f64::from(at.y)], zoom));
    }

    fn drag_point_by(s: &mut State, id: Kiid, index: usize, by: V2) -> V2 {
        let handle = points(s, id)[index];
        let wanted = handle + by;
        assert!(begin(s, screen(s, handle)), "a press on the handle begins the point edit");
        assert!(moved(s, screen(s, wanted), Mods::default()));
        points(s, id)[index]
    }

    #[test]
    fn dragging_a_point_of_a_rectangle_a_circle_a_line_an_arc_a_polygon_and_a_zone_moves_that_point_and_one_undo_restores_the_shape() {
        let Some(mut s) = board_state() else { return crate::test_skip::skipped() };
        let origin = V2::new(60_000_000, 60_000_000);
        center_view(&mut s, origin);
        let grid = i32::try_from(s.grid()).expect("the grid fits");
        let step = V2::new(grid * 4, grid * 3);
        let at = |x: i32, y: i32| json!([origin.x + x * grid * 8, origin.y + y * grid * 8]);
        let cases = [
            ("board.add_rectangle", json!({ "start": at(0, 0), "end": at(4, 3) }), 2),
            ("board.add_circle", json!({ "center": at(0, 0), "point": at(3, 0) }), 1),
            ("board.add_line", json!({ "start": at(0, 0), "end": at(5, 1) }), 1),
            ("board.add_polygon", json!({ "points": [at(0, 0), at(4, 0), at(4, 4), at(0, 4)] }), 2),
            ("board.add_arc", json!({ "center": at(0, 0), "start": at(3, 0), "end": at(0, 3), "clockwise": false }), 0),
            ("board.add_zone", json!({ "layer": "F.Cu", "points": [at(0, 0), at(4, 0), at(4, 4), at(0, 4)] }), 2),
        ];
        for (command, args, index) in cases {
            let id = drawn(&mut s, command, args);
            let before = points(&s, id);
            assert!(before.len() > index, "{command} has the edit point {index}");
            let after = drag_point_by(&mut s, id, index, step);
            let reached = points(&s, id);
            assert_ne!(reached[index], before[index], "{command}: the point moved");
            assert!((after.x - (before[index].x + step.x)).abs() <= grid && (after.y - (before[index].y + step.y)).abs() <= grid, "{command}: the point follows the pointer, snapped to the grid");
            s.tools.active = None;
            s.history_apply(false).expect("one undo");
            assert_eq!(points(&s, id), before, "{command}: one undo puts the shape back");
        }
    }

    #[test]
    fn move_corner_and_move_midpoint_to_ask_for_the_exact_position_of_the_handle_under_the_pointer() {
        let Some(mut s) = board_state() else { return crate::test_skip::skipped() };
        let origin = V2::new(60_000_000, 60_000_000);
        center_view(&mut s, origin);
        let id = drawn(&mut s, "board.add_polygon", json!({ "points": [[origin.x, origin.y], [origin.x + 8_000_000, origin.y], [origin.x + 8_000_000, origin.y + 8_000_000], [origin.x, origin.y + 8_000_000]] }));
        let corner = points(&s, id)[2];
        s.ui.pointer = Some(screen(&s, V2::new(origin.x + 20_000_000, origin.y + 20_000_000)));
        assert!(handle_under_pointer(&s, false).is_none(), "no handle under the pointer: the menu entry is off");
        s.ui.pointer = Some(screen(&s, corner));
        assert!(handle_under_pointer(&s, false).is_some());
        s.run_kicad_action("pcbnew.InteractiveEdit.moveCorner");
        let title = |s: &State| s.palette.form.as_ref().and_then(|form| form.dialog.map(|dialog| dialog.title));
        assert_eq!(title(&s), Some("Move Corner to Location"));
        let form = s.palette.form.as_mut().expect("the dialog is open");
        assert_eq!(form.values().get("x").and_then(Value::as_i64), Some(i64::from(corner.x)), "the fields start with the position of the corner");
        form.fill_length("x", i64::from(corner.x) + 3_000_000);
        form.fill_length("y", i64::from(corner.y) + 2_000_000);
        crate::shell::palette::form::apply(&mut s);
        assert_eq!(points(&s, id)[2], V2::new(corner.x + 3_000_000, corner.y + 2_000_000), "OK moves the corner there");
        let middle = line_center(&s, id, 0);
        s.ui.pointer = Some(screen(&s, middle));
        s.run_kicad_action("pcbnew.InteractiveEdit.moveMidpoint");
        assert_eq!(title(&s), Some("Move Midpoint to Location"));
    }

    fn line_center(s: &State, id: Kiid, line: usize) -> V2 {
        handles_of(s, id, &Source::Board).into_iter().find_map(|(target, at)| (target == Target::Line(line)).then_some(at)).expect("the line has a handle")
    }

    fn drag_line_by(s: &mut State, id: Kiid, line: usize, by: V2, mods: Mods) {
        let handle = line_center(s, id, line);
        assert!(begin(s, screen(s, handle)), "a press on the side handle begins the point edit");
        assert!(moved(s, screen(s, handle + by), mods));
        s.tools.active = None;
    }

    #[test]
    fn a_polygon_side_slides_along_its_neighbours_and_folds_at_their_meeting_point_and_ctrl_keeps_its_length() {
        let Some(mut s) = board_state() else { return crate::test_skip::skipped() };
        let origin = V2::new(60_000_000, 60_000_000);
        center_view(&mut s, origin);
        let unit = i32::try_from(s.grid()).expect("the grid fits") * 2;
        let at = |x: i32, y: i32| V2::new(origin.x + x * unit, origin.y + y * unit);
        let corners = [at(0, 0), at(10, 0), at(8, 10), at(2, 10)];
        let json_points: Vec<Value> = corners.iter().map(|corner| json!([corner.x, corner.y])).collect();
        let id = drawn(&mut s, "board.add_polygon", json!({ "points": json_points }));
        assert_eq!(points(&s, id), corners);

        drag_line_by(&mut s, id, 2, V2::new(3 * unit, 5 * unit), Mods::default());
        assert_eq!(points(&s, id), [at(0, 0), at(10, 0), at(7, 15), at(3, 15)], "the side moves only perpendicular to itself and its ends stay on the neighbours");
        s.history_apply(false).expect("one undo");
        assert_eq!(points(&s, id), corners, "one undo puts the polygon back");

        drag_line_by(&mut s, id, 2, V2::new(0, 40 * unit), Mods::default());
        let folded = points(&s, id);
        assert_eq!((folded[2], folded[3]), (at(5, 25), at(5, 25)), "the side stops where the neighbours meet");
        s.history_apply(false).expect("one undo");

        drag_line_by(&mut s, id, 2, V2::new(0, 5 * unit), Mods { cmd: true, ..Mods::default() });
        let kept = points(&s, id);
        assert_eq!(kept[2].x - kept[3].x, 6 * unit, "with Ctrl the side keeps its length");
        assert_eq!(kept[2].y, kept[3].y);
        assert!(kept[2].y > 10 * unit - unit, "and it moved up");
    }

    #[test]
    fn a_polygon_side_dragged_with_the_pointer_keeps_its_length_from_the_move_at_which_ctrl_is_held() {
        use rune::{Mods as KeyMods, PhysicalInput, PointerButton};
        if !std::path::Path::new(PIC).is_file() {
            return crate::test_skip::skipped();
        }
        let mut rt = crate::shell::layout_tests::runtime(1440.0, 900.0);
        rt.update(|s: &mut State, _| {
            s.install(crate::shell::open::open(std::path::Path::new(PIC), s.look(), None).unwrap());
            s.manager.shown = false;
            s.set_view(View::Board);
        });
        rt.frame(1.0 / 60.0);
        let canvas = crate::shell::layout_tests::rect_of(&rt, &format!("canvas{}", crate::shell::BOARD));
        let (mut id, mut start, mut corners) = (None, (0.0f32, 0.0f32), Vec::new());
        rt.update(|s: &mut State, _| {
            let middle = s.engine.as_ref().unwrap().design().pcb().footprints[0].pos;
            s.canvases[crate::shell::BOARD].jump_to(([f64::from(middle.x), f64::from(middle.y)], 2e-5));
            let at = |x: i32, y: i32| json!([middle.x + x, middle.y + y]);
            let polygon = drawn(s, "board.add_polygon", json!({ "points": [at(-14_000_000, -8_000_000), at(14_000_000, -8_000_000), at(10_000_000, 8_000_000), at(-10_000_000, 8_000_000)] }));
            corners = points(s, polygon);
            let side = line_center(s, polygon, 2);
            let local = screen(s, side);
            start = (canvas[0] + local[0], canvas[1] + local[1]);
            id = Some(polygon);
        });
        let id = id.unwrap();
        rt.frame(1.0 / 60.0);
        rt.button_down(start.0, start.1, PointerButton::Primary);
        rt.pointer_move(start.0, start.1 - 10.0);
        rt.frame(1.0 / 60.0);
        rt.physical_input(PhysicalInput::Modifiers(KeyMods { cmd: true, ctrl: true, ..KeyMods::default() }));
        rt.pointer_move(start.0, start.1 - 120.0);
        rt.frame(1.0 / 60.0);
        rt.button_up(start.0, start.1 - 120.0, PointerButton::Primary);
        rt.frame(1.0 / 60.0);
        rt.physical_input(PhysicalInput::Modifiers(KeyMods::default()));
        rt.update(|s: &mut State, _| {
            let moved = points(s, id);
            assert_eq!(moved[2].x - moved[3].x, corners[2].x - corners[3].x, "with Ctrl held the side keeps its length");
            assert_eq!(moved[2].y, moved[3].y);
            assert!(moved[2].y < corners[2].y, "and the side moved up with the pointer");
        });
    }

    #[test]
    fn a_polygon_side_dragged_with_the_pointer_to_the_neighbourhood_of_an_anchor_puts_its_middle_on_the_anchor() {
        use rune::PointerButton;
        if !std::path::Path::new(PIC).is_file() {
            return crate::test_skip::skipped();
        }
        let mut rt = crate::shell::layout_tests::runtime(1440.0, 900.0);
        rt.update(|s: &mut State, _| {
            s.install(crate::shell::open::open(std::path::Path::new(PIC), s.look(), None).unwrap());
            s.manager.shown = false;
            s.set_view(View::Board);
        });
        rt.frame(1.0 / 60.0);
        let canvas = crate::shell::layout_tests::rect_of(&rt, &format!("canvas{}", crate::shell::BOARD));
        let (mut id, mut start, mut aim, mut anchor) = (None, (0.0f32, 0.0f32), (0.0f32, 0.0f32), V2::ZERO);
        rt.update(|s: &mut State, _| {
            let middle = s.engine.as_ref().unwrap().design().pcb().footprints[0].pos;
            s.canvases[crate::shell::BOARD].jump_to(([f64::from(middle.x), f64::from(middle.y)], 2e-5));
            let at = |x: i32, y: i32| json!([middle.x + x, middle.y + y]);
            let layer = s.doc.layer(s.doc.active_layer).map(|row| row.name.clone()).expect("an active layer");
            let polygon = drawn(s, "board.add_polygon", json!({ "layer": layer, "points": [at(-10_000_000, -8_000_000), at(10_000_000, -8_000_000), at(10_000_000, 8_000_000), at(-10_000_000, 8_000_000)] }));
            let side = line_center(s, polygon, 2);
            let grid = i32::try_from(s.grid()).expect("the grid fits");
            anchor = V2::new(side.x, side.y - 8 * grid + 100_000);
            s.engine_apply(Call { command: "board.add_line".into(), args: json!({ "layer": layer, "start": [anchor.x - 3_000_000, anchor.y], "end": [anchor.x, anchor.y] }) }).unwrap();
            s.set_selection(std::collections::HashSet::from([polygon]));
            let (from, to) = (screen(s, side), screen(s, V2::new(anchor.x, anchor.y - 100_000)));
            start = (canvas[0] + from[0], canvas[1] + from[1]);
            aim = (canvas[0] + to[0], canvas[1] + to[1]);
            id = Some(polygon);
        });
        let id = id.unwrap();
        rt.frame(1.0 / 60.0);
        rt.button_down(start.0, start.1, PointerButton::Primary);
        rt.pointer_move(start.0, start.1 - 10.0);
        rt.frame(1.0 / 60.0);
        rt.pointer_move(aim.0, aim.1);
        rt.frame(1.0 / 60.0);
        rt.button_up(aim.0, aim.1, PointerButton::Primary);
        rt.frame(1.0 / 60.0);
        rt.update(|s: &mut State, _| {
            let moved = points(s, id);
            assert_eq!((moved[2].y, moved[3].y), (anchor.y, anchor.y), "the side moves to the anchor 100 micrometres past the grid line that the pointer is on");
        });
    }

    #[test]
    fn a_proposal_that_waits_for_the_extension_timeout_is_accepted_by_the_poll_and_the_cursor_snaps_again() {
        let Some(mut s) = board_state() else { return crate::test_skip::skipped() };
        let origin = V2::new(60_000_000, 60_000_000);
        center_view(&mut s, origin);
        let id = drawn(&mut s, "board.add_rectangle", json!({ "start": [origin.x, origin.y], "end": [origin.x + 8_000_000, origin.y + 6_000_000] }));
        let corner = points(&s, id)[2];
        let at = screen(&s, corner);
        assert!(begin(&mut s, at));
        s.ui.pointer = Some(at);
        let ids = [Kiid([1; 16]), Kiid([2; 16]), Kiid([3; 16])];
        let Some(Active::PointEdit(edit)) = &mut s.tools.active else { panic!("the point editor runs") };
        edit.snapper.construction.set_timeout_ms(20);
        for id in ids {
            edit.snapper.construction.propose_construction_items(crate::shell::tools::construction::temporary_batch(&[id]), false, crate::shell::tools::construction::now_ms());
        }
        assert!(edit.snapper.construction.pending_due_ms().is_some(), "the third temporary batch waits for the timeout");
        assert!(!edit.snapper.construction.involves_all_given_real_items(&[ids[2]]));
        std::thread::sleep(std::time::Duration::from_millis(40));
        let mut tx = rune::Tx::default();
        assert!(crate::shell::tools::poll(&mut s, 0.0, &mut tx), "the poll reports a change when the timeout accepts the proposal");
        let Some(Active::PointEdit(edit)) = &s.tools.active else { panic!("the point editor still runs") };
        assert!(edit.snapper.construction.involves_all_given_real_items(&[ids[2]]), "the batch is active without a pointer event");
        assert_eq!(edit.snapper.construction.pending_due_ms(), None);
    }

    #[test]
    fn the_point_editor_shows_the_snap_marker_on_the_anchor_that_the_dragged_point_took() {
        let Some(mut s) = board_state() else { return crate::test_skip::skipped() };
        let origin = V2::new(60_000_000, 60_000_000);
        s.canvases[crate::shell::BOARD].jump_to(([f64::from(origin.x + 10_000_000), f64::from(origin.y + 6_000_000)], 2e-5));
        let layer = s.doc.layer(s.doc.active_layer).map(|row| row.name.clone()).expect("an active layer");
        let id = drawn(&mut s, "board.add_rectangle", json!({ "layer": layer, "start": [origin.x, origin.y], "end": [origin.x + 8_000_000, origin.y + 6_000_000] }));
        let target = V2::new(origin.x + 20_210_000, origin.y + 13_190_000);
        s.engine_apply(Call { command: "board.add_line".into(), args: json!({ "layer": layer, "start": [target.x, target.y], "end": [target.x + 4_000_000, target.y + 3_000_000] }) }).unwrap();
        s.set_selection(HashSet::from([id]));
        let corner = points(&s, id)[2];
        let at = screen(&s, corner);
        assert!(begin(&mut s, at));
        let marker = |s: &State| matches!(&s.tools.active, Some(Active::PointEdit(edit)) if edit.cursor.is_some());
        assert!(!marker(&s), "no move yet: no marker");
        let near = V2::new(target.x + 30_000, target.y + 20_000);
        let to_near = screen(&s, near);
        assert!(moved(&mut s, to_near, Mods::default()));
        assert!(marker(&s), "the corner took the end of the line: the marker shows on it");
        assert_eq!(points(&s, id)[2], target);
        let away = V2::new(origin.x + 12_000_000, origin.y + 9_300_000);
        let to_away = screen(&s, away);
        assert!(moved(&mut s, to_away, Mods::default()));
        assert!(!marker(&s), "away from every anchor the marker is gone");
    }

    #[test]
    fn the_original_end_of_a_dragged_line_is_the_snap_line_origin_near_it_without_being_snapped_to() {
        let Some(mut s) = board_state() else { return crate::test_skip::skipped() };
        let origin = V2::new(60_000_000, 60_000_000);
        s.canvases[crate::shell::BOARD].jump_to(([f64::from(origin.x + 10_000_000), f64::from(origin.y + 6_000_000)], 2e-5));
        let layer = s.doc.layer(s.doc.active_layer).map(|row| row.name.clone()).expect("an active layer");
        let end = V2::new(origin.x + 12_210_000, origin.y + 9_190_000);
        let id = drawn(&mut s, "board.add_line", json!({ "layer": layer, "start": [origin.x, origin.y], "end": [end.x, end.y] }));
        let at = screen(&s, end);
        assert!(begin(&mut s, at));
        let near = screen(&s, V2::new(end.x + 30_000, end.y + 20_000));
        assert!(moved(&mut s, near, Mods::default()));
        assert_ne!(points(&s, id)[1], end, "the original end is a reference: the cursor does not snap to it");
        let origin_of_line = match &s.tools.active {
            Some(Active::PointEdit(edit)) => edit.snapper.lines.get_snap_line_origin(),
            _ => None,
        };
        assert_eq!(origin_of_line, Some(end), "but it is the origin of the snap lines");
        let away = screen(&s, V2::new(end.x + 5_000_000, end.y + 3_000_000));
        assert!(moved(&mut s, away, Mods::default()));
        assert_ne!(points(&s, id)[1].y, end.y, "away from the reference the end follows the pointer");
    }

    #[test]
    fn the_snap_anchors_debug_key_lists_the_anchors_in_range_marks_the_nearest_and_draws_them() {
        let Some(mut s) = board_state() else { return crate::test_skip::skipped() };
        let origin = V2::new(60_000_000, 60_000_000);
        center_view(&mut s, origin);
        let layer = s.doc.layer(s.doc.active_layer).map(|row| row.name.clone()).expect("an active layer");
        let _ = drawn(&mut s, "board.add_rectangle", json!({ "layer": layer, "start": [origin.x, origin.y], "end": [origin.x + 8_000_000, origin.y + 6_000_000] }));
        s.set_selection(HashSet::new());
        let near = V2::new(origin.x + 30_000, origin.y + 20_000);
        let mut quiet = grid::Snapper::default();
        grid::best_snap(&s, near, Mods { cmd: true, ..Mods::default() }, &mut quiet, &|_| true);
        assert!(quiet.debug.is_none(), "without the key nothing is listed");

        s.ui.advanced.enable_snap_anchors_debug = true;
        let mut snapper = grid::Snapper::default();
        grid::best_snap(&s, near, Mods { cmd: true, ..Mods::default() }, &mut snapper, &|_| true);
        let debug = snapper.debug.as_ref().expect("the key keeps the anchors");
        assert!(!debug.anchors.is_empty(), "the anchors in range are listed");
        assert_eq!(debug.nearest, Some(origin), "the corner is the nearest anchor");
        assert!(grid::guides(&s, &snapper).is_some(), "and the overlay draws them");
    }

    #[test]
    fn a_dragged_line_end_snaps_to_the_crossing_of_the_original_line_extended_and_a_hovered_line() {
        let Some(mut s) = board_state() else { return crate::test_skip::skipped() };
        let origin = V2::new(60_000_000, 60_000_000);
        s.canvases[crate::shell::BOARD].set_viewport([1200.0, 800.0]);
        s.canvases[crate::shell::BOARD].jump_to(([f64::from(origin.x - 4_000_000), f64::from(origin.y)], 2e-5));
        let layer = s.doc.layer(s.doc.active_layer).map(|row| row.name.clone()).expect("an active layer");
        let at = |x: i32, y: i32| V2::new(origin.x + x, origin.y + y);
        let line = |s: &mut State, from: V2, to: V2| drawn(s, "board.add_line", json!({ "layer": layer, "start": [from.x, from.y], "end": [to.x, to.y] }));
        let edited = line(&mut s, at(0, 0), at(10_000_000, 0));
        line(&mut s, at(-8_000_000, -9_000_000), at(-8_000_000, 5_000_000));
        s.set_selection(HashSet::from([edited]));
        let gridless = Mods { cmd: true, ..Mods::default() };
        let end = points(&s, edited)[1];
        let press = screen(&s, end);
        assert!(begin(&mut s, press), "a press on the end of the line begins the point edit");
        let held = |s: &State| matches!(&s.tools.active, Some(Active::PointEdit(edit)) if edit.snapper.construction.has_active_construction());
        assert!(held(&s), "the drag keeps the original line as a persistent construction item");
        for to in [at(-8_000_000, 3_000_000), at(-7_950_000, 40_000)] {
            let point = screen(&s, to);
            moved(&mut s, point, gridless);
        }
        assert_eq!(points(&s, edited)[1], at(-8_000_000, 0), "the end lands where the original line, extended, crosses the hovered line");
    }

    #[test]
    fn after_a_point_drag_the_edited_item_is_still_the_selection_and_keeps_its_handles() {
        let Some(mut s) = board_state() else { return crate::test_skip::skipped() };
        let origin = V2::new(60_000_000, 60_000_000);
        center_view(&mut s, origin);
        let grid = i32::try_from(s.grid()).expect("the grid fits");
        let id = drawn(&mut s, "board.add_rectangle", json!({ "start": [origin.x, origin.y], "end": [origin.x + grid * 32, origin.y + grid * 24] }));
        drag_point_by(&mut s, id, 0, V2::new(grid * 2, grid * 2));
        assert_eq!(s.selected, HashSet::from([id]), "the drag leaves the edited item as the only selected item");
        assert!(!points(&s, id).is_empty(), "the handles of the item stay");
    }

    #[test]
    fn a_hovered_corner_of_a_polygon_shows_its_angle_and_those_of_its_neighbours_and_a_rectangle_shows_none() {
        let Some(mut s) = board_state() else { return crate::test_skip::skipped() };
        let origin = V2::new(60_000_000, 60_000_000);
        center_view(&mut s, origin);
        let at = |x: i32, y: i32| json!([origin.x + x, origin.y + y]);
        let id = drawn(&mut s, "board.add_polygon", json!({ "points": [at(0, 0), at(8_000_000, 0), at(8_000_000, 6_000_000), at(0, 6_000_000)] }));
        s.ui.pointer = None;
        assert_eq!(angle_overlay(&s).len(), 1, "no corner is hovered: the empty canvas only");
        s.ui.pointer = Some(screen(&s, points(&s, id)[1]));
        assert_eq!(angle_overlay(&s).len(), 1 + 3, "the hovered corner and its two neighbours get a label");
        drawn(&mut s, "board.add_rectangle", json!({ "start": at(0, 20_000_000), "end": at(8_000_000, 26_000_000) }));
        s.ui.pointer = Some(screen(&s, V2::new(origin.x, origin.y + 20_000_000)));
        assert!(angle_overlay(&s).is_empty(), "a rectangle has no angle item");
    }

    #[test]
    fn with_the_angle_snap_modes_a_dragged_point_keeps_a_45_or_90_degree_line_to_where_it_started_and_the_snap_lines_show() {
        let Some(mut s) = board_state() else { return crate::test_skip::skipped() };
        let origin = V2::new(60_000_000, 60_000_000);
        center_view(&mut s, origin);
        let grid = i32::try_from(s.grid()).expect("the grid fits");
        let at = |x: i32, y: i32| json!([origin.x + x * grid * 8, origin.y + y * grid * 8]);
        let id = drawn(&mut s, "board.add_polygon", json!({ "points": [at(0, 0), at(4, 0), at(4, 4), at(0, 4)] }));
        let start = points(&s, id)[2];
        let by = V2::new(grid * 13, grid * 5);
        let along = |s: &State| match &s.tools.active {
            Some(Active::PointEdit(edit)) => edit.snapper.lines.get_snap_line_origin(),
            _ => None,
        };
        s.ui.pcbnew.editing_pcb_angle_snap_mode = 0;
        let free = drag_point_by(&mut s, id, 2, by);
        assert!(free != V2::new(start.x + by.x, start.y) && free.x != start.x && free.y != start.y, "free mode: the point goes where the pointer is: {free:?}");
        assert!(along(&s).is_none(), "and no snap line shows");
        cancel(&mut s);
        s.ui.pcbnew.editing_pcb_angle_snap_mode = 2;
        let moved_to = drag_point_by(&mut s, id, 2, by);
        assert!(moved_to.y == start.y && moved_to.x != start.x, "the 90 degree mode keeps the horizontal: {moved_to:?} from {start:?}");
        assert_eq!(along(&s), Some(start), "the snap lines start at the point's first position");
        assert!(grid::guides(&s, match &s.tools.active { Some(Active::PointEdit(edit)) => &edit.snapper, _ => unreachable!() }).is_some());
        cancel(&mut s);
        s.ui.pcbnew.editing_pcb_angle_snap_mode = 1;
        let diagonal = V2::new(grid * 12, grid * 11);
        let moved_to = drag_point_by(&mut s, id, 2, diagonal);
        let (dx, dy) = ((moved_to.x - start.x).abs(), (moved_to.y - start.y).abs());
        assert!(dx == dy || dx == 0 || dy == 0, "the 45 degree mode keeps an axis or a diagonal: {moved_to:?} from {start:?}");
        assert!(dx > 0 && dy > 0, "the pointer near the diagonal gives the diagonal: {moved_to:?}");
        cancel(&mut s);
        assert_eq!(points(&s, id)[2], start, "cancel restores the point");
    }

    #[test]
    fn the_end_of_a_line_keeps_its_45_degree_line_to_the_other_end_and_the_snap_lines_start_there() {
        let Some(mut s) = board_state() else { return crate::test_skip::skipped() };
        let origin = V2::new(60_000_000, 60_000_000);
        center_view(&mut s, origin);
        let grid = i32::try_from(s.grid()).expect("the grid fits");
        let id = drawn(&mut s, "board.add_line", json!({ "start": [origin.x, origin.y], "end": [origin.x + grid * 32, origin.y + grid * 6] }));
        let [start, end] = [points(&s, id)[0], points(&s, id)[1]];
        s.ui.pcbnew.editing_pcb_angle_snap_mode = 1;
        let moved_to = drag_point_by(&mut s, id, 1, V2::new(grid * 4, grid * 30));
        let (dx, dy) = ((moved_to.x - start.x).abs(), (moved_to.y - start.y).abs());
        assert!(dx == dy || dx == 0 || dy == 0, "the end keeps an axis or a diagonal to the other end: {moved_to:?} from {start:?}");
        assert!(moved_to != end, "the end moved");
        let origin_of_lines = match &s.tools.active {
            Some(Active::PointEdit(edit)) => edit.snapper.lines.get_snap_line_origin(),
            _ => None,
        };
        assert_eq!(origin_of_lines, Some(start), "the snap lines start at the other end of the line");
    }

    #[test]
    fn cancel_during_the_drag_puts_the_shape_back_and_only_one_selected_shape_has_handles() {
        let Some(mut s) = board_state() else { return crate::test_skip::skipped() };
        let origin = V2::new(60_000_000, 60_000_000);
        center_view(&mut s, origin);
        let grid = i32::try_from(s.grid()).expect("the grid fits");
        let id = drawn(&mut s, "board.add_rectangle", json!({ "start": [origin.x, origin.y], "end": [origin.x + grid * 32, origin.y + grid * 24] }));
        let before = points(&s, id);
        drag_point_by(&mut s, id, 2, V2::new(grid * 4, grid * 4));
        assert_ne!(points(&s, id), before);
        cancel(&mut s);
        assert!(s.tools.active.is_none());
        assert_eq!(points(&s, id), before, "cancel restores the rectangle");

        s.set_selection(HashSet::new());
        assert!(handles(&s).is_empty(), "no selection, no handles");
        let other = drawn(&mut s, "board.add_line", json!({ "start": [origin.x, origin.y], "end": [origin.x + grid * 16, origin.y] }));
        s.set_selection(HashSet::from([id, other]));
        assert!(handles(&s).is_empty(), "two selected items have no handles");
    }

    fn sheet_state() -> Option<State> {
        let path = std::path::Path::new(PIC);
        if !path.is_file() {
            return None;
        }
        let mut s = State::blank();
        s.install(crate::shell::open::open(path, s.look(), None).unwrap());
        s.set_view(View::Schematic);
        s.canvases[crate::shell::SHEET].set_viewport([1200.0, 800.0]);
        Some(s)
    }

    fn sheet_shape(s: &mut State, args: Value) -> Kiid {
        let document = crate::shell::palette::form::sheet_of(s).0.expect("the sheet has a document");
        let mut args = args;
        args["document"] = json!(document);
        s.engine_apply(Call { command: "shape.add".into(), args }).expect("the shape is added");
        let id = s.last_added[0];
        s.set_selection(HashSet::from([id]));
        id
    }

    fn sheet_points(s: &State, id: Kiid) -> Vec<V2> {
        handles_of(s, id, &Source::Sheet).into_iter().filter_map(|(target, at)| matches!(target, Target::Point(_)).then_some(at)).collect()
    }

    fn sheet_view_at(s: &mut State, at: V2) {
        let index = crate::shell::SHEET;
        let (_, zoom) = s.canvases[index].destination();
        s.canvases[index].jump_to(([f64::from(at.x), f64::from(at.y)], zoom));
    }

    #[test]
    fn dragging_a_corner_of_a_sheet_rectangle_follows_the_pointer_on_the_grid_and_one_undo_restores_it() {
        let Some(mut s) = sheet_state() else { return crate::test_skip::skipped() };
        sheet_view_at(&mut s, V2::new(80_000, 80_000));
        let id = sheet_shape(&mut s, json!({ "kind": "rectangle", "points": [[5_080_000, 5_080_000], [12_700_000, 10_160_000]] }));
        let before = sheet_points(&s, id);
        assert_eq!(before[..4], [V2::new(50_800, 50_800), V2::new(127_000, 50_800), V2::new(50_800, 101_600), V2::new(127_000, 101_600)]);
        let grid = i32::try_from(s.grid() / 100).expect("the grid fits");
        let corner = before[3];
        let (press, target) = (screen(&s, corner), screen(&s, V2::new(corner.x + grid * 4, corner.y + grid * 3)));
        assert!(begin(&mut s, press), "a press on the handle begins the point edit");
        assert!(moved(&mut s, target, Mods::default()));
        let after = sheet_points(&s, id);
        assert_eq!(after[0], before[0], "the opposite corner stays");
        assert!((after[3].x - (corner.x + grid * 4)).abs() <= grid && (after[3].y - (corner.y + grid * 3)).abs() <= grid, "{:?}", after[3]);
        assert_ne!(after[3], corner);
        s.tools.active = None;
        s.history_apply(false).expect("one undo");
        assert_eq!(sheet_points(&s, id), before);
    }

    #[test]
    fn dragging_a_corner_of_a_hierarchical_sheet_and_of_a_text_box_resizes_them_and_one_undo_restores_each() {
        let Some(mut s) = sheet_state() else { return crate::test_skip::skipped() };
        sheet_view_at(&mut s, V2::new(80_000, 80_000));
        let document = crate::shell::palette::form::sheet_of(&s).0.expect("the sheet has a document");
        let calls = [
            Call { command: "sheet.add".into(), args: json!({ "document": document, "name": "Child", "file": "point_edit_child.kicad_sch", "at": [5_080_000, 5_080_000], "size": [12_700_000, 7_620_000] }) },
            Call { command: "text_box.add".into(), args: json!({ "document": document, "text": "note", "start": [5_080_000, 8_890_000], "end": [10_160_000, 10_160_000] }) },
        ];
        let grid = i32::try_from(s.grid() / 100).expect("the grid fits");
        for call in calls {
            let command = call.command.clone();
            s.engine_apply(call).expect("the item is added");
            let id = s.last_added[0];
            s.set_selection(HashSet::from([id]));
            let before = sheet_points(&s, id);
            let corner = before[3];
            let (press, target) = (screen(&s, corner), screen(&s, V2::new(corner.x + grid * 4, corner.y + grid * 4)));
            assert!(begin(&mut s, press), "{command}: a press on the corner begins the point edit");
            assert!(moved(&mut s, target, Mods::default()));
            let after = sheet_points(&s, id);
            assert_eq!(after[0], before[0], "{command}: the opposite corner stays");
            assert_ne!(after[3], corner, "{command}: the corner moved");
            s.tools.active = None;
            s.history_apply(false).expect("one undo");
            assert_eq!(sheet_points(&s, id), before, "{command}");
        }
    }

    #[test]
    fn the_arc_editing_mode_cycles_and_an_arc_midpoint_drag_follows_it() {
        let Some(mut s) = sheet_state() else { return crate::test_skip::skipped() };
        sheet_view_at(&mut s, V2::new(80_000, 80_000));
        assert_eq!(arc_edit_mode(&s), 0);
        let id = sheet_shape(&mut s, json!({ "kind": "arc", "points": [[10_160_000, 5_080_000], [7_620_000, 7_620_000], [5_080_000, 5_080_000]] }));
        let before = sheet_points(&s, id);
        let grid = i32::try_from(s.grid() / 100).expect("the grid fits");
        let drag_mid = |s: &mut State| {
            let mid = sheet_points(s, id)[1];
            assert!(begin(s, screen(s, mid)), "a press on the midpoint begins the point edit");
            assert!(moved(s, screen(s, V2::new(mid.x, mid.y + grid * 4)), Mods::default()));
            s.tools.active = None;
        };
        drag_mid(&mut s);
        let radius_mode = sheet_points(&s, id);
        assert_ne!((radius_mode[0], radius_mode[2]), (before[0], before[2]), "the default mode keeps the centre and moves the ends to the new radius");
        s.history_apply(false).expect("one undo");
        assert_eq!(sheet_points(&s, id), before);

        cycle_arc_edit_mode(&mut s);
        assert_eq!(arc_edit_mode(&s), 2);
        cycle_arc_edit_mode(&mut s);
        assert_eq!(arc_edit_mode(&s), 1);
        drag_mid(&mut s);
        let kept = sheet_points(&s, id);
        assert_eq!((kept[0], kept[2]), (before[0], before[2]), "the mode that keeps the endpoints leaves the ends where they are");
        assert_ne!(kept[1], before[1]);
        cycle_arc_edit_mode(&mut s);
        assert_eq!(arc_edit_mode(&s), 0, "the cycle comes round");
        for (action, mode) in [(crate::shell::keymap::Action::ArcKeepEndpoint, 1), (crate::shell::keymap::Action::ArcKeepRadius, 2), (crate::shell::keymap::Action::ArcKeepCenter, 0)] {
            s.run(action);
            assert_eq!(arc_edit_mode(&s), mode, "{action:?} sets its mode at once");
        }
    }

    #[test]
    fn dragging_a_corner_of_a_symbol_rectangle_edits_the_library_symbol_and_one_undo_restores_it() {
        let Some(mut s) = crate::shell::symbol_editor::tests::editor() else { return crate::test_skip::skipped() };
        s.canvases[crate::shell::SYMBOL].set_viewport([1200.0, 800.0]);
        s.open_library_symbol("Device:R".into(), true);
        let id = s.symbol_editor.parts.iter().find(|part| part.label == "Rectangle").expect("Device:R has a body rectangle").id;
        s.set_selection(HashSet::from([id]));
        let source = source(&s).expect("the symbol editor has a source");
        let points = |s: &State| handles_of(s, id, &source).into_iter().filter_map(|(target, at)| matches!(target, Target::Point(_)).then_some(at)).collect::<Vec<_>>();
        let before = points(&s);
        let corner = before[3];
        let grid = i32::try_from(s.grid() / 100).expect("the grid fits");
        let (press, target) = (screen(&s, corner), screen(&s, V2::new(corner.x + grid * 2, corner.y + grid * 2)));
        assert!(begin(&mut s, press));
        assert!(moved(&mut s, target, Mods::default()));
        let after = points(&s);
        assert_eq!(after[0], before[0]);
        assert_ne!(after[3], corner, "the corner moved");
        s.tools.active = None;
        s.history_apply(false).expect("one undo");
        assert_eq!(points(&s), before);
    }

    #[test]
    fn dragging_a_side_of_a_symbol_rectangle_takes_the_pins_on_it_along_unless_the_setting_is_off() {
        let Some(mut s) = crate::shell::symbol_editor::tests::editor() else { return crate::test_skip::skipped() };
        s.canvases[crate::shell::SYMBOL].set_viewport([1200.0, 800.0]);
        s.open_library_symbol("Device:R".into(), true);
        let id = s.symbol_editor.parts.iter().find(|part| part.label == "Rectangle").expect("Device:R has a body rectangle").id;
        s.set_selection(HashSet::from([id]));
        let source = source(&s).expect("the symbol editor has a source");
        let pins = |s: &State| {
            let items = s.engine.as_ref().unwrap().query("lib_symbol.items", &json!({ "library": "Device", "symbol": "R" })).unwrap();
            items["items"].as_array().unwrap().iter().filter(|item| item["kind"] == "pin").map(|item| item["at"].clone()).collect::<Vec<_>>()
        };
        let grid = i32::try_from(s.grid() / 100).expect("the grid fits");
        for (drag_pins, moved_pins) in [(true, 1), (false, 0)] {
            s.ui.symbol_editor.drag_pins_along_with_edges = drag_pins;
            let before = pins(&s);
            let side = handles_of(&s, id, &source).into_iter().find_map(|(target, at)| (target == Target::Line(0)).then_some(at)).expect("the top side has a handle");
            let (press, target) = (screen(&s, side), screen(&s, V2::new(side.x, side.y - grid * 2)));
            assert!(begin(&mut s, press));
            assert!(moved(&mut s, target, Mods::default()));
            let after = pins(&s);
            assert_eq!(before.iter().zip(&after).filter(|(a, b)| a != b).count(), moved_pins, "drag_pins {drag_pins}: {before:?} -> {after:?}");
            s.tools.active = None;
            s.history_apply(false).expect("one undo");
            assert_eq!(pins(&s), before);
        }
    }

    #[test]
    fn cycle_arc_edit_mode_steps_through_the_three_modes_and_the_arc_handles_follow_the_mode() {
        use crate::shell::keymap::Action;
        let Some(mut s) = board_state() else { return crate::test_skip::skipped() };
        let origin = V2::new(60_000_000, 60_000_000);
        center_view(&mut s, origin);
        let grid = i32::try_from(s.grid()).expect("the grid fits");
        let at = |x: i32, y: i32| json!([origin.x + x * grid * 8, origin.y + y * grid * 8]);
        let id = drawn(&mut s, "board.add_arc", json!({ "center": at(0, 0), "start": at(3, 0), "end": at(0, 3), "clockwise": false }));
        assert_eq!(s.ui.pcbnew.editing_arc_edit_mode, 0, "the default mode keeps the center and adjusts angle and radius");
        let mut order = Vec::new();
        let mut results = Vec::new();
        for _ in 0..3 {
            let before = points(&s, id);
            drag_point_by(&mut s, id, 0, V2::new(grid * 6, grid * 5));
            results.push(points(&s, id));
            s.tools.active = None;
            s.history_apply(false).expect("one undo");
            assert_eq!(points(&s, id), before);
            s.run(Action::CycleArcEditMode);
            order.push(s.ui.pcbnew.editing_arc_edit_mode);
        }
        assert_eq!(order, [2, 1, 0], "KiCad cycles center-and-radius, then endpoints, then back");
        assert!(results[0] != results[1] && results[1] != results[2] && results[0] != results[2], "each mode moves the arc differently");
    }

    #[test]
    fn the_footprint_editor_drags_a_point_of_a_shape_and_keeps_its_own_arc_edit_mode() {
        use crate::shell::keymap::Action;
        let Some(mut s) = board_state() else { return crate::test_skip::skipped() };
        s.show_footprint_editor();
        s.open_library_footprint("footprints:TO-92".into(), true);
        s.canvases[crate::shell::FOOTPRINT].set_viewport([1200.0, 800.0]);
        let line = Kiid::parse("dddddddd-0000-4000-8000-0000000000b1").unwrap();
        let text = "(fp_line (start 0 0) (end 2 0) (stroke (width 0.1) (type solid)) (layer \"F.SilkS\") (uuid \"dddddddd-0000-4000-8000-0000000000b1\"))";
        s.engine_apply(Call { command: "footprint_item.add".into(), args: json!({ "document": "footprints:TO-92", "text": text }) }).expect("the line is added");
        s.set_selection(HashSet::from([line]));
        s.canvases[crate::shell::FOOTPRINT].jump_to(([1_000_000.0, 0.0], 2e-5));
        let before = points(&s, line);
        assert_eq!(before.len(), 2, "the line has two points");
        let moved_to = drag_point_by(&mut s, line, 1, V2::new(2_000_000, 1_000_000));
        assert!(moved_to != before[1], "the end of the line followed the pointer");
        s.tools.active = None;
        s.history_apply(false).expect("one undo");
        assert_eq!(points(&s, line), before);
        assert_eq!(s.footprint_editor.arc_edit_mode, 0);
        s.run(Action::CycleArcEditMode);
        assert_eq!(s.footprint_editor.arc_edit_mode, 2, "the footprint editor steps its own mode");
        assert_eq!(s.ui.pcbnew.editing_arc_edit_mode, 0, "the board editor keeps its mode");
    }
}
