// Port of KiCad 10.0.8 pcbnew/tools/pcb_selection_tool.cpp: the collector of selectPoint over the hits of the board
// scene (Selectable for footprint children, itemPassesFilter, the subtractive filter), GuessSelectionCandidates with
// hitTestDistance and FOOTPRINT::GetCoverageArea and CoverageRatio, the candidates of SelectMultiple, and
// selectAllItemsOnNet; with the menu text of SELECTION_TOOL::doSelectionMenu.

use std::collections::{BTreeSet, HashMap, HashSet};

use kelvin_engine::geom::V2;
use kelvin_engine::geom::box2::Box2I;
use kelvin_engine::kiid::Kiid;
use kelvin_engine::libeval::units::EdaUnits;
use kelvin_engine::pcb::board::Board;
use kelvin_engine::pcb::drc::describe::item_description;
use kelvin_engine::pcb::expr::item::ItemId;
use kelvin_engine::pcb::item::{PCB_ARC_T, PCB_BARCODE_T, PCB_FIELD_T, PCB_PAD_T, PCB_SHAPE_T, PCB_TABLE_T, PCB_TABLECELL_T, PCB_TEXT_T, PCB_TEXTBOX_T, PCB_TRACE_T, PCB_VIA_T};
use kelvin_engine::pcb::item_bbox::footprint_bbox;
use kelvin_engine::pcb::layer::{B_CU, B_SILKS, F_CU, F_SILKS, PcbLayerId};
use kelvin_engine::pcb::polyline::LineChain;
use kelvin_engine::pcb::shape::ShapeType;
use kelvin_engine::properties::ItemRef;
use kelvin_engine::settings::layer_ids::{LAYER_FOOTPRINTS_BK, LAYER_FOOTPRINTS_FR};
use kelvin_render::pcb::{ItemId as Painted, board_items};
use kelvin_render::Handle;

use super::super::model::Units;
use super::super::pcb::{FootprintBoxes, Pcb};
use super::super::sheets::box_of;
use super::super::{BOARD, State};
use super::filter::{BOARD_ROWS, BoardKind, Row};
use super::grid::{self, Anchor};
use super::select::{self, Area, Candidate, Modifiers, Picked};
use super::{Editor, Moving};

/// `MAX_SLOP` of `GuessSelectionCandidates`, in pixels.
const MAX_SLOP: f64 = 5.0;
const SIZE_RATIO: f64 = 1.5;
const MAX_COVER_RATIO: f64 = 0.70;

/// One item of the collector.
struct Hit {
    item: ItemId,
    distance: f64,
    handles: Vec<Handle>,
    bounds: (V2, V2),
    /// For a footprint, the boxes of its pads and text, which `CoverageRatio` counts as covered.
    cover: Vec<(V2, V2)>,
}

/// The board item that a painted item is, in the engine's terms.
pub fn engine_item(painted: Painted) -> Option<ItemId> {
    let n = |i: usize| i as u32;
    Some(match painted {
        Painted::Track(i) => ItemId::Track(n(i)),
        Painted::Drawing(i) => ItemId::Drawing(n(i)),
        Painted::Zone(i) => ItemId::Zone(n(i)),
        Painted::Point(i) => ItemId::Point(n(i)),
        Painted::Footprint(f) => ItemId::Footprint(n(f)),
        Painted::FpPad(f, p) => ItemId::Pad { footprint: n(f), pad: n(p) },
        Painted::FpDrawing(f, d) => ItemId::FpDrawing { footprint: n(f), drawing: n(d) },
        Painted::FpField(f, k) => ItemId::Field { footprint: n(f), field: n(k) },
        Painted::FpZone(f, z) => ItemId::FpZone { footprint: n(f), zone: n(z) },
        Painted::FpPoint(f, p) => ItemId::FpPoint { footprint: n(f), point: n(p) },
        Painted::BoardOutline => return None,
    })
}

/// The painted items of a footprint and of its children.
fn footprint_parts(board: &Board, f: usize) -> impl Iterator<Item = Painted> + '_ {
    let fp = &board.footprints[f];
    std::iter::once(Painted::Footprint(f))
        .chain((0..fp.pads.len()).map(move |p| Painted::FpPad(f, p)))
        .chain((0..fp.drawings.len()).map(move |d| Painted::FpDrawing(f, d)))
        .chain((0..fp.zones.len()).map(move |z| Painted::FpZone(f, z)))
        .chain((0..fp.points.len()).map(move |p| Painted::FpPoint(f, p)))
}

/// Each footprint's box without its text (`FOOTPRINT::GetBoundingBox( false )`) and with its fields, from the boxes
/// the scene drew.
/// `FOOTPRINT::GetBoundingBox( false )` and `GetBoundingBox( true )` of each footprint, in scene coordinates.
fn footprint_boxes<'a>(pcb: &'a Pcb, board: &Board) -> &'a [FootprintBoxes] {
    pcb.footprint_boxes.get_or_init(|| {
        let side = pcb.side();
        let shown = |b: Box2I| {
            let (a, c) = (side(V2::new(b.left(), b.top())), side(V2::new(b.right(), b.bottom())));
            (V2::new(a.x.min(c.x), a.y.min(c.y)), V2::new(a.x.max(c.x), a.y.max(c.y)))
        };
        board.footprints.iter().map(|fp| (footprint_bbox(board, fp, false).map(shown), footprint_bbox(board, fp, true).map(shown))).collect()
    })
}

fn footprint_box(pcb: &Pcb, board: &Board, f: usize) -> Option<(V2, V2)> {
    footprint_boxes(pcb, board).get(f).and_then(|b| b.0)
}

/// A board point or vector as the scene draws it, and back: the scene mirrors x while the board view is flipped.
pub fn mirror(s: &State, p: V2) -> V2 {
    if s.appearance.flipped { V2::new(-p.x, p.y) } else { p }
}

/// `GENERAL_COLLECTORS_GUIDE::IgnoreFootprintsOnBack` and `IgnoreFootprintsOnFront`: a footprint, and every item in it,
/// is not collected while the footprint layer of its side is hidden.
fn footprint_shown(pcb: &Pcb, board: &Board, f: usize) -> bool {
    let side = board.footprints[f].side();
    if side == B_CU {
        pcb.element_visible(LAYER_FOOTPRINTS_BK)
    } else if side == F_CU {
        pcb.element_visible(LAYER_FOOTPRINTS_FR)
    } else {
        true
    }
}

/// `Selectable` for a footprint child outside the footprint editor: only fields, pads and text select on their own.
fn selects_alone(board: &Board, item: ItemId) -> bool {
    item.parent_footprint().is_none() || matches!(item.kicad_type(board), PCB_FIELD_T | PCB_PAD_T | PCB_TEXT_T)
}

fn units(s: &State) -> EdaUnits {
    match s.doc.cursor.units {
        Units::Mm => EdaUnits::Mm,
        Units::Mil => EdaUnits::Mils,
    }
}

/// `doSelectionMenu`'s text of each candidate: `GetItemDescription( false )`, with the footprint's library id when two
/// footprints read the same.
fn candidates(board: &Board, hits: &[Hit], units: EdaUnits) -> Vec<Candidate> {
    let labels: Vec<String> = hits.iter().map(|h| item_description(board, h.item, units)).collect();
    hits.iter()
        .zip(&labels)
        .enumerate()
        .map(|(k, (hit, label))| {
            let twin = matches!(hit.item, ItemId::Footprint(_)) && labels.iter().enumerate().any(|(j, other)| j != k && other == label);
            let label = match hit.item {
                ItemId::Footprint(f) if twin => format!("{label} ({})", board.footprints[f as usize].fpid.format()),
                _ => label.clone(),
            };
            Candidate { id: hit.item.uuid(board), label, handles: hit.handles.clone() }
        })
        .collect()
}

/// `selectPoint`'s collector: the selectable items whose primitives pass within `accuracy` of `at`, with each
/// footprint whose box holds `at`.
pub fn point(s: &State, at: V2, accuracy: f64, mods: Modifiers) -> Picked {
    let (Some(pcb), Some((_, board))) = (&s.pcb, s.engine.as_ref().and_then(|e| e.design().board.as_ref())) else { return Picked::default() };
    let scene = &s.canvases[BOARD].scene;
    let reach = accuracy.round() as i32;
    let mut hits: Vec<Hit> = Vec::new();
    let mut found: HashMap<ItemId, usize> = HashMap::new();
    let mut add = |hits: &mut Vec<Hit>, item: ItemId, distance: f64, handles: &[Handle]| match found.get(&item) {
        Some(&k) => {
            hits[k].distance = hits[k].distance.min(distance);
            hits[k].handles.extend_from_slice(handles);
        }
        None => {
            found.insert(item, hits.len());
            hits.push(Hit { item, distance, handles: handles.to_vec(), bounds: (at, at), cover: Vec::new() });
        }
    };
    let t0 = std::time::Instant::now();
    let found_handles = scene.hit_test(at, reach);
    let t1 = std::time::Instant::now();
    let mut td = 0.0;
    for h in found_handles {
        let Some(item) = pcb.item_of(h).and_then(engine_item) else { continue };
        if item.parent_footprint().is_some_and(|f| !footprint_shown(pcb, board, f)) {
            continue;
        }
        let tq = std::time::Instant::now();
        let distance = scene.distance(h, at);
        td += tq.elapsed().as_secs_f64() * 1e3;
        if selects_alone(board, item) {
            add(&mut hits, item, distance, &[h]);
        }
        if let Some(f) = item.parent_footprint() {
            add(&mut hits, ItemId::Footprint(f as u32), distance, &[]);
        }
    }
    let grow = |(lo, hi): (V2, V2)| (V2::new(lo.x - reach, lo.y - reach), V2::new(hi.x + reach, hi.y + reach));
    for f in (0..board.footprints.len()).filter(|&f| footprint_shown(pcb, board, f)) {
        let Some(b) = footprint_box(pcb, board, f) else { continue };
        let (lo, hi) = grow(b);
        if at.x >= lo.x && at.x <= hi.x && at.y >= lo.y && at.y <= hi.y {
            add(&mut hits, ItemId::Footprint(f as u32), f64::INFINITY, &[]);
        }
    }
    let t2 = std::time::Instant::now();
    for hit in &mut hits {
        let ItemId::Footprint(f) = hit.item else {
            hit.bounds = box_of(scene, &hit.handles).unwrap_or((at, at));
            continue;
        };
        let f = f as usize;
        let fp = &board.footprints[f];
        hit.bounds = footprint_box(pcb, board, f).unwrap_or((at, at));
        let fields = (0..fp.fields.len()).map(|k| Painted::FpField(f, k));
        hit.handles = footprint_parts(board, f).chain(fields.clone()).flat_map(|part| pcb.handles(part).iter().copied()).collect();
        let texts = (0..fp.drawings.len()).filter(|&d| ItemId::FpDrawing { footprint: f as u32, drawing: d as u32 }.kicad_type(board) == PCB_TEXT_T).map(|d| Painted::FpDrawing(f, d));
        let pads = (0..fp.pads.len()).map(|p| Painted::FpPad(f, p));
        hit.cover = pads.chain(fields).chain(texts).filter_map(|part| box_of(scene, pcb.handles(part))).collect();
    }
    let t3 = std::time::Instant::now();
    eprintln!("kelvin-timing: hit_test {:.1} ms, distance {:.1} ms, footprints {:.1} ms, cover {:.1} ms, hits {}", (t1 - t0).as_secs_f64() * 1e3, td, (t2 - t1).as_secs_f64() * 1e3 - td, (t3 - t2).as_secs_f64() * 1e3, hits.len());
    hits.sort_by_key(|h| h.item);
    let mut rejected = Vec::new();
    hits.retain(|h| match s.tools.select.filter.board_rejects(BOARD, board, h.item, false) {
        Some(row) => {
            rejected.push(row);
            false
        }
        None => true,
    });
    if hits.is_empty() {
        return Picked { rejected, ..Picked::default() };
    }
    if mods.subtractive {
        hits.retain(|h| s.selected.contains(&h.item.uuid(board)));
    }
    let mut more = Vec::new();
    if hits.len() > 1 && !mods.skip_heuristics {
        let viewport = s.canvases[BOARD].viewport();
        let per_point = 1.0 / s.canvases[BOARD].points_per_nm;
        let screen = [viewport[0] * per_point, viewport[1] * per_point];
        let active = PcbLayerId(i32::from(s.doc.active_layer.0));
        more = guess(board, &mut hits, at, per_point, screen, active);
    }
    let units = units(s);
    let t4 = std::time::Instant::now();
    let picked = Picked { kept: candidates(board, &hits, units), more: candidates(board, &more, units), rejected: Vec::new() };
    eprintln!("kelvin-timing: guess {:.1} ms, candidates {:.1} ms", (t4 - t3).as_secs_f64() * 1e3, t4.elapsed().as_secs_f64() * 1e3);
    picked
}

/// `hitTestDistance`: how far `at` lies from the item, with the slop KiCad gives text, zone edges and footprints.
fn hit_distance(board: &Board, hit: &Hit, at: V2, max_slop: f64, screen: [f64; 2]) -> f64 {
    match hit.item.view(board) {
        ItemRef::PcbField(_) | ItemRef::PcbText(_) | ItemRef::PcbTextBox(_) if hit.distance <= max_slop => (hit.distance - max_slop / 2.0).max(0.0),
        ItemRef::Zone(zone) => {
            let edge = zone_edge_distance(&zone.outline, at);
            if edge <= max_slop / 2.0 {
                0.0
            } else if edge <= max_slop {
                max_slop / 2.0
            } else {
                hit.distance
            }
        }
        ItemRef::Footprint(_) => {
            let (lo, hi) = hit.bounds;
            if f64::from(hi.x - lo.x) > screen[0] || f64::from(hi.y - lo.y) > screen[1] {
                return f64::from(i32::MAX / 2);
            }
            let dx = f64::from((lo.x - at.x).max(at.x - hi.x).max(0));
            let dy = f64::from((lo.y - at.y).max(at.y - hi.y).max(0));
            dx.hypot(dy)
        }
        _ => hit.distance,
    }
}

fn zone_edge_distance(outline: &[kelvin_engine::pcb::polyline::LineChain], at: V2) -> f64 {
    let p = [f64::from(at.x), f64::from(at.y)];
    outline
        .iter()
        .flat_map(|chain| {
            let n = chain.points.len();
            (0..n).map(move |k| (chain.points[k], chain.points[(k + 1) % n]))
        })
        .map(|(a, b)| {
            let (a, b) = ([f64::from(a.x), f64::from(a.y)], [f64::from(b.x), f64::from(b.y)]);
            let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
            let length = dx * dx + dy * dy;
            let t = if length > 0.0 { (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / length).clamp(0.0, 1.0) } else { 0.0 };
            (p[0] - a[0] - t * dx).hypot(p[1] - a[1] - t * dy)
        })
        .fold(f64::INFINITY, f64::min)
}

fn box_area((lo, hi): (V2, V2)) -> f64 {
    f64::from(hi.x - lo.x) * f64::from(hi.y - lo.y)
}

/// `FOOTPRINT::GetCoverageArea`. Polygon areas are the areas of the drawn boxes.
fn coverage_area(board: &Board, hit: &Hit, at: V2, pixel: f64, max_slop: f64) -> f64 {
    match hit.item.view(board) {
        ItemRef::Zone(zone) if zone_edge_distance(&zone.outline, at) <= max_slop / 2.0 => pixel.round().powi(2) * MAX_SLOP,
        ItemRef::Via(via) => f64::from(via.padstack.drill.size.x / 2).powi(2),
        ItemRef::Track(track) => f64::from(track.width).powi(2),
        ItemRef::PcbShape(shape) => match shape.base.shape {
            ShapeType::Segment | ShapeType::Arc | ShapeType::Bezier => f64::from(shape.base.stroke.width).powi(2),
            ShapeType::Rectangle | ShapeType::Circle | ShapeType::Poly if !shape.base.is_any_fill() => f64::from(shape.base.stroke.width).powi(2),
            _ => box_area(hit.bounds),
        },
        _ => box_area(hit.bounds),
    }
}

/// `FOOTPRINT::CoverageRatio`: how much of the footprint's box its pads, its text and the other collected items cover.
/// The covered region is the sum of the clipped boxes, so overlaps count twice.
fn coverage_ratio(board: &Board, hits: &[Hit], footprint: &Hit, f: u32) -> f64 {
    let own = footprint.bounds;
    let area = box_area(own);
    if area == 0.0 {
        return 1.0;
    }
    let clip = |(lo, hi): (V2, V2)| {
        let (lo, hi) = (V2::new(lo.x.max(own.0.x), lo.y.max(own.0.y)), V2::new(hi.x.min(own.1.x), hi.y.min(own.1.y)));
        if hi.x > lo.x && hi.y > lo.y { box_area((lo, hi)) } else { 0.0 }
    };
    let covers = |h: &Hit| match h.item {
        ItemId::Footprint(g) => g != f,
        item if item.parent_footprint() == Some(f as usize) => false,
        item => matches!(item.kicad_type(board), PCB_FIELD_T | PCB_TEXT_T | PCB_TEXTBOX_T | PCB_SHAPE_T | PCB_BARCODE_T | PCB_TRACE_T | PCB_ARC_T | PCB_VIA_T),
    };
    let others = hits.iter().filter(|h| covers(h)).map(|h| h.bounds);
    let covered: f64 = footprint.cover.iter().copied().chain(others).map(clip).sum();
    (covered / area).min(1.0)
}

/// `GuessSelectionCandidates`: drops what the cursor is less likely to mean and returns it, for "Show More Choices".
fn guess(board: &Board, hits: &mut Vec<Hit>, at: V2, pixel: f64, screen: [f64; 2], active: PcbLayerId) -> Vec<Hit> {
    let mut set_aside = Vec::new();
    if active == F_SILKS || active == B_SILKS {
        let silk_types = [PCB_FIELD_T, PCB_TEXT_T, PCB_TEXTBOX_T, PCB_TABLE_T, PCB_TABLECELL_T, PCB_SHAPE_T, PCB_BARCODE_T];
        let preferred: Vec<bool> = hits.iter().map(|h| silk_types.contains(&h.item.kicad_type(board)) && matches!(h.item.layer(board), F_SILKS | B_SILKS)).collect();
        if preferred.iter().any(|&p| p) {
            let mut k = 0;
            hits.retain(|_| {
                k += 1;
                preferred[k - 1]
            });
            if hits.len() == 1 {
                return set_aside;
            }
        }
    }
    let single_pixel = pixel.round();
    let max_slop = (MAX_SLOP * pixel).round();
    let slop: Vec<f64> = hits.iter().map(|h| hit_distance(board, h, at, max_slop, screen)).collect();
    let min_slop = slop.iter().copied().fold(f64::INFINITY, f64::min);
    if min_slop.is_finite() {
        transfer(hits, &mut set_aside, |k, _| slop[k] > min_slop + single_pixel);
    }
    let mut by_area: Vec<(usize, f64)> = hits.iter().enumerate().map(|(k, h)| (k, coverage_area(board, h, at, pixel, max_slop))).collect();
    by_area.sort_by(|a, b| a.1.total_cmp(&b.1));
    let mut rejected: HashSet<usize> = HashSet::new();
    let mut rejecting = false;
    for k in 1..by_area.len() {
        rejecting |= by_area[k].1 > by_area[k - 1].1 * SIZE_RATIO;
        if rejecting {
            rejected.insert(by_area[k].0);
        }
    }
    for (k, h) in hits.iter().enumerate() {
        if let ItemId::Footprint(f) = h.item
            && coverage_ratio(board, hits, h, f) > MAX_COVER_RATIO
        {
            rejected.remove(&k);
        }
    }
    if hits.len() > rejected.len() {
        transfer(hits, &mut set_aside, |k, _| rejected.contains(&k));
    }
    if hits.len() > 1 && hits.iter().any(|h| h.item.is_on_layer(board, active)) {
        transfer(hits, &mut set_aside, |_, h| !h.item.is_on_layer(board, active));
    }
    set_aside
}

/// `COLLECTOR::Transfer` of every item that `out` names.
fn transfer(hits: &mut Vec<Hit>, set_aside: &mut Vec<Hit>, out: impl Fn(usize, &Hit) -> bool) {
    let all = std::mem::take(hits);
    for (k, h) in all.into_iter().enumerate() {
        if out(k, &h) { set_aside.push(h) } else { hits.push(h) }
    }
}

/// `SelectMultiple`: footprints by their boxes with their text, the other items by their own; pads only when the area
/// takes nothing else.
pub fn area(s: &State, area: &Area) -> Vec<Kiid> {
    let (Some(pcb), Some((_, board))) = (&s.pcb, s.engine.as_ref().and_then(|e| e.design().board.as_ref())) else { return Vec::new() };
    let scene = &s.canvases[BOARD].scene;
    let filter = &s.tools.select.filter;
    let shown = |item: Painted| box_of(scene, pcb.handles(item));
    let mut taken = Vec::new();
    let mut pads = Vec::new();
    let boxes = footprint_boxes(pcb, board);
    for (f, fp) in board.footprints.iter().enumerate().filter(|&(f, _)| footprint_shown(pcb, board, f)) {
        if let Some(b) = boxes.get(f).and_then(|b| b.1)
            && area.takes(b)
            && filter.board_passes(BOARD, board, ItemId::Footprint(f as u32), true)
        {
            taken.push(fp.uuid);
            continue;
        }
        for p in 0..fp.pads.len() {
            let item = ItemId::Pad { footprint: f as u32, pad: p as u32 };
            if shown(Painted::FpPad(f, p)).is_some_and(|b| area.takes(b)) && filter.board_passes(BOARD, board, item, true) {
                pads.push(item.uuid(board));
            }
        }
    }
    let loose = (0..board.tracks.len()).map(Painted::Track).chain((0..board.drawings.len()).map(Painted::Drawing)).chain((0..board.zones.len()).map(Painted::Zone)).chain((0..board.points.len()).map(Painted::Point));
    for painted in loose {
        let Some(item) = engine_item(painted) else { continue };
        let held = match painted {
            Painted::Zone(z) => shown(painted).is_some_and(|b| zone_taken(area, &board.zones[z].outline, b)),
            _ => shown(painted).is_some_and(|b| area.takes(b)),
        };
        if held && filter.board_passes(BOARD, board, item, true) {
            taken.push(item.uuid(board));
        }
    }
    if taken.is_empty() { pads } else { taken }
}

/// `ZONE::HitTest` for a box or a lasso: a crossing area takes a zone only where it meets the zone's outline, not where
/// it lies inside the zone.
fn zone_taken(area: &Area, outline: &[LineChain], bounds: (V2, V2)) -> bool {
    let chains = || outline.iter().map(|chain| chain.points.as_slice()).filter(|points| !points.is_empty());
    match area {
        Area::Rect { touching: false, .. } => area.takes(bounds),
        Area::Rect { lo, hi, touching: true } => {
            let all: Vec<V2> = chains().flatten().copied().collect();
            let held = |p: V2| p.x >= lo.x && p.x <= hi.x && p.y >= lo.y && p.y <= hi.y;
            let sides = [*lo, V2::new(hi.x, lo.y), *hi, V2::new(lo.x, hi.y)];
            let meets = |a: V2, b: V2| held(a) || held(b) || (0..4).any(|k| select::crosses(a, b, sides[k], sides[(k + 1) % 4]));
            area.takes(bounds) && (0..all.len()).any(|i| held(all[i]) || meets(all[i], all[(i + 1) % all.len()]))
        }
        Area::Lasso { points, touching } => {
            let mut segments = chains().flat_map(|c| (0..c.len()).map(move |i| (c[i], c[(i + 1) % c.len()])));
            let crosses = |(a, b): (V2, V2)| select::edges(points).any(|(p, q)| select::crosses(a, b, p, q));
            if *touching {
                segments.any(|s| select::inside(points, s.0) || crosses(s))
            } else {
                chains().next().is_some_and(|c| select::inside(points, c[0])) && !segments.any(crosses)
            }
        }
    }
}

/// `selectAllItemsOnNet` for the nets of the selected items: their tracks, arcs, vias and shapes.
pub fn net_items(s: &State) -> Vec<Kiid> {
    let Some((_, board)) = s.engine.as_ref().and_then(|e| e.design().board.as_ref()) else { return Vec::new() };
    let filter = &s.tools.select.filter;
    let mut nets: HashSet<i32> = HashSet::new();
    let mut each = |item: ItemId| {
        if s.selected.contains(&item.uuid(board))
            && let Some(net) = item.net(board).filter(|&n| n > 0)
        {
            nets.insert(net);
        }
    };
    (0..board.tracks.len() as u32).for_each(|i| each(ItemId::Track(i)));
    (0..board.zones.len() as u32).for_each(|i| each(ItemId::Zone(i)));
    (0..board.drawings.len() as u32).for_each(|i| each(ItemId::Drawing(i)));
    for (f, fp) in board.footprints.iter().enumerate() {
        (0..fp.pads.len() as u32).for_each(|p| each(ItemId::Pad { footprint: f as u32, pad: p }));
    }
    let on_net = |item: ItemId| item.net(board).is_some_and(|n| nets.contains(&n)) && filter.board_passes(BOARD, board, item, true);
    let tracks = (0..board.tracks.len() as u32).map(ItemId::Track);
    let shapes = (0..board.drawings.len() as u32).map(ItemId::Drawing).filter(|&i| i.kicad_type(board) == PCB_SHAPE_T);
    tracks.chain(shapes).filter(|&i| on_net(i)).map(|i| i.uuid(board)).collect()
}

pub struct BoardEditor;

impl Editor for BoardEditor {
    fn canvas(&self) -> usize {
        BOARD
    }

    fn nm_per_iu(&self) -> f64 {
        1.0
    }

    fn filter_rows(&self) -> &'static [Row] {
        BOARD_ROWS
    }

    fn point(&self, s: &State, at: V2, accuracy: f64, mods: Modifiers) -> Picked {
        point(s, at, accuracy, mods)
    }

    fn area(&self, s: &State, region: &Area) -> Vec<Kiid> {
        area(s, region)
    }

    fn anchors(&self, s: &State, lo: V2, hi: V2, keep: &dyn Fn(Kiid) -> bool) -> Vec<Anchor> {
        grid::board_anchors(s, lo, hi, keep)
    }

    fn grid_origin(&self, s: &State) -> V2 {
        let origin = s.engine.as_ref().and_then(|e| e.design().board.as_ref()).map_or(V2::ZERO, |(_, b)| b.design.grid_origin);
        self.mirror(s, origin)
    }

    fn mirror(&self, s: &State, p: V2) -> V2 {
        mirror(s, p)
    }

    /// `RequestSelection` with the filters of `EDIT_TOOL::doMoveSelection`: a footprint child moves its footprint
    /// (`FilterCollectorForFreePads`, and `FilterCollectorForHierarchy` because the engine moves top-level items), and
    /// locked items stay (`FilterCollectorForLockedItems`).
    fn moving(&self, s: &State) -> Moving {
        let (Some(pcb), Some((_, board))) = (&s.pcb, s.engine.as_ref().and_then(|e| e.design().board.as_ref())) else { return Moving::default() };
        let top = |item: ItemId| item.parent_footprint().map_or(item, |f| ItemId::Footprint(f as u32));
        let painted: Vec<(Painted, ItemId)> = board_items(board).into_iter().filter_map(|p| Some((p, engine_item(p)?))).collect();
        let picked: BTreeSet<ItemId> = painted.iter().map(|&(_, item)| item).filter(|&item| s.selected.contains(&item.uuid(board))).map(top).collect();
        let (locked, kept): (BTreeSet<ItemId>, BTreeSet<ItemId>) = picked.into_iter().partition(|&item| locked(board, item));
        let handles = painted.iter().filter(|&&(_, item)| kept.contains(&top(item))).flat_map(|&(p, _)| pcb.handles(p).iter().copied()).collect();
        Moving { ids: kept.iter().map(|item| item.uuid(board)).collect(), handles, locked: locked.len() }
    }
}

/// The kind of an item for the selection filter.
pub fn kind(board: &Board, item: ItemId) -> BoardKind {
    match item.view(board) {
        ItemRef::Footprint(_) => BoardKind::Footprint,
        ItemRef::Pad(_) => BoardKind::Pad,
        ItemRef::Track(_) => BoardKind::Track,
        ItemRef::Via(_) => BoardKind::Via,
        ItemRef::Zone(zone) if zone.is_rule_area => BoardKind::Keepout,
        ItemRef::Zone(_) => BoardKind::Zone,
        ItemRef::PcbShape(_) | ItemRef::Target(_) => BoardKind::Graphics,
        ItemRef::ReferenceImage(_) if item.parent_footprint().is_some() => BoardKind::TextOfFootprintImage,
        ItemRef::ReferenceImage(_) => BoardKind::Graphics,
        ItemRef::PcbField(_) | ItemRef::PcbText(_) | ItemRef::PcbTextBox(_) | ItemRef::PcbTable(_) | ItemRef::PcbTableCell(_) => BoardKind::Text,
        ItemRef::Dimension(_) => BoardKind::Dimension,
        ItemRef::Point(_) => BoardKind::Point,
        _ => BoardKind::Other,
    }
}

/// Whether the item or its footprint is locked.
pub fn locked(board: &Board, item: ItemId) -> bool {
    let own = match item.view(board) {
        ItemRef::Footprint(fp) => fp.locked,
        ItemRef::Track(track) => track.locked,
        ItemRef::Via(via) => via.locked,
        ItemRef::Zone(zone) => zone.locked,
        ItemRef::PcbShape(shape) => shape.locked,
        ItemRef::PcbText(text) => text.locked,
        ItemRef::PcbField(field) => field.text.locked,
        ItemRef::PcbTextBox(textbox) => textbox.locked,
        ItemRef::PcbTable(table) => table.locked,
        ItemRef::Target(target) => target.locked,
        ItemRef::ReferenceImage(image) => image.locked,
        ItemRef::Barcode(barcode) => barcode.locked,
        ItemRef::Point(point) => point.locked,
        ItemRef::Dimension(dimension) => dimension.text.locked,
        _ => false,
    };
    own || item.parent_footprint().is_some_and(|f| board.footprints[f].locked)
}
