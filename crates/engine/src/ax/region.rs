use std::collections::HashSet;

use crate::core::pcb_item::{BoardRef, ids};
use crate::geom::V2;
use crate::geom::box2::Box2I;
use crate::geom::shape_line_chain::ShapeLineChain;
use crate::geom::shape_poly_set::ShapePolySet;
use crate::kiid::Kiid;
use crate::pcb::board::Board;
use crate::pcb::board_bbox::zone_bbox;
use crate::pcb::drc::item_props::clearance_overrides;
use crate::pcb::expr::item::ItemId;
use crate::pcb::item_bbox::{pad_bbox, text_bbox, track_bbox};
use crate::pcb::layer::{EDGE_CUTS, MARGIN, PcbLayerId};
use crate::pcb::polyline::{LineChain, SHAPE_IS_PT};
use crate::pcb::shared::Shared;
use crate::pcb::track::BoardTrack;
use crate::pcb::zone::Zone;

use super::geometry::{drawing_box, drawing_meets, hull, track_box_distance};
use super::names::Names;

pub const START_MARGIN: i32 = 1_000_000;
const CUT_SENSITIVE: [&str; 4] = ["track_dangling", "via_dangling", "starved_thermal", "connection_width"];

#[derive(Debug, Clone)]
pub struct Region {
    pub area: Option<Box2I>,
    pub seeds: HashSet<Kiid>,
    reach: Vec<Box2I>,
    window: Option<Box2I>,
}

fn outline_layer(layer: PcbLayerId) -> bool {
    layer == EDGE_CUTS || layer == MARGIN
}

impl Region {
    fn seed(&mut self, uuid: Kiid, bbox: Box2I) {
        self.seeds.insert(uuid);
        if self.area.is_none() {
            self.reach.push(bbox);
        }
    }

    pub fn around(board: &Board, names: &Names, area: Box2I) -> Region {
        let mut region = Region { area: Some(area), seeds: HashSet::new(), reach: vec![area], window: None };
        let max_error = board.design.max_error;
        let (bodies, wholes) = (names.part_boxes(board), names.whole_boxes(board));
        for (index, footprint) in board.footprints.iter().enumerate() {
            if !wholes[index].intersects(&area) {
                continue;
            }
            if bodies[index].intersects(&area) {
                region.seed(footprint.uuid, bodies[index]);
            }
            for pad in &footprint.pads {
                let bbox = pad_bbox(pad, max_error);
                if bbox.intersects(&area) {
                    region.seed(pad.uuid, bbox);
                    region.reach.push(bbox);
                }
            }
            for field in footprint.fields.iter().filter(|field| field.text.base.visible) {
                let bbox = text_bbox(board, Some(footprint), &field.text);
                if bbox.intersects(&area) {
                    region.seed(field.text.uuid, bbox);
                }
            }
            for drawing in footprint.drawings.iter().filter(|drawing| !outline_layer(drawing.layer())) {
                if let Some(bbox) = drawing_meets(board, Some(footprint), drawing, &area) {
                    region.seed(drawing.uuid(), bbox);
                }
            }
        }
        for track in board.tracks.iter() {
            let (uuid, meets) = match track {
                BoardTrack::Track(segment) => (segment.uuid, track_box_distance(segment, &area) == 0),
                BoardTrack::Via(via) => (via.uuid, track_bbox(board, track).intersects(&area)),
            };
            if meets {
                region.seed(uuid, track_bbox(board, track));
            }
        }
        for drawing in board.drawings.iter().filter(|drawing| !outline_layer(drawing.layer())) {
            if let Some(bbox) = drawing_meets(board, None, drawing, &area) {
                region.seed(drawing.uuid(), bbox);
            }
        }
        region
    }

    pub fn of_items(board: &Board, names: &Names, items: &[ItemId]) -> Region {
        let mut region = Region { area: None, seeds: HashSet::new(), reach: Vec::new(), window: None };
        let max_error = board.design.max_error;
        for &item in items {
            match item {
                ItemId::Footprint(index) => {
                    region.seeds.extend(ids(BoardRef::Footprint(&board.footprints[index as usize])));
                    region.reach.push(names.whole_boxes(board)[index as usize]);
                }
                ItemId::Pad { footprint, pad } => {
                    let pad = &board.footprints[footprint as usize].pads[pad as usize];
                    region.seed(pad.uuid, pad_bbox(pad, max_error));
                }
                ItemId::Track(index) => {
                    let track = &board.tracks[index as usize];
                    region.seed(item.uuid(board), track_bbox(board, track));
                }
                ItemId::Zone(index) => region.seed(item.uuid(board), zone_bbox(&board.zones[index as usize])),
                ItemId::Drawing(index) => {
                    if let Some(bbox) = drawing_box(board, None, &board.drawings[index as usize]) {
                        region.seed(item.uuid(board), bbox);
                    }
                }
                other => {
                    if let Some(footprint) = other.parent_footprint() {
                        region.seed(other.uuid(board), names.whole_boxes(board)[footprint]);
                    }
                }
            }
        }
        region
    }

    pub fn widened(&self, board: &Board, names: &Names, margin: i32) -> Region {
        let Some(area) = self.area else { return self.clone() };
        let near = Region::around(board, names, area.inflated_by(margin));
        Region { area: self.area, seeds: &self.seeds | &near.seeds, reach: self.reach.clone(), window: Some(area.inflated_by(margin.saturating_mul(2))) }
    }

    pub fn keeps(&self, code: &str, position: V2, items: &[Kiid]) -> bool {
        let window = match self.area {
            Some(area) if CUT_SENSITIVE.contains(&code) => Some(area),
            _ => self.window,
        };
        self.area.is_some_and(|area| area.contains(position)) || (items.iter().any(|uuid| self.seeds.contains(uuid)) && window.is_none_or(|window| window.contains(position)))
    }

    pub fn sub_board(&self, board: &Board, names: &Names, margin: i32) -> Board {
        let reach: Vec<Box2I> = self.reach.iter().map(|bbox| bbox.inflated_by(margin)).collect();
        let Some(hull) = hull(&reach) else { return empty_copy(board) };
        let touches = |bbox: &Box2I| bbox.intersects(&hull) && reach.iter().any(|r| r.intersects(bbox));
        let wholes = names.whole_boxes(board);
        let mut sub = empty_copy(board);
        sub.footprints = board
            .footprints
            .iter()
            .enumerate()
            .filter(|(index, footprint)| touches(&wholes[*index]) || footprint.drawings.iter().any(|drawing| outline_layer(drawing.layer())))
            .map(|(_, footprint)| footprint.clone())
            .collect();
        sub.tracks = Shared::new(board.tracks.iter().filter(|track| touches(&track_bbox(board, track))).cloned().collect());
        sub.drawings = Shared::new(
            board
                .drawings
                .iter()
                .filter(|drawing| outline_layer(drawing.layer()) || drawing_box(board, None, drawing).is_some_and(|bbox| touches(&bbox)))
                .cloned()
                .collect(),
        );
        sub.zones = Shared::new(board.zones.iter().filter(|zone| zone_bbox(zone).intersects(&hull)).map(|zone| clipped(zone, &hull)).collect());
        sub
    }
}

fn empty_copy(board: &Board) -> Board {
    let mut sub = board.clone();
    sub.footprints = Vec::new();
    sub.tracks = Shared::new(Vec::new());
    sub.drawings = Shared::new(Vec::new());
    sub.zones = Shared::new(Vec::new());
    sub.groups.clear();
    sub.generators.clear();
    sub.markers.clear();
    sub.zone_triangulations = Default::default();
    sub
}

pub fn board_clearances(board: &Board) -> i32 {
    let zone_clearance = |zone: &Zone| if zone.is_rule_area { 0 } else { zone.clearance };
    let mut worst = START_MARGIN;
    for zone in board.zones.iter() {
        worst = worst.max(zone_clearance(zone));
    }
    for (f, footprint) in board.footprints.iter().enumerate() {
        for pad in 0..footprint.pads.len() as u32 {
            if let Some((value, _)) = clearance_overrides(board, ItemId::Pad { footprint: f as u32, pad }) {
                worst = worst.max(value);
            }
        }
        for zone in &footprint.zones {
            worst = worst.max(zone_clearance(zone));
        }
    }
    worst
}

fn clipped(zone: &Zone, hull: &Box2I) -> Zone {
    let mut zone = zone.clone();
    for fill in zone.fills.values_mut() {
        let mut kept = Vec::new();
        let mut cut = ShapePolySet::new();
        for outline in &fill.outlines {
            let mut bbox = Box2I::default();
            bbox.compute(&outline.points);
            if !bbox.intersects(hull) {
                continue;
            }
            if hull.contains_box(&bbox) {
                kept.push(outline.clone());
                continue;
            }
            let points = clip_ring(&outline.points, hull);
            if points.len() >= 3 {
                cut.add_outline(&ShapeLineChain::from_points(&points, true));
            }
        }
        cut.boolean_add(&ShapePolySet::new());
        cut.fracture(false);
        kept.extend((0..cut.outline_count()).map(|index| {
            let points = cut.coutline(index).cpoints().to_vec();
            LineChain { shapes: vec![(SHAPE_IS_PT, SHAPE_IS_PT); points.len()], points, arcs: Vec::new(), closed: true }
        }));
        fill.outlines = kept;
        fill.islands.clear();
    }
    zone
}

fn clip_ring(points: &[V2], window: &Box2I) -> Vec<V2> {
    let mut ring = points.to_vec();
    for side in 0..4 {
        let input = std::mem::take(&mut ring);
        let Some(&last) = input.last() else { break };
        let inside = |p: V2| match side {
            0 => p.x >= window.left(),
            1 => p.x <= window.right(),
            2 => p.y >= window.top(),
            _ => p.y <= window.bottom(),
        };
        let crossing = |a: V2, b: V2| {
            let (ax, ay, bx, by) = (f64::from(a.x), f64::from(a.y), f64::from(b.x), f64::from(b.y));
            match side {
                0 | 1 => {
                    let x = if side == 0 { window.left() } else { window.right() };
                    V2::new(x, (ay + (f64::from(x) - ax) * (by - ay) / (bx - ax)).round() as i32)
                }
                _ => {
                    let y = if side == 2 { window.top() } else { window.bottom() };
                    V2::new((ax + (f64::from(y) - ay) * (bx - ax) / (by - ay)).round() as i32, y)
                }
            }
        };
        let mut previous = last;
        for &point in &input {
            match (inside(previous), inside(point)) {
                (true, true) => ring.push(point),
                (true, false) => ring.push(crossing(previous, point)),
                (false, true) => {
                    ring.push(crossing(previous, point));
                    ring.push(point);
                }
                (false, false) => {}
            }
            previous = point;
        }
    }
    ring
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ring_is_cut_to_the_window() {
        let window = Box2I::by_corners(V2::new(0, 0), V2::new(10, 10));
        let mut square = clip_ring(&[V2::new(-10, -10), V2::new(20, -10), V2::new(20, 20), V2::new(-10, 20)], &window);
        square.sort_by_key(|p| (p.x, p.y));
        square.dedup();
        assert_eq!(square, [V2::new(0, 0), V2::new(0, 10), V2::new(10, 0), V2::new(10, 10)]);
        let triangle = clip_ring(&[V2::new(5, 5), V2::new(15, 5), V2::new(5, 15)], &window);
        assert_eq!(triangle, [V2::new(5, 10), V2::new(5, 5), V2::new(10, 5), V2::new(10, 10), V2::new(10, 10)]);
        assert!(clip_ring(&[V2::new(20, 20), V2::new(30, 20), V2::new(30, 30)], &window).is_empty());
    }
}
