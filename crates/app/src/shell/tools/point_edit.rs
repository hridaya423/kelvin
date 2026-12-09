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
    held: Option<u64>,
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
    s.tools.active = Some(Active::PointEdit(PointEdit { id, source, target, held: None, snapper, cursor: None, constrainer, polygon }));
    true
}

pub fn moved(s: &mut State, point: [f32; 2], mods: Mods) -> bool {
    let Some(Active::PointEdit(edit)) = &s.tools.active else { return false };
    if edit.polygon.is_some() {
        return polygon::moved(s, point, mods);
    }
    let (id, source, target, held, constrainer) = (edit.id, edit.source.clone(), edit.target, edit.held, edit.constrainer);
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
    let append = super::on_top(s, held);
    let applied = s.engine_apply_with(call, append);
    match applied {
        Ok(changed) => {
            let held = if changed.is_some() { super::revision(s) } else { held };
            if let Some(Active::PointEdit(edit)) = &mut s.tools.active {
                edit.snapper = snapper;
                edit.cursor = cursor;
                edit.held = held;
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
    if super::on_top(s, edit.held) {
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
    s.engine_apply(call).expect("scene point_edit scene: board.add_rectangle");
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
    s.engine_apply(rectangle).expect("scene point_edit scene: board.add_rectangle");
    s.engine_apply(polygon).expect("scene point_edit scene: board.add_polygon");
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
    let polygon = std::collections::HashSet::clone(&s.selected);
    let Some(middle) = s.engine.as_ref().and_then(|engine| engine.design().board.as_ref()).and_then(|(_, board)| board.footprints.first().map(|footprint| footprint.pos)) else { return };
    let Some(layer) = s.doc.layer(s.doc.active_layer).map(|row| row.name.clone()) else { return };
    let at = |x: i32, y: i32| V2::new(middle.x + x, middle.y + y);
    for (from, to) in [(at(-20_000_000, 14_000_000), at(-10_000_000, 14_000_000)), (at(-24_000_000, 9_000_000), at(-24_000_000, 16_000_000))] {
        let call = Call { command: "board.add_line".into(), args: json!({ "layer": layer, "start": [from.x, from.y], "end": [to.x, to.y] }) };
        s.engine_apply(call).expect("scene point_edit scene: board.add_line");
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
    s.engine_apply(call).expect("scene point_edit scene: board.add_arc");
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
    s.engine_apply(call).expect("scene point_edit scene: board.add_polygon");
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
    s.engine_apply(call).expect("scene point_edit scene: board.add_polygon");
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
        s.engine_apply(Call { command: "shape.add".into(), args: json!({ "document": document, "kind": kind, "points": points }) }).expect("scene point_edit scene: shape.add");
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
    s.engine_apply(call).expect("scene point_edit scene: line.add");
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
    s.engine_apply(call).expect("scene point_edit scene: sheet.add");
    let pin = Call { command: "sheet_pin.add".into(), args: json!({ "sheet": s.last_added[0].to_string(), "name": "OUT", "side": "right" }) };
    s.engine_apply(pin).expect("scene hierarchical_sheet_scene: sheet_pin.add");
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
mod tests;
