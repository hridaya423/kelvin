// Port of KiCad 10.0.8 pcbnew/router/pns_tool_base.cpp (TOOL_BASE::Reset, pickSingleItem and snapToItem), with PCB_GRID_HELPER::AlignToSegment and AlignToArc of pcbnew/tools/pcb_grid_helper.cpp, for a
// caller without a view: every layer is visible, the contrast is normal, and the grid does not align a point.

use std::path::Path;

use self_cell::self_cell;

use crate::geom::seg::Seg;
use crate::geom::shape_arc::ShapeArc;
use crate::geom::V2;
use crate::pcb::board::Board;
use crate::project::project_file::ProjectFile;

use super::pns_item::{ItemId, NetHandle, ARC_T, SEGMENT_T, SOLID_T, VIA_T};
use super::pns_kicad_iface::{BoardRules, KicadIface, KicadIfaceError};
use super::pns_router::Router;
use super::pns_routing_settings::PnsMode;

struct SessionBoard {
    board: Board,
    rules: BoardRules,
}

self_cell!(
    struct IfaceCell {
        owner: SessionBoard,
        #[covariant]
        dependent: KicadIface,
    }
);

self_cell!(
    struct RouterCell {
        owner: IfaceCell,
        #[not_covariant]
        dependent: Router,
    }
);

pub struct ToolBase {
    cell: RouterCell,
}

unsafe impl Send for ToolBase {}

impl ToolBase {
    pub fn new(
        board: &Board,
        project: Option<&ProjectFile>,
        rules_path: Option<&Path>,
        make_iface: impl for<'b> FnOnce(&'b Board, &'b BoardRules) -> Result<KicadIface<'b>, KicadIfaceError>,
    ) -> Result<ToolBase, KicadIfaceError> {
        let owner = SessionBoard { board: board.clone(), rules: BoardRules::new(board, project, rules_path) };
        let iface = IfaceCell::try_new(owner, |owner| make_iface(&owner.board, &owner.rules))?;
        let mut cell = RouterCell::new(iface, |iface| Router::new(iface.borrow_dependent()));
        cell.with_dependent_mut(|_, router| router.sync_world());
        Ok(ToolBase { cell })
    }

    pub fn with<R: Send>(&mut self, f: impl for<'a> FnOnce(&'a KicadIface<'a>, &mut Router<'a>) -> R) -> R {
        self.cell.with_dependent_mut(|cell, router| f(cell.borrow_dependent(), router))
    }

    pub fn iface(&self) -> &KicadIface<'_> {
        self.cell.borrow_owner().borrow_dependent()
    }
}

pub fn pick_single_item(
    router: &Router<'_>,
    at: V2,
    net: NetHandle,
    layer: i32,
    top_layer: i32,
    ignore_pads: bool,
    avoid_items: &[ItemId],
) -> Option<ItemId> {
    let tl = if layer > 0 { layer } else { top_layer };
    let iface = router.get_interface();
    let world = router.get_world();
    let mut prioritized: [Option<ItemId>; 5] = [None; 5];
    let mut dist = [i64::MAX; 5];

    let candidates = router.query_hover_items(at, 0);

    for id in candidates.items.iter().filter_map(|entry| entry.stored()) {
        let item = world.item(id);

        if !item.is_routable() || !iface.is_pns_copper_layer(item.layers().start()) {
            continue;
        }

        if !iface.is_any_layer_visible(&item.layers()) || avoid_items.contains(&id) {
            continue;
        }

        if item.of_kind(SOLID_T) && ignore_pads {
            continue;
        } else if iface.get_net_code(net) <= 0 || item.net() == net {
            if item.of_kind(VIA_T | SOLID_T) {
                let centre = item.shape(layer).map_or(at, |shape| shape.centre());
                let d = (centre - at).squared_euclidean_norm();

                if d < dist[2] {
                    prioritized[2] = Some(id);
                    dist[2] = d;
                }

                if item.layers().overlaps_layer(tl) && d < dist[0] {
                    prioritized[0] = Some(id);
                    dist[0] = d;
                }
            } else {
                let d = (item.anchor(0) - at).squared_euclidean_norm().min((item.anchor(1) - at).squared_euclidean_norm());

                if d < dist[3] {
                    prioritized[3] = Some(id);
                    dist[3] = d;
                }

                if item.layers().overlaps_layer(tl) && d < dist[1] {
                    prioritized[1] = Some(id);
                    dist[1] = d;
                }
            }
        } else if item.of_kind(SOLID_T) && item.is_free_pad() {
            if item.shape(-1).is_some_and(|shape| shape.collide_seg(&Seg::new(at, at), 0, None, None)) {
                prioritized[0] = Some(id);
                dist[0] = 0;
            }
        } else if item.net().is_null() && router.settings().mode() == PnsMode::MarkObstacles {
            if item.layers().overlaps_layer(tl) {
                prioritized[4] = Some(id);
            }
        }
    }

    prioritized.into_iter().flatten().find(|id| layer < 0 || world.item(*id).layers().overlaps_layer(layer))
}

pub fn snap_to_item(router: &Router<'_>, item: Option<ItemId>, p: V2) -> V2 {
    let Some(item) = item.map(|id| router.get_world().item(id)) else { return p };

    if !router.get_interface().is_item_visible(item) {
        return p;
    }

    match item.kind() {
        SOLID_T => {
            let solid = item.as_solid().expect("a solid item is a solid");
            if solid.anchor_points.is_empty() {
                return item.anchor(0);
            }
            let mut anchor = V2::ZERO;
            let mut min_dist = i64::MAX;
            for candidate in &solid.anchor_points {
                let dist_sq = (p - *candidate).squared_euclidean_norm();
                if dist_sq < min_dist {
                    min_dist = dist_sq;
                    anchor = *candidate;
                }
            }
            anchor
        }
        VIA_T => item.as_via().expect("a via item is a via").pos,
        SEGMENT_T | ARC_T => {
            let (a, b) = (item.anchor(0), item.anchor(1));
            let half_width = i64::from(item.width() / 2);
            let w_sq = half_width * half_width;
            let dist_a_sq = (p - a).squared_euclidean_norm();
            let dist_b_sq = (p - b).squared_euclidean_norm();
            if dist_a_sq < w_sq || dist_b_sq < w_sq {
                if dist_a_sq < dist_b_sq { a } else { b }
            } else if item.kind() == SEGMENT_T {
                align_to_segment(p, item.as_segment().expect("a segment item is a segment").seg())
            } else {
                align_to_arc(p, &item.as_arc().expect("an arc item is an arc").arc)
            }
        }
        _ => p,
    }
}

const GRID_SNAP_EPSILON_SQ: i64 = 4;

fn snap_axes(aligned: V2) -> [Seg; 4] {
    [
        Seg::new(aligned, aligned + V2::new(1, 0)),
        Seg::new(aligned, aligned + V2::new(0, 1)),
        Seg::new(aligned, aligned + V2::new(1, 1)),
        Seg::new(aligned, aligned + V2::new(1, -1)),
    ]
}

fn nearest_snap(point: V2, aligned: V2, ends: [V2; 2], intersections: &[V2]) -> V2 {
    let mut nearest = aligned;
    let mut min_d_sq = i64::MAX;
    for end in ends {
        let d_sq = (end - point).squared_euclidean_norm();
        if d_sq < min_d_sq {
            min_d_sq = d_sq;
            nearest = end;
        }
    }
    for &intersection in intersections {
        let d_sq = (intersection - aligned).squared_euclidean_norm();
        if d_sq < min_d_sq {
            min_d_sq = d_sq;
            nearest = intersection;
        }
    }
    nearest
}

pub fn align_to_segment(point: V2, seg: &Seg) -> V2 {
    let intersections: Vec<V2> = snap_axes(point)
        .iter()
        .filter_map(|axis| seg.intersect_lines(axis))
        .filter(|hit| seg.squared_distance(*hit) <= GRID_SNAP_EPSILON_SQ)
        .collect();
    nearest_snap(point, point, [seg.a, seg.b], &intersections)
}

pub fn align_to_arc(point: V2, arc: &ShapeArc) -> V2 {
    let mut intersections = Vec::new();
    for axis in snap_axes(point) {
        arc.intersect_line(&axis, &mut intersections);
    }
    nearest_snap(point, point, [arc.p0(), arc.p1()], &intersections)
}
