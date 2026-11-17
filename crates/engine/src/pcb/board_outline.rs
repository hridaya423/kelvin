// Port of KiCad 10.0.8 pcbnew/convert_shape_list_to_polygon.cpp (doConvertOutlineToPolygon,
// BuildBoardPolygonOutlines) and pcbnew/board.cpp (GetBoardPolygonOutlines), without the error reports.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use crate::geom::box2::Box2I;
use crate::geom::eda_angle::ANGLE_360;
use crate::geom::roundrect::RoundRect;
use crate::geom::seg::Seg;
use crate::geom::shape::ErrorLoc;
use crate::geom::shape_arc::ShapeArc;
use crate::geom::shape_line_chain::ShapeLineChain;
use crate::geom::shape_poly_set::ShapePolySet;
use crate::geom::shape_rect::ShapeRect;
use crate::geom::vector2d::lexicographical_compare;
use crate::geom::V2;

use super::board::Board;
use super::board_bbox::{board_edges_bbox, board_physical_bbox};
use super::footprint::Footprint;
use super::item::Drawing;
use super::item_polygons::{bezier_points, pad_effective_polygon, poly_outlines, rect_corners, shape_center, shape_radius, shape_width};
use super::layer::EDGE_CUTS;
use super::shape::{EdaShape, ShapeType};
use super::units::mm_to_iu;

const DEFAULT_CHAINING_EPSILON_MM: f64 = 0.01;

fn close_enough(left: V2, right: V2, limit: i32) -> bool {
    (left - right).squared_euclidean_norm() <= (limit as i64) * (limit as i64)
}

fn closer_to_first(reference: V2, first: V2, second: V2) -> bool {
    (reference - first).squared_euclidean_norm() < (reference - second).squared_euclidean_norm()
}

fn free_end(first: &EdaShape, second: &EdaShape) -> V2 {
    let gap = |pt: V2| (pt - second.start).squared_euclidean_norm().min((pt - second.end).squared_euclidean_norm());
    if gap(first.start) <= gap(first.end) { first.end } else { first.start }
}

/// `VECTOR2::operator>`: KiCad orders vectors by their squared length.
fn longer(a: V2, b: V2) -> bool {
    a.squared_euclidean_norm() > b.squared_euclidean_norm()
}

fn is_copper_outside(footprint: &Footprint, shape: &ShapePolySet, max_error: i32) -> bool {
    for pad in &footprint.pads {
        for layer in pad.padstack.unique_layers() {
            let mut poly = shape.clone_drop_triangulation();
            poly.clear_arcs();
            poly.boolean_intersection(&pad_effective_polygon(pad, layer, max_error, ErrorLoc::Inside));
            if poly.outline_count() == 0 {
                return true;
            }
        }
    }
    false
}

fn process_closed_shape(shape: &EdaShape, contour: &mut ShapeLineChain, error_max: i32, max_error: i32) {
    match shape.shape {
        ShapeType::Poly => {
            for outline in poly_outlines(shape) {
                for &pt in outline.cpoints() {
                    contour.append(pt, false);
                }
            }
            contour.set_closed(true);
        }
        ShapeType::Circle => {
            let center = shape_center(shape);
            let start = V2::new(center.x + shape_radius(shape), center.y);
            contour.append_arc_with_error(&ShapeArc::from_center(center, start, ANGLE_360, 0), error_max);
            contour.set_closed(true);
            contour.clear_arcs();
        }
        ShapeType::Rectangle if shape.corner_radius > 0 => {
            let rect = ShapeRect::new(shape.start.x, shape.start.y, shape.end.x - shape.start.x, shape.end.y - shape.start.y);
            let mut poly = ShapePolySet::new();
            RoundRect::new(rect, shape.corner_radius, true).transform_to_polygon(&mut poly, max_error);
            contour.append_chain(poly.coutline(0));
            contour.clear_arcs();
            contour.set_closed(true);
        }
        ShapeType::Rectangle => {
            for pt in rect_corners(shape) {
                contour.append(pt, false);
            }
            contour.set_closed(true);
        }
        _ => {}
    }
}

fn process_shape_segment(shape: &EdaShape, contour: &mut ShapeLineChain, prev_pt: &mut V2, error_max: i32, chaining_epsilon: i32) {
    match shape.shape {
        ShapeType::Segment => {
            let next = if closer_to_first(*prev_pt, shape.start, shape.end) { shape.end } else { shape.start };
            contour.append(next, false);
            *prev_pt = next;
        }
        ShapeType::Arc => {
            let (mut pstart, pmid, mut pend) = (shape.start, shape.arc_mid(), shape.end);
            if !close_enough(*prev_pt, pstart, chaining_epsilon) && !close_enough(*prev_pt, pend, chaining_epsilon) {
                return;
            }
            if closer_to_first(*prev_pt, pend, pstart) {
                std::mem::swap(&mut pstart, &mut pend);
            }
            pstart = *prev_pt;
            let mut arc_chain = ShapeLineChain::new();
            arc_chain.append_arc_with_error(&ShapeArc::new(pstart, pmid, pend, 0), error_max);
            arc_chain.clear_arcs();
            contour.append_chain(&arc_chain);
            *prev_pt = pend;
        }
        ShapeType::Bezier => {
            let (next, reverse) =
                if closer_to_first(*prev_pt, shape.start, shape.end) { (shape.end, false) } else { (shape.start, true) };
            let mut points = bezier_points(shape, error_max);
            if reverse {
                points.reverse();
            }
            for pt in points {
                if *prev_pt == pt {
                    continue;
                }
                contour.append(pt, false);
                *prev_pt = pt;
            }
            *prev_pt = next;
        }
        _ => {}
    }
}

/// The two neighbours `findNeighbours` returns: the nearest unchained shape and the nearest chained one.
fn find_neighbours(
    endpoints: &[(V2, usize)],
    shape: usize,
    point: V2,
    chaining_epsilon: i32,
    is_consumed: &dyn Fn(usize) -> bool,
) -> (Option<usize>, Option<usize>) {
    let radius_sq = chaining_epsilon as f64 * chaining_epsilon as f64;
    let mut matches: Vec<(usize, f64)> = endpoints
        .iter()
        .enumerate()
        .filter_map(|(index, (pt, _))| {
            let (dx, dy) = (pt.x as f64 - point.x as f64, pt.y as f64 - point.y as f64);
            let dist = dx * dx + dy * dy;
            (dist < radius_sq).then_some((index, dist))
        })
        .collect();
    matches.sort_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(&b.0)));
    let (mut available, mut consumed) = (None, None);
    for (index, _) in matches {
        let candidate = endpoints[index].1;
        if candidate == shape {
            continue;
        }
        let slot = if is_consumed(candidate) { &mut consumed } else { &mut available };
        if slot.is_none() {
            *slot = Some(candidate);
        }
        if available.is_some() && consumed.is_some() {
            break;
        }
    }
    (available, consumed)
}

fn build_contour_hierarchy(contours: &[ShapeLineChain]) -> BTreeMap<usize, Vec<usize>> {
    let mut map = BTreeMap::new();
    for (ii, contour) in contours.iter().enumerate() {
        if contour.point_count() < 1 {
            continue;
        }
        let first = contour.cpoint(0);
        let parents = (0..contours.len()).filter(|&jj| jj != ii && contours[jj].point_inside(first, 0, true)).collect();
        map.insert(ii, parents);
    }
    map
}

fn find_crossing_contours(contours: &[ShapeLineChain]) -> BTreeSet<usize> {
    let mut crossing = BTreeSet::new();
    for ii in 0..contours.len() {
        for jj in ii + 1..contours.len() {
            let mut intersections = Vec::new();
            if contours[ii].intersect_chain(&contours[jj], &mut intersections, true, None) != 0 {
                crossing.insert(ii);
                crossing.insert(jj);
            }
        }
    }
    crossing
}

fn check_self_intersections(polygons: &ShapePolySet) -> bool {
    let mut segments = Vec::new();
    let mut it = polygons.citerate_segments_with_holes();
    while it.valid() {
        let mut segment = it.get(polygons);
        if lexicographical_compare(segment.a, segment.b) > 0 {
            std::mem::swap(&mut segment.a, &mut segment.b);
        }
        segments.push(segment);
        it.advance(polygons);
    }
    segments.sort_by(|a: &Seg, b: &Seg| {
        let order = if a.a != b.a { lexicographical_compare(a.a, b.a) } else { lexicographical_compare(a.b, b.b) };
        order.cmp(&0)
    });
    for i in 0..segments.len() {
        let seg1 = segments[i];
        for seg2 in &segments[i + 1..] {
            if longer(seg2.a, seg1.b) {
                break;
            }
            if (seg1.a == seg2.a && seg1.b == seg2.b) || (seg1.a == seg2.b && seg1.b == seg2.a) {
                return false;
            }
            if seg1.intersect(seg2, true, false).is_some() {
                return false;
            }
        }
    }
    true
}

/// `doConvertOutlineToPolygon` without the error handler, which is also all that `aAllowDisjoint` selects.
pub fn convert_outline_to_polygon(
    shapes: &[&EdaShape],
    polygons: &mut ShapePolySet,
    error_max: i32,
    max_error: i32,
    chaining_epsilon: i32,
) -> bool {
    if shapes.is_empty() {
        return true;
    }
    let endpoints: Vec<(V2, usize)> = shapes.iter().enumerate().flat_map(|(i, s)| [(s.start, i), (s.end, i)]).collect();
    let mut consumed = vec![false; shapes.len()];
    let mut contours: Vec<ShapeLineChain> = Vec::new();
    let mut next_seed = 0;
    loop {
        while next_seed < shapes.len() && consumed[next_seed] {
            next_seed += 1;
        }
        if next_seed >= shapes.len() {
            break;
        }
        let graphic = next_seed;
        consumed[graphic] = true;
        let mut contour = ShapeLineChain::new();
        contour.set_width(shape_width(shapes[graphic]));
        if matches!(shapes[graphic].shape, ShapeType::Poly | ShapeType::Circle | ShapeType::Rectangle) {
            process_closed_shape(shapes[graphic], &mut contour, error_max, max_error);
        } else {
            let mut chain = VecDeque::from([graphic]);
            let mut closed = false;
            let (mut front_pt, mut back_pt) = (shapes[graphic].start, shapes[graphic].end);
            for forward in [true, false] {
                if !forward && closed {
                    break;
                }
                let mut curr = if forward { *chain.back().unwrap() } else { *chain.front().unwrap() };
                let mut prev = if forward { back_pt } else { front_pt };
                loop {
                    let snapshot = consumed.clone();
                    let (available, _) =
                        find_neighbours(&endpoints, curr, prev, chaining_epsilon, &|candidate| snapshot[candidate]);
                    if let Some(next) = available {
                        consumed[next] = true;
                        if forward {
                            chain.push_back(next);
                        } else {
                            chain.push_front(next);
                        }
                        prev = if closer_to_first(prev, shapes[next].start, shapes[next].end) { shapes[next].end } else { shapes[next].start };
                        curr = next;
                        continue;
                    }
                    let chain_pt = if forward { front_pt } else { back_pt };
                    if chain.len() > 1 && close_enough(prev, chain_pt, chaining_epsilon) {
                        closed = true;
                    }
                    if forward {
                        back_pt = prev;
                    } else {
                        front_pt = prev;
                    }
                    break;
                }
            }
            let first = chain[0];
            let start_pt = if chain.len() > 1 { free_end(shapes[first], shapes[chain[1]]) } else { shapes[first].start };
            contour.append(start_pt, false);
            let mut prev_pt = start_pt;
            for &shape in &chain {
                process_shape_segment(shapes[shape], &mut contour, &mut prev_pt, error_max, chaining_epsilon);
            }
            if close_enough(contour.cpoint(0), contour.clast_point(), chaining_epsilon) {
                if contour.cpoint(0) != contour.clast_point() && contour.point_count() > 2 {
                    let last = contour.point_count() - 1;
                    if contour.is_arc_end(last as usize) {
                        let arc = contour.arc(contour.arc_index(last as usize) as usize).clone();
                        let mut arc_chain = ShapeLineChain::new();
                        arc_chain.append_arc_with_error(&ShapeArc::new(arc.p0(), arc.arc_mid(), contour.cpoint(0), 0), error_max);
                        arc_chain.clear_arcs();
                        contour.remove_shape(last);
                        contour.append_chain(&arc_chain);
                    } else {
                        let first_pt = contour.cpoint(0);
                        contour.set_point(-1, first_pt);
                    }
                }
                contour.set_closed(true);
            }
        }
        contours.push(contour);
    }
    if contours.iter().any(|contour| !contour.is_closed()) {
        return false;
    }
    for contour in &mut contours {
        if !contour.cached_bbox().is_valid() {
            contour.generate_bbox_cache();
        }
    }
    let hierarchy = build_contour_hierarchy(&contours);
    let crossing = find_crossing_contours(&contours);
    let mut contour_to_outline = BTreeMap::new();
    for (&index, parents) in &hierarchy {
        if parents.len() % 2 == 0 {
            if !parents.is_empty() && crossing.contains(&index) {
                continue;
            }
            polygons.add_outline(&contours[index]);
            contour_to_outline.insert(index, polygons.outline_count() - 1);
        }
    }
    if crossing.is_empty() {
        for (&index, parents) in &hierarchy {
            if parents.len() % 2 == 1 {
                for &parent in parents {
                    if hierarchy[&parent].len() == parents.len() - 1 {
                        polygons.add_hole(&contours[index], contour_to_outline[&parent]);
                        break;
                    }
                }
            }
        }
    } else {
        let (mut cutouts, mut islands) = (ShapePolySet::new(), ShapePolySet::new());
        for (&index, parents) in &hierarchy {
            if parents.is_empty() {
                continue;
            }
            if parents.len() % 2 == 1 || crossing.contains(&index) {
                cutouts.add_outline(&contours[index]);
            } else {
                islands.add_outline(&contours[index]);
            }
        }
        if cutouts.outline_count() > 0 {
            cutouts.simplify();
            polygons.boolean_subtract(&cutouts);
        }
        if islands.outline_count() > 0 {
            islands.simplify();
            polygons.boolean_add(&islands);
        }
    }
    check_self_intersections(polygons)
}

fn edge_shapes(drawings: &[Drawing]) -> Vec<&EdaShape> {
    drawings
        .iter()
        .filter_map(|drawing| match drawing {
            Drawing::Shape(shape) if shape.layer == EDGE_CUTS => Some(&shape.base),
            _ => None,
        })
        .collect()
}

/// The rectangle `BuildBoardPolygonOutlines` infers when the board has no valid outline. `None` where it needs the
/// bounding box of a footprint and `footprint_bbox` is `None`.
fn inferred_outline(board: &Board, footprint_bbox: Option<&dyn Fn(usize) -> Box2I>) -> Option<ShapePolySet> {
    let mut bbox = board_edges_bbox(board);
    if bbox.width() == 0 || bbox.height() == 0 {
        bbox = board_physical_bbox(board, footprint_bbox)?;
    }
    if bbox.width() == 0 || bbox.height() == 0 {
        bbox.inflate_by(mm_to_iu(1.0));
    }
    let mut outline = ShapePolySet::new();
    let index = outline.new_outline();
    let (origin, end) = (bbox.origin(), bbox.end());
    for corner in [origin, V2::new(origin.x, end.y), end, V2::new(end.x, origin.y)] {
        outline.append(corner, index, -1);
    }
    Some(outline)
}

/// `BuildBoardPolygonOutlines` with arcs not allowed in polygons. `footprint_bbox` gives the footprint boxes that an
/// inferred outline needs.
fn build_board_polygon_outlines(
    board: &Board,
    outlines: &mut ShapePolySet,
    infer_outline_if_necessary: bool,
    footprint_bbox: Option<&dyn Fn(usize) -> Box2I>,
) -> bool {
    let error_max = board.design.max_error;
    let chaining_epsilon = mm_to_iu(DEFAULT_CHAINING_EPSILON_MM);
    let mut fp_holes = ShapePolySet::new();
    let mut success = false;
    let mut used_by_holes: BTreeSet<*const EdaShape> = BTreeSet::new();
    for footprint in &board.footprints {
        let fp_shapes = edge_shapes(&footprint.drawings);
        if fp_shapes.is_empty() {
            continue;
        }
        let mut fp_outlines = ShapePolySet::new();
        success = convert_outline_to_polygon(&fp_shapes, &mut fp_outlines, error_max, error_max, chaining_epsilon);
        if success && (is_copper_outside(footprint, &fp_outlines, error_max) || fp_outlines.outline_count() > 1) {
            fp_holes.append_set(&fp_outlines);
            used_by_holes.extend(fp_shapes.iter().map(|shape| *shape as *const EdaShape));
        }
    }
    let mut seg_list: Vec<&EdaShape> = Vec::new();
    for footprint in &board.footprints {
        seg_list.extend(edge_shapes(&footprint.drawings).into_iter().filter(|shape| !used_by_holes.contains(&(*shape as *const EdaShape))));
    }
    seg_list.extend(edge_shapes(&board.drawings));
    if !seg_list.is_empty() {
        success = convert_outline_to_polygon(&seg_list, outlines, error_max, error_max, chaining_epsilon);
    }
    if (!success || outlines.outline_count() == 0) && infer_outline_if_necessary {
        if let Some(inferred) = inferred_outline(board, footprint_bbox) {
            *outlines = inferred;
        }
    }
    fp_holes.simplify();
    outlines.boolean_subtract(&fp_holes);
    success
}

/// `BOARD::GetBoardPolygonOutlines`. An inferred outline is not built for a board with footprints.
pub fn board_polygon_outlines(board: &Board, infer_outline_if_necessary: bool) -> (bool, ShapePolySet) {
    let mut outlines = ShapePolySet::new();
    let success = build_board_polygon_outlines(board, &mut outlines, infer_outline_if_necessary, None);
    outlines.simplify();
    (success, outlines)
}

/// `BOARD::GetBoardPolygonOutlines( aOutlines, true )`, with `FOOTPRINT::GetBoundingBox( true )` by footprint index
/// for the inferred outline.
pub fn board_polygon_outlines_inferred(board: &Board, footprint_bbox: &dyn Fn(usize) -> Box2I) -> (bool, ShapePolySet) {
    let mut outlines = ShapePolySet::new();
    let success = build_board_polygon_outlines(board, &mut outlines, true, Some(footprint_bbox));
    outlines.simplify();
    (success, outlines)
}
