// Port of KiCad 10.0.8 pcbnew/tools/convert_tool.cpp (getStartEndPoints, makePolysFromChainedSegs,
// makePolysFromOpenGraphics and makePolysFromClosedGraphics).

use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};

use crate::geom::V2;
use crate::geom::shape::ErrorLoc;
use crate::geom::shape_arc::ShapeArc;
use crate::geom::shape_line_chain::ShapeLineChain;
use crate::geom::shape_poly_set::ShapePolySet;
use crate::kiid::Kiid;
use crate::pcb::barcode::Barcode;
use crate::pcb::board::Board;
use crate::pcb::layer::UNDEFINED_LAYER;
use crate::pcb::plot::layer_outlines::track_to_polygon;
use crate::pcb::polyline::{LineChain, PolySegment, ShapeArc as FileArc};
use crate::pcb::shape::{EdaShape, FillType, Shape, ShapeType};
use crate::pcb::text::Text;
use crate::pcb::text_polygons::text_to_poly_set;
use crate::pcb::track::BoardTrack;
use crate::pcb::zone::Zone;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Strategy {
    CopyLineWidth,
    Centerline,
    BoundingHull,
}

#[derive(Clone)]
pub(super) enum Source {
    Shape(Shape),
    Track(BoardTrack),
    Zone(Zone),
    Text(Text),
    Barcode(Barcode),
}

#[derive(Clone)]
pub(super) struct Selected {
    pub id: Kiid,
    pub source: Source,
    pub parent: Option<Kiid>,
}

const CHAINING_EPSILON: i32 = 100;

pub(super) fn geom_chain_with_arcs(chain: &LineChain) -> ShapeLineChain {
    let mut out = ShapeLineChain::new();
    for segment in chain.segments() {
        match segment {
            PolySegment::Point(point) => out.append(point, false),
            PolySegment::Arc(arc) => out.append_arc(&ShapeArc::new(arc.start, arc.mid, arc.end, 0)),
        }
    }
    out.set_closed(chain.closed);
    out
}

pub(super) fn file_chain_with_arcs(chain: &ShapeLineChain) -> LineChain {
    LineChain {
        points: chain.cpoints().to_vec(),
        shapes: chain.cshapes().to_vec(),
        arcs: chain.carcs().iter().map(|arc| FileArc::new(arc.p0(), arc.arc_mid(), arc.p1())).collect(),
        closed: true,
    }
}

pub(super) fn poly_set_with_arcs(polygons: &[Vec<LineChain>]) -> ShapePolySet {
    let mut set = ShapePolySet::new();
    for polygon in polygons {
        let Some((outline, holes)) = polygon.split_first() else { continue };
        let index = set.add_outline(&geom_chain_with_arcs(outline));
        for hole in holes {
            set.add_hole(&geom_chain_with_arcs(hole), index);
        }
    }
    set
}

pub(super) fn zone_outline_set(zone: &Zone) -> ShapePolySet {
    poly_set_with_arcs(&[zone.outline.clone()])
}

pub(super) fn is_closed(shape: &EdaShape, max_error: i32) -> bool {
    match shape.shape {
        ShapeType::Circle | ShapeType::Rectangle => true,
        ShapeType::Arc | ShapeType::Segment => false,
        ShapeType::Poly => shape.poly.first().and_then(|polygon| polygon.first()).is_some_and(|outline| outline.closed),
        ShapeType::Bezier => {
            let points = shape.bezier_points(max_error);
            points.len() >= 3 && points[0] == points[points.len() - 1]
        }
    }
}

pub(super) fn start_end_points(source: &Source) -> Option<(V2, V2)> {
    match source {
        Source::Shape(shape) => match shape.base.shape {
            ShapeType::Segment | ShapeType::Arc | ShapeType::Poly | ShapeType::Bezier => {
                (shape.base.start != shape.base.end).then_some((shape.base.start, shape.base.end))
            }
            _ => None,
        },
        Source::Track(BoardTrack::Track(track)) => Some((track.start, track.end)),
        _ => None,
    }
}

fn is_arc(source: &Source) -> bool {
    match source {
        Source::Shape(shape) => shape.base.shape == ShapeType::Arc,
        Source::Track(BoardTrack::Track(track)) => track.mid.is_some(),
        _ => false,
    }
}

fn arc_of(source: &Source) -> ShapeArc {
    match source {
        Source::Shape(shape) => ShapeArc::new(shape.base.start, shape.base.arc_mid(), shape.base.end, shape.base.width()),
        Source::Track(BoardTrack::Track(track)) => {
            ShapeArc::new(track.start, track.mid.expect("an arc track has a middle point"), track.end, track.width)
        }
        _ => unreachable!("only arcs ask for an arc"),
    }
}

fn close_enough(a: V2, b: V2, limit: i32) -> bool {
    let (dx, dy) = (i64::from(a.x) - i64::from(b.x), i64::from(a.y) - i64::from(b.y));
    dx * dx + dy * dy <= i64::from(limit) * i64::from(limit)
}

fn key_of(point: V2) -> (i32, i32) {
    (point.x, point.y)
}

fn key_point(key: (i32, i32)) -> V2 {
    V2::new(key.0, key.1)
}

struct Walk<'a> {
    items: &'a [&'a Selected],
    max_error: i32,
    connections: BTreeMap<(i32, i32), Vec<(usize, usize)>>,
    keys: HashMap<(usize, usize), (i32, i32)>,
    skip: &'a mut HashSet<Kiid>,
    outline: ShapeLineChain,
    inserted: Vec<usize>,
}

impl Walk<'_> {
    fn insert(&mut self, item: usize, anchor: V2, forward: bool) {
        let source = &self.items[item].source;
        if is_arc(source) {
            let arc = arc_of(source);
            let arc = if anchor == arc.p0() { arc } else { arc.reversed() };
            match forward {
                true => self.outline.append_arc(&arc),
                false => self.outline.insert_arc(0, &arc),
            }
            self.inserted.push(item);
        } else if let Source::Shape(shape) = source
            && shape.base.shape == ShapeType::Bezier
        {
            let mut points = shape.base.bezier_points(self.max_error);
            if anchor != shape.base.start {
                points.reverse();
            }
            for point in points {
                match forward {
                    true => self.outline.append(point, false),
                    false => self.outline.insert(0, point),
                }
            }
            self.inserted.push(item);
        } else if let Some((a, b)) = start_end_points(source) {
            let point = if anchor == a { b } else { a };
            match forward {
                true => self.outline.append(point, false),
                false => self.outline.insert(0, point),
            }
            self.inserted.push(item);
        }
    }

    fn process(&mut self, item: usize, anchor_index: usize, forward: bool) {
        let id = self.items[item].id;
        if self.skip.contains(&id) {
            return;
        }
        self.skip.insert(id);
        let (a, b) = start_end_points(&self.items[item].source).expect("a chained item has end points");
        self.insert(item, if anchor_index == 0 { a } else { b }, forward);
        let next = 1 - anchor_index;
        let neighbours = self.connections[&self.keys[&(item, next)]].clone();
        for (other_anchor, other) in neighbours {
            if other != item {
                self.process(other, other_anchor, forward);
            }
        }
    }
}

fn hull_of(selected: &Selected, board: &Board, poly: &mut ShapePolySet, max_error: i32) {
    match &selected.source {
        Source::Shape(shape) => shape.base.transform_shape_to_polygon(poly, 0, max_error, ErrorLoc::Inside, false),
        Source::Track(track) => track_to_polygon(board, track, poly, UNDEFINED_LAYER, 0, max_error, ErrorLoc::Inside),
        _ => {}
    }
}

pub(super) fn polys_from_chained_segs(
    items: &[Selected],
    strategy: Strategy,
    board: &Board,
    max_error: i32,
    skip: &mut HashSet<Kiid>,
) -> ShapePolySet {
    let mut poly = ShapePolySet::new();
    let refs: Vec<&Selected> = items.iter().collect();
    let mut connections: BTreeMap<(i32, i32), Vec<(usize, usize)>> = BTreeMap::new();
    let mut keys: HashMap<(usize, usize), (i32, i32)> = HashMap::new();
    let mut to_check: VecDeque<usize> = VecDeque::new();
    let find_insertion_point = |connections: &BTreeMap<(i32, i32), Vec<(usize, usize)>>, point: V2| -> (i32, i32) {
        if connections.contains_key(&key_of(point)) {
            return key_of(point);
        }
        connections.keys().copied().find(|&candidate| close_enough(point, key_point(candidate), CHAINING_EPSILON)).unwrap_or(key_of(point))
    };
    for (index, item) in refs.iter().enumerate() {
        if let Some((a, b)) = start_end_points(&item.source) {
            to_check.push_back(index);
            let key_a = find_insertion_point(&connections, a);
            let key_b = find_insertion_point(&connections, b);
            connections.entry(key_a).or_default().push((0, index));
            connections.entry(key_b).or_default().push((1, index));
            keys.insert((index, 0), key_a);
            keys.insert((index, 1), key_b);
        }
    }
    let mut walk = Walk { items: &refs, max_error, connections, keys, skip, outline: ShapeLineChain::new(), inserted: Vec::new() };
    while let Some(candidate) = to_check.pop_front() {
        walk.inserted.clear();
        walk.outline = ShapeLineChain::new();
        if walk.skip.contains(&refs[candidate].id) {
            continue;
        }
        let (a, _) = start_end_points(&refs[candidate].source).expect("a chained item has end points");
        if !is_arc(&refs[candidate].source) {
            walk.insert(candidate, a, true);
        }
        walk.process(candidate, 1, true);
        let left = walk.connections[&walk.keys[&(candidate, 0)]].iter().find(|(_, other)| *other != candidate).copied();
        if let Some((left_anchor, left_item)) = left {
            walk.process(left_item, left_anchor, false);
        }
        let outline = &walk.outline;
        if outline.point_count() < 3 || !close_enough(outline.cpoint(0), outline.cpoint(-1), CHAINING_EPSILON) {
            for &index in &walk.inserted {
                walk.skip.remove(&refs[index].id);
            }
            continue;
        }
        let mut closed = walk.outline.clone();
        closed.set_closed(true);
        poly.add_outline(&closed);
        if strategy == Strategy::BoundingHull {
            for &index in &walk.inserted {
                hull_of(refs[index], board, &mut poly, max_error);
            }
        }
        walk.inserted.clear();
    }
    poly
}

pub(super) fn polys_from_open_graphics(
    items: &[Selected],
    gap: i32,
    board: &Board,
    max_error: i32,
    skip: &mut HashSet<Kiid>,
) -> ShapePolySet {
    let mut poly = ShapePolySet::new();
    for item in items {
        if skip.contains(&item.id) {
            continue;
        }
        match &item.source {
            Source::Shape(shape) if !is_closed(&shape.base, max_error) => {
                shape.base.transform_shape_to_polygon(&mut poly, gap, max_error, ErrorLoc::Inside, false);
                skip.insert(item.id);
            }
            Source::Track(track) => {
                track_to_polygon(board, track, &mut poly, UNDEFINED_LAYER, gap, max_error, ErrorLoc::Inside);
                skip.insert(item.id);
            }
            _ => {}
        }
    }
    poly
}

pub(super) fn polys_from_closed_graphics(
    items: &[Selected],
    strategy: Strategy,
    board: &Board,
    max_error: i32,
    skip: &mut HashSet<Kiid>,
) -> ShapePolySet {
    let mut poly = ShapePolySet::new();
    for item in items {
        if skip.contains(&item.id) {
            continue;
        }
        match &item.source {
            Source::Shape(shape) => {
                if !is_closed(&shape.base, max_error) {
                    continue;
                }
                if shape.base.shape == ShapeType::Circle && strategy != Strategy::BoundingHull {
                    let centre = shape.base.start;
                    let radius = shape.base.radius();
                    let arc = ShapeArc::new(centre - V2::new(radius, 0), centre + V2::new(radius, 0), centre - V2::new(radius, 0), 0);
                    let outline = poly.new_outline();
                    poly.append_arc(&arc, outline, -1, None);
                } else if strategy != Strategy::BoundingHull {
                    let mut solid = shape.base.clone();
                    solid.fill = FillType::FilledShape;
                    solid.stroke.width = 0;
                    solid.transform_shape_to_polygon(&mut poly, 0, max_error, ErrorLoc::Inside, false);
                } else {
                    shape.base.transform_shape_to_polygon(&mut poly, 0, max_error, ErrorLoc::Inside, false);
                }
                skip.insert(item.id);
            }
            Source::Zone(zone) => {
                poly.append_set(&zone_outline_set(zone));
                skip.insert(item.id);
            }
            Source::Text(text) => {
                let footprint = item.parent.and_then(|id| board.footprints.iter().find(|footprint| footprint.uuid == id));
                text_to_poly_set(board, footprint, text, text.knockout, &mut poly, 0, max_error, ErrorLoc::Inside);
                skip.insert(item.id);
            }
            Source::Barcode(barcode) => {
                let footprint = item.parent.and_then(|id| board.footprints.iter().find(|footprint| footprint.uuid == id));
                if strategy == Strategy::BoundingHull {
                    barcode.bounding_hull(&barcode.assemble(board, footprint), &mut poly, UNDEFINED_LAYER, 0);
                } else {
                    barcode.transform_shape_to_polygon(board, footprint, &mut poly, UNDEFINED_LAYER, 0, max_error, ErrorLoc::Inside);
                }
                skip.insert(item.id);
            }
            Source::Track(_) => {}
        }
    }
    poly
}
