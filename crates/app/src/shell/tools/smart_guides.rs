use kelvin_app::canvas::guides::{self, Extent, Gap, Guided, Line, Target};
use kelvin_engine::geom::V2;
use kelvin_engine::geom::box2::Box2I;
use kelvin_engine::kiid::Kiid;
use kelvin_engine::pcb::board::Board;
use kelvin_engine::pcb::expr::item::ItemId;
use kelvin_engine::pcb::footprint::Footprint;
use kelvin_engine::pcb::footprint_bbox::pcb_text_bbox;
use kelvin_engine::pcb::item::Drawing;
use kelvin_engine::pcb::item_bbox::{footprint_bbox, pad_bbox};
use kelvin_engine::pcb::layer::{B_CRTYD, B_CU, B_FAB, EDGE_CUTS, F_CRTYD, F_FAB, Lset, PcbLayerId};
use kelvin_engine::pcb::shape::ShapeType;
use kelvin_engine::pcb::text::Text;
use rune::{El, LineCap, Shape, canvas, el, text};

use super::super::model::length_text;
use super::super::pcb::visible_layers;
use super::super::{BOARD, State, View};
use super::{board, canvas as view_of, screen, world};
use crate::theme::{motion, radius, text as ty};

const REACH_POINTS: f64 = 6.0;
const SMALLEST_REACH_POINTS: f64 = 2.0;
const NEARBY_POINTS: f64 = 360.0;
const VISIBLE_POINTS: f64 = 5.0;
const CANDIDATES: usize = 32;
const SEGMENT_NM: i64 = 2_000_000;
const MARK: f32 = 3.0;
const TICK: f32 = 4.0;
const SMALLEST_GAP: f32 = 3.0;
const HALO: f32 = 3.0;

pub struct Smart {
    revision: u64,
    moving: Extent,
    parts: Vec<Target>,
    outline: Vec<Target>,
}

#[derive(Clone, Copy, PartialEq)]
enum Side {
    Front,
    Back,
}

fn side_of(layer: PcbLayerId) -> Side {
    if layer.is_back() { Side::Back } else { Side::Front }
}

fn extent(b: Box2I) -> Extent {
    Extent::new(b.origin(), b.end())
}

fn merged(boxes: impl Iterator<Item = Box2I>) -> Option<Box2I> {
    boxes.reduce(|mut all, next| {
        all.merge(&next);
        all
    })
}

fn shapes_on<'a>(board: &'a Board, fp: &'a Footprint, layer: PcbLayerId) -> impl Iterator<Item = Box2I> + 'a {
    fp.drawings.iter().filter_map(move |drawing| match drawing {
        Drawing::Shape(shape) if shape.layer == layer => {
            let mut b = shape.base.bounding_box(board.design.max_error);
            b.inflate_by(-(shape.base.stroke.width.max(0) / 2));
            Some(b)
        }
        _ => None,
    })
}

fn body(board: &Board, fp: &Footprint) -> Option<Extent> {
    let back = fp.layer == B_CU;
    let courtyard = merged(shapes_on(board, fp, if back { B_CRTYD } else { F_CRTYD }));
    let found = courtyard
        .or_else(|| merged(fp.pads.iter().map(|pad| pad_bbox(pad, board.design.max_error)).chain(shapes_on(board, fp, if back { B_FAB } else { F_FAB }))))
        .or_else(|| footprint_bbox(board, fp, false))?;
    Some(Extent { origin: Some(fp.pos), ..extent(found) })
}

fn text_extent(board: &Board, fp: Option<&Footprint>, text: &Text) -> Extent {
    Extent { origin: Some(text.base.pos), ..extent(pcb_text_bbox(board, fp, text)) }
}

enum Carried {
    Part(Extent, Side),
    Words(Extent, PcbLayerId, Option<usize>),
}

fn carried(board: &Board, item: ItemId) -> Option<Carried> {
    match item {
        ItemId::Footprint(f) => {
            let fp = board.footprints.get(f as usize)?;
            Some(Carried::Part(body(board, fp)?, side_of(fp.layer)))
        }
        ItemId::Field { footprint, field } => {
            let fp = board.footprints.get(footprint as usize)?;
            let words = &fp.fields.get(field as usize)?.text;
            Some(Carried::Words(text_extent(board, Some(fp), words), words.layer, Some(footprint as usize)))
        }
        ItemId::FpDrawing { footprint, drawing } => {
            let fp = board.footprints.get(footprint as usize)?;
            let Drawing::Text(words) = fp.drawings.get(drawing as usize)? else { return None };
            Some(Carried::Words(text_extent(board, Some(fp), words), words.layer, Some(footprint as usize)))
        }
        ItemId::Drawing(d) => {
            let Drawing::Text(words) = board.drawings.get(d as usize)? else { return None };
            Some(Carried::Words(text_extent(board, None, words), words.layer, None))
        }
        _ => None,
    }
}

pub fn prepare(s: &State, ids: &[Kiid], kept: Option<Box<Smart>>) -> Option<Box<Smart>> {
    if s.ui.view != View::Board {
        return None;
    }
    let revision = s.engine.as_ref()?.revision();
    if let Some(kept) = kept.filter(|kept| kept.revision == revision) {
        return Some(kept);
    }
    let host = board::host(s)?;
    let b = host.board;
    let mut moving: Option<Extent> = None;
    let mut origin = None;
    let mut count = 0;
    let mut sides = Vec::new();
    let mut word_layers = Vec::new();
    let mut owners = Vec::new();
    for id in ids {
        let Some(item) = board::item_by_uuid(s, &host, id) else { continue };
        let found = match carried(b, item) {
            Some(Carried::Part(extent, side)) => {
                sides.push(side);
                extent
            }
            Some(Carried::Words(extent, layer, owner)) => {
                word_layers.push(layer);
                owners.extend(owner);
                extent
            }
            None => continue,
        };
        count += 1;
        origin = found.origin;
        moving = Some(moving.map_or(found, |all| all.union(found)));
    }
    let mut moving = moving?;
    moving.origin = origin.filter(|_| count == 1);
    let skip: std::collections::HashSet<&Kiid> = ids.iter().collect();
    let shown = visible_layers(&s.doc.layers);
    let only_words = sides.is_empty();
    let mut parts = Vec::new();
    for (f, fp) in b.footprints.iter().enumerate() {
        let wanted = if only_words { owners.contains(&f) } else { sides.contains(&side_of(fp.layer)) };
        if !wanted || !board::footprint_shown(&host, f) || skip.contains(&fp.uuid) {
            continue;
        }
        if let Some(extent) = body(b, fp) {
            let extent = if only_words { Extent { origin: None, ..extent } } else { extent };
            parts.push(Target { extent, axes: [true; 2], spaced: !only_words });
        }
    }
    if only_words {
        parts.extend(words(b, &word_layers, shown, &skip).map(|extent| Target { extent, axes: [true; 2], spaced: false }));
    }
    let mut outline = if shown.contains(EDGE_CUTS) && !only_words { outline(b) } else { Vec::new() };
    if s.appearance.flipped {
        moving = moving.mirrored_x();
        for target in parts.iter_mut().chain(&mut outline) {
            target.extent = target.extent.mirrored_x();
        }
    }
    Some(Box::new(Smart { revision, moving, parts, outline }))
}

fn words<'a>(b: &'a Board, layers: &'a [PcbLayerId], shown: Lset, skip: &'a std::collections::HashSet<&Kiid>) -> impl Iterator<Item = Extent> + 'a {
    let seen = move |words: &Text| words.base.visible && shown.contains(words.layer) && layers.contains(&words.layer) && !skip.contains(&words.uuid);
    let of_parts = b.footprints.iter().filter(move |fp| !skip.contains(&fp.uuid)).flat_map(move |fp| {
        let fields = fp.fields.iter().map(|field| &field.text);
        let drawn = fp.drawings.iter().filter_map(|drawing| match drawing {
            Drawing::Text(words) => Some(words),
            _ => None,
        });
        fields.chain(drawn).filter(move |words| seen(words)).map(move |words| text_extent(b, Some(fp), words))
    });
    let on_board = b.drawings.iter().filter_map(move |drawing| match drawing {
        Drawing::Text(words) if seen(words) => Some(text_extent(b, None, words)),
        _ => None,
    });
    of_parts.chain(on_board)
}

fn outline(b: &Board) -> Vec<Target> {
    let drawings = b.drawings.iter().chain(b.footprints.iter().flat_map(|fp| fp.drawings.iter()));
    let mut whole: Option<Extent> = None;
    let mut edges = Vec::new();
    let mut side = |from: V2, to: V2| {
        let upright = from.x == to.x && i64::from(to.y - from.y).abs() >= SEGMENT_NM;
        let level = from.y == to.y && i64::from(to.x - from.x).abs() >= SEGMENT_NM;
        if upright || level {
            edges.push(Target { extent: Extent::new(from, to), axes: [upright, level], spaced: false });
        }
    };
    for drawing in drawings {
        let Drawing::Shape(shape) = drawing else { continue };
        if shape.layer != EDGE_CUTS {
            continue;
        }
        let mut found = shape.base.bounding_box(b.design.max_error);
        found.inflate_by(-(shape.base.stroke.width.max(0) / 2));
        whole = Some(whole.map_or(extent(found), |all| all.union(extent(found))));
        let (start, end) = (shape.base.start, shape.base.end);
        match shape.base.shape {
            ShapeType::Segment => side(start, end),
            ShapeType::Rectangle => {
                for corner in [V2::new(end.x, start.y), V2::new(start.x, end.y)] {
                    side(start, corner);
                    side(corner, end);
                }
            }
            ShapeType::Poly => {
                for ring in shape.base.poly.iter().filter_map(|polygon| polygon.first()) {
                    for (k, &from) in ring.points.iter().enumerate() {
                        side(from, ring.points[(k + 1) % ring.points.len()]);
                    }
                }
            }
            ShapeType::Arc | ShapeType::Circle | ShapeType::Bezier => {}
        }
    }
    edges.extend(whole.map(|extent| Target { extent, axes: [true; 2], spaced: false }));
    edges
}

fn distance(a: &Extent, b: &Extent) -> f64 {
    let gap = |a0: i32, a1: i32, b0: i32, b1: i32| (i64::from(b0) - i64::from(a1)).max(i64::from(a0) - i64::from(b1)).max(0) as f64;
    gap(a.lo.x, a.hi.x, b.lo.x, b.hi.x).hypot(gap(a.lo.y, a.hi.y, b.lo.y, b.hi.y))
}

fn on_screen(a: &Extent, window: &Extent) -> bool {
    a.lo.x <= window.hi.x && a.hi.x >= window.lo.x && a.lo.y <= window.hi.y && a.hi.y >= window.lo.y
}

pub fn solve(s: &State, smart: &Smart, raw: V2, grid: V2, magnet: [bool; 2]) -> Guided {
    let ppn = view_of(s).points_per_nm;
    let still = Guided { by: grid, ..Guided::default() };
    let wide = f64::from(smart.moving.hi.x - smart.moving.lo.x) * ppn;
    let tall = f64::from(smart.moving.hi.y - smart.moving.lo.y) * ppn;
    if wide.max(tall) < VISIBLE_POINTS {
        return still;
    }
    let reach = (wide.min(tall) / 2.0).clamp(SMALLEST_REACH_POINTS, REACH_POINTS);
    let [width, height] = view_of(s).viewport();
    let window = Extent::new(world(s, [0.0, 0.0]), world(s, [width as f32, height as f32]));
    let placed = smart.moving.moved(grid);
    let mut near: Vec<(f64, &Target)> = smart
        .parts
        .iter()
        .filter(|t| on_screen(&t.extent, &window) && f64::from((t.extent.hi.x - t.extent.lo.x).max(t.extent.hi.y - t.extent.lo.y)) * ppn >= VISIBLE_POINTS)
        .map(|t| (distance(&placed, &t.extent) * ppn, t))
        .filter(|(points, _)| *points <= NEARBY_POINTS)
        .collect();
    if near.len() > CANDIDATES {
        near.select_nth_unstable_by(CANDIDATES, |a, b| a.0.total_cmp(&b.0));
        near.truncate(CANDIDATES);
    }
    let targets: Vec<Target> = near.into_iter().map(|(_, t)| *t).chain(smart.outline.iter().filter(|t| on_screen(&t.extent, &window)).copied()).collect();
    guides::solve(&guides::Request { moving: smart.moving, targets: &targets, raw, grid, tolerance: (reach / ppn).round() as i32, magnet })
}

pub fn scene(s: &mut State, at: [f64; 2], points_per_mm: f64) {
    s.set_view(View::Board);
    s.canvases[BOARD].jump_to(([at[0] * 1e6, at[1] * 1e6], points_per_mm * 1e-6));
}

pub fn overlay(s: &State, guided: &Guided) -> Vec<El> {
    if guided.lines.is_empty() && guided.gaps.is_empty() {
        return Vec::new();
    }
    let color = s.theme.c.accent;
    let mut strokes: Vec<([f32; 2], [f32; 2])> = Vec::new();
    for line in &guided.lines {
        line_strokes(s, line, &mut strokes);
    }
    let mut labels = Vec::new();
    for (k, gap) in guided.gaps.iter().enumerate() {
        let (from, to) = gap_ends(s, gap);
        if (to[0] - from[0]).hypot(to[1] - from[1]) < SMALLEST_GAP {
            continue;
        }
        strokes.push((from, to));
        let side = if gap.axis == 0 { [0.0, TICK] } else { [TICK, 0.0] };
        for end in [from, to] {
            strokes.push(([end[0] - side[0], end[1] - side[1]], [end[0] + side[0], end[1] + side[1]]));
        }
        if !guided.gaps[..k].iter().any(|other| other.axis == gap.axis) {
            let middle = [(from[0] + to[0]) / 2.0, (from[1] + to[1]) / 2.0];
            let at = if gap.axis == 0 { [middle[0] - 22.0, middle[1] + TICK + 4.0] } else { [middle[0] + TICK + 4.0, middle[1] - 8.0] };
            let said = tidy(&length_text(i64::from(gap.to - gap.from), s.doc.cursor.units));
            labels.push(
                el().key(format!("guide-gap-{}", gap.axis))
                    .pin(Some(at[0].round()), Some(at[1].round()), None, None)
                    .px(4.0)
                    .radius(radius::KEYCAP)
                    .fill(s.theme.c.primary)
                    .transition(motion::at_once())
                    .instant_changes()
                    .child(text(said).font(ty::MICRO).color(s.theme.c.primary_ink)),
            );
        }
    }
    let halo = s.theme.c.ground.alpha(0.85);
    let under = strokes.iter().fold(Shape::new(), |shape, &(a, b)| shape.line(a, b, HALO, LineCap::Butt, halo));
    let shape = strokes.iter().fold(under, |shape, &(a, b)| shape.line(a, b, 1.0, LineCap::Butt, color));
    let mut out = vec![canvas(shape).key("smart-guides").pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).transition(motion::at_once())];
    out.extend(labels);
    out
}

fn tidy(said: &str) -> String {
    let Some((value, unit)) = said.split_once(' ') else { return said.to_owned() };
    if !value.contains('.') {
        return said.to_owned();
    }
    format!("{} {unit}", value.trim_end_matches('0').trim_end_matches('.'))
}

fn gap_ends(s: &State, gap: &Gap) -> ([f32; 2], [f32; 2]) {
    let at = |along: i32| screen(s, if gap.axis == 0 { V2::new(along, gap.cross) } else { V2::new(gap.cross, along) });
    (at(gap.from), at(gap.to))
}

fn line_strokes(s: &State, line: &Line, out: &mut Vec<([f32; 2], [f32; 2])>) {
    let at = |across: i32| screen(s, if line.axis == 0 { V2::new(line.at, across) } else { V2::new(across, line.at) });
    out.push((at(line.span[0]), at(line.span[1])));
    for &mark in &line.marks {
        let p = screen(s, mark);
        out.push(([p[0] - MARK, p[1] - MARK], [p[0] + MARK, p[1] + MARK]));
        out.push(([p[0] - MARK, p[1] + MARK], [p[0] + MARK, p[1] - MARK]));
    }
}

#[cfg(test)]
#[path = "smart_guides_tests.rs"]
pub(super) mod tests;
