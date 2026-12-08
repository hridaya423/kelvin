use kelvin_app::canvas::guides::{self, Extent, Gap, Guided, Line, Solid, Target};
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
use kelvin_engine::settings::layer_ids::{LAYER_FOOTPRINTS_BK, LAYER_FOOTPRINTS_FR};
use kelvin_engine::pcb::text::Text;
use rune::{El, LineCap, Shape, canvas, el, row, text};

use super::super::model::length_text;
use super::super::pcb::visible_layers;
use super::super::{BOARD, State, View};
use super::box_grid::BoxGrid;
use super::{board, canvas as view_of, screen, world};
use crate::theme::{motion, radius, text as ty};

const REACH_POINTS: f64 = 6.0;
const SMALLEST_REACH_POINTS: f64 = 2.0;
const NEARBY_POINTS: f64 = 360.0;
const VISIBLE_POINTS: f64 = 5.0;
const SEGMENT_NM: i64 = 2_000_000;
const MARK: f32 = 3.0;
const TICK: f32 = 5.0;
const LABEL_ROOM: [f32; 2] = [160.0, 24.0];
const SMALLEST_GAP: f32 = 3.0;
const LINE: f32 = 1.5;
const CASING: f32 = 4.5;
const BAND: f32 = 0.24;

pub struct Smart {
    made_for: Seen,
    moving: Extent,
    bodies: Vec<Solid>,
    parts: Vec<Part>,
    index: BoxGrid,
    outline: Vec<Target>,
}

#[derive(Clone, Copy, PartialEq)]
struct Seen {
    revision: u64,
    layers: Lset,
    footprints: [bool; 2],
    flipped: bool,
}

#[derive(Clone, Copy)]
struct Part {
    target: Target,
    back: bool,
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
    Part(Extent, bool),
    Words(Extent, PcbLayerId, Option<usize>),
}

fn carried(board: &Board, item: ItemId) -> Option<Carried> {
    match item {
        ItemId::Footprint(f) => {
            let fp = board.footprints.get(f as usize)?;
            Some(Carried::Part(body(board, fp)?, fp.layer.is_back()))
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
    let host = board::host(s)?;
    let made_for = Seen {
        revision: s.engine.as_ref()?.revision(),
        layers: visible_layers(&s.doc.layers),
        footprints: [host.pcb.element_visible(LAYER_FOOTPRINTS_FR), host.pcb.element_visible(LAYER_FOOTPRINTS_BK)],
        flipped: s.appearance.flipped,
    };
    if let Some(kept) = kept.filter(|kept| kept.made_for == made_for) {
        return Some(kept);
    }
    let b = host.board;
    let mut moving: Option<Extent> = None;
    let mut origin = None;
    let mut count = 0;
    let mut bodies = Vec::new();
    let mut word_layers = Vec::new();
    let mut owners = Vec::new();
    for id in ids {
        let Some(item) = board::item_by_uuid(s, &host, id) else { continue };
        let found = match carried(b, item) {
            Some(Carried::Part(extent, back)) => {
                bodies.push(Solid { extent, back });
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
    let only_words = bodies.is_empty();
    let mut parts = Vec::new();
    for (f, fp) in b.footprints.iter().enumerate() {
        if (only_words && !owners.contains(&f)) || !board::footprint_shown(&host, f) || skip.contains(&fp.uuid) {
            continue;
        }
        let back = fp.layer.is_back();
        let under = !only_words && !bodies.iter().any(|body| body.back == back);
        if let Some(extent) = body(b, fp) {
            let extent = if only_words { Extent { origin: None, ..extent } } else { extent };
            parts.push(Part { target: Target { extent, axes: [true; 2], spaced: !only_words && !under, centres_only: under }, back });
        }
    }
    if only_words {
        parts.extend(words(b, &word_layers, made_for.layers, &skip).map(|extent| Part { target: Target { extent, axes: [true; 2], spaced: false, centres_only: false }, back: false }));
    }
    let mut outline = if made_for.layers.contains(EDGE_CUTS) && !only_words { outline(b) } else { Vec::new() };
    if made_for.flipped {
        moving = moving.mirrored_x();
        let extents = bodies.iter_mut().map(|body| &mut body.extent).chain(parts.iter_mut().map(|part| &mut part.target.extent)).chain(outline.iter_mut().map(|target| &mut target.extent));
        for extent in extents {
            *extent = extent.mirrored_x();
        }
    }
    let index = indexed(&parts);
    Some(Box::new(Smart { made_for, moving, bodies, parts, index, outline }))
}

fn words<'a>(b: &'a Board, layers: &'a [PcbLayerId], shown: Lset, skip: &'a std::collections::HashSet<&Kiid>) -> impl Iterator<Item = Extent> + 'a {
    let seen = move |words: &Text| words.base.visible && shown.contains(words.layer) && layers.contains(&words.layer) && !skip.contains(&words.uuid);
    let of_parts = b.footprints.iter().filter(move |fp| !skip.contains(&fp.uuid)).flat_map(move |fp| {
        let fields = fp.fields.iter().map(|field| &field.text);
        let drawn = fp.drawings.iter().filter_map(|drawing| match drawing {
            Drawing::Text(words) => Some(&**words),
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
            edges.push(Target { extent: Extent::new(from, to), axes: [upright, level], spaced: false, centres_only: false });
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
    edges.extend(whole.map(|extent| Target { extent, axes: [true; 2], spaced: false, centres_only: false }));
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
    let (targets, obstacles) = near(smart, smart.moving.moved(grid), window, ppn);
    guides::solve(&guides::Request { moving: smart.moving, targets: &targets, bodies: &smart.bodies, obstacles: &obstacles, raw, grid, tolerance: (reach / ppn).round() as i32, magnet })
}

fn indexed(parts: &[Part]) -> BoxGrid {
    BoxGrid::of(parts.iter().map(|part| {
        let Extent { lo, hi, .. } = part.target.extent;
        Some(([lo.x.into(), lo.y.into()], [hi.x.into(), hi.y.into()]))
    }))
}

fn candidates(smart: &Smart, placed: Extent, ppn: f64) -> Vec<u32> {
    let reach = (NEARBY_POINTS / ppn).ceil() as i64 + 1;
    smart.index.near([i64::from(placed.lo.x) - reach, i64::from(placed.lo.y) - reach], [i64::from(placed.hi.x) + reach, i64::from(placed.hi.y) + reach])
}

fn near(smart: &Smart, placed: Extent, window: Extent, ppn: f64) -> (Vec<Target>, Vec<Solid>) {
    let mut targets = Vec::new();
    let mut obstacles = Vec::new();
    for Part { target, back } in candidates(smart, placed, ppn).into_iter().map(|at| smart.parts[at as usize]) {
        let extent = target.extent;
        if distance(&placed, &extent) * ppn > NEARBY_POINTS {
            continue;
        }
        if target.spaced {
            obstacles.push(Solid { extent, back });
        }
        let size = f64::from((extent.hi.x - extent.lo.x).max(extent.hi.y - extent.lo.y)) * ppn;
        if on_screen(&extent, &window) && size >= VISIBLE_POINTS && (!target.centres_only || placed.touches(&extent)) {
            targets.push(target);
        }
    }
    targets.extend(smart.outline.iter().filter(|t| on_screen(&t.extent, &window)).copied());
    (targets, obstacles)
}

pub fn scene(s: &mut State, at: [f64; 2], points_per_mm: f64) {
    s.set_view(View::Board);
    s.canvases[BOARD].jump_to(([at[0] * 1e6, at[1] * 1e6], points_per_mm * 1e-6));
}

pub fn gap_scene(s: &mut State, gap: i32, axis: usize, points_per_mm: f64) {
    const ROW: V2 = V2::new(150_000_000, 20_000_000);
    const ASIDE: i32 = 8_000_000;
    s.set_view(View::Board);
    let Some(board) = s.engine.as_ref().and_then(|engine| engine.design().board.as_ref()).map(|(_, board)| board) else { return };
    let named = |name: &str| board.footprints.iter().find(|fp| fp.reference() == name).and_then(|fp| Some((fp.uuid, body(board, fp)?)));
    let (Some(low), Some(high), Some(moved)) = (named("R1"), named("R2"), named("R3")) else { return };
    let size = if axis == 0 { moved.1.hi.x - moved.1.lo.x } else { moved.1.hi.y - moved.1.lo.y };
    let at = |along: i32, across: i32| if axis == 0 { V2::new(ROW.x + along, ROW.y + across) } else { V2::new(ROW.x + across, ROW.y + along) };
    let places = [(low, at(-(size + gap), 0)), (high, at(size + gap, 0)), (moved, at(0, ASIDE))];
    for ((id, extent), centre) in places {
        let by = centre - V2::new(extent.lo.x / 2 + extent.hi.x / 2, extent.lo.y / 2 + extent.hi.y / 2);
        s.engine_call(kelvin_engine::core::Call { command: "item.move".into(), args: serde_json::json!({ "ids": [id.to_string()], "dx": by.x, "dy": by.y }) });
    }
    s.canvases[BOARD].set_viewport([1440.0, 900.0]);
    s.canvases[BOARD].jump_to(([f64::from(ROW.x), f64::from(ROW.y)], points_per_mm * 1e-6));
    let Some(from) = s.engine.as_ref().and_then(|engine| engine.design().board.as_ref()).and_then(|(_, board)| board.footprints.iter().find(|fp| fp.uuid == moved.0)).map(|fp| fp.pos) else { return };
    s.set_selection([moved.0].into_iter().collect());
    s.ui.pointer = Some(screen(s, from));
    s.run(super::super::keymap::Action::Move);
    let point = screen(s, from - at(0, ASIDE) + at(0, 0));
    s.ui.pointer = Some(point);
    super::edit::moved(s, point, rune::Mods::default());
}

pub fn overlay(s: &State, guided: &Guided) -> Vec<El> {
    if guided.lines.is_empty() && guided.gaps.is_empty() {
        return Vec::new();
    }
    let color = s.theme.c.guide;
    let mut bands = Shape::new();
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
        let corner = |along: i32, across: i32| screen(s, if gap.axis == 0 { V2::new(along, across) } else { V2::new(across, along) });
        let [low, high] = gap.span;
        bands = bands.fill(vec![corner(gap.from, low), corner(gap.to, low), corner(gap.to, high), corner(gap.from, high)], color.alpha(BAND));
        strokes.push((from, to));
        let side = if gap.axis == 0 { [0.0, TICK] } else { [TICK, 0.0] };
        for end in [from, to] {
            strokes.push(([end[0] - side[0], end[1] - side[1]], [end[0] + side[0], end[1] + side[1]]));
        }
        if !guided.gaps[..k].iter().any(|other| other.axis == gap.axis) {
            let middle = [(from[0] + to[0]) / 2.0, (from[1] + to[1]) / 2.0];
            let said = tidy(&length_text(i64::from(gap.to - gap.from), s.doc.cursor.units));
            let label = el().key(format!("guide-gap-{}", gap.axis))
                .px(4.0)
                .radius(radius::KEYCAP)
                .fill(color)
                .transition(motion::at_once())
                .instant_changes()
                .child(text(said).font(ty::MICRO).color(s.theme.c.guide_ink));
            labels.push(centred_on(middle, gap.axis).child(label));
        }
    }
    let casing = s.theme.c.ground;
    let under = strokes.iter().fold(bands, |shape, &(a, b)| shape.line(a, b, CASING, LineCap::Round, casing));
    let shape = strokes.iter().fold(under, |shape, &(a, b)| shape.line(a, b, LINE, LineCap::Butt, color));
    let mut out = vec![canvas(shape).key("smart-guides").pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).transition(motion::at_once())];
    out.extend(labels);
    out
}

fn centred_on([x, y]: [f32; 2], axis: usize) -> El {
    let holder = row().key(format!("guide-gap-room-{axis}")).transition(motion::at_once()).instant_changes();
    if axis == 0 {
        holder.pin(Some((x - LABEL_ROOM[0] / 2.0).round()), Some((y + TICK + 4.0).round()), None, None).w(LABEL_ROOM[0]).justify_center()
    } else {
        holder.pin(Some((x + TICK + 4.0).round()), Some((y - LABEL_ROOM[1] / 2.0).round()), None, None).h(LABEL_ROOM[1]).items_center()
    }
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
