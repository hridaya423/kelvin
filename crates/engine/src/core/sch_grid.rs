// Port of KiCad 10.0.8 eeschema/tools/ee_grid_helper.cpp (GetGridSize for the default grid settings of
// common/settings/app_settings.cpp, GetItemGrid, BestSnapAnchor, computeAnchors, nearestAnchor) and
// common/tool/grid_helper.cpp (Align, computeNearest), for a view that shows every item, has its grid origin at zero,
// and draws no construction lines.

use std::collections::BTreeMap;

use serde_json::{Value, json};

use crate::geom::box2::Box2I;
use crate::geom::trigo::test_segment_hit;
use crate::geom::util::ki_round;
use crate::geom::{V2, V2L};
use crate::kiid::Kiid;
use crate::sch::LibSymbol;
use crate::sch::format::mils_to_iu;
use crate::sch::screen::SchItem;
use crate::sch::wires;

use super::args::{ArgDef, ArgKind, Args};
use super::queries::QueryDef;
use super::sch_create::{point_iu, screen_document};
use super::sch_edit::{Work, grid};
use super::{CommandError, Engine};

/// `SNAP_RANGE` of eeschema/default_values.h, in mils.
const SNAP_RANGE: f64 = 55.0;

pub(super) const GRID_SNAP: QueryDef = QueryDef {
    name: "grid.snap",
    title: "Snap a point",
    description: "The point that KiCad's cursor snaps to at a point of a schematic document, for an item that uses the \
                  given grid. With grid snapping, the nearest grid point (connectable items and wires on 50 mils, text \
                  on 10 mils, graphics on the current 50 mil grid). Without it, the nearest connection point of a \
                  connectable item within 55 mils, if the grid is not the graphics grid, or else the point itself. \
                  Returns `at`, the grid size, what the point snapped to, and the item of a connection point.",
    args: &[
        ArgDef::new("document", ArgKind::Text, "The schematic document, as summary names it.").required(),
        ArgDef::new("at", ArgKind::Point, "The point in nanometres, a multiple of 100.").required(),
        ArgDef::new("grid", ArgKind::Text, "The grid of the item that the point places or moves.")
            .values(&["connectable", "wires", "text", "graphics"])
            .default("\"connectable\""),
        ArgDef::new("snap_to_grid", ArgKind::Bool, "KiCad's grid snapping setting.").default("true"),
    ],
    run: grid_snap,
};

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Grid {
    Current,
    Connectable,
    Wires,
    Text,
    Graphics,
}

/// `EE_GRID_HELPER::GetGridSize` with the default overrides of the schematic editor: connectable items and wires
/// on 50 mils, text on 10 mils, graphics on the current grid.
pub(super) fn grid_size(kind: Grid) -> i32 {
    match kind {
        Grid::Connectable | Grid::Wires => mils_to_iu(50.0),
        Grid::Text => mils_to_iu(10.0),
        Grid::Current | Grid::Graphics => grid(),
    }
}

/// `EE_GRID_HELPER::GetItemGrid`. A group takes its members in member order, where KiCad iterates an unordered set.
pub(super) fn item_grid(work: &Work, item: &SchItem) -> Grid {
    match item {
        SchItem::Symbol(_) | SchItem::Sheet(_) | SchItem::NoConnect(_) | SchItem::Label(_) | SchItem::RuleArea(_) => Grid::Connectable,
        SchItem::Text(_) => Grid::Text,
        SchItem::Shape(_) | SchItem::TextBox(_) | SchItem::Bitmap(_) => Grid::Graphics,
        SchItem::Junction(_) | SchItem::BusEntry(_) => Grid::Wires,
        SchItem::Line(_) if wires::is_connectable(item) => Grid::Wires,
        SchItem::Line(_) => Grid::Graphics,
        SchItem::Group(group) => {
            let members: Vec<SchItem> = group.members.iter().filter_map(|&member| work.get(member)).collect();
            let Some(first) = members.first() else { return Grid::Current };
            let mut kind = item_grid(work, first);
            for member in &members {
                let member_kind = item_grid(work, member);
                if grid_size(member_kind) > grid_size(kind) {
                    kind = member_kind;
                }
            }
            kind
        }
        SchItem::Table(_) => Grid::Current,
    }
}

/// `GRID_HELPER::Align` with the grid origin at zero: `computeNearest`, or the point itself without grid snapping.
pub(super) fn align(point: V2, size: i32, use_grid: bool) -> V2 {
    if !use_grid {
        return point;
    }
    let nearest = |value: i32| ki_round(f64::from(value) / f64::from(size)) * size;
    V2::new(nearest(point.x), nearest(point.y))
}

/// `EE_GRID_HELPER::computeAnchors` without text: the snappable anchors of one item, each with its item.
fn compute_anchors(
    item: &SchItem,
    work: &Work,
    lib_symbols: &BTreeMap<String, LibSymbol>,
    reference: V2,
    use_grid: bool,
    anchors: &mut Vec<(V2, Kiid)>,
) {
    let anchored = match item {
        SchItem::Group(group) => {
            for member in group.members.iter().filter_map(|&member| work.get(member)) {
                compute_anchors(&member, work, lib_symbols, reference, use_grid, anchors);
            }
            false
        }
        SchItem::Line(_) => wires::is_connectable(item),
        SchItem::Symbol(_) | SchItem::Sheet(_) | SchItem::Junction(_) | SchItem::NoConnect(_) | SchItem::Label(_) | SchItem::BusEntry(_) => true,
        _ => false,
    };
    if !anchored {
        return;
    }
    for point in wires::connection_points(item, lib_symbols) {
        anchors.push((point, item.uuid()));
    }
    if let SchItem::Line(line) = item {
        let point = align(reference, grid(), use_grid);
        let possible = if line.start.x == line.end.x {
            Some(V2::new(line.start.x, point.y))
        } else if line.start.y == line.end.y {
            Some(V2::new(point.x, line.start.y))
        } else {
            None
        };
        if let Some(possible) = possible.filter(|&possible| test_segment_hit(possible, line.start, line.end, 0)) {
            anchors.push((possible, line.uuid));
        }
    }
}

/// `EE_GRID_HELPER::BestSnapAnchor` with snapping on and nothing skipped.
fn grid_snap(engine: &Engine, args: &Args) -> Result<Value, CommandError> {
    let design = engine.design();
    let doc = screen_document(design, args.text("document"))?;
    let origin = point_iu("at", args.point("at"))?;
    let kind = match args.text("grid") {
        "wires" => Grid::Wires,
        "text" => Grid::Text,
        "graphics" => Grid::Graphics,
        _ => Grid::Connectable,
    };
    let use_grid = args.bool("snap_to_grid");
    let snap_range = mils_to_iu(SNAP_RANGE);
    let snap_distance = f64::from(V2::new(snap_range, snap_range).euclidean_norm());
    let area = Box2I::new(V2::new(origin.x - snap_range / 2, origin.y - snap_range / 2), V2L::new(i64::from(snap_range), i64::from(snap_range)));
    let work = Work::new(design, doc);
    let screen = design.screen(doc);
    let mut anchors = Vec::new();
    for item in &screen.items {
        if work.bbox(item).intersects(&area) {
            compute_anchors(item, &work, &screen.lib_symbols, origin, use_grid, &mut anchors);
        }
    }
    let mut nearest: Option<(f64, V2, Kiid)> = None;
    if kind != Grid::Graphics {
        for &(point, id) in &anchors {
            let dist = point.distance(origin);
            if nearest.is_none_or(|(best, _, _)| dist < best) {
                nearest = Some((dist, point, id));
            }
        }
    }
    let size = grid_size(kind);
    let nearest_grid = align(origin, size, use_grid);
    let (point, snapped, item) = match nearest {
        Some((dist, point, id)) if dist < snap_distance => {
            if use_grid && f64::from((nearest_grid - origin).euclidean_norm()) < snap_distance {
                (nearest_grid, "grid", None)
            } else {
                (point, "anchor", Some(id.to_string()))
            }
        }
        _ if use_grid => (nearest_grid, "grid", None),
        _ => (origin, "none", None),
    };
    Ok(json!({
        "at": [i64::from(point.x) * 100, i64::from(point.y) * 100],
        "grid": i64::from(size) * 100,
        "snapped_to": snapped,
        "item": item,
    }))
}

#[cfg(test)]
mod tests;
