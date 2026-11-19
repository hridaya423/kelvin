// Port of KiCad 10.0.8 pcbnew/tools/pcb_selection_tool.cpp (selectPoint, GuessSelectionCandidates, hitTestDistance),
// pcbnew/collectors.cpp (GENERAL_COLLECTOR::Inspect and Collect, with the guide of getCollectorsGuide) and
// pcbnew/footprint.cpp (GetCoverageArea, CoverageRatio), for the board editor with every layer and element visible
// and no high-contrast mode, where FilterCollectorForFootprints and pruneObscuredSelectionCandidates change nothing.

use serde_json::{Value as Json, json};

use crate::geom::V2;
use crate::geom::box2::Box2I;
use crate::geom::convert_basic_shapes_to_polygon::{transform_arc_to_polygon, transform_circle_to_polygon, transform_oval_to_polygon};
use crate::geom::seg::Seg;
use crate::geom::shape::{ARC_LOW_DEF, ErrorLoc, Shape};
use crate::geom::shape_circle::ShapeCircle;
use crate::geom::shape_poly_set::ShapePolySet;
use crate::geom::shape_rect::ShapeRect;
use crate::kiid::Kiid;
use crate::pcb::board::Board;
use crate::pcb::board_connected_item::ItemRef as ConnRef;
use crate::pcb::drc::geometry::zone_outline_poly_set;
use crate::pcb::expr::item::ItemId;
use crate::pcb::footprint::Footprint;
use crate::pcb::footprint_hull::{bounding_hull, hit_test_accurate, polygon_area, transform_fp_texts_to_poly_set, transform_pads_to_poly_set};
use crate::pcb::item::Drawing;
use crate::pcb::item_bbox::{footprint_bbox, point_bbox};
use crate::pcb::item_hit::{
    drawing_hit_point, footprint_hit_point, pad_hit_point, point_hit_point, text_hit_point, track_hit_point, zone_hit_for_corner,
    zone_hit_for_edge,
};
use crate::pcb::layer::{B_SILKS, F_SILKS, PCB_LAYER_ID_COUNT, PcbLayerId, UNDEFINED_LAYER};
use crate::pcb::pad::{Pad, PadAttrib};
use crate::pcb::pad_geom::PadEffectiveShape;
use crate::pcb::shape::ShapeType;
use crate::pcb::text::Text;
use crate::pcb::text_polygons::{effective_text_shape, text_to_poly_set, text_to_polygon};
use crate::pcb::track::BoardTrack;
use crate::pcb::units::ki_round;
use crate::pcb::zone::Zone;

use super::args::{ArgDef, ArgKind, Args};
use super::pcb_item::BoardRef;
use super::pcb_property::layer_by_name;
use super::pcb_select::{Candidate, ENTERED_DOC, FILTER_DOC, Scope};
use super::queries::QueryDef;
use super::{CommandError, Engine};

pub(super) const SELECT_POINT: QueryDef = QueryDef {
    name: "board.select_point",
    title: "Select at a point",
    description: "Returns the ids that KiCad's selection tool selects with a click at point. More than one id is what \
                  KiCad's disambiguation menu offers. KiCad hits within 5 screen pixels, prefers the active layer, \
                  and gives way to the closest and then the smallest item under the cursor. entered_group comes back \
                  null when the point is outside the entered group, as KiCad leaves the group then. untested lists \
                  items whose geometry is not ported (dimensions, text boxes, tables, barcodes, reference images, \
                  targets); when one of them is a candidate, the ids are every candidate, as KiCad's menu shows them \
                  before its guesses. A tuning pattern hits on its tracks only: its outline is not ported.",
    args: &[
        ArgDef::new("point", ArgKind::Point, "The click [x, y] in nanometres.").required(),
        ArgDef::new("pixel", ArgKind::Number, "The size of a screen pixel in nanometres, from the zoom.").required(),
        ArgDef::new("layer", ArgKind::Text, "The active layer.").default("\"F.Cu\""),
        ArgDef::new(
            "viewport",
            ArgKind::Box,
            "The visible area [x1, y1, x2, y2] in nanometres: a footprint larger than it comes last. Without it, no \
             footprint is larger than the view.",
        ),
        ArgDef::new("zone_fills", ArgKind::Bool, "Whether zone fills show, so that a click inside a fill hits the zone.").default("true"),
        ArgDef::new("on_drag", ArgKind::Bool, "The click starts a drag: locked items are left out.").default("false"),
        ArgDef::new("filter", ArgKind::Json, FILTER_DOC),
        ArgDef::new("entered_group", ArgKind::Id, ENTERED_DOC),
    ],
    run: select_point,
};

const MAX_SLOP: i32 = 5;

/// `GENERAL_COLLECTORS_GUIDE` of `getCollectorsGuide` with every element visible.
struct Guide {
    layer: PcbLayerId,
    pixel: f64,
    accuracy: i32,
    zone_fills: bool,
    viewport: Option<Box2I>,
}

fn to_i32(value: i64, name: &str) -> Result<i32, CommandError> {
    i32::try_from(value).map_err(|_| CommandError::argument(name, format!("{value} is outside the board's coordinate range")))
}

fn select_point(engine: &Engine, args: &Args) -> Result<Json, CommandError> {
    let [x, y] = args.point("point");
    let position = V2::new(to_i32(x, "point")?, to_i32(y, "point")?);
    let pixel = args.number("pixel");
    if pixel <= 0.0 {
        return Err(CommandError::argument("pixel", format!("{pixel} is not a positive size")));
    }
    let mut scope = Scope::new(engine, args, args.opt_id("entered_group"))?;
    let board = scope.board;
    let layer = layer_by_name(board, args.text("layer")).ok_or_else(|| CommandError::argument("layer", format!("{:?} is not a layer of the board", args.text("layer"))))?;
    if let Some(entered) = scope.entered
        && let Some(group) = board.groups.iter().find(|group| group.uuid == entered)
        && scope.group_bbox(&group.members).is_some_and(|bbox| !bbox.contains(position))
    {
        scope.entered = None;
    }
    let viewport = match args.opt_box("viewport") {
        Some([x1, y1, x2, y2]) => Some(Box2I::by_corners(
            V2::new(to_i32(x1, "viewport")?, to_i32(y1, "viewport")?),
            V2::new(to_i32(x2, "viewport")?, to_i32(y2, "viewport")?),
        )),
        None => None,
    };
    let guide = Guide { layer, pixel, accuracy: ki_round(5.0 * pixel), zone_fills: args.bool("zone_fills"), viewport };
    let mut untested = Vec::new();
    let mut collector = collect(&scope, &guide, position, &mut untested);
    let on_drag = args.bool("on_drag");
    collector.retain(|candidate| scope.selectable(*candidate) && !(on_drag && scope.locked(*candidate)));
    collector.retain(|candidate| scope.passes(*candidate, false));
    scope.filter_for_hierarchy(&mut collector, false);
    if collector.len() > 1
        && let Err(unported) = guess_selection_candidates(&scope, &guide, &mut collector, position)
    {
        untested.extend(unported);
    }
    let ids: Vec<String> = collector.iter().map(|candidate| candidate.uuid().to_string()).collect();
    let untested: Vec<String> = untested.iter().map(Kiid::to_string).collect();
    Ok(json!({ "ids": ids, "entered_group": scope.entered.map(|id| id.to_string()), "untested": untested }))
}

/// The items of the board in the order of `BOARD::Visit` over `GENERAL_COLLECTOR::AllBoardItems`: each footprint with
/// its texts, pads, fields and itself, then the drawings, tracks, zones, points and tuning patterns. The other children
/// of a footprint, which `Selectable` refuses in the board editor, and the groups, whose `HitTest` is false, are left
/// out. The cells of a table are not ported.
fn visit_order(board: &Board) -> Vec<(ItemId, Candidate<'_>)> {
    let mut list = Vec::new();
    for (index, footprint) in board.footprints.iter().enumerate() {
        let fp = index as u32;
        for (drawing_index, drawing) in footprint.drawings.iter().enumerate() {
            if matches!(drawing, Drawing::Text(_)) {
                list.push((ItemId::FpDrawing { footprint: fp, drawing: drawing_index as u32 }, Candidate::FpDrawing(footprint, drawing)));
            }
        }
        list.extend(footprint.pads.iter().enumerate().map(|(pad, item)| (ItemId::Pad { footprint: fp, pad: pad as u32 }, Candidate::Pad(footprint, item))));
        list.extend(footprint.fields.iter().enumerate().map(|(field, item)| (ItemId::Field { footprint: fp, field: field as u32 }, Candidate::Field(footprint, item))));
        list.push((ItemId::Footprint(fp), Candidate::Item(BoardRef::Footprint(footprint))));
    }
    list.extend(board.drawings.iter().enumerate().map(|(index, item)| (ItemId::Drawing(index as u32), Candidate::Item(BoardRef::Drawing(item)))));
    list.extend(board.tracks.iter().enumerate().map(|(index, item)| (ItemId::Track(index as u32), Candidate::Item(BoardRef::Track(item)))));
    list.extend(board.zones.iter().enumerate().map(|(index, item)| (ItemId::Zone(index as u32), Candidate::Item(BoardRef::Zone(item)))));
    list.extend(board.points.iter().enumerate().map(|(index, item)| (ItemId::Point(index as u32), Candidate::Item(BoardRef::Point(item)))));
    list.extend(board.generators.iter().enumerate().map(|(index, item)| (ItemId::Generator(index as u32), Candidate::Item(BoardRef::Generator(item)))));
    list
}

/// `GENERAL_COLLECTOR::Collect`: the hits on the active layer, then the hits on the other visible layers.
fn collect<'a>(scope: &Scope<'a>, guide: &Guide, position: V2, untested: &mut Vec<Kiid>) -> Vec<Candidate<'a>> {
    let board = scope.board;
    let mut primary = Vec::new();
    let mut secondary = Vec::new();
    for (item, candidate) in visit_order(board) {
        match inspect(scope, guide, candidate, position) {
            Some(true) if item.is_on_layer(board, guide.layer) => primary.push(candidate),
            Some(true) => secondary.push(candidate),
            Some(false) => {}
            None => untested.push(candidate.uuid()),
        }
    }
    primary.extend(secondary);
    primary
}

/// `GENERAL_GUIDE::IsLayerVisible` with every layer visible.
fn layer_visible(layer: PcbLayerId) -> bool {
    (0..PCB_LAYER_ID_COUNT).contains(&layer.0)
}

/// `ZONE::HitTestFilledArea` with no accuracy: a rule area hits inside its outline.
fn filled_area_hit(zone: &Zone, layer: PcbLayerId, position: V2) -> bool {
    if zone.is_rule_area {
        return zone_outline_poly_set(zone).contains(position, -1, 0, false);
    }
    zone.hit_test_filled_area(layer, position, 0)
}

/// `GENERAL_COLLECTOR::Inspect`: whether the click hits the item. `None` when its geometry is not ported.
fn inspect(scope: &Scope, guide: &Guide, candidate: Candidate, position: V2) -> Option<bool> {
    let board = scope.board;
    let accuracy = guide.accuracy;
    Some(match candidate {
        Candidate::Field(footprint, field) => {
            field.text.base.visible && layer_visible(field.text.layer) && text_hit_point(board, Some(footprint), &field.text, position, accuracy)
        }
        Candidate::FpDrawing(footprint, drawing) => layer_visible(drawing.layer()) && drawing_hit_point(board, Some(footprint), drawing, position, accuracy)?,
        Candidate::Pad(_, pad) => pad_hit_point(pad, position, accuracy, board.design.max_error),
        Candidate::Item(item) => match item {
            BoardRef::Footprint(footprint) => {
                footprint_hit_point(board, footprint, position, accuracy)? && hit_test_accurate(board, footprint, position, accuracy)?
            }
            BoardRef::Track(track @ BoardTrack::Via(_)) => track_hit_point(track, position, accuracy),
            BoardRef::Track(track @ BoardTrack::Track(segment)) => layer_visible(segment.layer) && track_hit_point(track, position, accuracy),
            BoardRef::Zone(zone) => {
                zone_hit_for_corner(zone, position, accuracy * 2)
                    || zone_hit_for_edge(zone, position, accuracy)
                    || (guide.zone_fills && zone.layers.seq().into_iter().any(|layer| layer_visible(layer) && filled_area_hit(zone, layer, position)))
            }
            BoardRef::Drawing(drawing) => {
                let accuracy = if matches!(drawing, Drawing::Dimension(_)) { ki_round(f64::from(accuracy) * 1.5) } else { accuracy };
                layer_visible(drawing.layer()) && drawing_hit_point(board, None, drawing, position, accuracy)?
            }
            BoardRef::Point(point) => layer_visible(point.layer) && point_hit_point(point, position, accuracy),
            BoardRef::Generator(generator) => {
                if !layer_visible(generator.layer) {
                    return Some(false);
                }
                let mut hit = false;
                for member in scope.members(&generator.members) {
                    let BoardRef::Track(track) = member else { return None };
                    hit |= track_hit_point(track, position, accuracy);
                }
                hit
            }
            BoardRef::Group(_) => false,
        },
    })
}

/// The item of the board that `candidate` is.
fn item_id(board: &Board, candidate: Candidate) -> ItemId {
    let index = |found: Option<usize>| found.expect("a candidate is an item of the board") as u32;
    let footprint_index = |footprint: &Footprint| index(board.footprints.iter().position(|item| std::ptr::eq(item, footprint)));
    match candidate {
        Candidate::Field(footprint, field) => {
            ItemId::Field { footprint: footprint_index(footprint), field: index(footprint.fields.iter().position(|item| std::ptr::eq(item, field))) }
        }
        Candidate::Pad(footprint, pad) => {
            ItemId::Pad { footprint: footprint_index(footprint), pad: index(footprint.pads.iter().position(|item| std::ptr::eq(item, pad))) }
        }
        Candidate::FpDrawing(footprint, drawing) => ItemId::FpDrawing {
            footprint: footprint_index(footprint),
            drawing: index(footprint.drawings.iter().position(|item| std::ptr::eq(item, drawing))),
        },
        Candidate::Item(item) => match item {
            BoardRef::Footprint(footprint) => ItemId::Footprint(footprint_index(footprint)),
            BoardRef::Drawing(drawing) => ItemId::Drawing(index(board.drawings.iter().position(|item| std::ptr::eq(item, drawing)))),
            BoardRef::Track(track) => ItemId::Track(index(board.tracks.iter().position(|item| std::ptr::eq(item, track)))),
            BoardRef::Zone(zone) => ItemId::Zone(index(board.zones.iter().position(|item| std::ptr::eq(item, zone)))),
            BoardRef::Point(point) => ItemId::Point(index(board.points.iter().position(|item| std::ptr::eq(item, point)))),
            BoardRef::Group(group) => ItemId::Group(index(board.groups.iter().position(|item| std::ptr::eq(item, group)))),
            BoardRef::Generator(generator) => ItemId::Generator(index(board.generators.iter().position(|item| std::ptr::eq(item, generator)))),
        },
    }
}

/// The single-layer types that a silk layer in front prefers: fields, texts, text boxes, tables, shapes and barcodes.
fn single_layer_silk_type(candidate: Candidate) -> bool {
    match candidate {
        Candidate::Field(..) | Candidate::FpDrawing(..) => true,
        Candidate::Item(BoardRef::Drawing(drawing)) => {
            matches!(drawing, Drawing::Text(_) | Drawing::TextBox(_) | Drawing::Table(_) | Drawing::Shape(_) | Drawing::Barcode(_))
        }
        _ => false,
    }
}

/// `GuessSelectionCandidates`. `Err` with the candidates whose geometry is not ported; the collector is then as
/// before.
fn guess_selection_candidates<'a>(scope: &Scope<'a>, guide: &Guide, collector: &mut Vec<Candidate<'a>>, position: V2) -> Result<(), Vec<Kiid>> {
    let board = scope.board;
    let active = guide.layer;
    let mut work = collector.clone();
    if active == F_SILKS || active == B_SILKS {
        let preferred: Vec<Candidate> = work
            .iter()
            .copied()
            .filter(|&candidate| {
                let layer = item_id(board, candidate).layer(board);
                single_layer_silk_type(candidate) && (layer == F_SILKS || layer == B_SILKS)
            })
            .collect();
        if !preferred.is_empty() {
            work = preferred;
            if work.len() == 1 {
                *collector = work;
                return Ok(());
            }
        }
    }
    let single_pixel = ki_round(guide.pixel);
    let max_slop = ki_round(f64::from(MAX_SLOP) * guide.pixel);
    let mut unported = Vec::new();
    let slops: Vec<i32> = work
        .iter()
        .map(|&candidate| {
            hit_test_distance(scope, guide, candidate, position, max_slop).unwrap_or_else(|| {
                unported.push(candidate.uuid());
                i32::MAX
            })
        })
        .collect();
    if !unported.is_empty() {
        return Err(unported);
    }
    let min_slop = slops.iter().copied().min().unwrap_or(i32::MAX);
    if min_slop < i32::MAX {
        let mut slop = slops.into_iter();
        work.retain(|_| slop.next().expect("one slop per candidate") <= min_slop + single_pixel);
    }
    let mut by_area = Vec::with_capacity(work.len());
    for &candidate in &work {
        let area = match candidate {
            Candidate::Item(BoardRef::Zone(zone)) if zone_hit_for_edge(zone, position, max_slop / 2) => (Seg::square(single_pixel) * i64::from(MAX_SLOP)) as f64,
            Candidate::Item(BoardRef::Track(BoardTrack::Via(via))) => Seg::square(via.padstack.drill.size.x / 2) as f64,
            _ => match coverage_area(scope, candidate, guide.accuracy) {
                Some(area) => area,
                None => {
                    unported.push(candidate.uuid());
                    continue;
                }
            },
        };
        by_area.push((candidate, area));
    }
    let mut ratios = Vec::new();
    for &candidate in &work {
        if let Candidate::Item(BoardRef::Footprint(footprint)) = candidate {
            match coverage_ratio(scope, footprint, &work, guide.accuracy) {
                Some(ratio) => ratios.push((candidate.uuid(), ratio)),
                None => unported.push(candidate.uuid()),
            }
        }
    }
    if !unported.is_empty() {
        return Err(unported);
    }
    by_area.sort_by(|(_, a), (_, b)| a.total_cmp(b));
    const SIZE_RATIO: f64 = 1.5;
    let mut rejected: Vec<Kiid> = Vec::new();
    let mut rejecting = false;
    for pair in by_area.windows(2) {
        if pair[1].1 > pair[0].1 * SIZE_RATIO {
            rejecting = true;
        }
        if rejecting {
            rejected.push(pair[1].0.uuid());
        }
    }
    const MAX_COVER_RATIO: f64 = 0.70;
    rejected.retain(|id| !ratios.iter().any(|(footprint, ratio)| footprint == id && *ratio > MAX_COVER_RATIO));
    if work.len() > rejected.len() {
        work.retain(|candidate| !rejected.contains(&candidate.uuid()));
    }
    if work.len() > 1 && work.iter().any(|&candidate| item_id(board, candidate).is_on_layer(board, active)) {
        work.retain(|&candidate| item_id(board, candidate).is_on_layer(board, active));
    }
    *collector = work;
    Ok(())
}

fn collide(shape: &Shape, position: V2, max_distance: i32) -> i32 {
    let mut distance = i32::MAX;
    shape.as_ref().collide_seg(&Seg::new(position, position), max_distance, Some(&mut distance), None);
    distance
}

fn text_distance(board: &Board, footprint: Option<&Footprint>, text: &Text, position: V2, max_distance: i32) -> i32 {
    let mut distance = i32::MAX;
    if effective_text_shape(board, footprint, text).collide_seg(&Seg::new(position, position), max_distance, Some(&mut distance), None) {
        distance = (distance - max_distance / 2).clamp(0, distance);
    }
    distance
}

/// `PAD::GetEffectiveShape( aLayer )` with the flashing of the board's connectivity.
fn pad_effective_shape(scope: &Scope, footprint: &Footprint, pad: &Pad, layer: PcbLayerId) -> Shape {
    let board = scope.board;
    let shapes = pad.build_effective_shapes(board.design.max_error);
    let ItemId::Pad { footprint: fp, pad: index } = item_id(board, Candidate::Pad(footprint, pad)) else { unreachable!("a pad is a pad") };
    let flash = pad.attribute != PadAttrib::Pth || scope.connectivity.flash_layer(board, ConnRef::Pad { footprint: fp, pad: index }, layer);
    match pad.effective_shape(&shapes, layer, flash, board) {
        PadEffectiveShape::Null => Shape::Null,
        PadEffectiveShape::Hole(hole) => Shape::Segment(hole),
        PadEffectiveShape::Circle(circle) => Shape::Circle(circle),
        PadEffectiveShape::Layer(layer) => Shape::Compound(shapes.layers[&layer].clone()),
    }
}

/// `hitTestDistance`. `None` when the item's shape is not ported.
fn hit_test_distance(scope: &Scope, guide: &Guide, candidate: Candidate, position: V2, max_distance: i32) -> Option<i32> {
    let board = scope.board;
    Some(match candidate {
        Candidate::Field(footprint, field) => text_distance(board, Some(footprint), &field.text, position, max_distance),
        Candidate::FpDrawing(footprint, Drawing::Text(text)) => text_distance(board, Some(footprint), text, position, max_distance),
        Candidate::FpDrawing(..) => return None,
        Candidate::Pad(footprint, pad) => pad
            .padstack
            .unique_layers()
            .into_iter()
            .map(|layer| collide(&pad_effective_shape(scope, footprint, pad, layer), position, max_distance))
            .min()
            .unwrap_or(i32::MAX),
        Candidate::Item(item) => match item {
            BoardRef::Drawing(Drawing::Text(text)) => text_distance(board, None, text, position, max_distance),
            BoardRef::Drawing(Drawing::Shape(shape)) => collide(&Shape::Compound(shape.effective_shape(board.design.max_error)), position, max_distance),
            BoardRef::Drawing(Drawing::Target(target)) => collide(&Shape::Circle(ShapeCircle::new(target.pos, target.size / 2)), position, max_distance),
            BoardRef::Drawing(_) => return None,
            BoardRef::Zone(zone) => {
                if zone_hit_for_edge(zone, position, max_distance / 2) {
                    0
                } else if zone_hit_for_edge(zone, position, max_distance) {
                    max_distance / 2
                } else if zone.is_rule_area {
                    collide(&Shape::PolySet(zone_outline_poly_set(zone)), position, max_distance)
                } else {
                    i32::MAX
                }
            }
            BoardRef::Footprint(footprint) => {
                let bbox = footprint_bbox(board, footprint, false)?;
                let distance = collide(&Shape::PolySet(bounding_hull(board, footprint)?), position, max_distance);
                match guide.viewport {
                    Some(viewport) if bbox.height() > viewport.height() || bbox.width() > viewport.width() => i32::MAX / 2,
                    _ => distance,
                }
            }
            BoardRef::Group(group) => members_distance(scope, guide, &group.members, position, max_distance)?,
            BoardRef::Generator(generator) => members_distance(scope, guide, &generator.members, position, max_distance)?,
            BoardRef::Track(BoardTrack::Track(track)) => collide(&track.effective_shape(UNDEFINED_LAYER, board), position, max_distance),
            BoardRef::Track(track @ BoardTrack::Via(via)) => {
                let ItemId::Track(index) = item_id(board, Candidate::Item(BoardRef::Track(track))) else { unreachable!("a via is a track") };
                let flash = scope.connectivity.flash_layer(board, ConnRef::Track(index), UNDEFINED_LAYER);
                collide(&Shape::Circle(via.effective_shape(UNDEFINED_LAYER, flash, board)), position, max_distance)
            }
            BoardRef::Point(point) => collide(&Shape::Rect(ShapeRect::from_box(&point_bbox(point))), position, max_distance),
        },
    })
}

fn members_distance(scope: &Scope, guide: &Guide, members: &[Kiid], position: V2, max_distance: i32) -> Option<i32> {
    let mut distance = i32::MAX;
    for member in scope.members(members) {
        distance = distance.min(hit_test_distance(scope, guide, Candidate::Item(member), position, max_distance)?);
    }
    Some(distance)
}

/// `FOOTPRINT::GetCoverageArea`. `None` when the item's polygon is not ported.
fn coverage_area(scope: &Scope, candidate: Candidate, text_margin: i32) -> Option<f64> {
    let board = scope.board;
    let mut poly = ShapePolySet::new();
    match candidate {
        Candidate::Field(footprint, field) => text_to_poly_set(board, Some(footprint), &field.text, field.text.knockout, &mut poly, text_margin, ARC_LOW_DEF, ErrorLoc::Inside),
        Candidate::FpDrawing(footprint, Drawing::Text(text)) => text_to_poly_set(board, Some(footprint), text, text.knockout, &mut poly, text_margin, ARC_LOW_DEF, ErrorLoc::Inside),
        Candidate::FpDrawing(..) => return None,
        Candidate::Pad(_, pad) => {
            for layer in pad.padstack.unique_layers() {
                let mut layer_poly = ShapePolySet::new();
                pad.transform_shape_to_polygon(&mut layer_poly, layer, 0, ARC_LOW_DEF, ErrorLoc::Outside, board.design.max_error);
                poly.boolean_add(&layer_poly);
            }
        }
        Candidate::Item(item) => match item {
            BoardRef::Group(group) => return members_area(scope, &group.members, text_margin),
            BoardRef::Generator(generator) => return members_area(scope, &generator.members, text_margin),
            BoardRef::Footprint(footprint) => poly = bounding_hull(board, footprint)?,
            BoardRef::Drawing(Drawing::Text(text)) => text_to_poly_set(board, None, text, text.knockout, &mut poly, text_margin, ARC_LOW_DEF, ErrorLoc::Inside),
            BoardRef::Drawing(Drawing::Shape(shape)) => {
                let width = shape.base.width();
                match shape.base.shape {
                    ShapeType::Segment | ShapeType::Arc | ShapeType::Bezier => return Some(f64::from(width.wrapping_mul(width))),
                    ShapeType::Rectangle | ShapeType::Circle | ShapeType::Poly if !shape.base.is_any_fill() => {
                        return Some(f64::from(width.wrapping_mul(width)));
                    }
                    _ => shape.base.transform_shape_to_polygon(&mut poly, 0, ARC_LOW_DEF, ErrorLoc::Outside, false),
                }
            }
            BoardRef::Drawing(_) => return None,
            BoardRef::Track(BoardTrack::Track(track)) => return Some(f64::from(track.width) * f64::from(track.width)),
            BoardRef::Track(BoardTrack::Via(via)) => transform_circle_to_polygon(&mut poly, via.pos, via.width(UNDEFINED_LAYER) / 2, ARC_LOW_DEF, ErrorLoc::Outside),
            BoardRef::Zone(zone) => {
                if !zone.is_rule_area {
                    for layer in zone.layers.seq() {
                        let mut layer_poly = ShapePolySet::new();
                        if zone.fills.contains_key(&layer) {
                            layer_poly.append_set(&zone.fill_poly_set(layer));
                        }
                        poly.boolean_add(&layer_poly);
                    }
                }
                if poly.outline_count() == 0 {
                    poly = zone_outline_poly_set(zone);
                }
            }
            BoardRef::Point(_) => {}
        },
    }
    Some(polygon_area(&mut poly))
}

fn members_area(scope: &Scope, members: &[Kiid], text_margin: i32) -> Option<f64> {
    let mut area = 0.0;
    for member in scope.members(members) {
        area += coverage_area(scope, Candidate::Item(member), text_margin)?;
    }
    Some(area)
}

/// `TransformShapeToPolygon` on `UNDEFINED_LAYER` of a candidate that covers a footprint. `None` when its polygon is
/// not ported.
fn cover_polygon(board: &Board, candidate: Candidate, buffer: &mut ShapePolySet) -> Option<()> {
    let (error, outside) = (ARC_LOW_DEF, ErrorLoc::Outside);
    match candidate {
        Candidate::Field(footprint, field) => text_to_polygon(board, Some(footprint), &field.text, buffer, 0, error, outside),
        Candidate::FpDrawing(footprint, Drawing::Text(text)) => text_to_polygon(board, Some(footprint), text, buffer, 0, error, outside),
        Candidate::Item(BoardRef::Drawing(Drawing::Text(text))) => text_to_polygon(board, None, text, buffer, 0, error, outside),
        Candidate::Item(BoardRef::Drawing(Drawing::Shape(shape))) => shape.base.transform_shape_to_polygon(buffer, 0, error, outside, false),
        Candidate::Item(BoardRef::Drawing(Drawing::TextBox(_) | Drawing::Barcode(_))) | Candidate::FpDrawing(..) => return None,
        Candidate::Item(BoardRef::Track(BoardTrack::Track(track))) => match track.mid {
            Some(mid) => transform_arc_to_polygon(buffer, track.start, mid, track.end, track.width, error, outside),
            None => transform_oval_to_polygon(buffer, track.start, track.end, track.width, error, outside, 0),
        },
        Candidate::Item(BoardRef::Track(BoardTrack::Via(via))) => transform_circle_to_polygon(buffer, via.pos, via.width(UNDEFINED_LAYER) / 2, error, outside),
        _ => {}
    }
    Some(())
}

/// `FOOTPRINT::CoverageRatio`: the share of the footprint's hull that its pads and texts and the other candidates
/// cover. `None` when a polygon is not ported.
fn coverage_ratio(scope: &Scope, footprint: &Footprint, collector: &[Candidate], text_margin: i32) -> Option<f64> {
    let board = scope.board;
    let mut footprint_region = bounding_hull(board, footprint)?;
    let mut covered = ShapePolySet::new();
    transform_pads_to_poly_set(board, footprint, &mut covered, ARC_LOW_DEF, ErrorLoc::Outside);
    transform_fp_texts_to_poly_set(board, footprint, &mut covered, text_margin, ARC_LOW_DEF, ErrorLoc::Outside)?;
    for &candidate in collector {
        let own = match candidate {
            Candidate::Field(parent, _) | Candidate::FpDrawing(parent, _) => std::ptr::eq(parent, footprint),
            _ => false,
        };
        match candidate {
            Candidate::Item(BoardRef::Footprint(other)) if !std::ptr::eq(other, footprint) => {
                covered.add_outline(bounding_hull(board, other)?.coutline(0));
            }
            _ if !own => cover_polygon(board, candidate, &mut covered)?,
            _ => {}
        }
    }
    covered.boolean_intersection(&footprint_region);
    let footprint_area = polygon_area(&mut footprint_region);
    let uncovered_area = footprint_area - polygon_area(&mut covered);
    let covered_area = footprint_area - uncovered_area;
    if footprint_area == 0.0 {
        return Some(1.0);
    }
    let ratio = covered_area / footprint_area;
    if ratio < 0.0 {
        return Some(1.0);
    }
    Some(ratio.min(1.0))
}
