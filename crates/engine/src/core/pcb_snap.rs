// Port of KiCad 10.0.8 pcbnew/tools/pcb_grid_helper.cpp (PCB_GRID_HELPER::BestSnapAnchor, queryVisible,
// computeAnchors, nearestAnchor, GetBoardIntersectable, FindSquareDistanceToItem), common/tool/grid_helper.cpp
// (GRID_HELPER::Align, AlignGrid, computeNearest) and GAL::GetVisibleGridSize of include/gal/graphics_abstraction_layer.h,
// for a grid helper without state: no snap lines, no construction geometry, and no item activated by hovering.

use std::collections::{HashMap, HashSet};

use serde_json::{Value as Json, json};

use crate::geom::V2;
use crate::geom::box2::Box2I;
use crate::geom::circle::Circle;
use crate::geom::intersection::{IntersectableGeom, find_intersections};
use crate::geom::nearest::{NearableGeom, get_nearest_point, get_nearest_point_of_any};
use crate::geom::oval::{OVAL_CAP_TIPS, OVAL_CARDINAL_EXTREMES, OVAL_CENTER, OVAL_SIDE_MIDPOINTS, get_oval_key_points};
use crate::geom::point_types::{
    PT_CENTER, PT_CORNER, PT_END, PT_INTERSECTION, PT_MID, PT_NONE, PT_ON_ELEMENT, PT_QUADRANT, TypedPoint2I,
};
use crate::geom::seg::Seg;
use crate::geom::shape::ErrorLoc;
use crate::geom::shape_arc::ShapeArc;
use crate::geom::shape_poly_set::ShapePolySet;
use crate::geom::shape_segment::ShapeSegment;
use crate::geom::shape_utils::get_circle_key_points;
use crate::geom::trigo::rotate_point;
use crate::geom::util::ki_round;
use crate::kiid::Kiid;
use crate::pcb::board::Board;
use crate::pcb::connectivity::items::zone_bbox;
use crate::pcb::footprint::Footprint;
use crate::pcb::group::Group;
use crate::pcb::item::Drawing;
use crate::pcb::item_bbox::{drawing_bbox, footprint_bbox, pad_bbox, point_bbox, track_bbox};
use crate::pcb::layer::{F_CU, Lset};
use crate::pcb::pad::Pad;
use crate::pcb::padstack::PadShape;
use crate::pcb::point::Point;
use crate::pcb::shape::{EdaShape, ShapeType};
use crate::pcb::shape_geom::geom_angle;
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
    ],
    run: snap,
};

const OVAL_KEY_POINTS: u32 = OVAL_CENTER | OVAL_CAP_TIPS | OVAL_SIDE_MIDPOINTS | OVAL_CARDINAL_EXTREMES;
const SNAP_SIZE: f64 = 25.0;
const SNAP_HYSTERESIS: f64 = 5.0;
const GRID_MIN_SPACING: f64 = 10.0;
const GRID_TICK: f64 = 5.0;

/// A board item in KiCad's view: a footprint's children are view items of their own. Texts and fields have no anchor
/// that snaps, so the walk leaves them out.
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

/// The items of the view in the order that stands for KiCad's set of item pointers: each footprint with its pads,
/// drawings, zones, points and groups, then the board's drawings, tracks, zones, points and groups.
fn view_items(board: &Board) -> Vec<View<'_>> {
    let mut list = Vec::new();
    for footprint in &board.footprints {
        list.push(View::Footprint(footprint));
        list.extend(footprint.pads.iter().map(View::Pad));
        list.extend(footprint.drawings.iter().filter(|drawing| !matches!(drawing, Drawing::Text(_))).map(|drawing| View::Drawing(Some(footprint), drawing)));
        list.extend(footprint.zones.iter().map(|zone| View::Zone(Some(footprint), zone)));
        list.extend(footprint.points.iter().map(|point| View::Point(Some(footprint), point)));
        list.extend(footprint.groups.iter().map(View::Group));
    }
    list.extend(board.drawings.iter().filter(|drawing| !matches!(drawing, Drawing::Text(_))).map(|drawing| View::Drawing(None, drawing)));
    list.extend(board.tracks.iter().map(View::Track));
    list.extend(board.zones.iter().map(|zone| View::Zone(None, zone)));
    list.extend(board.points.iter().map(|point| View::Point(None, point)));
    list.extend(board.groups.iter().map(View::Group));
    list
}

/// An anchor that snaps (`SNAPPABLE`); the others play no part in `BestSnapAnchor`. `items` index `Snapper::sources`.
struct Anchor {
    pos: V2,
    constructed: bool,
    types: i32,
    items: Vec<usize>,
}

/// An item that an anchor names, with its geometry for `FindSquareDistanceToItem`.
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

struct Snapper<'a> {
    board: &'a Board,
    lookup: HashMap<Kiid, View<'a>>,
    cursor: V2,
    grid: V2,
    magnetic: Magnetic,
    anchors: Vec<Anchor>,
    sources: Vec<Source>,
    source_index: HashMap<Kiid, usize>,
    untested: Vec<Kiid>,
}

impl<'a> Snapper<'a> {
    fn source(&mut self, view: View<'a>) -> usize {
        let id = view.uuid();
        if let Some(&index) = self.source_index.get(&id) {
            return index;
        }
        self.sources.push(Source { id, geom: intersectable(view) });
        self.source_index.insert(id, self.sources.len() - 1);
        self.sources.len() - 1
    }

    fn anchor(&mut self, pos: V2, view: View<'a>, types: i32) {
        let item = self.source(view);
        self.anchors.push(Anchor { pos, constructed: false, types, items: vec![item] });
    }

    fn typed(&mut self, points: Vec<TypedPoint2I>, view: View<'a>) {
        for point in points {
            self.anchor(point.point, view, point.types);
        }
    }

    /// `GetLayerSet`.
    fn layer_set(&self, view: View<'a>, depth: usize) -> Lset {
        match view {
            View::Footprint(footprint) => Lset::of(&[footprint.layer]),
            View::Pad(pad) => pad.padstack.layer_set,
            View::Drawing(_, drawing) => drawing.layer_set(),
            View::Track(BoardTrack::Track(track)) => track.layer_set(),
            View::Track(BoardTrack::Via(via)) => via.board_layer_set(self.board),
            View::Zone(_, zone) => zone.layers,
            View::Point(_, point) => Lset::of(&[point.layer]),
            View::Group(group) if depth < self.lookup.len() => group
                .members
                .iter()
                .filter_map(|member| self.lookup.get(member))
                .fold(Lset::EMPTY, |layers, &member| layers.or(self.layer_set(member, depth + 1))),
            View::Group(_) => Lset::EMPTY,
        }
    }

    /// `GetBoundingBox`; `None` where the geometry is not ported.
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
                for member in group.members.iter().filter_map(|member| self.lookup.get(member)) {
                    if depth >= self.lookup.len() {
                        return None;
                    }
                    bbox.merge(&self.bounding_box(*member, depth + 1)?);
                }
                bbox.inflate_by(mm_to_iu(0.25));
                Some(bbox)
            }
        }
    }

    /// `ViewBBox`: a shape's box grows by its width. KiCad also grows the boxes of footprints, pads and tracks by the
    /// board's largest clearance, which needs the design rules; the port does not.
    fn view_bbox(&self, view: View<'a>) -> Option<Box2I> {
        let bbox = self.bounding_box(view, 0)?;
        Some(match view {
            View::Drawing(_, Drawing::Shape(shape)) => bbox.inflated_by(shape.base.width()),
            _ => bbox,
        })
    }

    /// `computeAnchors` of one item, with every item visible.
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
                    self.anchor(track.start, view, PT_END);
                    self.anchor(track.end, view, PT_END);
                    if let Some(mid) = track.mid {
                        self.anchor(mid, view, PT_MID);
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
                    for member in group.members.iter().filter_map(|member| self.lookup.get(member).copied()).collect::<Vec<_>>() {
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

    /// `handlePadShape`.
    fn pad_shape_anchors(&mut self, pad: &'a Pad, layer: crate::pcb::layer::PcbLayerId, view: View<'a>) {
        self.anchor(pad.pos, view, PT_CENTER);
        let orientation = geom_angle(pad.padstack.orientation);
        match pad.shape(layer) {
            PadShape::Circle => {
                let circle = Circle { center: pad.shape_pos(layer), radius: pad.size(F_CU).x / 2 };
                self.typed(get_circle_key_points(&circle, false), view);
            }
            PadShape::Oval => {
                let oval = ShapeSegment::by_size_and_center(pad.size(layer), pad.pos, orientation);
                self.typed(get_oval_key_points(&oval, OVAL_KEY_POINTS), view);
            }
            PadShape::Rectangle | PadShape::Trapezoid | PadShape::RoundRect | PadShape::ChamferedRect => {
                let half = pad.size(layer) / 2.0;
                let delta = match pad.shape(layer) {
                    PadShape::Trapezoid => pad.padstack.copper_layer(layer).shape.trapezoid_delta_size / 2.0,
                    _ => V2::default(),
                };
                let mut corners = [
                    V2::new(-half.x - delta.y, half.y + delta.x),
                    V2::new(half.x + delta.y, half.y - delta.x),
                    V2::new(half.x - delta.y, -half.y + delta.x),
                    V2::new(-half.x + delta.y, -half.y - delta.x),
                ];
                for corner in &mut corners {
                    rotate_point(corner, orientation);
                    *corner = *corner + pad.shape_pos(layer);
                }
                for ii in 0..4 {
                    let seg = Seg::new(corners[ii], corners[(ii + 1) % 4]);
                    self.anchor(seg.a, view, PT_CORNER);
                    self.anchor(seg.center(), view, PT_MID);
                    if ii == 3 {
                        self.anchor(seg.b, view, PT_CORNER);
                    }
                }
            }
            PadShape::Custom => {
                let mut outline = ShapePolySet::new();
                pad.transform_shape_to_polygon(&mut outline, layer, 0, self.board.design.max_error, ErrorLoc::Inside, self.board.design.max_error);
                if outline.outline_count() > 0 {
                    for &point in outline.coutline(0).cpoints() {
                        self.anchor(point, view, PT_NONE);
                    }
                }
            }
        }
        let hole = pad.padstack.drill.size;
        if hole.x > 0 && hole.y > 0 {
            if hole.x == hole.y {
                self.typed(get_circle_key_points(&Circle { center: pad.pos, radius: hole.x / 2 }, true), view);
            } else {
                self.typed(get_oval_key_points(&ShapeSegment::by_size_and_center(hole, pad.pos, orientation), OVAL_KEY_POINTS), view);
            }
        }
    }

    /// `addRectPoints` of the box `ByCorners( start, end )`, which is not normalised.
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

    /// `handleShape`.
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

    /// The table's outer corners, from its first cell's draw rotation; a rotation that is not a multiple of 90
    /// degrees needs `GetCornersInSequence` for polygon cells, which is not ported.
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

    /// `nearestAnchor( aPos, SNAPPABLE )`. An intersection is offered only when the user hovered over all its items
    /// (`InvolvesAllGivenRealItems`); no item is, so the intersections at the nearest distance drop out.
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
        at_min.retain(|anchor| !anchor.constructed);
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

/// `GetBoardIntersectable`: the ideal geometry of a graphic line, circle, arc or rectangle, or of a track.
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

/// `GAL::GetVisibleGridSize` with the default grid style, minimum spacing and tick.
fn visible_grid(grid: V2, pixel: f64) -> (f64, f64) {
    let (mut x, mut y) = (f64::from(grid.x).max(100.0), f64::from(grid.y).max(100.0));
    let threshold = GRID_MIN_SPACING * pixel;
    while x.min(y) <= threshold {
        x *= GRID_TICK;
        y *= GRID_TICK;
    }
    (x, y)
}

/// `GRID_HELPER::Align`: the nearest grid point, or the aux axis where it is nearer.
fn align(point: V2, grid: V2, origin: V2, aux_axis: Option<V2>) -> V2 {
    let nearest = |p: i32, g: i32, o: i32| ki_round(f64::from(p - o) / f64::from(g)).wrapping_mul(g).wrapping_add(o);
    let mut aligned = V2::new(nearest(point.x, grid.x, origin.x), nearest(point.y, grid.y, origin.y));
    if let Some(axis) = aux_axis {
        if (axis.x - point.x).abs() < (aligned.x - point.x).abs() {
            aligned.x = axis.x;
        }
        if (axis.y - point.y).abs() < (aligned.y - point.y).abs() {
            aligned.y = axis.y;
        }
    }
    aligned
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

/// `PCB_GRID_HELPER::BestSnapAnchor( aOrigin, aLayers, aGrid, aSkip )`.
fn snap(engine: &Engine, args: &Args) -> Result<Json, CommandError> {
    let board = engine.design().pcb();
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

    let items = view_items(board);
    let lookup: HashMap<Kiid, View> = items.iter().map(|&view| (view.uuid(), view)).collect();
    let mut snapper = Snapper {
        board,
        lookup,
        cursor,
        grid,
        magnetic,
        anchors: Vec::new(),
        sources: Vec::new(),
        source_index: HashMap::new(),
        untested: Vec::new(),
    };

    let mut skipped: HashSet<Kiid> = HashSet::new();
    let mut pending: Vec<Kiid> = args.opt_ids("skip").unwrap_or_default().to_vec();
    while let Some(id) = pending.pop() {
        if !skipped.insert(id) {
            continue;
        }
        match snapper.lookup.get(&id) {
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
    for &view in &items {
        if skipped.contains(&view.uuid()) {
            continue;
        }
        let private = match view {
            View::Drawing(Some(footprint), drawing) => drawing.layer_set().without(footprint.private_layers) == Lset::EMPTY,
            View::Zone(Some(footprint), zone) => zone.layers.without(footprint.private_layers) == Lset::EMPTY,
            View::Point(Some(footprint), point) => footprint.private_layers.contains(point.layer),
            _ => false,
        };
        if private || !(snapper.magnetic.all_layers || layers.and(snapper.layer_set(view, 0)).any()) {
            continue;
        }
        let Some(bbox) = snapper.view_bbox(view) else {
            snapper.untested.push(view.uuid());
            continue;
        };
        if !bbox.intersects(&horizon) {
            continue;
        }
        snapper.compute_anchors(view, 0);
        if let Some(geom) = intersectable(view) {
            let source = snapper.source(view);
            intersectables.push((source, geom));
        }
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
            return Ok(answer(nearest.pos, "anchor", ids, nearest.types));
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
