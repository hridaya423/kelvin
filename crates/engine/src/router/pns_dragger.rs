// Port of KiCad 10.0.8 pcbnew/router/pns_dragger.h and pns_dragger.cpp.

use crate::geom::box2::Box2I;
use crate::geom::direction45::Direction45;
use crate::geom::seg::Seg;
use crate::geom::util::ki_round;
use crate::geom::vector2d::{V2D, V2L};
use crate::geom::V2;

use super::pns_algo_base::AlgoCtx;
use super::pns_item::{Item, ItemId, ItemRef, NetHandle, ANY_T, ARC_T, MK_LOCKED, SEGMENT_T, VIA_T};
use super::pns_itemset::{ItemSet, SetEntry};
use super::pns_line::{Line, MAX_TANGENT_ANGLE_DEVIATION, MAX_TRACK_LENGTH_TO_KEEP, PCB_IU_PER_MM};
use super::pns_link_holder::LinkHolder;
use super::pns_mouse_trail_tracer::MouseTrailTracer;
use super::pns_node::{NodeId, World};
use super::pns_optimizer::{Optimizer, LIMIT_CORNER_COUNT, MERGE_COLINEAR, MERGE_SEGMENTS};
use super::pns_router::{commit_routing, DM_ARC, DM_CORNER, DM_FREE_ANGLE, DM_SEGMENT, DM_VIA};
use super::pns_routing_settings::PnsMode;
use super::pns_segment::Segment;
use super::pns_shove::{Shove, ShoveStatus, SHP_DONT_LOCK_ENDPOINTS, SHP_REVERSED, SHP_SHOVE};
use super::pns_via::{Via, ViaHandle};
use super::pns_walkaround::{WalkPolicy, Walkaround, WalkaroundStatus};

pub struct Dragger {
    world: NodeId,
    initial_via: ViaHandle,
    dragged_via: ViaHandle,
    last_node: Option<NodeId>,
    pre_drag_node: NodeId,
    mode: i32,
    dragged_line: Line,
    last_drag_solution: Line,
    shove: Option<Shove>,
    dragged_segment_index: i32,
    drag_status: bool,
    current_mode: PnsMode,
    last_valid_point: V2,
    dragged_items: ItemSet,
    free_angle_mode: bool,
    force_mark_obstacles_mode: bool,
    mouse_trail_tracer: MouseTrailTracer,
}

impl Dragger {
    pub fn new(world: NodeId) -> Dragger {
        Dragger {
            world,
            initial_via: ViaHandle::default(),
            dragged_via: ViaHandle::default(),
            last_node: None,
            pre_drag_node: world,
            mode: DM_SEGMENT,
            dragged_line: Line::default(),
            last_drag_solution: Line::default(),
            shove: None,
            dragged_segment_index: 0,
            drag_status: false,
            current_mode: PnsMode::MarkObstacles,
            last_valid_point: V2::ZERO,
            dragged_items: ItemSet::new(),
            free_angle_mode: false,
            force_mark_obstacles_mode: false,
            mouse_trail_tracer: MouseTrailTracer::new(),
        }
    }

    pub fn set_world(&mut self, world: NodeId) {
        self.world = world;
    }

    fn propagate_via_forces(&self, ctx: &AlgoCtx<'_, '_>, node: NodeId, via: &mut Via) -> bool {
        let mut force = V2::ZERO;
        let lead = -self.mouse_trail_tracer.get_trail_lead_vector();
        let iter_limit = ctx.settings.via_force_prop_iteration_limit;

        if via.pushout_force(ctx.world, node, lead, &mut force, ANY_T, iter_limit) {
            via.set_pos(via.pos + force);
            return true;
        }

        false
    }

    fn check_virtual_via(&self, world: &World<'_>, p: V2, seg_id: ItemId) -> Option<ItemId> {
        let item = world.item(seg_id);
        let seg = item.as_segment().expect("a segment start item");
        let w2 = (seg.width() / 2) as f64;

        let dist_a = (V2D::from(p) - V2D::from(seg.seg().a)).euclidean_norm();
        let dist_b = (V2D::from(p) - V2D::from(seg.seg().b)).euclidean_norm();

        let psnap = if dist_a <= w2 {
            seg.seg().a
        } else if dist_b <= w2 {
            seg.seg().b
        } else {
            return None;
        };

        let jt = world.find_joint_for(self.world, psnap, &item)?;

        jt.link_list().iter().copied().find(|id| {
            let linked = world.item(*id);
            linked.is_virtual() && linked.of_kind(VIA_T)
        })
    }

    fn start_drag_segment(&mut self, world: &World<'_>, p: V2, seg_id: ItemId) -> bool {
        let seg = world.item(seg_id).as_segment().expect("a segment start item");
        let w2 = (seg.width() / 2) as f64;

        self.dragged_line =
            world.assemble_line_ex(self.world, seg_id, Some(&mut self.dragged_segment_index), false, false, true);
        self.last_drag_solution = self.dragged_line.clone();

        let dist_a = (V2D::from(p) - V2D::from(seg.seg().a)).euclidean_norm();
        let dist_b = (V2D::from(p) - V2D::from(seg.seg().b)).euclidean_norm();

        if dist_a < w2 || dist_b < w2 {
            self.mode = DM_CORNER;

            if dist_b <= dist_a {
                self.dragged_segment_index += 1;
            }
        } else if self.free_angle_mode {
            if dist_b < dist_a
                && self.dragged_segment_index < self.dragged_line.point_count() - 2
                && !self.dragged_line.line.is_pt_on_arc((self.dragged_segment_index + 1) as usize)
            {
                self.dragged_segment_index += 1;
            }

            self.mode = DM_CORNER;
        } else {
            self.mode = DM_SEGMENT;
        }

        true
    }

    fn start_drag_arc(&mut self, ctx: &mut AlgoCtx<'_, '_>, arc_id: ItemId) -> bool {
        let arc = ctx.world.item(arc_id).as_arc().expect("an arc start item").clone_item();
        let central_angle = arc.arc.central_angle().as_degrees().abs();

        if central_angle + MAX_TANGENT_ANGLE_DEVIATION >= 180.0 {
            let limit = 180.0 - MAX_TANGENT_ANGLE_DEVIATION;
            ctx.set_failure_reason(&format!("Unable to drag arc tracks of {limit:.1} degrees or greater."));
            return false;
        }

        let mut probe_idx = 0;
        let probe = ctx.world.assemble_line_ex(self.world, arc_id, Some(&mut probe_idx), false, false, true);

        let mut arc_idx: isize = -1;
        let mut first_arc_pt = -1;
        let mut last_arc_pt = -1;

        for i in 0..probe.point_count() {
            let a = probe.line.arc_index(i as usize);

            if a < 0 {
                continue;
            }

            if arc_idx < 0 {
                arc_idx = a;
            }

            if a == arc_idx {
                if first_arc_pt < 0 {
                    first_arc_pt = i;
                }

                last_arc_pt = i;
            }
        }

        let isolated_start = first_arc_pt == 0;
        let isolated_end = last_arc_pt == probe.point_count() - 1;

        if isolated_start || isolated_end {
            let max_stub_iu = ki_round(MAX_TRACK_LENGTH_TO_KEEP * PCB_IU_PER_MM);
            let stub_len = 1.max(max_stub_iu / 2);

            let center = arc.arc.center();
            let mid = arc.arc.arc_mid();

            let outward_tangent = |endpoint: V2| -> V2 {
                let radial = endpoint - center;
                let mut perp = V2::new(-radial.y, radial.x);
                let to_mid = mid - endpoint;

                if perp.x.wrapping_mul(to_mid.x).wrapping_add(perp.y.wrapping_mul(to_mid.y)) > 0 {
                    perp = V2::new(radial.y, -radial.x);
                }

                let mag = (perp.x as f64).hypot(perp.y as f64);

                if mag <= 0.0 {
                    return V2::new(stub_len, 0);
                }

                V2::new(
                    ki_round(perp.x.wrapping_mul(stub_len) as f64 / mag),
                    ki_round(perp.y.wrapping_mul(stub_len) as f64 / mag),
                )
            };

            if isolated_start {
                let p0 = arc.arc.p0();
                let stub_far = p0 + outward_tangent(p0);
                let mut stub = Segment::new(Seg::new(stub_far, p0), arc.base.net);
                stub.set_width(arc.width());
                stub.base.layers = arc.base.layers;
                ctx.world.add_segment(self.pre_drag_node, stub, false);
            }

            if isolated_end {
                let p1 = arc.arc.p1();
                let stub_far = p1 + outward_tangent(p1);
                let mut stub = Segment::new(Seg::new(p1, stub_far), arc.base.net);
                stub.set_width(arc.width());
                stub.base.layers = arc.base.layers;
                ctx.world.add_segment(self.pre_drag_node, stub, false);
            }

            self.dragged_line = ctx.world.assemble_line_ex(
                self.pre_drag_node,
                arc_id,
                Some(&mut self.dragged_segment_index),
                false,
                false,
                true,
            );
        } else {
            self.dragged_line =
                ctx.world.assemble_line_ex(self.world, arc_id, Some(&mut self.dragged_segment_index), false, false, true);
        }

        self.mode = DM_ARC;

        true
    }

    fn start_drag_via(&mut self, world: &World<'_>, via_id: ItemId) -> bool {
        self.initial_via = world.item(via_id).as_via().expect("a via start item").make_handle();
        self.dragged_via = self.initial_via;

        self.mode = DM_VIA;

        true
    }

    fn find_via_fanout_by_handle(world: &World<'_>, node: NodeId, handle: &ViaHandle) -> ItemSet {
        let mut rv = ItemSet::new();

        let Some(jt) = world.find_joint(node, handle.pos, handle.layers.start(), handle.net) else {
            return rv;
        };

        let mut found_via = false;

        for &id in jt.link_list() {
            let item = world.item(id);

            if item.of_kind(SEGMENT_T | ARC_T) {
                let mut seg_index = 0;
                let mut l = world.assemble_line_ex(node, id, Some(&mut seg_index), false, false, true);

                if seg_index != 0 {
                    l.reverse();
                }

                rv.add_line(&l);
            } else if item.of_kind(VIA_T) && !found_via {
                rv.add(id);
                found_via = true;
            }
        }

        rv
    }

    pub fn start(&mut self, ctx: &mut AlgoCtx<'_, '_>, p: V2, primitives: &ItemSet) -> bool {
        if primitives.empty() {
            return false;
        }

        self.last_node = None;
        self.dragged_items.clear();
        self.current_mode = ctx.settings.mode();
        self.free_angle_mode = self.mode & DM_FREE_ANGLE != 0;
        self.force_mark_obstacles_mode = false;
        self.last_valid_point = p;

        self.mouse_trail_tracer.clear();
        self.mouse_trail_tracer.add_trail_point(p);

        self.pre_drag_node = ctx.world.branch(self.world);

        if self.current_mode == PnsMode::Shove && !self.free_angle_mode {
            let mut shove = Shove::new(self.pre_drag_node);
            shove.set_default_shove_policy(SHP_SHOVE);
            self.shove = Some(shove);
        }

        let Some(start_item) = primitives.items[0].stored() else {
            return false;
        };

        ctx.world.base_mut(start_item).unmark(MK_LOCKED);

        match ctx.world.item(start_item).kind() {
            SEGMENT_T => match self.check_virtual_via(ctx.world, p, start_item) {
                Some(vvia) => self.start_drag_via(ctx.world, vvia),
                None => self.start_drag_segment(ctx.world, p, start_item),
            },
            VIA_T => self.start_drag_via(ctx.world, start_item),
            ARC_T => self.start_drag_arc(ctx, start_item),
            _ => false,
        }
    }

    pub fn set_mode(&mut self, mode: i32) {
        self.mode = mode;
    }

    pub fn mode(&self) -> i32 {
        self.mode
    }

    pub fn current_nets(&self) -> Vec<NetHandle> {
        if self.mode == DM_VIA {
            vec![self.dragged_via.net]
        } else {
            vec![self.dragged_line.base.net]
        }
    }

    pub fn current_layer(&self) -> i32 {
        ItemRef::from(&self.dragged_line).layer()
    }

    pub fn get_original_line(&self) -> &Line {
        &self.dragged_line
    }

    pub fn get_force_mark_obstacles_mode(&self, drag_status: &mut bool) -> bool {
        *drag_status = self.drag_status;
        self.force_mark_obstacles_mode
    }

    fn replace_last_node(&mut self, world: &mut World<'_>, parent: NodeId) -> NodeId {
        if let Some(last) = self.last_node.take() {
            world.delete_node(last);
        }

        let last = world.branch(parent);
        self.last_node = Some(last);
        last
    }

    fn drag_mark_obstacles(&mut self, ctx: &mut AlgoCtx<'_, '_>, p: V2) -> bool {
        let last = self.replace_last_node(ctx.world, self.pre_drag_node);

        match self.mode {
            DM_SEGMENT | DM_CORNER => {
                let thresh = if ctx.settings.smooth_dragged_segments { self.dragged_line.width() / 4 } else { 0 };
                let mut orig_line = self.dragged_line.clone();
                let mut dragged = self.dragged_line.clone();
                dragged.set_snap_threshhold(thresh);
                dragged.clear_links();

                if self.mode == DM_SEGMENT {
                    dragged.drag_segment(p, self.dragged_segment_index, false);
                } else {
                    dragged.drag_corner(p, self.dragged_segment_index, self.free_angle_mode, Direction45::default());
                }

                ctx.world.remove_line(last, &mut orig_line);
                ctx.world.add_line(last, &mut dragged, false);

                self.dragged_items.clear();
                self.dragged_items.add_line(&dragged);
            }
            DM_ARC => {
                let mut orig_line = self.dragged_line.clone();
                let mut dragged = self.dragged_line.clone();
                dragged.clear_links();

                dragged.drag_arc(p, self.dragged_segment_index);

                ctx.world.remove_line(last, &mut orig_line);
                ctx.world.add_line(last, &mut dragged, false);

                self.dragged_items.clear();
                self.dragged_items.add_line(&dragged);
            }
            DM_VIA => {
                self.drag_via_mark_obstacles(ctx, self.initial_via, last, p);
            }
            _ => {}
        }

        self.drag_status = if ctx.settings.allow_drc_violations() {
            true
        } else {
            ctx.world.check_colliding_set(last, &self.dragged_items, ANY_T).is_none()
        };

        true
    }

    fn drag_via_mark_obstacles(&mut self, ctx: &mut AlgoCtx<'_, '_>, handle: ViaHandle, node: NodeId, p: V2) -> bool {
        let last = self.last_node.expect("via drag needs a drag node");
        self.dragged_items.clear();

        let fanout = Dragger::find_via_fanout_by_handle(ctx.world, node, &handle);

        if fanout.empty() {
            return true;
        }

        for entry in fanout.items {
            match entry {
                SetEntry::Owned(item) => {
                    let Item::Line(l) = *item else { continue };
                    let mut orig_line = l.clone();
                    let mut dragged_line = l;

                    dragged_line.drag_corner(
                        p,
                        orig_line.line.find(handle.pos, 0),
                        self.free_angle_mode,
                        Direction45::default(),
                    );
                    dragged_line.clear_links();

                    self.dragged_items.add_line(&dragged_line);

                    ctx.world.remove_line(last, &mut orig_line);
                    ctx.world.add_line(last, &mut dragged_line, false);
                }
                SetEntry::Stored(id) => {
                    let Some(via) = ctx.world.item(id).as_via() else { continue };
                    let mut nvia = via.clone_item();

                    nvia.set_pos(p);

                    ctx.world.remove(last, id);
                    let nid = ctx.world.add_via(last, nvia);
                    self.dragged_items.add(nid);
                }
            }
        }

        true
    }

    fn drag_via_walkaround(&mut self, ctx: &mut AlgoCtx<'_, '_>, handle: ViaHandle, node: NodeId, p: V2) -> bool {
        let last = self.last_node.expect("via drag needs a drag node");
        self.dragged_items.clear();

        let fanout = Dragger::find_via_fanout_by_handle(ctx.world, node, &handle);

        if fanout.empty() {
            return true;
        }

        let mut via_prop_ok = false;
        let mut via_target_pos = V2::ZERO;

        for entry in &fanout.items {
            let SetEntry::Stored(id) = *entry else { continue };
            let Some(via) = ctx.world.item(id).as_via() else { continue };
            let mut dragged_via = via.clone_item();

            dragged_via.set_pos(p);

            ctx.world.remove(last, id);

            if self.propagate_via_forces(ctx, last, &mut dragged_via) {
                via_target_pos = dragged_via.pos;
                via_prop_ok = true;
                let nid = ctx.world.add_via(last, dragged_via);
                self.dragged_items.add(nid);
            }
        }

        if !via_prop_ok {
            return false;
        }

        for entry in fanout.items {
            let SetEntry::Owned(item) = entry else { continue };
            let Item::Line(l) = *item else { continue };
            let mut orig_line = l.clone();
            let mut dragged_line = l;

            dragged_line.drag_corner(
                via_target_pos,
                orig_line.line.find(handle.pos, 0),
                self.free_angle_mode,
                Direction45::default(),
            );
            dragged_line.clear_links();

            if ctx.world.check_colliding(self.world, ItemRef::from(&dragged_line), ANY_T).is_some() {
                let Some(mut walk_line) = Dragger::try_walkaround(ctx, last, &dragged_line) else {
                    return false;
                };

                ctx.world.remove_line(last, &mut orig_line);
                self.optimize_and_update_dragged_line(ctx, &mut walk_line, &orig_line, p);
            } else {
                self.dragged_items.add_line(&dragged_line);

                ctx.world.remove_line(last, &mut orig_line);
                ctx.world.add_line(last, &mut dragged_line, false);
            }
        }

        true
    }

    fn optimize_and_update_dragged_line(&mut self, ctx: &mut AlgoCtx<'_, '_>, dragged: &mut Line, orig: &Line, p: V2) {
        let last = self.last_node.expect("optimizing a drag needs a drag node");
        let mut dragged_post_opt = Line::default();

        dragged.clear_links();
        dragged.unmark(ctx.world, -1);

        let mut optimizer = Optimizer::new(last, ctx.settings.get_corner_mode());

        let mut effort = MERGE_SEGMENTS;

        if ctx.settings.smooth_dragged_segments {
            effort |= MERGE_COLINEAR;
        }

        optimizer.set_effort_level(effort);

        let mut anchor = p;

        if dragged.line.find(p, 0) < 0 {
            anchor = dragged.line.nearest_point(p, true);
        }

        optimizer.set_preserve_vertex(anchor);
        dragged.line.split_at(anchor, false);

        if !ctx.settings.optimize_entire_dragged_track {
            let affected_area = dragged.changed_area(orig).unwrap_or_else(|| Box2I::new(p, V2L::new(0, 0)));
            optimizer.set_restrict_area(affected_area);
        }

        optimizer.optimize(ctx.world, dragged, Some(&mut dragged_post_opt), Some(orig));
        *dragged = dragged_post_opt.clone();

        ctx.world.add_line(last, &mut dragged_post_opt, false);
        self.dragged_items.clear();
        self.dragged_items.add_line(&dragged_post_opt);
    }

    fn try_walkaround(ctx: &AlgoCtx<'_, '_>, node: NodeId, orig: &Line) -> Option<Line> {
        let mut walkaround = Walkaround::new(node, ctx.settings);
        walkaround.set_solids_only(false);
        walkaround.set_iteration_limit(ctx.settings.walkaround_iteration_limit);
        walkaround.set_length_limit(true, 30.0);
        walkaround.set_allowed_policies(&[WalkPolicy::Shortest]);

        let wr = walkaround.route(ctx.world, ctx.settings, orig);
        let shortest = WalkPolicy::Shortest as usize;

        (wr.status[shortest] == WalkaroundStatus::Done).then(|| wr.lines[shortest].clone())
    }

    fn drag_walkaround(&mut self, ctx: &mut AlgoCtx<'_, '_>, p: V2) -> bool {
        let last = self.replace_last_node(ctx.world, self.pre_drag_node);
        let mut ok = false;

        match self.mode {
            DM_SEGMENT | DM_CORNER | DM_ARC => {
                let mut dragged = self.dragged_line.clone();
                let mut orig_line = self.dragged_line.clone();

                if self.mode == DM_ARC {
                    dragged.drag_arc(p, self.dragged_segment_index);
                } else {
                    let thresh = if ctx.settings.smooth_dragged_segments { self.dragged_line.width() / 4 } else { 0 };
                    dragged.set_snap_threshhold(thresh);

                    if self.mode == DM_SEGMENT {
                        dragged.drag_segment(p, self.dragged_segment_index, false);
                    } else {
                        dragged.drag_corner(p, self.dragged_segment_index, false, Direction45::default());
                    }
                }

                let mut dragged_walk = if ctx.world.check_colliding(self.world, ItemRef::from(&dragged), ANY_T).is_some() {
                    let walk = Dragger::try_walkaround(ctx, last, &dragged);
                    ok = walk.is_some();
                    walk.unwrap_or(dragged)
                } else {
                    ok = true;
                    dragged
                };

                if dragged_walk.point_count() < 2 {
                    ok = false;
                }

                if ok {
                    ctx.world.remove_line(last, &mut orig_line);
                    self.optimize_and_update_dragged_line(ctx, &mut dragged_walk, &orig_line, p);
                }
            }
            DM_VIA => {
                ok = self.drag_via_walkaround(ctx, self.initial_via, last, p);
            }
            _ => {}
        }

        self.drag_status = ok;

        ok
    }

    fn shove_dragged_line(&mut self, ctx: &mut AlgoCtx<'_, '_>, p: V2) {
        let mut dragged_pre_shove = self.dragged_line.clone();

        if self.mode == DM_ARC {
            dragged_pre_shove.drag_arc(p, self.dragged_segment_index);
        } else {
            let thresh = if ctx.settings.smooth_dragged_segments { self.dragged_line.width() / 2 } else { 0 };
            dragged_pre_shove.set_snap_threshhold(thresh);

            if self.mode == DM_SEGMENT {
                dragged_pre_shove.drag_segment(p, self.dragged_segment_index, false);
            } else {
                dragged_pre_shove.drag_corner(p, self.dragged_segment_index, false, Direction45::default());
            }
        }

        let shove = self.shove.as_mut().expect("shove dragging needs a shove");
        let mut ok = false;

        if self.mode != DM_ARC || dragged_pre_shove.point_count() >= 2 {
            let pre_shove_node = shove.current_node();
            ctx.world.remove_line(pre_shove_node, &mut dragged_pre_shove);

            let mut policy = SHP_SHOVE | SHP_DONT_LOCK_ENDPOINTS;

            if self.mode == DM_CORNER && self.dragged_segment_index == 0 {
                policy |= SHP_REVERSED;
            }

            shove.clear_heads();
            shove.add_heads_line(ctx.world, &dragged_pre_shove, policy);
            ok = shove.run(ctx) == ShoveStatus::Ok;
        }

        let mut dragged_post_shove =
            if ok && shove.heads_modified(-1) { shove.get_modified_head(0) } else { dragged_pre_shove };

        self.last_node = Some(ctx.world.branch(shove.current_node()));

        if ok {
            dragged_post_shove.clear_links();
            dragged_post_shove.unmark(ctx.world, -1);
            let orig = self.dragged_line.clone();
            self.optimize_and_update_dragged_line(ctx, &mut dragged_post_shove, &orig, p);
            self.last_drag_solution = dragged_post_shove;
        }

        self.drag_status = ok;
    }

    fn drag_shove(&mut self, ctx: &mut AlgoCtx<'_, '_>, p: V2) -> bool {
        if let Some(last) = self.last_node.take() {
            ctx.world.delete_node(last);
        }

        match self.mode {
            DM_SEGMENT | DM_CORNER | DM_ARC => self.shove_dragged_line(ctx, p),
            DM_VIA => {
                let shove = self.shove.as_mut().expect("shove dragging needs a shove");

                shove.disable_post_shove_optimizations(LIMIT_CORNER_COUNT);

                shove.clear_heads();
                shove.add_heads_via(self.dragged_via, p, SHP_SHOVE);

                let st = shove.run(ctx);

                if shove.heads_modified(-1) {
                    self.dragged_via = shove.get_modified_head_via(0);
                }

                let last = ctx.world.branch(shove.current_node());
                self.last_node = Some(last);

                self.dragged_items.clear();

                self.drag_status =
                    if st != ShoveStatus::Ok { self.drag_via_walkaround(ctx, self.dragged_via, last, p) } else { true };
            }
            _ => {}
        }

        self.drag_status
    }

    pub fn fix_route(&mut self, ctx: &mut AlgoCtx<'_, '_>, force_commit: bool) -> bool {
        let node = self.current_node();

        if self.drag_status {
            commit_routing(ctx.world, node);
            return true;
        }

        if self.force_mark_obstacles_mode {
            if force_commit {
                commit_routing(ctx.world, node);
                return true;
            }

            return false;
        }

        self.drag(ctx, self.last_valid_point);
        let node = self.current_node();

        if self.drag_status {
            commit_routing(ctx.world, node);
            return true;
        }

        false
    }

    pub fn drag(&mut self, ctx: &mut AlgoCtx<'_, '_>, p: V2) -> bool {
        self.mouse_trail_tracer.add_trail_point(p);

        let first_drag = self.last_node.is_none();

        let mut ret = if self.free_angle_mode || self.force_mark_obstacles_mode {
            self.drag_mark_obstacles(ctx, p)
        } else {
            match self.current_mode {
                PnsMode::MarkObstacles => self.drag_mark_obstacles(ctx, p),
                PnsMode::Shove => self.drag_shove(ctx, p),
                PnsMode::Walkaround => self.drag_walkaround(ctx, p),
            }
        };

        if ret {
            self.last_valid_point = p;
        } else if first_drag {
            self.force_mark_obstacles_mode = true;

            ret = self.drag_mark_obstacles(ctx, p);

            if ret {
                self.last_valid_point = p;
            }
        } else if let Some(last) = self.last_node {
            let parent = ctx.world.get_parent(last).expect("a drag node has a parent");
            let restored = ctx.world.branch(parent);
            ctx.world.delete_node(last);
            self.last_node = Some(restored);
            self.dragged_items.clear();
            self.last_drag_solution.clear_links();
            ctx.world.add_line(restored, &mut self.last_drag_solution, false);
        }

        ret
    }

    pub fn current_node(&self) -> NodeId {
        self.last_node.unwrap_or(self.world)
    }

    pub fn traces(&self) -> ItemSet {
        self.dragged_items.clone()
    }
}
