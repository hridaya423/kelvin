// Port of KiCad 10.0.8 pcbnew/tools/pcb_grid_helper.cpp (PCB_GRID_HELPER::BestSnapAnchor, queryVisible,
// computeAnchors, nearestAnchor, GetBoardIntersectable, FindSquareDistanceToItem), common/tool/grid_helper.cpp
// (GRID_HELPER::Align, AlignGrid, computeNearest) and GAL::GetVisibleGridSize of include/gal/graphics_abstraction_layer.h,
// and common/tool/construction_manager.cpp (CONSTRUCTION_MANAGER::InvolvesAllGivenRealItems), for a grid helper without state:
// no snap lines; the items whose construction geometry is active come in as an argument.

use crate::core::ReadScope;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::{Arc, Mutex};

use serde_json::{Value as Json, json};

use crate::action::grid_helper::{GridHelper, SNAPPABLE};
use crate::action::pcb_grid_helper::{pad_anchors, track_anchors};
use crate::geom::V2;
use crate::geom::box2::Box2I;
use crate::geom::circle::Circle;
use crate::geom::half_line::HalfLine;
use crate::geom::line::Line;
use crate::geom::intersection::{IntersectableGeom, find_intersections};
use crate::geom::nearest::{NearableGeom, get_nearest_point, get_nearest_point_of_any};
use crate::geom::point_types::{
    PT_CENTER, PT_CORNER, PT_END, PT_INTERSECTION, PT_MID, PT_NONE, PT_ON_ELEMENT, PT_QUADRANT,
};
use crate::geom::seg::Seg;
use crate::geom::shape_arc::ShapeArc;
use crate::geom::util::ki_round;
use crate::geom::vector2d::V2D;
use crate::font::strings::unescape_string;
use crate::kiid::Kiid;
use crate::pcb::board::Board;
use crate::pcb::connectivity::items::zone_bbox;
use crate::pcb::expr::item::ItemId;
use crate::pcb::footprint::Footprint;
use crate::pcb::group::Group;
use crate::pcb::item::Drawing;
use crate::pcb::item_bbox::{drawing_bbox, footprint_bbox, pad_bbox, point_bbox, track_bbox};
use crate::pcb::layer::Lset;
use crate::pcb::pad::Pad;
use crate::pcb::point::Point;
use crate::pcb::shape::{EdaShape, ShapeType};
use crate::pcb::table::Table;
use crate::pcb::track::BoardTrack;
use crate::pcb::trigo::{ANGLE_90, ANGLE_180, ANGLE_270, ANGLE_0};
use crate::pcb::units::mm_to_iu;
use crate::pcb::zone::Zone;

use super::args::{ArgDef, ArgKind, Args};
use super::pcb_property::layer_by_name;
use super::pcb_transform::corners_in_sequence;
use super::queries::QueryDef;
use super::{CommandError, Engine};

pub(super) const SNAP: QueryDef = QueryDef {
    name: "board.snap",
    effects: &[],
    scope: ReadScope::Board,
    title: "Snap a point",
    description: "Returns the point where KiCad's board tools put the cursor: the nearest anchor of an item within the \
                  snap range (pad centres, corners and edge midpoints, via centres, track and shape ends, midpoints, \
                  arc and circle centres and quadrants, rectangle and polygon corners, zone corners, footprint \
                  origins and centres, points and targets), else the nearest grid point; with the grid not used, the \
                  nearest point on a line, arc, circle or rectangle within range. The range is 25 screen pixels, \
                  held to the visible grid while the grid is used, less a hysteresis of 5 pixels. Intersections of \
                  lines and tracks are anchors that KiCad offers only after the user hovers over both items, so a \
                  nearest intersection snaps nothing. untested lists items in range whose geometry is not ported \
                  (dimensions, reference images, and footprints and groups that hold them).",
    args: &[
        ArgDef::new("point", ArgKind::Point, "The cursor, [x, y] in nanometres.").required(),
        ArgDef::new("layers", ArgKind::Json, "The layer names whose items attract: the active layer, or the layers of the items that move.")
            .required(),
        ArgDef::new("pixel", ArgKind::Number, "The size of one screen pixel in nanometres, which the zoom sets.").required(),
        ArgDef::new("grid", ArgKind::Point, "The grid size [x, y] in nanometres.").required(),
        ArgDef::new("grid_origin", ArgKind::Point, "The grid origin; by default the board's."),
        ArgDef::new("use_grid", ArgKind::Bool, "The tool uses the grid; KiCad turns it off while the user holds the grid key.")
            .default("true"),
        ArgDef::new("grid_snapping", ArgKind::Bool, "The view snaps to the grid (KiCad's grid snapping setting).").default("true"),
        ArgDef::new("snap", ArgKind::Bool, "Item anchors attract; KiCad turns it off while the user holds the snap key.")
            .default("true"),
        ArgDef::new("magnetic_pads", ArgKind::Bool, "Pads attract always; KiCad's default attracts them in the track tool only, which routes on its own.")
            .default("false"),
        ArgDef::new("magnetic_tracks", ArgKind::Bool, "Tracks and vias attract always; KiCad's default attracts them in the track tool only.")
            .default("false"),
        ArgDef::new("magnetic_graphics", ArgKind::Bool, "Graphic shapes, text boxes and tables attract.").default("true"),
        ArgDef::new("all_layers", ArgKind::Bool, "Items on every layer attract.").default("false"),
        ArgDef::new("skip", ArgKind::Ids, "Items that do not attract, with their children and members, such as the items that move."),
        ArgDef::new("held", ArgKind::Point, "The anchor that the previous call snapped to: it holds while the cursor stays within the range plus the hysteresis."),
        ArgDef::new("aux_axis", ArgKind::Point, "An origin whose x and y attract the grid point, as during a move."),
        ArgDef::new(
            "construction",
            ArgKind::Json,
            "The items with active construction geometry (KiCad extension snaps), a list of {id, extension_only, geometry}: a graphic line gives its line, or with extension_only two half lines past its ends; an arc gives its circle, or its opposite arc; an arc, a circle and a rectangle give their centre. The geometry {kind, start, end, center, mid} stands for a clone of an item that is not on the board any more. The intersections of that geometry with the other items snap, and only for items listed here.",
        ),
    ],
    run: snap,
};

const SNAP_SIZE: f64 = 25.0;
const SNAP_HYSTERESIS: f64 = 5.0;
const GRID_MIN_SPACING: f64 = 10.0;
const GRID_TICK: f64 = 5.0;

#[derive(Clone, Copy)]
enum View<'a> {
    Footprint(&'a Footprint),
    Pad(&'a Pad),
    Drawing(Option<&'a Footprint>, &'a Drawing),
    Track(&'a BoardTrack),
    Zone(Option<&'a Footprint>, &'a Zone),
    Point(Option<&'a Footprint>, &'a Point),
    Group(&'a Group),
}

impl<'a> View<'a> {
    fn uuid(self) -> Kiid {
        match self {
            View::Footprint(footprint) => footprint.uuid,
            View::Pad(pad) => pad.uuid,
            View::Drawing(_, drawing) => drawing.uuid(),
            View::Track(track) => track.uuid(),
            View::Zone(_, zone) => zone.uuid,
            View::Point(_, point) => point.uuid,
            View::Group(group) => group.uuid,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Key {
    Footprint(u32),
    Pad(u32, u32),
    FpDrawing(u32, u32),
    FpZone(u32, u32),
    FpPoint(u32, u32),
    FpGroup(u32, u32),
    Drawing(u32),
    Track(u32),
    Zone(u32),
    Point(u32),
    Group(u32),
}

impl Key {
    fn view(self, board: &Board) -> View<'_> {
        let footprint = |index: u32| &board.footprints[index as usize];
        match self {
            Key::Footprint(f) => View::Footprint(footprint(f)),
            Key::Pad(f, k) => View::Pad(&footprint(f).pads[k as usize]),
            Key::FpDrawing(f, k) => View::Drawing(Some(footprint(f)), &footprint(f).drawings[k as usize]),
            Key::FpZone(f, k) => View::Zone(Some(footprint(f)), &footprint(f).zones[k as usize]),
            Key::FpPoint(f, k) => View::Point(Some(footprint(f)), &footprint(f).points[k as usize]),
            Key::FpGroup(f, k) => View::Group(&footprint(f).groups[k as usize]),
            Key::Drawing(k) => View::Drawing(None, &board.drawings[k as usize]),
            Key::Track(k) => View::Track(&board.tracks[k as usize]),
            Key::Zone(k) => View::Zone(None, &board.zones[k as usize]),
            Key::Point(k) => View::Point(None, &board.points[k as usize]),
            Key::Group(k) => View::Group(&board.groups[k as usize]),
        }
    }
}

fn shown_drawings(drawings: &[Drawing]) -> impl Iterator<Item = u32> {
    drawings.iter().enumerate().filter(|(_, drawing)| !matches!(drawing, Drawing::Text(_))).map(|(k, _)| k as u32)
}

fn footprint_keys(board: &Board, index: usize, list: &mut Vec<Key>) {
    let n = |index: usize| index as u32;
    let (f, footprint) = (n(index), &board.footprints[index]);
    list.push(Key::Footprint(f));
    list.extend((0..footprint.pads.len()).map(|k| Key::Pad(f, n(k))));
    list.extend(shown_drawings(&footprint.drawings).map(|k| Key::FpDrawing(f, k)));
    list.extend((0..footprint.zones.len()).map(|k| Key::FpZone(f, n(k))));
    list.extend((0..footprint.points.len()).map(|k| Key::FpPoint(f, n(k))));
    list.extend((0..footprint.groups.len()).map(|k| Key::FpGroup(f, n(k))));
}

fn names_another_item(text: &str) -> bool {
    let own = unescape_string(text).replace("${REFERENCE}", "").replace("${VALUE}", "");
    own.contains("${") || own.contains("@{")
}

fn drawing_reads_the_board(drawing: &Drawing) -> bool {
    match drawing {
        Drawing::Shape(_) | Drawing::Target(_) | Drawing::ReferenceImage(_) => false,
        Drawing::Text(text) => names_another_item(&text.base.text),
        _ => true,
    }
}

fn box_reads_the_board(view: View) -> bool {
    match view {
        View::Footprint(footprint) => footprint.drawings.iter().any(drawing_reads_the_board) || footprint.fields.iter().any(|field| names_another_item(&field.text.base.text)),
        View::Drawing(_, drawing) => drawing_reads_the_board(drawing),
        View::Group(_) => true,
        View::Pad(_) | View::Track(_) | View::Zone(..) | View::Point(..) => false,
    }
}

fn view_keys(board: &Board) -> Vec<Key> {
    let n = |index: usize| index as u32;
    let mut list = Vec::new();
    for f in 0..board.footprints.len() {
        footprint_keys(board, f, &mut list);
    }
    list.extend(shown_drawings(&board.drawings).map(Key::Drawing));
    list.extend((0..board.tracks.len()).map(|k| Key::Track(n(k))));
    list.extend((0..board.zones.len()).map(|k| Key::Zone(n(k))));
    list.extend((0..board.points.len()).map(|k| Key::Point(n(k))));
    list.extend((0..board.groups.len()).map(|k| Key::Group(n(k))));
    list
}

struct Anchor {
    pos: V2,
    constructed: bool,
    types: i32,
    items: Vec<usize>,
}

struct Source {
    id: Kiid,
    geom: Option<IntersectableGeom>,
}

struct Magnetic {
    pads: bool,
    tracks: bool,
    graphics: bool,
    all_layers: bool,
}

#[derive(Clone, Copy)]
struct Lookup<'a, 'i> {
    board: &'a Board,
    keys: &'i [Key],
    by_id: &'i [u32],
}

impl<'a, 'i> Lookup<'a, 'i> {
    fn get(&self, id: &Kiid) -> Option<View<'a>> {
        let board = self.board;
        let view = |index: u32| self.keys[index as usize].view(board);
        let past = self.by_id.partition_point(|&index| view(index).uuid() <= *id);
        self.by_id[..past].last().map(|&index| view(index)).filter(|found| found.uuid() == *id)
    }

    fn len(&self) -> usize {
        self.keys.len()
    }

    fn layer_set(&self, view: View<'a>, depth: usize) -> Lset {
        match view {
            View::Footprint(footprint) => Lset::of(&[footprint.layer]),
            View::Pad(pad) => pad.padstack.layer_set,
            View::Drawing(_, drawing) => drawing.layer_set(),
            View::Track(BoardTrack::Track(track)) => track.layer_set(),
            View::Track(BoardTrack::Via(via)) => via.board_layer_set(self.board),
            View::Zone(_, zone) => zone.layers,
            View::Point(_, point) => Lset::of(&[point.layer]),
            View::Group(group) if depth < self.len() => group
                .members
                .iter()
                .filter_map(|member| self.get(member))
                .fold(Lset::EMPTY, |layers, member| layers.or(self.layer_set(member, depth + 1))),
            View::Group(_) => Lset::EMPTY,
        }
    }

    fn bounding_box(&self, view: View<'a>, depth: usize) -> Option<Box2I> {
        let board = self.board;
        match view {
            View::Footprint(footprint) => footprint_bbox(board, footprint, true),
            View::Pad(pad) => Some(pad_bbox(pad, board.design.max_error)),
            View::Drawing(footprint, drawing) => drawing_bbox(board, footprint, drawing),
            View::Track(track) => Some(track_bbox(board, track)),
            View::Zone(_, zone) => Some(zone_bbox(zone)),
            View::Point(_, point) => Some(point_bbox(point)),
            View::Group(group) => {
                let mut bbox = Box2I::default();
                for member in group.members.iter().filter_map(|member| self.get(member)) {
                    if depth >= self.len() {
                        return None;
                    }
                    bbox.merge(&self.bounding_box(member, depth + 1)?);
                }
                bbox.inflate_by(mm_to_iu(0.25));
                Some(bbox)
            }
        }
    }

    fn view_bbox(&self, view: View<'a>) -> Option<Box2I> {
        let bbox = self.bounding_box(view, 0)?;
        Some(match view {
            View::Drawing(_, Drawing::Shape(shape)) => bbox.inflated_by(shape.base.width()),
            _ => bbox,
        })
    }
}

struct Snapper<'a, 'i> {
    involved: HashSet<Kiid>,
    board: &'a Board,
    lookup: Lookup<'a, 'i>,
    cursor: V2,
    grid: V2,
    magnetic: Magnetic,
    anchors: Vec<Anchor>,
    sources: Vec<Source>,
    source_index: HashMap<Kiid, usize>,
    untested: Vec<Kiid>,
}

impl<'a, 'i> Snapper<'a, 'i> {
    fn source(&mut self, view: View<'a>) -> usize {
        let id = view.uuid();
        if let Some(&index) = self.source_index.get(&id) {
            return index;
        }
        self.sources.push(Source { id, geom: intersectable(view) });
        self.source_index.insert(id, self.sources.len() - 1);
        self.sources.len() - 1
    }

    fn virtual_source(&mut self, id: Kiid) -> usize {
        self.sources.push(Source { id, geom: None });
        self.sources.len() - 1
    }

    fn anchor(&mut self, pos: V2, view: View<'a>, types: i32) {
        let item = self.source(view);
        self.anchors.push(Anchor { pos, constructed: false, types, items: vec![item] });
    }

    fn compute_anchors(&mut self, view: View<'a>, depth: usize) {
        match view {
            View::Footprint(footprint) => self.footprint_anchors(footprint, view),
            View::Pad(pad) => {
                if self.magnetic.pads {
                    self.pad_anchors(pad, view);
                }
            }
            View::Drawing(footprint, drawing) => match drawing {
                Drawing::Shape(shape) if self.magnetic.graphics => self.shape_anchors(&shape.base, view),
                Drawing::TextBox(text_box) if self.magnetic.graphics => self.shape_anchors(&text_box.shape, view),
                Drawing::Table(table) if self.magnetic.graphics => self.table_anchors(table, view),
                Drawing::Target(target) => self.anchor(target.pos, view, PT_CENTER),
                Drawing::Barcode(barcode) if self.magnetic.graphics => {
                    let bbox = barcode.assemble(self.board, footprint).symbol_poly.bbox(0);
                    self.anchor(barcode.pos, view, PT_CENTER);
                    self.rect_anchors(bbox.origin(), bbox.end(), view);
                }
                Drawing::Dimension(_) | Drawing::ReferenceImage(_) => self.untested.push(view.uuid()),
                _ => {}
            },
            View::Track(BoardTrack::Track(track)) => {
                if self.magnetic.tracks {
                    for spec in track_anchors(track, false).into_iter().filter(|spec| spec.flags & SNAPPABLE != 0) {
                        self.anchor(spec.pos, view, spec.point_type);
                    }
                }
            }
            View::Track(BoardTrack::Via(via)) => {
                if self.magnetic.tracks {
                    self.anchor(via.pos, view, PT_CENTER);
                }
            }
            View::Zone(_, zone) => {
                for &point in zone.outline.iter().flat_map(|chain| &chain.points) {
                    self.anchor(point, view, PT_CORNER);
                }
            }
            View::Point(_, point) => self.anchor(point.pos, view, PT_CENTER),
            View::Group(group) => {
                if depth < self.lookup.len() {
                    for member in group.members.iter().filter_map(|member| self.lookup.get(member)).collect::<Vec<_>>() {
                        self.compute_anchors(member, depth + 1);
                    }
                }
            }
        }
    }

    fn footprint_anchors(&mut self, footprint: &'a Footprint, view: View<'a>) {
        for pad in &footprint.pads {
            if self.magnetic.pads && pad_bbox(pad, self.board.design.max_error).contains(self.cursor) {
                self.pad_anchors(pad, View::Pad(pad));
            }
        }
        for point in &footprint.points {
            self.anchor(point.pos, view, PT_CENTER);
        }
        self.anchor(footprint.pos, view, PT_CENTER);
        let Some(bbox) = footprint_bbox(self.board, footprint, false) else {
            self.untested.push(footprint.uuid);
            return;
        };
        let centre = bbox.centre();
        if squared(centre - footprint.pos) > squared(self.grid) {
            self.anchor(centre, view, PT_CENTER);
        }
    }

    fn pad_anchors(&mut self, pad: &'a Pad, view: View<'a>) {
        for layer in pad.padstack.unique_layers() {
            self.pad_shape_anchors(pad, layer, view);
        }
    }

    fn pad_shape_anchors(&mut self, pad: &'a Pad, layer: crate::pcb::layer::PcbLayerId, view: View<'a>) {
        for spec in pad_anchors(pad, layer, self.board.design.max_error, false) {
            self.anchor(spec.pos, view, spec.point_type);
        }
    }

    fn rect_anchors(&mut self, start: V2, end: V2, view: View<'a>) {
        let top_right = V2::new(end.x, start.y);
        let bottom_left = V2::new(start.x, end.y);
        let centre = Box2I::by_corners(start, end).centre();
        self.anchor(centre, view, PT_CENTER);
        for (a, b) in [(start, top_right), (top_right, end), (end, bottom_left), (bottom_left, start)] {
            self.anchor(a, view, PT_CORNER);
            self.anchor(Seg::new(a, b).center(), view, PT_MID);
        }
    }

    fn shape_anchors(&mut self, shape: &EdaShape, view: View<'a>) {
        let (start, end) = (shape.start, shape.end);
        match shape.shape {
            ShapeType::Circle => {
                let r = (start - end).euclidean_norm();
                self.anchor(start, view, PT_CENTER);
                for offset in [V2::new(-r, 0), V2::new(r, 0), V2::new(0, -r), V2::new(0, r)] {
                    self.anchor(start + offset, view, PT_QUADRANT);
                }
            }
            ShapeType::Arc => {
                self.anchor(start, view, PT_END);
                self.anchor(end, view, PT_END);
                self.anchor(shape.arc_mid(), view, PT_MID);
                self.anchor(shape.arc_center, view, PT_CENTER);
            }
            ShapeType::Rectangle => self.rect_anchors(start, end, view),
            ShapeType::Segment => {
                self.anchor(start, view, PT_END);
                self.anchor(end, view, PT_END);
                self.anchor(shape.shape_center(self.board.design.max_error), view, PT_MID);
            }
            ShapeType::Poly => {
                for &point in shape.poly.iter().filter_map(|polygon| polygon.first()).flat_map(|outline| &outline.points) {
                    self.anchor(point, view, PT_CORNER);
                }
            }
            ShapeType::Bezier => {
                self.anchor(start, view, PT_END);
                self.anchor(end, view, PT_END);
                self.anchor(start, view, PT_NONE);
            }
        }
    }

    fn table_anchors(&mut self, table: &'a Table, view: View<'a>) {
        let (rows, cols) = (table.row_count(), table.col_count as usize);
        if rows == 0 || cols == 0 {
            return;
        }
        let cell = |row: usize, col: usize| &table.cells[row * cols + col].textbox;
        let angle = cell(0, 0).text.angle.normalized();
        if ![ANGLE_0, ANGLE_90, ANGLE_180, ANGLE_270].contains(&angle) {
            self.untested.push(table.uuid);
            return;
        }
        let corner = |row: usize, col: usize, index: usize| corners_in_sequence(&cell(row, col).shape, angle)[index];
        for point in [corner(0, 0, 0), corner(rows - 1, 0, 3), corner(0, cols - 1, 1), corner(rows - 1, cols - 1, 2)] {
            self.anchor(point, view, PT_END);
        }
    }

    fn nearest_anchor(&self) -> Option<&Anchor> {
        let mut min_dist = i64::MAX;
        let mut at_min: Vec<&Anchor> = Vec::new();
        for anchor in &self.anchors {
            if at_min.first().is_some_and(|front| front.pos == anchor.pos) {
                at_min.push(anchor);
            } else {
                let dist = anchor.pos.squared_distance(self.cursor) as f64;
                if dist < min_dist as f64 {
                    min_dist = dist as i64;
                    at_min.clear();
                    at_min.push(anchor);
                }
            }
        }
        at_min.retain(|anchor| !anchor.constructed || anchor.items.iter().all(|&item| self.involved.contains(&self.sources[item].id)));
        let mut min_to_item = i64::MAX;
        let mut best = None;
        for anchor in at_min {
            let mut to_item = anchor
                .items
                .iter()
                .filter_map(|&item| self.sources[item].geom.as_ref())
                .map(|geom| get_nearest_point(&nearable(geom), self.cursor).squared_distance(self.cursor))
                .min()
                .unwrap_or(i64::MAX);
            to_item = to_item.min(min_dist);
            if to_item < min_to_item {
                min_to_item = to_item;
                best = Some(anchor);
            }
        }
        best
    }
}

fn intersectable(view: View) -> Option<IntersectableGeom> {
    match view {
        View::Drawing(_, Drawing::Shape(shape)) => {
            let shape = &shape.base;
            match shape.shape {
                ShapeType::Segment => Some(IntersectableGeom::Seg(Seg::new(shape.start, shape.end))),
                ShapeType::Circle => Some(IntersectableGeom::Circle(Circle { center: shape.start, radius: shape.radius() })),
                ShapeType::Arc => Some(IntersectableGeom::Arc(ShapeArc::new(shape.start, shape.arc_mid(), shape.end, 0))),
                ShapeType::Rectangle => Some(IntersectableGeom::Box(Box2I::by_corners(shape.start, shape.end))),
                _ => None,
            }
        }
        View::Track(BoardTrack::Track(track)) => Some(match track.mid {
            Some(mid) => IntersectableGeom::Arc(ShapeArc::new(track.start, mid, track.end, 0)),
            None => IntersectableGeom::Seg(Seg::new(track.start, track.end)),
        }),
        _ => None,
    }
}

struct ConstructionShape {
    kind: ShapeType,
    start: V2,
    end: V2,
    center: V2,
    mid: V2,
    radius: i32,
}

fn construction_shape_of(view: View, max_error: i32) -> Option<ConstructionShape> {
    let View::Drawing(_, Drawing::Shape(shape)) = view else { return None };
    let shape = &shape.base;
    let arc = shape.shape == ShapeType::Arc;
    Some(ConstructionShape {
        kind: shape.shape,
        start: shape.start,
        end: shape.end,
        center: match shape.shape {
            ShapeType::Arc => shape.arc_center,
            ShapeType::Rectangle => shape.shape_center(max_error),
            _ => shape.start,
        },
        mid: if arc { shape.arc_mid() } else { shape.start },
        radius: if arc { shape.radius() } else { 0 },
    })
}

fn construction_shape_from(geometry: &Json) -> Option<ConstructionShape> {
    let point = |name: &str| Some(V2::new(i32::try_from(geometry[name][0].as_i64()?).ok()?, i32::try_from(geometry[name][1].as_i64()?).ok()?));
    let kind = match geometry["kind"].as_str()? {
        "segment" => ShapeType::Segment,
        "arc" => ShapeType::Arc,
        "circle" => ShapeType::Circle,
        "rectangle" => ShapeType::Rectangle,
        _ => return None,
    };
    let (start, center) = (point("start")?, point("center")?);
    Some(ConstructionShape { kind, start, end: point("end")?, center, mid: point("mid")?, radius: ki_round(center.distance(start)) })
}

fn construction_geometry(shape: &ConstructionShape, extension_only: bool) -> (Vec<IntersectableGeom>, Vec<V2>) {
    let (mut geoms, mut points) = (Vec::new(), Vec::new());
    match shape.kind {
        ShapeType::Segment if !extension_only => geoms.push(IntersectableGeom::Line(Line::new(shape.start, shape.end))),
        ShapeType::Segment => {
            let along = shape.end - shape.start;
            geoms.push(IntersectableGeom::HalfLine(HalfLine::new(shape.start, shape.start - along)));
            geoms.push(IntersectableGeom::HalfLine(HalfLine::new(shape.end, shape.end + along)));
        }
        ShapeType::Arc => {
            if extension_only {
                let opposite = shape.center + (shape.center - shape.mid);
                geoms.push(IntersectableGeom::Arc(ShapeArc::new(shape.start, opposite, shape.end, 0)));
            } else {
                geoms.push(IntersectableGeom::Circle(Circle { center: shape.center, radius: shape.radius }));
            }
            points.push(shape.center);
        }
        ShapeType::Circle => points.push(shape.start),
        ShapeType::Rectangle => points.push(shape.center),
        _ => {}
    }
    (geoms, points)
}

fn nearable(geom: &IntersectableGeom) -> NearableGeom {
    match geom {
        IntersectableGeom::Line(line) => NearableGeom::Line(line.clone()),
        IntersectableGeom::HalfLine(half_line) => NearableGeom::HalfLine(half_line.clone()),
        IntersectableGeom::Seg(seg) => NearableGeom::Seg(*seg),
        IntersectableGeom::Circle(circle) => NearableGeom::Circle(circle.clone()),
        IntersectableGeom::Arc(arc) => NearableGeom::Arc(arc.clone()),
        IntersectableGeom::Box(bbox) => NearableGeom::Box(*bbox),
    }
}

fn squared(v: V2) -> i64 {
    i64::from(v.x) * i64::from(v.x) + i64::from(v.y) * i64::from(v.y)
}

fn visible_grid(grid: V2, pixel: f64) -> (f64, f64) {
    let (mut x, mut y) = (f64::from(grid.x).max(100.0), f64::from(grid.y).max(100.0));
    let threshold = GRID_MIN_SPACING * pixel;
    while x.min(y) <= threshold {
        x *= GRID_TICK;
        y *= GRID_TICK;
    }
    (x, y)
}

fn align(point: V2, grid: V2, origin: V2, aux_axis: Option<V2>) -> V2 {
    GridHelper { manual_grid: V2D::from(grid), manual_origin: origin, aux_axis, ..GridHelper::default() }.align(point)
}

fn to_v2(point: [i64; 2], name: &str) -> Result<V2, CommandError> {
    match (i32::try_from(point[0]), i32::try_from(point[1])) {
        (Ok(x), Ok(y)) => Ok(V2::new(x, y)),
        _ => Err(CommandError::argument(name, "a coordinate is out of range".to_string())),
    }
}

fn layers_arg(board: &Board, args: &Args) -> Result<Lset, CommandError> {
    let names = args.json("layers").as_array().ok_or_else(|| CommandError::argument("layers", "a list of layer names".to_string()))?;
    let mut layers = Lset::EMPTY;
    for name in names {
        let name = name.as_str().ok_or_else(|| CommandError::argument("layers", "a list of layer names".to_string()))?;
        layers.set(layer_by_name(board, name).ok_or_else(|| CommandError::argument("layers", format!("no layer {name}")))?);
    }
    Ok(layers)
}

fn type_names(types: i32) -> Vec<&'static str> {
    [
        (PT_CENTER, "center"),
        (PT_END, "end"),
        (PT_MID, "mid"),
        (PT_QUADRANT, "quadrant"),
        (PT_CORNER, "corner"),
        (PT_INTERSECTION, "intersection"),
        (PT_ON_ELEMENT, "on_element"),
    ]
    .into_iter()
    .filter(|(bit, _)| types & bit != 0)
    .map(|(_, name)| name)
    .collect()
}

pub(super) struct SnapIndex {
    keys: Arc<Vec<Key>>,
    by_id: Arc<Vec<u32>>,
    boxed: BoxIndex,
    unboxed: Arc<Vec<usize>>,
    board_boxes: Arc<Vec<u32>>,
    skips: Mutex<Option<(Vec<Kiid>, Arc<HashSet<Kiid>>)>>,
}

impl Clone for SnapIndex {
    fn clone(&self) -> SnapIndex {
        SnapIndex { keys: self.keys.clone(), by_id: self.by_id.clone(), boxed: self.boxed.clone(), unboxed: self.unboxed.clone(), board_boxes: self.board_boxes.clone(), skips: Mutex::new(None) }
    }
}

const BOX_FANOUT: usize = 16;

#[derive(Clone)]
struct BoxIndex {
    levels: Vec<Vec<[i32; 4]>>,
    ids: Arc<Vec<u32>>,
}

fn union(group: &[[i32; 4]]) -> [i32; 4] {
    group.iter().fold(group[0], |c, b| [c[0].min(b[0]), c[1].min(b[1]), c[2].max(b[2]), c[3].max(b[3])])
}

fn narrow(corners: [i64; 4]) -> [i32; 4] {
    corners.map(|value| value.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32)
}

fn boxes_overlap(a: &[i32; 4], b: &[i32; 4]) -> bool {
    !(a[0] > b[2] || b[0] > a[2] || a[1] > b[3] || b[1] > a[3])
}

impl BoxIndex {
    fn new(mut entries: Vec<([i32; 4], u32)>) -> BoxIndex {
        let leaves = entries.len().div_ceil(BOX_FANOUT);
        let slice = (leaves as f64).sqrt().ceil().max(1.0) as usize * BOX_FANOUT;
        entries.sort_unstable_by_key(|(b, id)| (i64::from(b[0]) + i64::from(b[2]), *id));
        for part in entries.chunks_mut(slice) {
            part.sort_unstable_by_key(|(b, id)| (i64::from(b[1]) + i64::from(b[3]), *id));
        }
        let ids = Arc::new(entries.iter().map(|(_, id)| *id).collect());
        let mut ground: Vec<[i32; 4]> = entries.into_iter().map(|(b, _)| b).collect();
        ground.shrink_to_fit();
        let mut levels = vec![ground];
        while levels.last().is_some_and(|level| level.len() > BOX_FANOUT) {
            let next = levels[levels.len() - 1].chunks(BOX_FANOUT).map(union).collect();
            levels.push(next);
        }
        BoxIndex { levels, ids }
    }

    fn set(&mut self, keys: usize, changes: &[(u32, [i32; 4])]) {
        let mut wanted = vec![u32::MAX; keys];
        for (at, &(key, _)) in changes.iter().enumerate() {
            wanted[key as usize] = at as u32;
        }
        let mut touched = Vec::new();
        for (slot, &key) in self.ids.iter().enumerate() {
            if let Some(&(_, bbox)) = changes.get(wanted[key as usize] as usize) {
                self.levels[0][slot] = bbox;
                touched.push(slot / BOX_FANOUT);
            }
        }
        for level in 1..self.levels.len() {
            touched.dedup();
            let (below, above) = self.levels.split_at_mut(level);
            let below = &below[level - 1];
            for &i in &touched {
                above[0][i] = union(&below[i * BOX_FANOUT..((i + 1) * BOX_FANOUT).min(below.len())]);
            }
            touched.iter_mut().for_each(|i| *i /= BOX_FANOUT);
        }
    }

    fn search(&self, query: &[i32; 4], found: &mut Vec<usize>) {
        if let Some(top) = self.levels.len().checked_sub(1) {
            self.search_in(top, 0..self.levels[top].len(), query, found);
        }
    }

    fn search_in(&self, level: usize, range: std::ops::Range<usize>, query: &[i32; 4], found: &mut Vec<usize>) {
        let boxes = &self.levels[level];
        for i in range {
            if !boxes_overlap(&boxes[i], query) {
                continue;
            }
            if level == 0 {
                found.push(self.ids[i] as usize);
            } else {
                let below = self.levels[level - 1].len();
                self.search_in(level - 1, i * BOX_FANOUT..((i + 1) * BOX_FANOUT).min(below), query, found);
            }
        }
    }
}

impl SnapIndex {
    pub(super) fn build(board: &Board) -> SnapIndex {
        let mut keys = view_keys(board);
        keys.shrink_to_fit();
        let mut pairs: Vec<(Kiid, u32)> = keys.iter().enumerate().map(|(index, key)| (key.view(board).uuid(), index as u32)).collect();
        pairs.sort_unstable();
        let by_id: Vec<u32> = pairs.into_iter().map(|(_, index)| index).collect();
        let lookup = Lookup { board, keys: &keys, by_id: &by_id };
        let (mut boxed, mut unboxed, mut board_boxes) = (Vec::new(), Vec::new(), Vec::new());
        for (index, key) in keys.iter().enumerate() {
            if box_reads_the_board(key.view(board)) {
                board_boxes.push(index as u32);
            }
            match lookup.view_bbox(key.view(board)) {
                Some(bbox) => {
                    let (lo, hi) = corners(&bbox);
                    boxed.push((narrow([lo[0], lo[1], hi[0], hi[1]]), index as u32));
                }
                None => unboxed.push(index),
            }
        }
        unboxed.shrink_to_fit();
        SnapIndex { keys: Arc::new(keys), by_id: Arc::new(by_id), boxed: BoxIndex::new(boxed), unboxed: Arc::new(unboxed), board_boxes: Arc::new(board_boxes), skips: Mutex::new(None) }
    }

    pub(super) fn patch(&mut self, board: &Board, touched: &[ItemId]) -> bool {
        let mut affected: BTreeSet<usize> = self.board_boxes.iter().map(|&k| k as usize).collect();
        let at = |id: Kiid, key: Key| {
            let uuid = |i: u32| self.keys[i as usize].view(board).uuid();
            let past = self.by_id.partition_point(|&i| uuid(i) <= id);
            self.by_id[..past].last().map(|&i| i as usize).filter(|&i| self.keys[i] == key)
        };
        let unlisted = |i: usize, key: Key| box_reads_the_board(key.view(board)) && self.board_boxes.binary_search(&(i as u32)).is_err();
        let footprints: BTreeSet<usize> = touched.iter().filter_map(|&item| if let ItemId::Footprint(f) = item { Some(f as usize) } else { item.parent_footprint() }).collect();
        let mut fresh = Vec::new();
        for f in footprints {
            let Some(start) = at(board.footprints[f].uuid, Key::Footprint(f as u32)) else { return false };
            fresh.clear();
            footprint_keys(board, f, &mut fresh);
            let end = start + fresh.len();
            let follows = |key: &Key| matches!(*key, Key::Pad(of, _) | Key::FpDrawing(of, _) | Key::FpZone(of, _) | Key::FpPoint(of, _) | Key::FpGroup(of, _) if of as usize == f);
            if self.keys.get(start..end) != Some(&fresh[..]) || self.keys.get(end).is_some_and(follows) {
                return false;
            }
            if fresh.iter().zip(start..end).any(|(&key, i)| unlisted(i, key)) {
                return false;
            }
            affected.extend(start..end);
        }
        for &item in touched {
            let (id, key) = match item {
                ItemId::Drawing(k) | ItemId::TableCell { table: k, .. } => {
                    let drawing = &board.drawings[k as usize];
                    let held = at(drawing.uuid(), Key::Drawing(k));
                    if held.is_some() == matches!(drawing, Drawing::Text(_)) {
                        return false;
                    }
                    if held.is_none() {
                        continue;
                    }
                    (drawing.uuid(), Key::Drawing(k))
                }
                ItemId::Track(k) => (board.tracks[k as usize].uuid(), Key::Track(k)),
                ItemId::Zone(k) => (board.zones[k as usize].uuid, Key::Zone(k)),
                ItemId::Point(k) => (board.points[k as usize].uuid, Key::Point(k)),
                ItemId::Group(k) => (board.groups[k as usize].uuid, Key::Group(k)),
                _ => continue,
            };
            let Some(i) = at(id, key) else { return false };
            if unlisted(i, key) {
                return false;
            }
            affected.insert(i);
        }
        let lookup = Lookup { board, keys: &self.keys, by_id: &self.by_id };
        let mut changes = Vec::with_capacity(affected.len());
        for i in affected {
            let bbox = lookup.view_bbox(self.keys[i].view(board));
            if bbox.is_some() != self.is_boxed(i) {
                return false;
            }
            if let Some(bbox) = bbox {
                let (lo, hi) = corners(&bbox);
                changes.push((i as u32, narrow([lo[0], lo[1], hi[0], hi[1]])));
            }
        }
        self.boxed.set(self.keys.len(), &changes);
        *self.skips.get_mut().unwrap_or_else(|poisoned| poisoned.into_inner()) = None;
        true
    }

    #[cfg(any(test, debug_assertions))]
    pub(super) fn difference(&self, fresh: &SnapIndex) -> Option<String> {
        if self.keys != fresh.keys {
            return Some(format!("{} keys against {}", self.keys.len(), fresh.keys.len()));
        }
        if self.by_id != fresh.by_id || self.unboxed != fresh.unboxed {
            return Some("the uuid order or the items without a box differ".to_string());
        }
        if fresh.board_boxes.iter().any(|k| self.board_boxes.binary_search(k).is_err()) {
            return Some("an item whose box reads the board is not listed".to_string());
        }
        let by_key = |index: &SnapIndex| {
            let mut boxes = vec![None; index.keys.len()];
            for (&key, &bbox) in index.boxed.ids.iter().zip(&index.boxed.levels[0]) {
                boxes[key as usize] = Some(bbox);
            }
            boxes
        };
        let (mine, theirs) = (by_key(self), by_key(fresh));
        if let Some(i) = (0..mine.len()).find(|&i| mine[i] != theirs[i]) {
            return Some(format!("{:?}: box {:?} against {:?}", self.keys[i], mine[i], theirs[i]));
        }
        for level in 1..self.boxed.levels.len() {
            if self.boxed.levels[level - 1].chunks(BOX_FANOUT).map(union).ne(self.boxed.levels[level].iter().copied()) {
                return Some(format!("level {level} of the tree does not cover its children"));
            }
        }
        None
    }

    #[cfg(test)]
    pub(super) fn held_bytes(&self) -> (usize, usize, usize) {
        let boxes = self.boxed.levels.iter().map(|level| level.capacity() * size_of::<[i32; 4]>()).sum::<usize>();
        let rest = self.keys.capacity() * size_of::<Key>() + self.by_id.capacity() * 4 + self.boxed.ids.capacity() * 4 + self.unboxed.capacity() * 8;
        (boxes, rest, self.board_boxes.len())
    }

    #[cfg(test)]
    pub(super) fn shares_keys(&self, other: &SnapIndex) -> bool {
        Arc::ptr_eq(&self.keys, &other.keys)
    }

    fn is_boxed(&self, index: usize) -> bool {
        self.unboxed.binary_search(&index).is_err()
    }

    fn layer_set(&self, board: &Board, index: usize) -> Lset {
        Lookup { board, keys: &self.keys, by_id: &self.by_id }.layer_set(self.keys[index].view(board), 0)
    }

    fn skipped(&self, board: &Board, ids: &[Kiid]) -> Arc<HashSet<Kiid>> {
        let mut last = self.skips.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some((key, set)) = last.as_ref()
            && key.as_slice() == ids
        {
            return set.clone();
        }
        let lookup = Lookup { board, keys: &self.keys, by_id: &self.by_id };
        let mut skipped: HashSet<Kiid> = HashSet::new();
        let mut pending: Vec<Kiid> = ids.to_vec();
        while let Some(id) = pending.pop() {
            if !skipped.insert(id) {
                continue;
            }
            match lookup.get(&id) {
                Some(View::Footprint(footprint)) => {
                    pending.extend(footprint.pads.iter().map(|pad| pad.uuid));
                    pending.extend(footprint.drawings.iter().map(Drawing::uuid));
                    pending.extend(footprint.zones.iter().map(|zone| zone.uuid));
                    pending.extend(footprint.points.iter().map(|point| point.uuid));
                    pending.extend(footprint.groups.iter().map(|group| group.uuid));
                }
                Some(View::Group(group)) => pending.extend(group.members.iter().copied()),
                _ => {}
            }
        }
        let skipped = Arc::new(skipped);
        *last = Some((ids.to_vec(), skipped.clone()));
        skipped
    }

    fn near(&self, horizon: &Box2I) -> Vec<usize> {
        let (lo, hi) = corners(horizon);
        let mut found = self.unboxed.to_vec();
        self.boxed.search(&narrow([lo[0], lo[1], hi[0], hi[1]]), &mut found);
        found.sort_unstable();
        found
    }
}

fn corners(bbox: &Box2I) -> ([i64; 2], [i64; 2]) {
    let mut bbox = *bbox;
    bbox.normalize();
    let (origin, size) = (bbox.origin(), bbox.size());
    let (x, y) = (i64::from(origin.x), i64::from(origin.y));
    ([x, y], [x + size.x, y + size.y])
}

pub(super) fn snap_index(engine: &Engine) -> std::sync::Arc<SnapIndex> {
    let items = engine.board_items();
    let board = engine.design().pcb();
    engine.snap_index.get_from(engine.revision(), |previous| engine.board_lineage.snap(previous, board, &items, engine.revision()))
}

fn snap(engine: &Engine, args: &Args) -> Result<Json, CommandError> {
    snap_on(engine.design().pcb(), args, &snap_index(engine))
}

pub fn snap_board(board: &Board, args: &Json) -> Result<Json, CommandError> {
    snap_on(board, &Args::parse(SNAP.args, args)?, &SnapIndex::build(board))
}

fn snap_on(board: &Board, args: &Args, index: &SnapIndex) -> Result<Json, CommandError> {
    let cursor = to_v2(args.point("point"), "point")?;
    let grid = to_v2(args.point("grid"), "grid")?;
    if grid.x <= 0 || grid.y <= 0 {
        return Err(CommandError::argument("grid", "a grid size is positive".to_string()));
    }
    let pixel = args.number("pixel");
    if !(pixel > 0.0) {
        return Err(CommandError::argument("pixel", "a pixel size is positive".to_string()));
    }
    let origin = args.opt_point("grid_origin").map(|point| to_v2(point, "grid_origin")).transpose()?.unwrap_or(board.design.grid_origin);
    let aux_axis = args.opt_point("aux_axis").map(|point| to_v2(point, "aux_axis")).transpose()?;
    let held = args.opt_point("held").map(|point| to_v2(point, "held")).transpose()?;
    let layers = layers_arg(board, args)?;
    let use_grid = args.bool("use_grid");
    let can_use_grid = use_grid && args.bool("grid_snapping");
    let magnetic = Magnetic {
        pads: args.bool("magnetic_pads"),
        tracks: args.bool("magnetic_tracks"),
        graphics: args.bool("magnetic_graphics"),
        all_layers: args.bool("all_layers"),
    };

    let mut snapper = Snapper {
        involved: HashSet::new(),
        board,
        lookup: Lookup { board, keys: &index.keys, by_id: &index.by_id },
        cursor,
        grid,
        magnetic,
        anchors: Vec::new(),
        sources: Vec::new(),
        source_index: HashMap::new(),
        untested: Vec::new(),
    };

    let skipped = index.skipped(board, args.opt_ids("skip").unwrap_or_default());

    let snap_scale = SNAP_SIZE * pixel;
    let snap_range = ki_round(if use_grid { snap_scale.min(visible_grid(grid, pixel).0) } else { snap_scale });
    let left = f64::from(cursor.x) - f64::from(snap_range) / 2.0;
    let top = f64::from(cursor.y) - f64::from(snap_range) / 2.0;
    let clamp = |v: f64| v.clamp(-f64::from(i32::MAX), f64::from(i32::MAX)) as i64;
    let horizon = Box2I::by_corners(
        V2::new(clamp(left) as i32, clamp(top) as i32),
        V2::new(clamp(left + f64::from(snap_range)) as i32, clamp(top + f64::from(snap_range)) as i32),
    );

    let mut intersectables: Vec<(usize, IntersectableGeom)> = Vec::new();
    for at in index.near(&horizon) {
        let view = index.keys[at].view(board);
        let boxed = index.is_boxed(at);
        if skipped.contains(&view.uuid()) {
            continue;
        }
        let private = match view {
            View::Drawing(Some(footprint), drawing) => drawing.layer_set().without(footprint.private_layers) == Lset::EMPTY,
            View::Zone(Some(footprint), zone) => zone.layers.without(footprint.private_layers) == Lset::EMPTY,
            View::Point(Some(footprint), point) => footprint.private_layers.contains(point.layer),
            _ => false,
        };
        if private || !(snapper.magnetic.all_layers || layers.and(index.layer_set(board, at)).any()) {
            continue;
        }
        if !boxed {
            snapper.untested.push(view.uuid());
            continue;
        }
        snapper.compute_anchors(view, 0);
        if let Some(geom) = intersectable(view) {
            let source = snapper.source(view);
            intersectables.push((source, geom));
        }
    }
    for entry in args.opt_json("construction").and_then(Json::as_array).into_iter().flatten() {
        let Some(id) = entry["id"].as_str().and_then(Kiid::parse) else { continue };
        let (shape, source) = if entry["geometry"].is_object() {
            let Some(shape) = construction_shape_from(&entry["geometry"]) else { continue };
            (shape, snapper.virtual_source(id))
        } else {
            let Some(view) = snapper.lookup.get(&id) else { continue };
            if skipped.contains(&id) {
                continue;
            }
            let Some(shape) = construction_shape_of(view, board.design.max_error) else { continue };
            (shape, snapper.source(view))
        };
        let (geoms, points) = construction_geometry(&shape, entry["extension_only"].as_bool().unwrap_or(false));
        snapper.involved.insert(id);
        intersectables.extend(geoms.into_iter().map(|geom| (source, geom)));
        snapper.anchors.extend(points.into_iter().map(|pos| Anchor { pos, constructed: true, types: PT_NONE, items: vec![source] }));
    }
    for ii in 0..intersectables.len() {
        for jj in ii + 1..intersectables.len() {
            let ((a, a_geom), (b, b_geom)) = (&intersectables[ii], &intersectables[jj]);
            if snapper.sources[*a].id == snapper.sources[*b].id {
                continue;
            }
            let mut points = Vec::new();
            find_intersections(b_geom, a_geom, &mut points);
            for pos in points {
                snapper.anchors.push(Anchor { pos, constructed: true, types: PT_INTERSECTION, items: vec![*a, *b] });
            }
        }
    }

    let hysteresis = ki_round(SNAP_HYSTERESIS * pixel);
    let snap_in = (snap_range - hysteresis).max(0);
    let snap_out = snap_range + hysteresis;
    let nearest_grid = if can_use_grid { align(cursor, grid, origin, aux_axis) } else { cursor };
    let mut untested = std::mem::take(&mut snapper.untested);
    untested.sort_unstable();
    untested.dedup();
    let untested: Vec<String> = untested.iter().map(Kiid::to_string).collect();
    let answer = |point: V2, how: &str, items: Vec<String>, types: i32| {
        json!({ "point": [point.x, point.y], "snapped": how, "items": items, "types": type_names(types), "untested": untested })
    };
    if args.bool("snap") {
        if let Some(held) = held
            && held.distance(cursor) <= f64::from(snap_out)
        {
            return Ok(answer(held, "held", Vec::new(), PT_NONE));
        }
        if let Some(nearest) = snapper.nearest_anchor()
            && nearest.pos.distance(cursor) <= f64::from(snap_in)
        {
            let ids = nearest.items.iter().map(|&item| snapper.sources[item].id.to_string()).collect();
            let mut anchor = answer(nearest.pos, "anchor", ids, nearest.types);
            anchor["constructed"] = json!(nearest.constructed);
            return Ok(anchor);
        }
        if !use_grid {
            let candidates: Vec<NearableGeom> = intersectables.iter().map(|(_, geom)| nearable(geom)).collect();
            if let Some(point) = get_nearest_point_of_any(&candidates, cursor)
                && point.distance(cursor) <= f64::from(snap_range)
            {
                return Ok(answer(point, "element", Vec::new(), PT_ON_ELEMENT));
            }
        }
    }
    Ok(answer(nearest_grid, if can_use_grid { "grid" } else { "none" }, Vec::new(), PT_NONE))
}
