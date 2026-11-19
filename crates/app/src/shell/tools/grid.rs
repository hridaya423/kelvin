// Port of KiCad 10.0.8 common/tool/grid_helper.cpp (Align, computeNearest), pcbnew/tools/pcb_grid_helper.cpp
// (BestSnapAnchor, computeAnchors with the magnetic settings KiCad ships: graphics on, pads and tracks only in the
// track tool) and common/preview_items/snap_indicator.cpp with common/origin_viewitem.cpp (the snap marker).

use std::collections::BTreeSet;

use kelvin_engine::geom::V2;
use kelvin_engine::kiid::Kiid;
use kelvin_engine::geom::point_types::{PT_CENTER, PT_CORNER, PT_END, PT_MID, PT_NONE, PT_QUADRANT};
use kelvin_engine::pcb::board::Board;
use kelvin_engine::pcb::expr::item::ItemId;
use kelvin_engine::pcb::shape::{EdaShape, ShapeType};
use kelvin_engine::properties::ItemRef;
use rune::{Color, El, LineCap, Mods, Shape, canvas};

use super::super::{BOARD, State};
use super::{board, per_point, screen};

/// `BestSnapAnchor`'s `snapSize`, in pixels.
const SNAP_SIZE: f64 = 25.0;
/// `ADVANCED_CFG::m_SnapHysteresis`, in pixels.
const SNAP_HYSTERESIS: f64 = 5.0;
/// `SNAP_INDICATOR`'s size, in pixels.
const INDICATOR: f32 = 16.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Anchor {
    pub pos: V2,
    pub types: i32,
}

impl Anchor {
    fn distance(self, at: V2) -> f64 {
        f64::from(self.pos.x - at.x).hypot(f64::from(self.pos.y - at.y))
    }
}

/// `GRID_HELPER::computeNearest`: the grid point nearest `p`.
pub fn align(p: V2, grid: f64, origin: V2) -> V2 {
    if grid <= 0.0 {
        return p;
    }
    let axis = |v: i32, o: i32| ((f64::from(v - o) / grid).round() * grid).round() as i32 + o;
    V2::new(axis(p.x, origin.x), axis(p.y, origin.y))
}

/// The snap state that outlives one pointer event: `GRID_HELPER::m_snapItem`.
#[derive(Clone, Copy, Debug, Default)]
pub struct Snapper {
    pub item: Option<Anchor>,
}

/// Where the cursor snaps: the held anchor while the cursor stays near it, else the nearest anchor in reach, else the
/// grid. Shift turns object snapping off; Ctrl (Cmd on macOS) turns grid snapping off. Anchors come from the top-level
/// items for which `keep` holds, as `BestSnapAnchor` skips the items that move.
pub fn best_snap(s: &State, at: V2, mods: Mods, snapper: &mut Snapper, keep: &dyn Fn(Kiid) -> bool) -> (V2, Option<Anchor>) {
    let editor = super::editor(s);
    let use_grid = !mods.cmd;
    let pixel = per_point(s);
    let grid = s.grid() as f64 / editor.nm_per_iu();
    let snap_scale = SNAP_SIZE * pixel;
    let snap_range = if use_grid { snap_scale.min(grid) } else { snap_scale }.round();
    let hysteresis = (SNAP_HYSTERESIS * pixel).round();
    let (snap_in, snap_out) = ((snap_range - hysteresis).max(0.0), snap_range + hysteresis);
    let nearest_grid = if use_grid { align(at, grid, editor.grid_origin(s)) } else { at };
    if mods.shift {
        snapper.item = None;
        return (nearest_grid, None);
    }
    let half = (snap_range / 2.0) as i32;
    let anchors = editor.anchors(s, V2::new(at.x - half, at.y - half), V2::new(at.x + half, at.y + half), keep);
    if let Some(held) = snapper.item {
        if held.distance(at) <= snap_out {
            return (held.pos, Some(held));
        }
        snapper.item = None;
    }
    let nearest = anchors.into_iter().min_by(|a, c| a.distance(at).total_cmp(&c.distance(at)));
    match nearest {
        Some(anchor) if anchor.distance(at) <= snap_in => {
            snapper.item = Some(anchor);
            (anchor.pos, Some(anchor))
        }
        _ => (nearest_grid, None),
    }
}

/// `queryVisible` and `computeAnchors` over the drawn board items whose boxes meet `lo`..`hi`: the snappable anchors.
pub fn board_anchors(s: &State, lo: V2, hi: V2, keep: &dyn Fn(Kiid) -> bool) -> Vec<Anchor> {
    let (Some(pcb), Some((_, b))) = (&s.pcb, s.engine.as_ref().and_then(|e| e.design().board.as_ref())) else { return Vec::new() };
    let scene = &s.canvases[BOARD].scene;
    let top = |item: ItemId| item.parent_footprint().map_or(item, |f| ItemId::Footprint(f as u32)).uuid(b);
    let mut items: Vec<ItemId> = scene.query(lo, hi).into_iter().filter_map(|h| pcb.item_of(h).and_then(board::engine_item)).filter(|&i| keep(top(i))).collect();
    items.sort();
    items.dedup();
    let footprints: BTreeSet<usize> = items.iter().filter_map(|i| i.parent_footprint()).collect();
    let mut out = Vec::new();
    for f in footprints {
        footprint_anchors(s, b, f, &mut out);
    }
    for item in items {
        item_anchors(b, item, &mut out);
    }
    for anchor in &mut out {
        anchor.pos = board::mirror(s, anchor.pos);
    }
    out
}

/// The anchors of a footprint itself: its points, its position, and the centre of its box when that lies more than a
/// grid step from the position.
fn footprint_anchors(s: &State, b: &Board, f: usize, out: &mut Vec<Anchor>) {
    let fp = &b.footprints[f];
    out.extend(fp.points.iter().map(|p| Anchor { pos: p.pos, types: PT_CENTER }));
    out.push(Anchor { pos: fp.pos, types: PT_CENTER });
    let Some(pcb) = &s.pcb else { return };
    let scene = &s.canvases[BOARD].scene;
    let parts = (0..fp.pads.len()).map(|p| kelvin_render::pcb::ItemId::FpPad(f, p)).chain((0..fp.drawings.len()).map(|d| kelvin_render::pcb::ItemId::FpDrawing(f, d)));
    if let Some((lo, hi)) = parts.filter_map(|part| super::super::sheets::box_of(scene, pcb.handles(part))).reduce(super::super::sheets::join) {
        let center = board::mirror(s, V2::new(lo.x + (hi.x - lo.x) / 2, lo.y + (hi.y - lo.y) / 2));
        let grid = s.grid() as f64;
        if f64::from(center.x - fp.pos.x).hypot(f64::from(center.y - fp.pos.y)) > grid * std::f64::consts::SQRT_2 {
            out.push(Anchor { pos: center, types: PT_CENTER });
        }
    }
}

fn item_anchors(b: &Board, item: ItemId, out: &mut Vec<Anchor>) {
    match item.view(b) {
        ItemRef::PcbShape(shape) => shape_anchors(&shape.base, out),
        ItemRef::PcbTextBox(textbox) => shape_anchors(&textbox.shape, out),
        ItemRef::Target(target) => out.push(Anchor { pos: target.pos, types: PT_CENTER }),
        ItemRef::Point(point) => out.push(Anchor { pos: point.pos, types: PT_CENTER }),
        ItemRef::Zone(zone) => out.extend(zone.outline.iter().flat_map(|chain| chain.points.iter()).map(|&pos| Anchor { pos, types: PT_CORNER })),
        ItemRef::Dimension(dimension) => out.extend([dimension.start, dimension.end].map(|pos| Anchor { pos, types: PT_NONE })),
        _ => {}
    }
}

/// `handleShape` of `computeAnchors`.
fn shape_anchors(shape: &EdaShape, out: &mut Vec<Anchor>) {
    let mid = |a: V2, c: V2| V2::new(a.x + (c.x - a.x) / 2, a.y + (c.y - a.y) / 2);
    let (start, end) = (shape.start, shape.end);
    match shape.shape {
        ShapeType::Circle => {
            let r = f64::from(end.x - start.x).hypot(f64::from(end.y - start.y)).round() as i32;
            out.push(Anchor { pos: start, types: PT_CENTER });
            out.extend([V2::new(start.x - r, start.y), V2::new(start.x + r, start.y), V2::new(start.x, start.y - r), V2::new(start.x, start.y + r)].map(|pos| Anchor { pos, types: PT_QUADRANT }));
        }
        ShapeType::Arc => {
            out.extend([Anchor { pos: start, types: PT_END }, Anchor { pos: end, types: PT_END }, Anchor { pos: shape.arc_mid(), types: PT_MID }, Anchor { pos: shape.arc_center, types: PT_CENTER }]);
        }
        ShapeType::Rectangle => {
            let corners = [start, V2::new(end.x, start.y), end, V2::new(start.x, end.y)];
            out.push(Anchor { pos: mid(start, end), types: PT_CENTER });
            for k in 0..4 {
                out.push(Anchor { pos: corners[k], types: PT_CORNER });
                out.push(Anchor { pos: mid(corners[k], corners[(k + 1) % 4]), types: PT_MID });
            }
        }
        ShapeType::Segment => out.extend([Anchor { pos: start, types: PT_END }, Anchor { pos: end, types: PT_END }, Anchor { pos: mid(start, end), types: PT_MID }]),
        ShapeType::Poly => out.extend(shape.poly.iter().flatten().flat_map(|chain| chain.points.iter()).map(|&pos| Anchor { pos, types: PT_CORNER })),
        ShapeType::Bezier => out.extend([Anchor { pos: start, types: PT_END }, Anchor { pos: end, types: PT_END }]),
    }
}

/// `SNAP_INDICATOR::ViewDraw`: the circle and cross of the origin marker at the anchor, with the icon of its type to the
/// lower right.
pub fn indicator(s: &State, anchor: Anchor, color: Color) -> Shape {
    let p = screen(s, anchor.pos);
    let r = INDICATOR;
    let ring = |c: [f32; 2], radius: f32| (0..=32).map(|k| {
        let a = k as f32 / 32.0 * std::f32::consts::TAU;
        [c[0] + radius * a.cos(), c[1] + radius * a.sin()]
    }).collect::<Vec<_>>();
    let line = |shape: Shape, a: [f32; 2], b: [f32; 2]| shape.line(a, b, 1.0, LineCap::Butt, color);
    let mut shape = Shape::new().stroke_with(ring(p, r), false, 1.0, LineCap::Butt, color);
    shape = line(shape, [p[0] - r, p[1]], [p[0] + r, p[1]]);
    shape = line(shape, [p[0], p[1] - r], [p[0], p[1] + r]);
    let icon = [p[0] + 24.0, p[1] + 10.0];
    let node_radius = INDICATOR / 8.0;
    let node = |shape: Shape, c: [f32; 2]| shape.fill(ring(c, node_radius), color);
    let size = INDICATOR;
    if anchor.types & PT_CORNER != 0 {
        let corner = [icon[0] - size / 2.0 + node_radius, icon[1] - size / 2.0 + node_radius];
        shape = line(shape, corner, [corner[0] + size - node_radius, corner[1]]);
        shape = line(shape, corner, [corner[0], corner[1] + size - node_radius]);
        shape = node(shape, corner);
    } else if anchor.types & PT_END != 0 {
        let start = [icon[0] - (size / 2.0 - node_radius), icon[1]];
        shape = node(shape, start);
        shape = line(shape, start, [start[0] + size - node_radius, start[1]]);
    } else if anchor.types & PT_MID != 0 {
        shape = node(shape, icon);
        shape = line(shape, [icon[0] - size / 2.0, icon[1]], [icon[0] + size / 2.0, icon[1]]);
    } else if anchor.types & PT_CENTER != 0 {
        shape = shape.stroke_with(ring(icon, size / 4.0), false, 1.0, LineCap::Butt, color);
        shape = line(shape, [icon[0] - size / 2.0, icon[1]], [icon[0] + size / 2.0, icon[1]]);
        shape = line(shape, [icon[0], icon[1] - size / 2.0], [icon[0], icon[1] + size / 2.0]);
    } else if anchor.types & PT_QUADRANT != 0 {
        let quad = [icon[0], icon[1] - (size / 2.0 - node_radius)];
        let radius = size - node_radius * 2.0;
        let center = [quad[0], quad[1] + radius];
        let arc: Vec<[f32; 2]> = (0..=24).map(|k| {
            let a = (-160.0 + 140.0 * k as f32 / 24.0).to_radians();
            [center[0] + radius * a.cos(), center[1] + radius * a.sin()]
        }).collect();
        shape = node(shape, quad).stroke_with(arc, false, 1.0, LineCap::Butt, color);
    }
    shape
}

/// The snap marker over the canvas.
pub fn marker(s: &State, anchor: Anchor) -> El {
    canvas(indicator(s, anchor, s.theme.c.accent)).key("snap").pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn align_rounds_to_the_grid_about_the_origin() {
        assert_eq!(align(V2::new(1_240_000, -760_000), 500_000.0, V2::ZERO), V2::new(1_000_000, -1_000_000));
        assert_eq!(align(V2::new(1_260_000, 0), 500_000.0, V2::new(10, 0)), V2::new(1_500_010, 0));
    }
}
