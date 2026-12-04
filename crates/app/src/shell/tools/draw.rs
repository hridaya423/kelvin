// Port of KiCad 10.0.8 pcbnew/tools/drawing_tool.cpp (DrawLine, DrawRectangle, DrawCircle, DrawArc, drawShape and
// drawArc: the clicks, the cancel and delete-last-point steps, the width keys, the 45-degree limit of a rectangle and
// a circle), DrawZone with common/preview_items/polygon_geom_manager.cpp and pcbnew/tools/zone_create_helper.cpp (the
// polygon, zone and rule area outlines), common/preview_items/two_point_assistant.cpp (the readout),
// common/preview_items/arc_geom_manager.cpp (the arc posture), DrawBezier and drawOneBezier with
// common/preview_items/bezier_geom_manager.cpp and bezier_assistant.cpp (the four clicks, the chain) and PlaceVia
// (a click places a via of the default size, as the command does), over the `board.add_*` commands of the engine.
// The dimension tools are in draw_dimension.rs.

use kelvin_engine::action::grid_helper::GridHelperGrids;
use kelvin_engine::core::pcb_import_graphics::Imported;
use kelvin_engine::core::Call;
use kelvin_engine::core::pcb_draw::{arc_geometry, line_thickness};
use kelvin_engine::geom::V2;
use kelvin_engine::geom::geometry_utils::{get_vector_snapped45, get_vector_snapped90};
use kelvin_engine::libeval::units::EdaUnits;
use kelvin_engine::kiid::Kiid;
use kelvin_engine::pcb::item::Drawing;
use kelvin_engine::pcb::layer::PcbLayerId;
use kelvin_engine::pcb::shape::{Shape as BoardShape, ShapeType};
use kelvin_engine::pcb::zone::TeardropType;
use kelvin_engine::pcb::trigo::{EdaAngle, rotate_point_about};
use rune::{Drag, El, LineCap, Mods, Phase, Shape, Tx, canvas};
use serde_json::{Value, json};

use super::super::engine_away::Preview;
use super::super::keymap::Action;
use super::super::model::LayerId;
use super::super::{State, View};
use super::draw_dimension;
use super::draw_import;
use super::draw_marks;
use super::draw_table;
use super::via_net_card;
use super::grid::{self, Anchor, Snapper};
use super::measure::{ANGLE, dimension_label, readout, units};
use super::select::DRAG_SLOP;
use super::{Active, editor, screen, world};

const WIDTH_STEP: i32 = 100_000;
const BEZIER_STEPS: u32 = 48;

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Line,
    Rectangle,
    Circle,
    Arc,
    Bezier,
    Polygon,
    Zone,
    RuleArea,
    ZoneCutout,
    ZoneSimilar,
    Text,
    Barcode,
    ReferenceImage,
    TextBox,
    DimAligned,
    DimOrthogonal,
    DimCenter,
    DimRadial,
    DimLeader,
    Via,
    Point,
    Table,
    Characteristics,
    StackupTable,
    ImportGraphics,
}

impl Kind {
    fn grid(self) -> GridHelperGrids {
        match self {
            Kind::Text | Kind::Barcode | Kind::Table => GridHelperGrids::Text,
            Kind::Via | Kind::Point | Kind::Characteristics | Kind::StackupTable => GridHelperGrids::Current,
            _ => GridHelperGrids::Graphics,
        }
    }

    pub fn action(self) -> Action {
        match self {
            Kind::Line => Action::DrawLine,
            Kind::Rectangle => Action::DrawRectangle,
            Kind::Circle => Action::DrawCircle,
            Kind::Arc => Action::DrawArc,
            Kind::Bezier => Action::DrawBezier,
            Kind::Polygon => Action::DrawPolygon,
            Kind::Zone => Action::DrawZone,
            Kind::RuleArea => Action::DrawRuleArea,
            Kind::ZoneCutout => Action::DrawZoneCutout,
            Kind::ZoneSimilar => Action::DrawSimilarZone,
            Kind::Text => Action::DrawText,
            Kind::Barcode => Action::DrawBarcode,
            Kind::ReferenceImage => Action::DrawReferenceImage,
            Kind::TextBox => Action::DrawTextBox,
            Kind::DimAligned => Action::DrawAlignedDimension,
            Kind::DimOrthogonal => Action::DrawOrthogonalDimension,
            Kind::DimCenter => Action::DrawCenterDimension,
            Kind::DimRadial => Action::DrawRadialDimension,
            Kind::DimLeader => Action::DrawLeader,
            Kind::Via => Action::DrawVia,
            Kind::Point => Action::DrawPoint,
            Kind::Table => Action::DrawTable,
            Kind::Characteristics => Action::DrawCharacteristics,
            Kind::StackupTable => Action::DrawStackupTable,
            Kind::ImportGraphics => Action::ImportGraphics,
        }
    }

    fn board_table(self) -> bool {
        matches!(self, Kind::Characteristics | Kind::StackupTable)
    }

    fn fixed_width(self) -> bool {
        self.dimension() || matches!(self, Kind::Via | Kind::Point | Kind::Table | Kind::TextBox | Kind::Barcode | Kind::ReferenceImage | Kind::ImportGraphics) || self.board_table()
    }

    fn dimension(self) -> bool {
        matches!(self, Kind::DimAligned | Kind::DimOrthogonal | Kind::DimCenter | Kind::DimRadial | Kind::DimLeader)
    }

    fn outline(self) -> bool {
        matches!(self, Kind::Polygon | Kind::Zone | Kind::RuleArea | Kind::ZoneCutout | Kind::ZoneSimilar)
    }

    pub(super) fn command(self) -> &'static str {
        match self {
            Kind::Line => "board.add_line",
            Kind::Rectangle => "board.add_rectangle",
            Kind::Circle => "board.add_circle",
            Kind::Arc => "board.add_arc",
            Kind::Bezier => "board.add_bezier",
            Kind::Polygon => "board.add_polygon",
            Kind::Zone => "board.add_zone",
            Kind::RuleArea => "board.add_rule_area",
            Kind::ZoneCutout => "board.add_zone_cutout",
            Kind::ZoneSimilar => "board.add_zone_similar",
            Kind::Text => "board.add_text",
            Kind::Barcode => "board.add_barcode",
            Kind::ReferenceImage => "board.add_reference_image",
            Kind::TextBox => "board.add_text_box",
            Kind::DimAligned | Kind::DimOrthogonal | Kind::DimCenter | Kind::DimRadial | Kind::DimLeader => draw_dimension::command(self),
            Kind::Via => "board.add_via",
            Kind::Point => "board.add_point",
            Kind::Table => "board.add_table",
            Kind::Characteristics => "board.add_board_characteristics",
            Kind::StackupTable => "board.add_stackup_table",
            Kind::ImportGraphics => "board.import_graphics",
        }
    }

    fn first(self) -> &'static str {
        match self {
            Kind::Line | Kind::Rectangle | Kind::TextBox => "click the first point",
            Kind::Table => "click the first corner",
            Kind::Characteristics | Kind::StackupTable => "click where the table goes",
            Kind::Bezier => "click the start",
            Kind::DimAligned | Kind::DimOrthogonal => "click the first point to measure",
            Kind::DimCenter => "click the center",
            Kind::DimRadial => "click the center of the circle",
            Kind::DimLeader => "click the tip of the arrow",
            Kind::Via => "click to place a via",
            Kind::Point => "click to place a point",
            Kind::Polygon | Kind::Zone | Kind::RuleArea | Kind::ZoneCutout | Kind::ZoneSimilar => "click the first corner",
            Kind::Text => "click where the text goes",
            Kind::Barcode => "click where the barcode goes",
            Kind::ReferenceImage => "click where the center of the image goes",
            Kind::Circle | Kind::Arc => "click the center",
            Kind::ImportGraphics => "click where the graphics go",
        }
    }
}

pub struct Draw {
    pub(super) kind: Kind,
    pub(super) snapper: Snapper,
    pub(super) cursor: Option<(V2, Option<Anchor>)>,
    pub(super) points: Vec<V2>,
    pub(super) end: V2,
    pub(super) vertical: bool,
    angle_snap: bool,
    ortho: bool,
    pub(super) height: i32,
    pub(super) inward: bool,
    segments: Vec<(V2, V2)>,
    clockwise: bool,
    locked: bool,
    width: Option<(LayerId, i32)>,
    net: Option<i32>,
    settings: Option<Value>,
    source: Option<Kiid>,
    pub(super) table: std::cell::RefCell<Option<(String, kelvin_engine::pcb::table::Table)>>,
    pub(super) import: Option<(Value, Imported)>,
    pub(super) via_size: (i32, i32),
}

impl Draw {
    pub fn new(kind: Kind) -> Draw {
        Draw { kind, snapper: Snapper::default(), cursor: None, points: Vec::new(), end: V2::ZERO, vertical: false, angle_snap: false, ortho: false, height: 0, inward: false, segments: Vec::new(), clockwise: false, locked: false, width: None, net: None, settings: None, source: None, table: Default::default(), import: None, via_size: (0, 0) }
    }

    pub fn kind(&self) -> Kind {
        self.kind
    }

    pub fn first_corner(&self) -> Option<V2> {
        self.points.first().copied()
    }

    pub fn set_settings(&mut self, settings: Value, net: Option<i32>) {
        self.settings = Some(settings);
        if self.kind == Kind::Zone {
            self.net = net;
        }
    }

    pub fn abandon_outline(&mut self) {
        self.reset();
    }

    pub fn can_close_outline(&self) -> bool {
        self.kind.outline()
    }

    pub fn can_undo_point(&self) -> bool {
        matches!(self.kind, Kind::Line | Kind::Arc | Kind::Bezier) || self.kind.outline()
    }

    pub fn is_arc(&self) -> bool {
        self.kind == Kind::Arc
    }

    pub fn is_dimension(&self) -> bool {
        self.kind.dimension()
    }

    pub fn started(&self) -> bool {
        !self.points.is_empty()
    }

    fn reset(&mut self) {
        self.points.clear();
        self.height = 0;
        self.inward = false;
        self.segments.clear();
        self.clockwise = false;
        self.locked = false;
        self.settings = None;
    }
}

fn fresh(mode: i32, kind: Kind) -> Draw {
    let mut d = Draw::new(kind);
    d.set_mode(mode);
    d
}

impl Draw {
    fn set_mode(&mut self, mode: i32) {
        self.angle_snap = mode != 0;
        self.ortho = mode == 2;
    }
}

pub fn set_angle_snap_mode(s: &mut State, mode: i32) {
    if let Some(d) = draw(s) {
        d.set_mode(mode);
    }
}

fn draw(s: &mut State) -> Option<&mut Draw> {
    match &mut s.tools.active {
        Some(Active::Draw(d)) => Some(d),
        _ => None,
    }
}

pub fn selected_zone(s: &State) -> Option<Kiid> {
    let board = s.engine.as_ref()?.design().board.as_ref().map(|(_, board)| &**board)?;
    let [id] = s.shown_selection()[..] else { return None };
    board.zones.iter().any(|zone| zone.uuid == id && zone.teardrop_type == TeardropType::None).then_some(id)
}

fn footprint_kind(kind: Kind) -> bool {
    matches!(kind, Kind::Line | Kind::Rectangle | Kind::Circle | Kind::Arc | Kind::Bezier | Kind::Polygon | Kind::RuleArea | Kind::Text | Kind::TextBox | Kind::Table | Kind::ReferenceImage | Kind::Point | Kind::DimAligned | Kind::DimOrthogonal | Kind::DimCenter | Kind::DimRadial | Kind::DimLeader)
}

fn active_layer_name(s: &State) -> Option<String> {
    let row = s.doc.layer(s.doc.active_layer)?;
    Some(if s.ui.view == View::Footprint { PcbLayerId(i32::from(row.id.0)).name() } else { row.name.clone() })
}

pub fn start(s: &mut State, kind: Kind) {
    let footprint = s.ui.view == View::Footprint && s.footprint_editor.open.is_some() && footprint_kind(kind);
    if !(s.ui.view == View::Board || footprint) || s.engine.is_none() {
        return;
    }
    let mode = s.angle_snap_mode();
    if let Some(d) = draw(s) {
        if d.kind != kind {
            *d = fresh(mode, kind);
        }
        return;
    }
    let source = if matches!(kind, Kind::ZoneCutout | Kind::ZoneSimilar) {
        let Some(zone) = selected_zone(s) else {
            s.toast("Zone", "Select one zone first.", false);
            return;
        };
        Some(zone)
    } else {
        None
    };
    super::selection_tool(s);
    s.tools.select.cancel();
    let mut d = fresh(mode, kind);
    d.source = source;
    if let Some(engine) = s.engine.as_ref() {
        d.via_size = engine.via_size();
    }
    if kind == Kind::Zone {
        d.net = super::zone_settings::start_net(s);
    }
    s.tools.active = Some(Active::Draw(d));
}

fn ink_layer(s: &State, d: &Draw) -> LayerId {
    let source = d.source.and_then(|id| {
        let board = s.engine.as_ref()?.design().board.as_ref().map(|(_, board)| &**board)?;
        board.zones.iter().find(|zone| zone.uuid == id).map(|zone| zone.first_layer())
    });
    source.and_then(|layer| s.doc.layers.iter().find(|row| i32::from(row.id.0) == layer.0)).map_or(s.doc.active_layer, |row| row.id)
}

pub(super) fn layer(s: &State, d: &Draw) -> Option<(String, i32)> {
    let row = s.doc.layer(s.doc.active_layer)?;
    let base = || line_thickness(s.engine.as_ref().and_then(|e| e.project.as_ref()), PcbLayerId(i32::from(row.id.0)));
    let width = d.width.filter(|(id, _)| *id == row.id).map_or_else(base, |(_, width)| width);
    let name = if s.ui.view == View::Footprint { PcbLayerId(i32::from(row.id.0)).name() } else { row.name.clone() };
    Some((name, width))
}

fn constrained(d: &Draw, at: V2, mods: Mods) -> V2 {
    match d.points.first() {
        Some(&origin) if matches!(d.kind, Kind::Rectangle | Kind::Circle | Kind::TextBox) && mods.cmd => origin + get_vector_snapped45(at - origin, d.kind != Kind::Circle),
        Some(&origin) if d.kind == Kind::Line && d.ortho && !mods.cmd => origin + get_vector_snapped90(at - origin),
        Some(&origin) if d.kind == Kind::Line && d.angle_snap && !mods.cmd => origin + get_vector_snapped45(at - origin, false),
        Some(&origin) if d.kind == Kind::Arc && d.angle_snap && !mods.cmd => snapped_direction(origin, at),
        _ => at,
    }
}

fn snapped_direction(origin: V2, at: V2) -> V2 {
    let vector = at - origin;
    let length = f64::from(vector.euclidean_norm());
    let angle = (degrees(vector) / 45.0).round() * 45.0;
    let (sin, cos) = angle.to_radians().sin_cos();
    origin + V2::new((length * cos).round() as i32, (length * sin).round() as i32)
}

fn bezier_geometry(points: &[V2], cursor: V2) -> Option<(V2, V2, V2, V2)> {
    let start = *points.first()?;
    Some(match points.len() {
        1 => (start, cursor, cursor, cursor),
        2 => (start, points[1], cursor, cursor),
        _ => (start, points[1], points[2], points[2] + points[2] - cursor),
    })
}

fn bezier_polyline(start: V2, c1: V2, c2: V2, end: V2) -> Vec<V2> {
    let [p0, p1, p2, p3] = [start, c1, c2, end].map(|v| (f64::from(v.x), f64::from(v.y)));
    (0..=BEZIER_STEPS)
        .map(|k| {
            let t = f64::from(k) / f64::from(BEZIER_STEPS);
            let u = 1.0 - t;
            let w = [u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t];
            V2::new((w[0] * p0.0 + w[1] * p1.0 + w[2] * p2.0 + w[3] * p3.0).round() as i32, (w[0] * p0.1 + w[1] * p1.1 + w[2] * p2.1 + w[3] * p3.1).round() as i32)
        })
        .collect()
}

fn degrees(v: V2) -> f64 {
    EdaAngle::from_vector(f64::from(v.x), f64::from(v.y)).0.rem_euclid(360.0)
}

fn subtended(start: f64, end: f64, clockwise: bool) -> f64 {
    let mut angle = end - start;
    if end <= start {
        angle += 360.0;
    }
    if clockwise {
        angle -= 360.0;
    }
    -angle
}

fn follow_arc(d: &mut Draw) {
    let [origin, start] = d.points[..] else { return };
    let (start, end) = (degrees(start - origin), degrees(d.end - origin));
    if !d.locked {
        let mut ccw = end - start;
        if end <= start {
            ccw += 360.0;
        }
        let cw = (ccw - 360.0).abs();
        if ccw.min(cw) >= 90.0 {
            d.locked = true;
        } else {
            d.clockwise = cw < ccw;
        }
    } else if subtended(start, end, d.clockwise).abs() < 90.0 {
        d.locked = false;
    }
}

pub fn moved(s: &mut State, point: [f32; 2], mods: Mods) -> bool {
    let mut snapper = draw(s).map(|d| d.snapper.clone()).unwrap_or_default();
    let snap_mods = if draw(s).is_some_and(|d| draw_dimension::free_height(d)) { Mods { cmd: true, ..mods } } else { mods };
    let kind = draw(s).map_or(GridHelperGrids::Current, |d| d.kind.grid());
    let (cursor, anchor) = grid::best_snap_on(s, world(s, point), snap_mods, &mut snapper, &|_| true, kind);
    let at = editor(s).mirror(s, cursor);
    let is_via = draw(s).is_some_and(|d| d.kind == Kind::Via);
    let via = is_via.then(|| grid::via_snap(s, editor(s).mirror(s, world(s, point)), mods)).flatten();
    let via_size = is_via.then(|| s.engine.as_ref().map(|engine| engine.via_size())).flatten();
    let Some(d) = draw(s) else { return false };
    d.snapper = snapper;
    d.cursor = Some((cursor, anchor));
    if let (Kind::Via, Some(size)) = (d.kind, via_size) {
        d.via_size = size;
    }
    d.end = constrained(d, at, mods);
    if let Some(snapped) = via {
        d.end = snapped;
        d.cursor = Some((snapped, anchor));
    }
    if d.kind == Kind::Arc {
        follow_arc(d);
    }
    if d.kind.dimension() {
        let constrain = d.angle_snap && !mods.cmd;
        draw_dimension::follow(d, at, constrain);
    }
    true
}

pub fn primary(s: &mut State, d: &Drag, tx: &mut Tx) {
    let mods = tx.mods();
    match d.phase {
        Phase::Down => {}
        Phase::Move => {
            moved(s, [d.x, d.y], mods);
        }
        Phase::Up if d.cancelled() => {}
        Phase::Up => {
            moved(s, [d.x, d.y], mods);
            if d.dx.hypot(d.dy) <= DRAG_SLOP {
                place(s, d.clicks >= 2, tx);
            }
        }
    }
}

fn place(s: &mut State, double: bool, tx: &mut Tx) {
    if via_net_card::close(s) {
        return;
    }
    if draw(s).is_some_and(|draw| matches!(draw.kind, Kind::Text | Kind::Barcode | Kind::ReferenceImage)) {
        place_text(s, tx);
    } else if draw(s).is_some_and(|draw| draw.kind == Kind::TextBox && draw.started() && draw.end != draw.points[0]) {
        place_text_box(s, tx);
    } else if draw(s).is_some_and(|draw| draw.kind == Kind::DimLeader && draw.started() && draw.end != draw.points[0]) {
        place_leader(s, tx);
    } else {
        click(s, double);
    }
}

pub fn prime(s: &mut State, point: [f32; 2], tx: &mut Tx) {
    moved(s, point, tx.mods());
    if draw(s).is_some_and(|draw| draw.kind != Kind::ImportGraphics) {
        place(s, false, tx);
    }
}

fn place_text(s: &mut State, tx: &mut Tx) {
    let Some(d) = draw(s) else { return };
    let (at, kind, command) = (d.end, d.kind, d.kind.command());
    let Some(layer) = active_layer_name(s) else { return };
    s.open_symbol_form(command, tx);
    if let Some(form) = s.palette.form.as_mut() {
        form.preset_point("at", [i64::from(at.x), i64::from(at.y)]);
        form.fill("layer", &layer);
    }
    crate::shell::palette::form::check(s);
    tx.focus_when_shown(if kind == Kind::ReferenceImage { "arg-file" } else { "arg-text" }.to_owned(), false);
}

fn place_text_box(s: &mut State, tx: &mut Tx) {
    let Some(d) = draw(s) else { return };
    let (start, end) = (d.points[0], d.end);
    d.reset();
    let Some(layer) = active_layer_name(s) else { return };
    s.open_symbol_form("board.add_text_box", tx);
    if let Some(form) = s.palette.form.as_mut() {
        form.preset_point("start", [i64::from(start.x), i64::from(start.y)]);
        form.preset_point("end", [i64::from(end.x), i64::from(end.y)]);
        form.fill("layer", &layer);
    }
    crate::shell::palette::form::check(s);
    tx.focus_when_shown("arg-text".to_owned(), false);
}

fn place_leader(s: &mut State, tx: &mut Tx) {
    let Some(d) = draw(s) else { return };
    let (start, end) = (d.points[0], d.end);
    d.reset();
    let Some(layer) = s.doc.layer(s.doc.active_layer).map(|l| l.name.clone()) else { return };
    s.open_symbol_form("board.add_dimension_leader", tx);
    if let Some(form) = s.palette.form.as_mut() {
        form.preset_point("start", [i64::from(start.x), i64::from(start.y)]);
        form.preset_point("end", [i64::from(end.x), i64::from(end.y)]);
        form.fill("layer", &layer);
    }
    crate::shell::palette::form::check(s);
    tx.focus_when_shown("arg-text".to_owned(), false);
}

fn on_shape_end(s: &State, at: V2) -> bool {
    let Some((_, board)) = s.engine.as_ref().and_then(|e| e.design().board.as_ref()) else { return false };
    board.drawings.iter().any(|item| matches!(item, Drawing::Shape(shape) if shape.base.start == at || shape.base.end == at))
}

fn click(s: &mut State, double: bool) {
    let grid = s.grid();
    let Some(d) = draw(s) else { return };
    let (kind, end) = (d.kind, d.end);
    let snapped = d.cursor.is_some_and(|(_, anchor)| anchor.is_some());
    if kind == Kind::Via {
        if via_net_card::ask(s, end) {
            return;
        }
        let args = via_args(s, end);
        s.engine_send(Call { command: kind.command().into(), args }, Preview::None, |_| {});
        return;
    }
    if kind == Kind::Point {
        commit(s, json!({ "at": at_json(end) }));
        return;
    }
    if kind == Kind::ImportGraphics {
        draw_import::place(s);
        return;
    }
    if kind.board_table() {
        let units = match units(s) {
            EdaUnits::Mils => "mils",
            _ => "mm",
        };
        commit(s, json!({ "at": at_json(end), "units": units }));
        s.tools.active = None;
        return;
    }
    let Some(&origin) = d.points.first() else {
        d.points.push(end);
        if matches!(kind, Kind::Zone | Kind::RuleArea) {
            super::zone_settings::ask(s);
        }
        return;
    };
    match kind {
        Kind::Text | Kind::Barcode | Kind::ReferenceImage | Kind::Via | Kind::Point | Kind::TextBox | Kind::DimLeader | Kind::Characteristics | Kind::StackupTable | Kind::ImportGraphics => {}
        Kind::Polygon | Kind::Zone | Kind::RuleArea | Kind::ZoneCutout | Kind::ZoneSimilar => {
            if double || end == origin {
                finish_outline(s);
            } else if d.points.last() != Some(&end) {
                d.points.push(end);
            }
        }
        Kind::Line => {
            if end == origin || double {
                d.reset();
                return;
            }
            let closing = snapped && on_shape_end(s, end);
            commit(s, json!({ "start": at_json(origin), "end": at_json(end) }));
            let Some(d) = draw(s) else { return };
            d.segments.push((origin, end));
            if closing {
                d.reset();
            } else {
                d.points = vec![end];
            }
        }
        Kind::Table => {
            let args = draw_table::args(grid, d);
            d.reset();
            if let (Some(args), true) = (args, end != origin) {
                commit(s, args);
            }
        }
        Kind::Rectangle | Kind::Circle => {
            if end == origin {
                d.reset();
                return;
            }
            let args = if kind == Kind::Rectangle { json!({ "start": at_json(origin), "end": at_json(end) }) } else { json!({ "center": at_json(origin), "point": at_json(end) }) };
            d.reset();
            commit(s, args);
        }
        Kind::Bezier => bezier_click(s, double),
        Kind::DimAligned | Kind::DimOrthogonal | Kind::DimCenter | Kind::DimRadial => {
            if d.points.len() == 1 {
                if d.end == origin {
                    return;
                }
                if draw_dimension::two_steps(kind) {
                    d.points.push(d.end);
                    d.height = 0;
                    return;
                }
            }
            let Some(args) = draw_dimension::args(d) else { return };
            d.reset();
            commit(s, args);
        }
        Kind::Arc if d.points.len() == 1 => {
            if end != origin {
                d.points.push(end);
                d.locked = false;
            }
        }
        Kind::Arc => {
            let start = d.points[1];
            if degrees(end - origin) == degrees(start - origin) {
                return;
            }
            let args = json!({ "center": at_json(origin), "start": at_json(start), "end": at_json(end), "clockwise": !d.clockwise });
            d.reset();
            commit(s, args);
        }
    }
}

fn bezier_args(start: V2, c1: V2, c2: V2, end: V2) -> Value {
    json!({ "start": at_json(start), "c1": at_json(c1), "c2": at_json(c2), "end": at_json(end) })
}

fn bezier_click(s: &mut State, double: bool) {
    let Some(d) = draw(s) else { return };
    let cursor = d.end;
    if double {
        let geometry = bezier_geometry(&d.points, cursor).filter(|_| d.points.len() >= 2);
        d.reset();
        if let Some((start, c1, c2, end)) = geometry.filter(|(start, _, _, end)| end != start) {
            commit(s, bezier_args(start, c1, c2, end));
        }
        return;
    }
    if d.points.len() == 2 && cursor == d.points[0] {
        return;
    }
    d.points.push(cursor);
    let [start, c1, end, tangent] = d.points[..] else { return };
    let c2 = end + end - tangent;
    d.points = if end == c2 { vec![end] } else { vec![end, tangent] };
    commit(s, bezier_args(start, c1, c2, end));
}

fn finish_outline(s: &mut State) {
    let Some(d) = draw(s) else { return };
    let corners: Vec<Value> = d.points.iter().map(|&p| at_json(p)).collect();
    let (kind, zone_net, source, settings) = (d.kind, d.net, d.source, d.settings.take());
    d.reset();
    if corners.len() < 3 {
        return;
    }
    let mut args = json!({ "points": corners });
    if let (Some(zone), true) = (source, matches!(kind, Kind::ZoneCutout | Kind::ZoneSimilar)) {
        args["zone"] = json!(zone.to_string());
    }
    if let Some(settings) = settings {
        args["settings"] = settings;
    }
    if kind == Kind::Zone {
        s.tools.zone_net = zone_net;
    }
    commit_then(s, args, move |s| {
        if matches!(kind, Kind::ZoneCutout | Kind::ZoneSimilar) {
            s.tools.active = None;
            let added = std::mem::take(&mut s.last_added).into_iter().collect();
            s.set_selection(added);
        }
    });
}

fn at_json(p: V2) -> Value {
    json!([p.x, p.y])
}

pub(super) fn via_args(s: &mut State, at: V2) -> Value {
    let mut args = json!({ "at": at_json(at) });
    if let Some(engine) = s.engine.as_mut() {
        args["allow_drc_violations"] = json!(engine.route_allows_drc_violations());
    }
    if let Some((diameter, drill)) = s.engine.as_ref().and_then(|e| e.chosen_via_size()) {
        args["diameter"] = json!(diameter);
        args["drill"] = json!(drill);
    }
    args
}

fn step_via_size(s: &mut State, forward: bool) {
    super::route::run_pending_move(s);
    let Some(engine) = s.engine.as_mut() else { return };
    let choice = if forward { "via_size_next" } else { "via_size_prev" };
    match engine.route_step("route.set_sizes", &json!({ "choice": choice })) {
        Ok(step) => {
            if let Some(note) = step.note {
                s.toast("Via size".to_owned(), note, false);
            }
        }
        Err(error) => {
            let words = s.command_error_words("route.set_sizes", &error);
            s.toast("Not done".to_owned(), words, false);
        }
    }
}

fn commit(s: &mut State, args: Value) {
    commit_then(s, args, |_| {});
}

fn commit_then(s: &mut State, mut args: Value, then: impl FnOnce(&mut State) + 'static) {
    let Some(Active::Draw(d)) = &s.tools.active else { return };
    let Some((name, width)) = layer(s, d) else { return };
    let kind = d.kind;
    let overridden = d.width.is_some_and(|(id, _)| id == s.doc.active_layer) && !matches!(kind, Kind::Zone | Kind::RuleArea | Kind::ZoneCutout | Kind::ZoneSimilar) && !kind.dimension();
    if !matches!(kind, Kind::ZoneCutout | Kind::ZoneSimilar) {
        args["layer"] = json!(name);
    }
    if s.ui.view == View::Footprint {
        args["document"] = json!(s.footprint_editor.open);
    }
    if overridden {
        args["width"] = json!(width);
    }
    s.engine_send(Call { command: kind.command().into(), args }, Preview::None, move |s| {
        if matches!(kind, Kind::Table | Kind::Characteristics | Kind::StackupTable | Kind::Barcode | Kind::ReferenceImage) {
            let added = std::mem::take(&mut s.last_added).into_iter().collect();
            s.set_selection(added);
        }
        then(s);
    });
}

pub fn cancel(s: &mut State) {
    match draw(s) {
        Some(d) if d.started() => d.reset(),
        _ => s.tools.active = None,
    }
}

fn delete_last_point(s: &mut State) {
    let Some(d) = draw(s) else { return };
    if !d.started() {
        return;
    }
    match d.kind {
        Kind::Line if d.segments.last().is_some() => {
            let (origin, end) = d.segments.pop().expect("a segment was just seen");
            d.points = vec![origin];
            d.end = end;
            s.history(false);
        }
        Kind::Arc if d.points.len() > 1 => {
            d.points.pop();
            d.locked = false;
        }
        Kind::Bezier if d.points.len() > 1 => {
            d.points.pop();
        }
        Kind::Polygon | Kind::Zone | Kind::RuleArea | Kind::ZoneCutout | Kind::ZoneSimilar if d.points.len() > 1 => {
            d.points.pop();
        }
        _ => d.reset(),
    }
}

pub fn action(s: &mut State, a: Action) -> bool {
    let kind = match a {
        Action::DrawLine => Kind::Line,
        Action::DrawRectangle => Kind::Rectangle,
        Action::DrawCircle => Kind::Circle,
        Action::DrawArc => Kind::Arc,
        Action::DrawBezier => Kind::Bezier,
        Action::DrawAlignedDimension => Kind::DimAligned,
        Action::DrawOrthogonalDimension => Kind::DimOrthogonal,
        Action::DrawCenterDimension => Kind::DimCenter,
        Action::DrawRadialDimension => Kind::DimRadial,
        Action::DrawLeader => Kind::DimLeader,
        Action::DrawVia => Kind::Via,
        Action::DrawPoint => Kind::Point,
        Action::DrawTable => Kind::Table,
        Action::DrawCharacteristics => Kind::Characteristics,
        Action::DrawStackupTable => Kind::StackupTable,
        Action::DrawPolygon => Kind::Polygon,
        Action::DrawZone => Kind::Zone,
        Action::DrawRuleArea => Kind::RuleArea,
        Action::DrawZoneCutout => Kind::ZoneCutout,
        Action::DrawSimilarZone => Kind::ZoneSimilar,
        Action::DrawText => Kind::Text,
        Action::DrawBarcode => Kind::Barcode,
        Action::DrawReferenceImage => Kind::ReferenceImage,
        Action::DrawTextBox => Kind::TextBox,
        Action::ImportGraphics => return (s.ui.view == View::Board || s.ui.view == View::Footprint) && draw_import::open_dialog(s),
        _ => return tool_action(s, a),
    };
    if kind == Kind::ReferenceImage && s.ui.view == View::Board && s.engine.is_some() {
        open_image_form(s);
        return true;
    }
    start(s, kind);
    true
}

fn open_image_form(s: &mut State) {
    let Some(layer) = s.doc.layer(s.doc.active_layer).map(|l| l.name.clone()) else { return };
    s.tools.active = None;
    s.ui.palette_open = true;
    crate::shell::palette::open_form(s, "board.add_reference_image");
    if let Some(form) = s.palette.form.as_mut() {
        form.fill("layer", &layer);
    }
    crate::shell::palette::form::check(s);
}

fn tool_action(s: &mut State, a: Action) -> bool {
    let Some(d) = draw(s) else { return false };
    let (started, arc) = (d.started(), d.kind == Kind::Arc);
    match a {
        Action::RouteViaSizeNext | Action::RouteViaSizePrev if d.kind == Kind::Via => step_via_size(s, a == Action::RouteViaSizeNext),
        Action::RouteViaSizeNext | Action::RouteViaSizePrev => return false,
        Action::RouteCustomSize if d.kind == Kind::Via => {
            super::size_card::open(s);
            return true;
        }
        Action::DrawDeleteLastPoint | Action::RouteUndoSegment => delete_last_point(s),
        Action::DrawCloseOutline if d.can_close_outline() => {
            if started {
                finish_outline(s);
            }
        }
        Action::DrawCloseOutline => {}
        Action::DrawDimensionArrows => {
            if matches!(d.kind, Kind::DimAligned | Kind::DimOrthogonal | Kind::DimRadial) {
                d.inward = !d.inward;
            }
        }
        Action::Undo if started => d.reset(),
        Action::DrawArcPosture | Action::RouteSwitchPosture if arc => {
            d.clockwise = !d.clockwise;
            d.locked = true;
        }
        Action::DrawArcPosture | Action::RouteSwitchPosture => {}
        Action::DrawWidthUp | Action::DrawWidthDown if d.kind.fixed_width() => {}
        Action::DrawWidthUp | Action::DrawWidthDown => {
            let id = s.doc.active_layer;
            if let Some(Active::Draw(d)) = &s.tools.active
                && let Some((_, width)) = layer(s, d)
            {
                let next = if a == Action::DrawWidthUp { width + WIDTH_STEP } else { width - WIDTH_STEP };
                if next > 0 && (a == Action::DrawWidthUp || width > WIDTH_STEP) {
                    if let Some(d) = draw(s) {
                        d.width = Some((id, next));
                    }
                }
            }
        }
        _ => return false,
    }
    true
}

pub fn status(s: &State, d: &Draw) -> String {
    let name = s.keymap.binding(d.kind.action()).name.clone();
    let Some((_, width)) = self::layer(s, d) else { return name };
    let width = dimension_label("", f64::from(width), units(s), true);
    let next = match (d.kind, d.points.len()) {
        (_, 0) => d.kind.first(),
        (Kind::Polygon | Kind::Zone | Kind::RuleArea | Kind::ZoneCutout | Kind::ZoneSimilar, _) => "click the next corner · double-click closes",
        (Kind::Line, _) => "click the next point · Esc ends",
        (Kind::Rectangle | Kind::TextBox | Kind::Table, _) => "click the opposite corner",
        (Kind::Circle, _) => "click a point on the circle",
        (Kind::Arc, 1) => "click the start",
        (Kind::Arc, _) => "click the end · / flips",
        (Kind::DimAligned | Kind::DimOrthogonal, 1) => "click the second point to measure",
        (Kind::DimAligned | Kind::DimOrthogonal, _) => "click to set the height",
        (Kind::DimCenter, _) => "click the end of an arm",
        (Kind::DimRadial, _) => "click a point on the circle",
        (Kind::DimLeader, _) => "click the end of the line · a form takes the text",
        (Kind::Bezier, 1) => "click the first control point",
        (Kind::Bezier, 2) => "click the end",
        (Kind::Bezier, _) => "click the second control point · double-click ends",
        (Kind::Text | Kind::Barcode | Kind::ReferenceImage | Kind::Via | Kind::Point | Kind::Characteristics | Kind::StackupTable | Kind::ImportGraphics, _) => d.kind.first(),
    };
    if d.kind == Kind::Zone {
        let net = d.net.and_then(|code| s.doc.nets.iter().find(|n| n.code == code)).map_or("no net".to_owned(), |n| n.label());
        return format!("{name} · {net} · {next}");
    }
    if matches!(d.kind, Kind::RuleArea | Kind::ZoneCutout | Kind::ZoneSimilar | Kind::Text | Kind::Barcode | Kind::ReferenceImage | Kind::Via | Kind::Point | Kind::Table | Kind::TextBox | Kind::Characteristics | Kind::StackupTable | Kind::ImportGraphics) {
        return format!("{name} · {next}");
    }
    let snap = match (d.angle_snap && matches!(d.kind, Kind::Line | Kind::Arc), d.ortho && d.kind == Kind::Line) {
        (true, true) => " · constrained to H, V",
        (true, false) => " · constrained to H, V, 45",
        _ => "",
    };
    format!("{name} · {width}{snap} · {next}")
}

pub(super) fn halo_stroke(shape: Shape, points: Vec<[f32; 2]>, closed: bool, width: f32, ink: rune::Color, halo: rune::Color) -> Shape {
    shape.stroke_with(points.clone(), closed, width + 4.0, LineCap::Round, halo).stroke_with(points, closed, width, LineCap::Round, ink)
}

pub(super) fn circle(center: [f32; 2], radius: f32) -> Vec<[f32; 2]> {
    let n = (radius.sqrt() * 8.0).clamp(32.0, 256.0) as usize;
    (0..n)
        .map(|k| {
            let a = k as f32 / n as f32 * std::f32::consts::TAU;
            [center[0] + radius * a.cos(), center[1] + radius * a.sin()]
        })
        .collect()
}

fn arc_points(origin: V2, start: V2, end: V2, clockwise: bool) -> Option<Vec<V2>> {
    let (arc_start, arc_end) = arc_geometry(origin, start, end, clockwise).ok()?;
    let mut shape = BoardShape::new(ShapeType::Arc);
    (shape.base.arc_center, shape.base.start, shape.base.end) = (origin, arc_start, arc_end);
    let sweep = shape.base.arc_angle().0;
    let steps = 96;
    Some((0..=steps).map(|k| rotate_point_about(arc_start, origin, EdaAngle(-sweep * f64::from(k) / f64::from(steps)))).collect())
}

pub fn overlay(s: &State, d: &Draw) -> Vec<El> {
    let mut out = shapes(s, d);
    if let Some(&origin) = d.points.first().filter(|_| !matches!(d.kind, Kind::Via | Kind::Point | Kind::Table | Kind::ImportGraphics) && !d.kind.board_table()) {
        out.push(super::draw_marks::start_mark(s, screen(s, editor(s).mirror(s, origin))));
    }
    out
}

fn shapes(s: &State, d: &Draw) -> Vec<El> {
    let c = &s.theme.c;
    let mut out = Vec::new();
    out.extend(grid::guides(s, &d.snapper));
    if let Some((_, Some(anchor))) = d.cursor {
        out.push(grid::marker(s, anchor));
    }
    if d.kind == Kind::Via {
        return draw_marks::via(s, d, out);
    }
    if d.kind == Kind::Point {
        return draw_marks::point(s, d, out);
    }
    if d.kind.board_table() {
        return draw_table::board_overlay(s, d, out);
    }
    if d.kind == Kind::ImportGraphics {
        return draw_import::overlay(s, d, out);
    }
    if s.palette.form.as_ref().is_some_and(|form| form.creating.is_some()) {
        return out;
    }
    let Some(&origin) = d.points.first() else { return out };
    let scale = super::canvas(s).points_per_nm as f32;
    let to_screen = |p: V2| screen(s, editor(s).mirror(s, p));
    let view = |p: V2| editor(s).mirror(s, p);
    let halo = rune::Color { a: 0.7, ..c.ground };
    let Some((_, width)) = layer(s, d) else { return out };
    let ink = rune::Color { a: 0.8, ..s.layer_color(ink_layer(s, d)) };
    let stroke = (width as f32 * scale).max(1.0);
    let guide = rune::Color { a: 0.6, ..c.accent };
    let end = d.end;
    if d.kind.dimension() {
        return draw_dimension::overlay(s, d, out);
    }
    if d.kind == Kind::Table {
        return draw_table::overlay(s, d, out);
    }
    let mut shape = Shape::new();
    if d.kind.outline() {
        let chain: Vec<[f32; 2]> = d.points.iter().copied().chain([end]).map(to_screen).collect();
        if chain.len() >= 3 {
            shape = shape.fill(chain.clone(), rune::Color { a: 0.2, ..ink });
        }
        let first = chain[0];
        let last = chain[chain.len() - 1];
        shape = shape.line(last, first, 1.0, LineCap::Butt, guide);
        shape = halo_stroke(shape, chain, false, stroke.max(2.0), ink, halo);
        out.push(canvas(shape).key("draw").pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)));
        return out;
    }
    let strings: Vec<String>;
    let vector = end - origin;
    let (dx, dy) = (f64::from(vector.x), f64::from(vector.y));
    match d.kind {
        Kind::Line => {
            shape = halo_stroke(shape, vec![to_screen(origin), to_screen(end)], false, stroke, ink, halo);
            let angle = -dy.atan2(dx).to_degrees();
            strings = vec![dimension_label("l", dx.hypot(dy), units(s), true), dimension_label(ANGLE, angle, EdaUnits::Degrees, true)];
        }
        Kind::Rectangle | Kind::TextBox => {
            let corners = [origin, V2::new(end.x, origin.y), end, V2::new(origin.x, end.y)].map(to_screen).to_vec();
            shape = halo_stroke(shape, corners, true, stroke, ink, halo);
            strings = vec![dimension_label("x", dx.abs(), units(s), true), dimension_label("y", dy.abs(), units(s), true)];
        }
        Kind::Circle => {
            let radius = (dx.hypot(dy) as f32) * scale;
            shape = halo_stroke(shape, circle(to_screen(origin), radius), true, stroke, ink, halo);
            shape = shape.line(to_screen(origin), to_screen(end), 1.0, LineCap::Butt, guide);
            strings = vec![dimension_label("r", dx.hypot(dy), units(s), true)];
        }
        Kind::Polygon | Kind::Zone | Kind::RuleArea | Kind::ZoneCutout | Kind::ZoneSimilar | Kind::Text | Kind::Barcode | Kind::ReferenceImage | Kind::Via | Kind::Point | Kind::Table | Kind::Characteristics | Kind::StackupTable | Kind::ImportGraphics | Kind::DimAligned | Kind::DimOrthogonal | Kind::DimCenter | Kind::DimRadial | Kind::DimLeader => return out,
        Kind::Bezier => {
            let Some((start, c1, c2, finish)) = bezier_geometry(&d.points, end) else { return out };
            let handle = rune::Color { a: 0.95, ..c.accent };
            shape = shape.line(to_screen(start), to_screen(c1), 1.5, LineCap::Round, handle);
            if d.points.len() == 3 {
                shape = shape.line(to_screen(end), to_screen(c2), 1.5, LineCap::Round, handle);
            }
            if d.points.len() >= 2 {
                let curve = bezier_polyline(start, c1, c2, finish).into_iter().map(to_screen).collect::<Vec<_>>();
                shape = halo_stroke(shape, curve, false, stroke, ink, halo);
            }
            out.push(canvas(shape).key("draw").pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)));
            return out;
        }
        Kind::Arc => {
            let first = d.points.get(1).copied();
            shape = shape.line(to_screen(origin), to_screen(first.unwrap_or(end)), 1.0, LineCap::Butt, guide);
            let Some(start) = first else {
                let radius = dx.hypot(dy);
                shape = shape.stroke_with(circle(to_screen(origin), radius as f32 * scale), true, 1.0, LineCap::Butt, guide);
                let first_angle = (-degrees(vector)).rem_euclid(360.0);
                let strings = vec![dimension_label("r", radius, units(s), true), dimension_label(ANGLE, first_angle, EdaUnits::Degrees, true)];
                out.push(canvas(shape).key("draw").pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)));
                out.push(readout(s, strings, view(origin), view(end), to_screen(end)));
                return out;
            };
            let radius = f64::from((start - origin).euclidean_norm());
            let reach = if dx == 0.0 && dy == 0.0 { 1.0 } else { radius / dx.hypot(dy) };
            let ray = origin + V2::new((dx * reach) as i32, (dy * reach) as i32);
            shape = shape.line(to_screen(origin), to_screen(ray), 1.0, LineCap::Butt, guide);
            if let Some(points) = arc_points(origin, start, end, d.clockwise) {
                shape = halo_stroke(shape, points.into_iter().map(to_screen).collect::<Vec<_>>(), false, stroke, ink, halo);
            }
            let (start_angle, end_angle) = (degrees(start - origin), degrees(end - origin));
            let sweep = subtended(start_angle, end_angle, d.clockwise);
            let first_angle = -(start_angle - if d.clockwise { 360.0 } else { 0.0 });
            let last_angle = (first_angle + sweep + 180.0).rem_euclid(360.0) - 180.0;
            strings = vec![dimension_label("sweep", sweep, EdaUnits::Degrees, true), dimension_label(ANGLE, last_angle, EdaUnits::Degrees, true)];
        }
    }
    out.push(canvas(shape).key("draw").pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)));
    if vector != V2::ZERO {
        out.push(readout(s, strings, view(origin), view(end), to_screen(end)));
    }
    out
}

pub fn via_track_scene(s: &mut State) {
    start(s, Kind::Via);
    let track = s.engine.as_ref().and_then(|engine| {
        engine.design().board.as_ref().and_then(|(_, board)| {
            board.tracks.iter().find_map(|track| match track {
                kelvin_engine::pcb::track::BoardTrack::Track(track) if track.mid.is_none() && (track.end - track.start).euclidean_norm() > 6_000_000 => Some((track.start, track.end, track.width)),
                _ => None,
            })
        })
    });
    let Some((a, b, width)) = track else { return };
    let (middle, along) = (V2::new((a.x + b.x) / 2, (a.y + b.y) / 2), (b - a).euclidean_norm().max(1) as f64);
    let aside = V2::new((-(b.y - a.y) as f64 / along * f64::from(width) / 4.0) as i32, ((b.x - a.x) as f64 / along * f64::from(width) / 4.0) as i32);
    let point = screen(s, editor(s).mirror(s, middle + aside));
    moved(s, point, Mods::default());
}

pub fn scene(s: &mut State, kind: Kind, state: &str) {
    if s.ui.view != View::Footprint {
        s.ui.view = View::Board;
    }
    let scene_layer = if matches!(kind, Kind::Zone | Kind::RuleArea) { "top_layer" } else { "F.Silkscreen" };
    if let Some(row) = s.doc.layers.iter().find(|l| l.name == scene_layer) {
        s.doc.active_layer = row.id;
    }
    let mut d = Draw::new(kind);
    if kind == Kind::Zone {
        d.net = super::zone_settings::start_net(s);
    }
    if matches!(kind, Kind::ZoneCutout | Kind::ZoneSimilar) {
        d.source = s.engine.as_ref().and_then(|engine| engine.design().board.as_ref()).and_then(|(_, board)| board.zones.first().map(|zone| zone.uuid));
        s.set_selection(d.source.into_iter().collect());
    }
    let centre = s.canvases[s.ui.view.canvas()].center;
    let unit = if s.ui.view == View::Footprint { 2e5 } else { 1e6 };
    let at = |x: f64, y: f64| V2::new((centre[0] + x * unit) as i32, (centre[1] + y * unit) as i32);
    match (state, kind) {
        ("idle", _) => {}
        ("settings", _) => d.points = vec![at(-14.0, -6.0)],
        ("arc-radius", _) => {
            d.points = vec![at(0.0, 0.0)];
            d.end = at(9.0, -6.0);
        }
        (_, Kind::Line) if state == "snap-line" => {
            d.points = vec![world(s, [500.0, 420.0])];
            d.end = world(s, [820.0, 420.0]);
            d.cursor = Some((d.end, None));
            d.snapper.lines.set_snap_line_origin(d.points[0]);
            d.snapper.lines.set_snap_line_end(Some(d.end));
        }
        (_, Kind::Line) if state == "commit" => {
            d.points = vec![at(-12.0, 6.0)];
            d.end = at(10.0, -4.0);
        }
        (_, Kind::Line) => {
            d.points = vec![at(10.0, 8.0)];
            d.segments = vec![(at(-12.0, 6.0), at(-2.0, -4.0)), (at(-2.0, -4.0), at(10.0, 8.0))];
            d.end = at(18.0, -2.0);
        }
        (_, Kind::Rectangle | Kind::TextBox | Kind::Table) => {
            d.points = vec![at(-12.0, -8.0)];
            d.end = at(12.0, 8.0);
        }
        (_, Kind::Circle) => {
            d.points = vec![at(0.0, 0.0)];
            d.end = at(10.0, 6.0);
        }
        (_, Kind::Polygon | Kind::Zone | Kind::RuleArea | Kind::ZoneCutout | Kind::ZoneSimilar) => {
            d.points = vec![at(-14.0, -6.0), at(-2.0, -10.0), at(12.0, -4.0), at(14.0, 8.0)];
            d.end = at(-6.0, 10.0);
        }
        (_, Kind::Text | Kind::Barcode | Kind::ReferenceImage | Kind::ImportGraphics) => {}
        (_, Kind::Characteristics | Kind::StackupTable) => {
            d.end = at(-20.0, -12.0);
            d.cursor = Some((d.end, None));
        }
        (_, Kind::Via | Kind::Point) => {
            d.cursor = Some((at(8.0, -3.0), None));
            d.end = at(8.0, -3.0);
        }
        (_, Kind::DimAligned | Kind::DimOrthogonal) => {
            d.points = vec![at(-14.0, 2.0), at(10.0, -6.0)];
            d.height = 0;
            let cursor = at(6.0, 10.0);
            draw_dimension::follow(&mut d, cursor, false);
            d.end = cursor;
        }
        (_, Kind::DimCenter | Kind::DimRadial | Kind::DimLeader) => {
            d.points = vec![at(-4.0, 0.0)];
            let cursor = at(9.0, -4.0);
            draw_dimension::follow(&mut d, cursor, false);
        }
        (_, Kind::Bezier) if state == "control" => {
            d.points = vec![at(-14.0, 5.0)];
            d.end = at(-6.0, -9.0);
        }
        (_, Kind::Bezier) => {
            d.points = vec![at(-14.0, 5.0), at(-6.0, -9.0), at(10.0, 4.0)];
            d.end = at(16.0, 12.0);
        }
        (_, Kind::Arc) => {
            d.points = vec![at(0.0, 0.0), at(10.0, 0.0)];
            d.end = at(-6.0, -8.0);
            d.clockwise = false;
        }
    }
    s.tools.active = Some(Active::Draw(d));
    if state == "settings" {
        super::zone_settings::ask(s);
    }
    if state == "commit" && kind == Kind::Barcode {
        draw(s).expect("the tool was just set").end = at(0.0, 0.0);
        let mut tx = Tx::default();
        place_text(s, &mut tx);
        if let Some(form) = s.palette.form.as_mut() {
            form.fill("text", "KELVIN");
        }
        crate::shell::palette::form::apply(s);
    } else if state == "commit" && kind == Kind::TextBox {
        place_text_box(s, &mut Tx::default());
    } else if state == "commit" {
        if kind.outline() {
            finish_outline(s);
        } else {
            click(s, false);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shell::palette::form;

    #[test]
    fn the_line_mode_actions_set_free_45_and_90_and_a_line_in_progress_follows_the_new_mode() {
        let path = std::path::Path::new("D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro");
        if !path.is_file() {
            return crate::test_skip::skipped();
        }
        let mut s = State::blank();
        s.install(crate::shell::open::open(path, s.look(), None).unwrap());
        s.ui.view = View::Board;
        let mode = |s: &State| s.ui.pcbnew.editing_pcb_angle_snap_mode;
        s.run(Action::BoardLineMode90);
        assert_eq!(mode(&s), 2);
        start(&mut s, Kind::Line);
        draw(&mut s).unwrap().points = vec![V2::new(0, 0)];
        let at = V2::new(1000, 300);
        assert_eq!(constrained(draw(&mut s).unwrap(), at, Mods::default()), V2::new(1000, 0), "90 keeps the longer axis");
        assert_eq!(constrained(draw(&mut s).unwrap(), V2::new(300, 1000), Mods::default()), V2::new(0, 1000));
        s.run(Action::BoardLineMode45);
        assert_eq!(mode(&s), 1);
        assert_eq!(constrained(draw(&mut s).unwrap(), V2::new(1000, 900), Mods::default()), V2::new(1000, 1000), "45 allows the diagonal while the line is drawn");
        s.run(Action::BoardLineModeFree);
        assert_eq!(constrained(draw(&mut s).unwrap(), at, Mods::default()), at);
        assert_eq!([Action::BoardLineModeFree, Action::BoardLineMode45, Action::BoardLineMode90].map(|a| s.board_display_checked(a)), [Some(true), Some(false), Some(false)]);
        let next: Vec<i32> = (0..4).map(|_| {
            s.run(Action::BoardLineModeNext);
            mode(&s)
        }).collect();
        assert_eq!(next, [1, 2, 0, 1], "next goes free, 45, 90 and round");
        s.ui.view = View::Footprint;
        assert_eq!(s.ui.footprint_editor.editing_fp_angle_snap_mode, 1, "the footprint editor has its own setting");
        s.run(Action::BoardLineMode90);
        assert_eq!((mode(&s), s.ui.footprint_editor.editing_fp_angle_snap_mode), (1, 2));
    }

    fn board_state() -> Option<State> {
        let path = std::path::Path::new("D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro");
        if !path.is_file() {
            return None;
        }
        let mut s = State::blank();
        s.install(crate::shell::open::open(path, s.look(), None).unwrap());
        s.ui.view = View::Board;
        s.doc.active_layer = s.doc.layers.iter().find(|row| row.name == "F.Silkscreen").unwrap().id;
        Some(s)
    }

    fn drawings(s: &State) -> usize {
        s.engine.as_ref().unwrap().design().pcb().drawings.len()
    }

    #[test]
    fn the_hotkey_of_a_drawing_tool_places_its_first_point_at_the_pointer_unless_the_first_hotkey_only_selects_the_tool() {
        let Some(mut s) = board_state() else { return crate::test_skip::skipped() };
        s.keymap = crate::shell::keymap::Keymap::new(crate::shell::keymap::Preset::KiCad);
        s.ui.pointer = Some([700.0, 400.0]);
        let key = rune::KeyEvent { key: rune::Key::Text("L".to_owned()), mods: rune::Mods { shift: true, ..crate::shell::test_keys::primary() } };
        assert!(crate::shell::on_key(&mut s, &key, &mut Tx::default()));
        assert_eq!(draw(&mut s).expect("the line tool is active").points.len(), 1, "the hotkey with the pointer on the canvas sets the first point");
        s.tools.active = None;
        s.ui.common.input_immediate_actions = false;
        assert!(crate::shell::on_key(&mut s, &key, &mut Tx::default()));
        assert!(draw(&mut s).expect("the line tool is active").points.is_empty(), "with the first hotkey selecting the tool, the first point waits for a click");
    }

    fn click_at(s: &mut State, x: i32, y: i32) {
        draw(s).unwrap().end = V2::new(x * 1_000_000, y * 1_000_000);
        click(s, false);
    }

    #[test]
    fn the_width_keys_change_the_width_of_the_shapes_by_a_step_and_stop_above_the_step() {
        let Some(mut s) = board_state() else { return crate::test_skip::skipped() };
        start(&mut s, Kind::Line);
        let width = |s: &mut State| {
            let d = match s.tools.active.take() {
                Some(Active::Draw(d)) => d,
                _ => unreachable!("the line tool is active"),
            };
            let width = layer(s, &d).unwrap().1;
            s.tools.active = Some(Active::Draw(d));
            width
        };
        let base = width(&mut s);
        s.run(Action::DrawWidthUp);
        assert_eq!(width(&mut s), base + WIDTH_STEP);
        s.run(Action::DrawWidthDown);
        s.run(Action::DrawWidthDown);
        assert_eq!(width(&mut s), (base - WIDTH_STEP).max(base.min(WIDTH_STEP)));
        for _ in 0..20 {
            s.run(Action::DrawWidthDown);
        }
        assert!(width(&mut s) > 0 && width(&mut s) <= WIDTH_STEP, "the width never goes to zero or below");
    }

    #[test]
    fn the_arc_posture_key_flips_the_direction_and_locks_it_and_the_last_point_comes_back_with_backspace() {
        let Some(mut s) = board_state() else { return crate::test_skip::skipped() };
        start(&mut s, Kind::Arc);
        assert!(!draw(&mut s).unwrap().clockwise);
        click_at(&mut s, 100, 80);
        click_at(&mut s, 110, 80);
        s.run(Action::DrawArcPosture);
        let d = draw(&mut s).unwrap();
        assert_eq!((d.clockwise, d.locked), (true, true));
        s.run(Action::DrawDeleteLastPoint);
        let d = draw(&mut s).unwrap();
        assert_eq!((d.points.len(), d.locked), (1, false), "the arc goes back one point and the posture is free again");
        s.run(Action::DrawArcPosture);
        assert!(!draw(&mut s).unwrap().clockwise);
    }

    #[test]
    fn a_line_in_progress_ends_on_the_layer_that_became_active_after_its_first_point() {
        let Some(mut s) = board_state() else { return crate::test_skip::skipped() };
        let layer_of = |s: &State, name: &str| s.doc.layers.iter().find(|row| row.name == name).unwrap().id;
        let (first, second) = (layer_of(&s, "F.Silkscreen"), layer_of(&s, "F.Fab"));
        let before = drawings(&s);
        start(&mut s, Kind::Line);
        click_at(&mut s, 100, 80);
        s.doc.active_layer = second;
        s.layer_changed();
        click_at(&mut s, 110, 80);
        assert_eq!(drawings(&s), before + 1, "the second point commits one segment");
        let found: Vec<PcbLayerId> = s.engine.as_ref().unwrap().design().pcb().drawings.iter().rev().filter_map(|item| if let Drawing::Shape(shape) = item { Some(shape.layer) } else { None }).take(1).collect();
        assert_eq!(found, vec![PcbLayerId(i32::from(second.0))], "the segment is on the layer chosen after the first point");
        assert_ne!(first, second);
    }

    #[test]
    fn delete_last_point_takes_a_line_back_one_segment_and_undoes_its_commit() {
        let Some(mut s) = board_state() else { return crate::test_skip::skipped() };
        let before = drawings(&s);
        start(&mut s, Kind::Line);
        click_at(&mut s, 100, 80);
        click_at(&mut s, 110, 80);
        click_at(&mut s, 110, 90);
        assert_eq!(drawings(&s), before + 2);
        s.run(Action::DrawDeleteLastPoint);
        assert_eq!(drawings(&s), before + 1);
        assert_eq!(draw(&mut s).unwrap().points, vec![V2::new(110_000_000, 80_000_000)], "the chain continues from the start of the removed segment");
        s.run(Action::DrawDeleteLastPoint);
        assert_eq!(drawings(&s), before);
    }

    #[test]
    fn a_zone_asks_for_its_properties_at_the_first_corner_and_commits_them_with_the_outline_in_one_step() {
        let path = std::path::Path::new("D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro");
        if !path.is_file() {
            return crate::test_skip::skipped();
        }
        let mut s = State::blank();
        s.install(crate::shell::open::open(path, s.look(), None).unwrap());
        s.ui.view = View::Board;
        s.doc.active_layer = s.doc.layers.iter().find(|row| row.name == "top_layer").unwrap().id;
        let zones = |s: &State| s.engine.as_ref().unwrap().design().pcb().zones.len();
        let before = zones(&s);
        start(&mut s, Kind::Zone);
        let corner = |s: &mut State, x: i32, y: i32| {
            draw(s).unwrap().end = V2::new(x * 1_000_000, y * 1_000_000);
            click(s, false);
        };
        corner(&mut s, 100, 80);
        let form = s.palette.form.as_mut().expect("the first corner opens the zone dialog");
        assert_eq!((form.dialog.map(|d| d.title), form.creating.is_some()), (Some("Copper Zone Properties"), true));
        form.fill("name", "Shield");
        form.choose("fill_mode", "hatched");
        form::check(&mut s);
        form::apply(&mut s);
        assert!(s.palette.form.is_none(), "OK closes the dialog");
        assert_eq!(zones(&s), before, "nothing is drawn before the outline closes");
        corner(&mut s, 120, 80);
        corner(&mut s, 120, 100);
        corner(&mut s, 100, 100);
        click(&mut s, true);
        assert_eq!(zones(&s), before + 1);
        let zone = s.engine.as_ref().unwrap().design().pcb().zones.last().unwrap().clone();
        assert_eq!((zone.name.as_str(), zone.fill_mode), ("Shield", kelvin_engine::pcb::zone::ZoneFillMode::HatchPattern));
        s.engine.as_mut().unwrap().undo().unwrap();
        assert_eq!(zones(&s), before, "the zone and its settings are one undo step");
    }

    #[test]
    fn closing_the_zone_dialog_drops_the_first_corner() {
        let path = std::path::Path::new("D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro");
        if !path.is_file() {
            return crate::test_skip::skipped();
        }
        let mut s = State::blank();
        s.install(crate::shell::open::open(path, s.look(), None).unwrap());
        s.ui.view = View::Board;
        start(&mut s, Kind::RuleArea);
        draw(&mut s).unwrap().end = V2::new(100_000_000, 80_000_000);
        click(&mut s, false);
        assert_eq!(s.palette.form.as_ref().and_then(|f| f.dialog).map(|d| d.title), Some("Rule Area Properties"));
        form::close(&mut s);
        let d = draw(&mut s).expect("the tool stays active");
        assert!(!d.started(), "the cancelled dialog leaves no corner");
    }

    #[test]
    fn the_footprint_editor_draws_a_rule_area_into_the_open_footprint_without_asking_for_properties() {
        let Some(mut s) = board_state() else { return crate::test_skip::skipped() };
        s.show_footprint_editor();
        s.open_library_footprint("footprints:TO-92".into(), true);
        s.canvases[crate::shell::FOOTPRINT].set_viewport([1200.0, 800.0]);
        let document = s.footprint_editor.open.clone().expect("a footprint is open");
        let zones = |s: &State| {
            let engine = s.engine.as_ref().unwrap();
            let doc = engine.design().document(&document).unwrap();
            engine.design().footprint(doc).zones.iter().filter(|zone| zone.is_rule_area).count()
        };
        let before = zones(&s);
        s.run(Action::DrawRuleArea);
        assert!(matches!(s.tools.active, Some(Active::Draw(_))), "the tool starts in the footprint editor");
        for (x, y) in [(-4, -4), (4, -4), (4, 4)] {
            draw(&mut s).unwrap().end = V2::new(x * 1_000_000, y * 1_000_000);
            click(&mut s, false);
        }
        assert!(s.palette.form.is_none(), "no properties dialog opens in the footprint editor");
        draw(&mut s).unwrap().end = V2::new(4_000_000, 4_000_000);
        click(&mut s, true);
        assert_eq!(zones(&s), before + 1, "the rule area is in the footprint");
    }

    #[test]
    fn an_arc_keeps_its_posture_until_it_is_ninety_degrees_wide() {
        let mut d = Draw::new(Kind::Arc);
        d.points = vec![V2::new(0, 0), V2::new(1000, 0)];
        d.end = V2::new(0, -1000);
        follow_arc(&mut d);
        assert!(!d.clockwise && d.locked, "ninety degrees or more locks the posture that is set");
        d.locked = false;
        d.end = V2::new(1000, -300);
        follow_arc(&mut d);
        assert!(!d.locked);
    }

    #[test]
    fn a_bezier_takes_the_start_the_first_control_point_the_end_and_the_mirrored_second_control_point() {
        let points = [V2::new(0, 0), V2::new(100, 200), V2::new(1000, 0)];
        assert_eq!(bezier_geometry(&points[..1], V2::new(50, 50)), Some((points[0], V2::new(50, 50), V2::new(50, 50), V2::new(50, 50))));
        assert_eq!(bezier_geometry(&points[..2], V2::new(900, 10)), Some((points[0], points[1], V2::new(900, 10), V2::new(900, 10))));
        assert_eq!(bezier_geometry(&points, V2::new(1200, 100)), Some((points[0], points[1], points[2], V2::new(800, -100))));
        let curve = bezier_polyline(points[0], points[1], V2::new(800, -100), points[2]);
        assert_eq!((curve.first(), curve.last()), (Some(&points[0]), Some(&points[2])));
    }

    #[test]
    fn the_angle_snap_setting_limits_a_line_and_an_arc_and_ctrl_lifts_it() {
        let mut line = Draw::new(Kind::Line);
        line.points = vec![V2::new(0, 0)];
        let at = V2::new(1000, 300);
        assert_eq!(constrained(&line, at, Mods::default()), at, "direct by default");
        line.angle_snap = true;
        assert_eq!(constrained(&line, at, Mods::default()), V2::new(1000, 0));
        assert_eq!(constrained(&line, at, Mods { cmd: true, ..Mods::default() }), at);
        let mut arc = Draw::new(Kind::Arc);
        arc.angle_snap = true;
        arc.points = vec![V2::new(0, 0)];
        let snapped = constrained(&arc, V2::new(1000, 900), Mods::default());
        assert!((snapped.x - snapped.y).abs() <= 1, "{snapped:?} is on the 45 degree ray");
    }

    #[test]
    fn a_rectangle_keeps_to_the_diagonal_with_ctrl() {
        let mut d = Draw::new(Kind::Rectangle);
        d.points = vec![V2::new(0, 0)];
        let mods = Mods { cmd: true, ..Mods::default() };
        assert_eq!(constrained(&d, V2::new(1000, 400), mods), V2::new(1000, 1000));
        assert_eq!(constrained(&d, V2::new(1000, 400), Mods::default()), V2::new(1000, 400));
    }

    #[test]
    fn the_via_tool_places_a_via_per_click_stays_active_and_one_undo_takes_the_via_back() {
        let Some(mut s) = board_state() else { return crate::test_skip::skipped() };
        let vias = |s: &State| s.engine.as_ref().unwrap().design().pcb().tracks.iter().filter(|track| matches!(track, kelvin_engine::pcb::track::BoardTrack::Via(_))).count();
        let before = vias(&s);
        start(&mut s, Kind::Via);
        click_at(&mut s, 100, 80);
        assert_eq!(vias(&s), before + 1, "a click places a via");
        assert!(matches!(s.tools.active, Some(Active::Draw(_))), "the tool stays for the next via");
        click_at(&mut s, 105, 80);
        assert_eq!(vias(&s), before + 2);
        s.engine.as_mut().unwrap().undo().unwrap();
        assert_eq!(vias(&s), before + 1, "one undo step per via");
    }

    #[test]
    fn the_via_tool_takes_allow_drc_violations_from_the_router_settings() {
        let Some(mut s) = board_state() else { return crate::test_skip::skipped() };
        assert_eq!(via_args(&mut s, V2::ZERO)["allow_drc_violations"], json!(false), "the router starts without it");
        s.engine.as_mut().unwrap().route_step("route.set_settings", &json!({ "mode": "mark_obstacles", "allow_drc_violations": true })).expect("the settings are set");
        assert_eq!(via_args(&mut s, V2::ZERO)["allow_drc_violations"], json!(true));
        s.engine.as_mut().unwrap().route_step("route.set_settings", &json!({ "mode": "shove" })).expect("the mode changes");
        assert_eq!(via_args(&mut s, V2::ZERO)["allow_drc_violations"], json!(false), "the switch counts in mark obstacles mode only");
    }

    #[test]
    fn a_via_on_a_filled_copper_polygon_snaps_to_its_position_only_when_the_polygon_is_small_against_the_via() {
        let Some(mut s) = board_state() else { return crate::test_skip::skipped() };
        let mm = |value: i32| value * 1_000_000;
        let small = json!({ "layer": "F.Cu", "points": [[mm(60), mm(60)], [mm(61), mm(60)], [mm(60), mm(61)]], "width": 0 });
        let large = json!({ "layer": "F.Cu", "points": [[mm(80), mm(60)], [mm(90), mm(60)], [mm(85), mm(70)]], "width": 0 });
        for polygon in [small, large] {
            s.engine_apply(Call { command: "board.add_polygon".into(), args: polygon }).expect("the polygon is added");
        }
        s.ui.pcbnew.editing_magnetic_graphics = true;
        assert!(grid::via_snap(&s, V2::new(mm(60) + 200_000, mm(60) + 200_000), Mods::default()).is_some(), "a polygon smaller than four vias takes the via");
        assert_eq!(grid::via_snap(&s, V2::new(mm(85), mm(63)), Mods::default()), None, "a large filled polygon does not");
        assert_eq!(grid::via_snap(&s, V2::new(mm(60) + 200_000, mm(60) + 200_000), Mods { shift: true, ..Mods::default() }), None, "Shift lifts the snap");
    }

    #[test]
    fn a_via_beside_the_outline_of_an_unfilled_copper_polygon_snaps_onto_its_nearest_side_and_not_from_inside() {
        let Some(mut s) = board_state() else { return crate::test_skip::skipped() };
        let mm = |value: i32| value * 1_000_000;
        s.engine_apply(Call { command: "board.add_polygon".into(), args: json!({ "layer": "F.Cu", "points": [[mm(60), mm(60)], [mm(70), mm(60)], [mm(65), mm(70)]], "width": 0 }) }).expect("the polygon is added");
        let id = s.last_added.first().copied().expect("the polygon has an id");
        s.engine_apply(Call { command: "item.set".into(), args: json!({ "id": id.to_string(), "property": "Fill", "value": 0 }) }).expect("the fill is switched off");
        s.ui.pcbnew.editing_magnetic_graphics = true;
        let near = grid::via_snap(&s, V2::new(mm(65), mm(60) + 150_000), Mods::default()).expect("a pointer beside a side snaps onto it");
        assert_eq!(near.y, mm(60), "the via lands on the bottom side of the outline: {near:?}");
        assert_eq!(grid::via_snap(&s, V2::new(mm(65), mm(64)), Mods::default()), None, "inside an unfilled polygon, away from its sides, nothing snaps");
        assert_eq!(grid::via_snap(&s, V2::new(mm(65), mm(60) + 150_000), Mods { shift: true, ..Mods::default() }), None, "Shift lifts the snap");
    }

    #[test]
    fn a_via_clicked_beside_a_track_snaps_onto_it_takes_its_net_and_splits_it() {
        use kelvin_engine::geom::seg::Seg;
        use kelvin_engine::pcb::track::BoardTrack;
        let Some(mut s) = board_state() else { return crate::test_skip::skipped() };
        let count = |s: &State| {
            let tracks = &s.engine.as_ref().unwrap().design().pcb().tracks;
            (tracks.iter().filter(|track| matches!(track, BoardTrack::Via(_))).count(), tracks.iter().filter(|track| matches!(track, BoardTrack::Track(_))).count())
        };
        let candidates: Vec<(V2, V2, i32, i32)> = s
            .engine
            .as_ref()
            .unwrap()
            .design()
            .pcb()
            .tracks
            .iter()
            .filter_map(|track| match track {
                BoardTrack::Track(track) if track.mid.is_none() && (track.end - track.start).euclidean_norm() > 6_000_000 => Some((track.start, track.end, track.width, track.net)),
                _ => None,
            })
            .take(40)
            .collect();
        start(&mut s, Kind::Via);
        let before = count(&s);
        let mut placed = None;
        for (start_at, end_at, width, net) in candidates {
            let middle = V2::new((start_at.x + end_at.x) / 2, (start_at.y + end_at.y) / 2);
            let along = (end_at - start_at).euclidean_norm().max(1) as f64;
            let normal = V2::new((-(end_at.y - start_at.y) as f64 / along * f64::from(width) / 4.0) as i32, ((end_at.x - start_at.x) as f64 / along * f64::from(width) / 4.0) as i32);
            let mouse = middle + normal;
            let point = crate::shell::tools::screen(&s, mouse);
            moved(&mut s, point, Mods::default());
            let at = draw(&mut s).unwrap().end;
            assert!(Seg::new(start_at, end_at).distance(at) <= 1, "the via follows the track: {at:?} beside {start_at:?} {end_at:?}");
            click(&mut s, false);
            if count(&s).0 > before.0 {
                placed = Some((at, net));
                break;
            }
        }
        let (at, net) = placed.expect("a via fits on one of the tracks");
        let after = count(&s);
        assert_eq!(after.1, before.1 + 1, "the track is split at the via");
        let via = s.engine.as_ref().unwrap().design().pcb().tracks.iter().find_map(|track| match track {
            BoardTrack::Via(via) if via.pos == at => Some(via.net),
            _ => None,
        });
        assert_eq!(via, Some(net), "the via takes the net of the track");
        s.engine.as_mut().unwrap().undo().unwrap();
        assert_eq!(count(&s), before, "one undo step takes the via and the split back");
    }
}
