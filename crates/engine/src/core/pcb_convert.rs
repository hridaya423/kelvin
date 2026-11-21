// Port of KiCad 10.0.8 pcbnew/tools/convert_tool.cpp (CreatePolys, CreateLines, SegmentToArc) as commands for the
// board editor: the items of the selection are board items, not items of a footprint.

use std::collections::HashSet;

use serde_json::{Value, json};

use crate::geom::V2;
use crate::geom::roundrect::RoundRect;
use crate::geom::shape_line_chain::ShapeLineChain;
use crate::geom::corner_strategy::CornerStrategy;
use crate::geom::shape_poly_set::ShapePolySet;
use crate::geom::shape_rect::ShapeRect;
use crate::kiid::Kiid;
use crate::pcb::footprint::Footprint;
use crate::pcb::item::Drawing;
use crate::pcb::layer::PcbLayerId;
use crate::pcb::shape::{FillType, LineStyle, Shape, ShapeType};
use crate::pcb::track::{BoardTrack, Track};
use crate::pcb::trigo::calc_arc_center;
use crate::pcb::units::{ki_round, mm_to_iu};

use super::args::{ArgDef, ArgKind, Args};
use super::commands::CommandDef;
use super::commit::Commit;
use super::design::{DocId, Item};
use super::pcb_align::parent_footprint;
use super::pcb_convert_chain::{
    Selected, Source, Strategy, file_chain_with_arcs, poly_set_with_arcs, polys_from_chained_segs,
    polys_from_closed_graphics, polys_from_open_graphics, start_end_points, zone_outline_set,
};
use super::pcb_delete::{child_and_members, modify_footprint, remove_children};
use super::pcb_draw::{drawing_layer, line_thickness};
use super::pcb_edit::board_item;
use super::pcb_item::{BoardItem, shape_position};
use super::pcb_outset::board_item_width;
use super::pcb_zone_create::zone_template;
use super::pcb_zone_edit::{EDIT_ZONE, edit_zones};
use super::CommandError;

const STRATEGIES: &[&str] = &["centerline", "copy_line_width", "bounding_hull"];
const DEFAULT_TRACK_WIDTH_MM: f64 = 0.2;

pub(super) const CONVERT_TO_POLYGONS: CommandDef = CommandDef {
    name: "board.convert_to_polygons",
    title: "Create a polygon, zone or rule area from the selection",
    description: "Turns the closed shapes of the selection (graphic shapes, zones, texts, barcodes) and the chains of \
                  lines, arcs and curves that close (graphic shapes and tracks) into graphic polygons, zones or rule \
                  areas on the layer, as KiCad's Create from Selection does. The strategy is centerline (the outline \
                  of the shapes, filled), copy_line_width (the same, with the line width of the top left shape) or \
                  bounding_hull (the hull of the items, inflated by gap, drawn with the line width). A zone or rule \
                  area takes no copy_line_width. The source items are deleted with delete_originals. Items of a \
                  footprint are refused.",
    args: &[
        ArgDef::new("ids", ArgKind::Ids, "The items to convert.").required(),
        ArgDef::new("kind", ArgKind::Text, "What to create.").values(&["polygon", "zone", "rule_area"]).required(),
        ArgDef::new("layer", ArgKind::Text, "The layer of the new items, KiCad's active layer.").required(),
        ArgDef::new("strategy", ArgKind::Text, "How the outline follows the items.").values(STRATEGIES).default("\"centerline\""),
        ArgDef::new("gap", ArgKind::Integer, "The inflation of a bounding hull in nanometres.").default("0"),
        ArgDef::new("line_width", ArgKind::Integer, "The line width in nanometres; 0 takes the layer's width, except for centerline.").default("0"),
        ArgDef::new("delete_originals", ArgKind::Bool, "Delete the source items after the conversion.").default("true"),
        ArgDef::new("settings", ArgKind::Json, "For a zone or rule area: the properties of the zone dialog, as for board.add_zone."),
    ],
    kicad_actions: &["pcbnew.Convert.convertToPoly", "pcbnew.Convert.convertToZone", "pcbnew.Convert.convertToKeepout"],
    run: convert_to_polygons,
};

pub(super) const CONVERT_TO_LINES: CommandDef = CommandDef {
    name: "board.convert_to_lines",
    title: "Create lines or tracks from the selection",
    description: "Turns graphic polygons, rectangles and zones into graphic lines and arcs (kind lines) or tracks \
                  (kind tracks) on the layer, as KiCad's Create from Selection does. A graphic segment or arc becomes \
                  a track in both cases. Tracks need a copper layer. The tracks keep the net of their source. The \
                  source items are deleted with delete_originals. Items of a footprint count too; a field of a footprint is \n                  hidden, not deleted.",
    args: &[
        ArgDef::new("ids", ArgKind::Ids, "The items to convert.").required(),
        ArgDef::new("kind", ArgKind::Text, "What to create.").values(&["lines", "tracks"]).required(),
        ArgDef::new("layer", ArgKind::Text, "The layer of the new items, KiCad's active layer.").required(),
        ArgDef::new("delete_originals", ArgKind::Bool, "Delete the source items after the conversion.").default("true"),
    ],
    kicad_actions: &["pcbnew.Convert.convertToLines", "pcbnew.Convert.convertToTracks"],
    run: convert_to_lines,
};

pub(super) const SEGMENT_TO_ARC: CommandDef = CommandDef {
    name: "board.segment_to_arc",
    title: "Create an arc from a segment",
    description: "Creates an arc from the first selected graphic segment, graphic arc, track or arc track, as KiCad's \
                  Create Arc from Selection does: a segment gives an arc with its middle point pushed a tenth of its \
                  length to the side, an arc becomes a track and a track an arc. The source stays.",
    args: &[ArgDef::new("ids", ArgKind::Ids, "The selection; the first item counts.").required()],
    kicad_actions: &["pcbnew.Convert.convertToArc"],
    run: segment_to_arc,
};

fn child_source(footprint: &Footprint, id: Kiid) -> Option<Source> {
    if let Some(field) = footprint.fields.iter().find(|field| field.text.uuid == id) {
        return Some(Source::Text(field.text.clone()));
    }
    if let Some(zone) = footprint.zones.iter().find(|zone| zone.uuid == id) {
        return Some(Source::Zone(zone.clone()));
    }
    footprint.drawings.iter().find(|drawing| drawing.uuid() == id).and_then(|drawing| match drawing {
        Drawing::Shape(shape) => Some(Source::Shape(shape.clone())),
        Drawing::Text(text) => Some(Source::Text(text.clone())),
        Drawing::Barcode(barcode) => Some(Source::Barcode(barcode.clone())),
        _ => None,
    })
}

fn remove_source(commit: &mut Commit, item: &Selected) -> Result<(), CommandError> {
    let Some(footprint) = item.parent else { return commit.remove(DocId::Board, item.id) };
    let id = item.id;
    modify_footprint(commit, footprint, |footprint| {
        if let Some(field) = footprint.fields.iter_mut().find(|field| field.text.uuid == id) {
            field.text.base.visible = false;
            return;
        }
        let gone = child_and_members(footprint, id);
        remove_children(footprint, &gone);
    })
}

fn selection(commit: &Commit, ids: &[Kiid]) -> Result<Vec<Selected>, CommandError> {
    let mut found: Vec<Selected> = Vec::new();
    for &id in ids {
        if found.iter().any(|seen| seen.id == id) {
            continue;
        }
        if let Some(footprint) = parent_footprint(commit.design(), id) {
            if let Some(source) = child_source(footprint, id) {
                found.push(Selected { id, source, parent: Some(footprint.uuid) });
            }
            continue;
        }
        let source = match board_item(commit, id)? {
            BoardItem::Drawing(Drawing::Shape(shape)) => Source::Shape(shape),
            BoardItem::Drawing(Drawing::Text(text)) => Source::Text(text),
            BoardItem::Drawing(Drawing::Barcode(barcode)) => Source::Barcode(barcode),
            BoardItem::Track(track) => Source::Track(track),
            BoardItem::Zone(zone) => Source::Zone(zone),
            _ => continue,
        };
        found.push(Selected { id, source, parent: None });
    }
    Ok(found)
}

struct PolyConfig {
    strategy: Strategy,
    gap: i32,
}

fn polys_of(items: &[Selected], config: &PolyConfig, commit: &Commit) -> Option<(Vec<ShapePolySet>, HashSet<Kiid>)> {
    let board = commit.design().pcb();
    let max_error = board.design.max_error;
    let mut skip: HashSet<Kiid> = HashSet::new();
    let mut set = ShapePolySet::new();
    set.append_set(&polys_from_closed_graphics(items, config.strategy, board, max_error, &mut skip));
    if config.strategy == Strategy::BoundingHull {
        set.append_set(&polys_from_open_graphics(items, 0, board, max_error, &mut skip));
        set.clear_arcs();
        set.simplify();
        set.inflate(config.gap, CornerStrategy::RoundAllCorners, max_error, false);
    } else {
        set.append_set(&polys_from_chained_segs(items, config.strategy, board, max_error, &mut skip));
    }
    if set.is_empty() {
        return None;
    }
    let mut polys = Vec::new();
    for outline in 0..set.outline_count() {
        let mut one = ShapePolySet::from_outline(set.coutline(outline));
        for hole in 0..set.hole_count(outline) {
            one.add_hole(set.chole(outline, hole), 0);
        }
        polys.push(one);
    }
    Some((polys, skip))
}

fn strategy_of(args: &Args) -> Strategy {
    match args.text("strategy") {
        "copy_line_width" => Strategy::CopyLineWidth,
        "bounding_hull" => Strategy::BoundingHull,
        _ => Strategy::Centerline,
    }
}

fn coordinate(name: &str, value: i64) -> Result<i32, CommandError> {
    i32::try_from(value).map_err(|_| CommandError::argument(name, format!("{value} does not fit a coordinate")))
}

fn file_polygon(poly: &ShapePolySet) -> Vec<Vec<crate::pcb::polyline::LineChain>> {
    poly.cpolygons().iter().map(|polygon| polygon.iter().map(file_chain_with_arcs).collect()).collect()
}

fn convert_to_polygons(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let items = selection(commit, args.ids("ids"))?;
    if items.is_empty() {
        return Err(CommandError::Refused("the selection has nothing to convert".to_string()));
    }
    let layer = drawing_layer(commit, args)?;
    let kind = args.text("kind");
    let mut strategy = strategy_of(args);
    let gap = coordinate("gap", args.int("gap"))?;
    let mut line_width = coordinate("line_width", args.int("line_width"))?;
    let preflight = PolyConfig { strategy: Strategy::BoundingHull, gap };
    if polys_of(&items, &preflight, commit).is_none() {
        return Err(CommandError::Refused("the selection has nothing to convert".to_string()));
    }
    let delete_originals = args.bool("delete_originals");
    let (polys, skipped) = if kind == "polygon" {
        if strategy != Strategy::Centerline && line_width == 0 {
            line_width = line_thickness(commit.project(), layer);
        }
        let mut resolved_gap = gap;
        if strategy == Strategy::BoundingHull && resolved_gap > 0 {
            resolved_gap += ki_round(f64::from(line_width) / 2.0);
        }
        let resolved = PolyConfig { strategy, gap: resolved_gap };
        let Some(found) = polys_of(&items, &resolved, commit) else {
            let message = match strategy {
                Strategy::BoundingHull => "Resulting polygon would be empty",
                _ => "Objects must form a closed shape",
            };
            return Err(CommandError::Refused(format!("Could not convert selection: {message}")));
        };
        found
    } else {
        if strategy == Strategy::CopyLineWidth {
            strategy = Strategy::Centerline;
        }
        let Some(found) = polys_of(&items, &PolyConfig { strategy, gap }, commit) else {
            return Err(CommandError::Refused("the selection has nothing to convert".to_string()));
        };
        found
    };
    if kind == "polygon" {
        if strategy == Strategy::CopyLineWidth {
            line_width = top_left_line_width(&items).unwrap_or(line_width);
        }
        for poly in &polys {
            let mut graphic = Shape::new(ShapeType::Poly);
            graphic.base.stroke.width = line_width;
            graphic.base.stroke.style = LineStyle::Solid;
            graphic.base.fill = if strategy == Strategy::Centerline { FillType::FilledShape } else { FillType::NoFill };
            graphic.set_layer(layer);
            graphic.base.poly = file_polygon(poly);
            match items.first().and_then(|item| item.parent) {
                Some(footprint) => modify_footprint(commit, footprint, |footprint| footprint.drawings.push(Drawing::Shape(graphic)))?,
                None => commit.add(DocId::Board, Item::Board(BoardItem::Drawing(Drawing::Shape(graphic))))?,
            }
        }
    } else {
        let settings = args.opt_json("settings").cloned();
        for poly in &polys {
            let mut zone = zone_template(commit.project(), commit.design().pcb(), layer, kind == "rule_area");
            zone.priority = 0;
            zone.name = String::new();
            zone.outline = poly.cpolygons()[0].iter().map(file_chain_with_arcs).collect();
            let id = zone.uuid;
            commit.add(DocId::Board, Item::Board(BoardItem::Zone(zone)))?;
            if let Some(Value::Object(properties)) = &settings {
                let mut edit = properties.clone();
                edit.insert("selection".to_string(), json!([id.to_string()]));
                edit_zones(commit, &Args::parse(EDIT_ZONE.args, &Value::Object(edit))?, vec![id])?;
            }
        }
    }
    if delete_originals {
        for item in &items {
            if skipped.contains(&item.id) {
                remove_source(commit, item)?;
            }
        }
    }
    Ok(())
}

fn top_left_line_width(items: &[Selected]) -> Option<i32> {
    let mut best: Option<(V2, i32)> = None;
    for item in items {
        let Source::Shape(shape) = &item.source else { continue };
        let position = shape_position(&shape.base).unwrap_or_default();
        let better = match best {
            None => true,
            Some((top_left, _)) => position.x < top_left.x || (top_left.x == position.x && position.y < top_left.y),
        };
        if better {
            best = Some((position, shape.base.stroke.width));
        }
    }
    best.map(|(_, width)| width)
}

fn new_track(layer: PcbLayerId, start: V2, mid: Option<V2>, end: V2, width: Option<i32>, net: i32) -> Track {
    Track {
        start,
        mid,
        end,
        width: width.filter(|&width| width > 0).unwrap_or_else(|| mm_to_iu(DEFAULT_TRACK_WIDTH_MM)),
        layer,
        has_solder_mask: false,
        local_solder_mask_margin: None,
        net,
        locked: false,
        uuid: Kiid::random(),
    }
}

fn chain_items(chain: &ShapeLineChain, layer: PcbLayerId, width: Option<i32>, net: i32, tracks: bool) -> Vec<BoardItem> {
    let mut out = Vec::new();
    if chain.segment_count() == 0 && chain.arc_count() == 0 {
        return out;
    }
    for index in 0..chain.segment_count() {
        let seg = chain.segment(index);
        if seg.length() == 0 || chain.is_arc_segment(index as usize) {
            continue;
        }
        if tracks {
            out.push(BoardItem::Track(BoardTrack::Track(new_track(layer, seg.a, None, seg.b, width, net))));
        } else {
            let mut graphic = Shape::new(ShapeType::Segment);
            graphic.set_layer(layer);
            (graphic.base.start, graphic.base.end) = (seg.a, seg.b);
            if let Some(width) = width.filter(|&width| width > 0) {
                graphic.base.stroke.width = width;
            }
            out.push(BoardItem::Drawing(Drawing::Shape(graphic)));
        }
    }
    for index in 0..chain.arc_count() {
        let arc = chain.arc(index);
        if arc.p0() == arc.p1() {
            continue;
        }
        if tracks {
            out.push(BoardItem::Track(BoardTrack::Track(new_track(layer, arc.p0(), Some(arc.arc_mid()), arc.p1(), width, net))));
        } else {
            let mut graphic = Shape::new(ShapeType::Arc);
            graphic.set_layer(layer);
            graphic.base.fill = FillType::NoFill;
            graphic.base.set_arc_geometry(arc.p0(), arc.arc_mid(), arc.p1());
            if let Some(width) = width.filter(|&width| width > 0) {
                graphic.base.stroke.width = width;
            }
            out.push(BoardItem::Drawing(Drawing::Shape(graphic)));
        }
    }
    out
}

fn poly_set_items(poly: &ShapePolySet, layer: PcbLayerId, width: Option<i32>, net: i32, tracks: bool) -> Vec<BoardItem> {
    let mut out = Vec::new();
    for outline in 0..poly.outline_count() {
        out.extend(chain_items(poly.coutline(outline), layer, width, net, tracks));
        for hole in 0..poly.hole_count(outline) {
            out.extend(chain_items(poly.chole(outline, hole), layer, width, net, tracks));
        }
    }
    out
}

fn convert_to_lines(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let tracks = args.text("kind") == "tracks";
    let layer = drawing_layer(commit, args)?;
    if tracks && !layer.is_copper() {
        return Err(CommandError::argument("layer", "tracks need a copper layer".to_string()));
    }
    let wanted = |source: &Source| match source {
        Source::Shape(shape) => matches!(shape.base.shape, ShapeType::Segment | ShapeType::Arc | ShapeType::Poly | ShapeType::Rectangle),
        Source::Zone(_) => true,
        _ => false,
    };
    let items: Vec<Selected> = selection(commit, args.ids("ids"))?.into_iter().filter(|item| wanted(&item.source)).collect();
    if items.is_empty() {
        return Err(CommandError::Refused("the selection has nothing to convert".to_string()));
    }
    let max_error = commit.design().pcb().design.max_error;
    let mut created: Vec<BoardItem> = Vec::new();
    for item in &items {
        let net = match &item.source {
            Source::Shape(shape) => shape.net,
            Source::Zone(zone) => zone.net,
            _ => 0,
        };
        if let Source::Shape(shape) = &item.source {
            let base = &shape.base;
            let direct = match base.shape {
                ShapeType::Segment => Some(new_track(layer, base.start, None, base.end, Some(base.width()), net)),
                ShapeType::Arc => Some(new_track(layer, base.start, Some(base.arc_mid()), base.end, Some(base.width()), net)),
                _ => None,
            };
            if let Some(track) = direct {
                created.push(BoardItem::Track(BoardTrack::Track(track)));
                continue;
            }
        }
        let width = match &item.source {
            Source::Shape(shape) => board_item_width(shape),
            _ => None,
        };
        match &item.source {
            Source::Shape(shape) if shape.base.shape == ShapeType::Rectangle => {
                let rect = ShapeRect::from_corners(shape.base.start, shape.base.end);
                let mut poly = ShapePolySet::new();
                RoundRect::new(rect, shape.base.corner_radius, true).transform_to_polygon(&mut poly, max_error);
                created.extend(poly_set_items(&poly, layer, width, net, tracks));
            }
            Source::Shape(shape) if shape.base.shape == ShapeType::Poly => {
                created.extend(poly_set_items(&poly_set_with_arcs(&shape.base.poly), layer, width, net, tracks));
            }
            Source::Zone(zone) => created.extend(poly_set_items(&zone_outline_set(zone), layer, width, net, tracks)),
            _ => {}
        }
    }
    for item in created {
        commit.add(DocId::Board, Item::Board(item))?;
    }
    if args.bool("delete_originals") {
        for item in &items {
            remove_source(commit, item)?;
        }
    }
    Ok(())
}

fn segment_to_arc(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let Some(first) = args.ids("ids").first().copied() else {
        return Err(CommandError::argument("ids", "name an item".to_string()));
    };
    let Some(source) = selection(commit, &[first])?.into_iter().next() else {
        return Err(CommandError::Refused("the item cannot become an arc".to_string()));
    };
    if !matches!(source.source, Source::Shape(_) | Source::Track(_)) {
        return Err(CommandError::Refused("the item cannot become an arc".to_string()));
    }
    let Some((start, end)) = start_end_points(&source.source) else {
        return Err(CommandError::Refused("the item cannot become an arc".to_string()));
    };
    let seg = crate::geom::seg::Seg::new(start, end);
    let direction = end - start;
    let normal = V2::new(-direction.y, direction.x).resize((0.1 * f64::from(seg.length())) as i32);
    let mid = seg.center() + normal;
    match &source.source {
        Source::Shape(line) if line.base.shape == ShapeType::Segment => {
            let mut arc = Shape::new(ShapeType::Arc);
            arc.base.fill = FillType::NoFill;
            arc.set_layer(line.layer);
            arc.base.stroke = line.base.stroke.clone();
            arc.base.arc_center = calc_arc_center(start, mid, end);
            arc.base.start = start;
            arc.base.end = end;
            commit.add(DocId::Board, Item::Board(BoardItem::Drawing(Drawing::Shape(arc))))
        }
        Source::Shape(arc) if arc.base.shape == ShapeType::Arc => {
            let track = new_track(arc.layer, start, Some(arc.base.arc_mid()), end, Some(arc.base.width()), 0);
            commit.add(DocId::Board, Item::Board(BoardItem::Track(BoardTrack::Track(track))))
        }
        Source::Track(BoardTrack::Track(line)) if line.mid.is_none() => {
            let track = new_track(line.layer, start, Some(mid), end, Some(line.width), line.net);
            commit.add(DocId::Board, Item::Board(BoardItem::Track(BoardTrack::Track(track))))
        }
        Source::Track(BoardTrack::Track(arc)) => {
            let mut shape = Shape::new(ShapeType::Arc);
            shape.base.fill = FillType::NoFill;
            shape.set_layer(arc.layer);
            shape.base.stroke.width = arc.width;
            shape.base.set_arc_geometry(arc.start, arc.mid.expect("an arc track has a middle point"), arc.end);
            commit.add(DocId::Board, Item::Board(BoardItem::Drawing(Drawing::Shape(shape))))
        }
        _ => Ok(()),
    }
}
