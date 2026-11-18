// Port of KiCad 10.0.8 pcbnew/router/pns_kicad_iface.cpp (PNS_KICAD_IFACE_BASE::inheritTrackWidth and ImportSizes).

use crate::geom::seg::Seg;
use crate::geom::vector2d::V2D;
use crate::geom::V2;
use crate::router::pns_item::{Item, ItemId, ItemRef, NetHandle, ARC_T, SEGMENT_T, SOLID_T, VIA_T};
use crate::router::pns_layerset::PnsLayerRange;
use crate::router::pns_node::{Constraint, ConstraintType, RuleResolver, World};
use crate::router::pns_segment::Segment;
use crate::router::pns_sizes_settings::SizesSettings;
use crate::router::pns_via::{Via, ViaType};

use super::KicadIface;

impl KicadIface<'_> {
    pub fn inherit_track_width(&self, world: &World<'_>, item: ItemRef<'_>, start_position: V2) -> Option<i32> {
        let try_get_track_width = |i: ItemRef<'_>| match i.kind() {
            SEGMENT_T | ARC_T => i.width(),
            _ => -1,
        };

        let item_track_width = try_get_track_width(item);
        if item_track_width > 0 {
            return Some(item_track_width);
        }

        let p = match item.kind() {
            VIA_T | SOLID_T => item.anchor(0),
            _ => return None,
        };

        let node = item.owning_node(world).expect("an item that inherits a width belongs to a node");
        let jt = world.find_joint_for(node, p, &item).expect("a pad or via has a joint at its position");
        let linked: Vec<ItemId> = jt
            .link_list()
            .iter()
            .copied()
            .filter(|id| Some(*id) != item.id)
            .filter(|id| world.item(*id).of_kind(SEGMENT_T | ARC_T))
            .collect();

        if linked.is_empty() {
            return None;
        }

        let start_layer = self.start_layer.get();

        if start_position != V2::ZERO {
            let mut closest = None;
            let mut min_dist = i64::MAX;

            for id in &linked {
                let li = world.item(*id);
                if li.layer() != start_layer {
                    continue;
                }
                let anchor0 = li.anchor(0);
                let anchor1 = li.anchor(1);
                let other_end = if (anchor0 - p).squared_euclidean_norm() > (anchor1 - p).squared_euclidean_norm() { anchor0 } else { anchor1 };
                let dist = (other_end - start_position).squared_euclidean_norm();
                if dist < min_dist {
                    min_dist = dist;
                    closest = Some(li);
                }
            }

            if let Some(closest) = closest {
                let w = try_get_track_width(closest);
                if w > 0 {
                    return Some(w);
                }
            }
        }

        let mut min_current_layer = i32::MAX;
        let mut min_all_layers = i32::MAX;

        for id in &linked {
            let li = world.item(*id);
            let w = try_get_track_width(li);
            if w > 0 {
                min_all_layers = min_all_layers.min(w);
                if li.layer() == start_layer {
                    min_current_layer = min_current_layer.min(w);
                }
            }
        }

        if min_all_layers == i32::MAX {
            return None;
        }

        Some(if min_current_layer < i32::MAX { min_current_layer } else { min_all_layers })
    }

    fn query_dummy(&self, ty: ConstraintType, a: &Item, b: Option<&Item>, layer: i32, constraint: &mut Constraint) -> bool {
        self.resolver.query_constraint(ty, Some(a.as_ref()), b.map(Item::as_ref), layer, constraint)
    }

    pub fn import_sizes(
        &self,
        world: &World<'_>,
        sizes: &mut SizesSettings,
        start_item: Option<ItemRef<'_>>,
        start_position: V2D,
    ) -> bool {
        let bds = self.design_settings();
        let default = &self.rules.net_settings().default_net_class;
        let mut constraint = Constraint::default();

        if let Some(item) = start_item {
            if self.start_layer.get() < 0 {
                self.start_layer.set(item.layer());
            }
        }
        let start_layer = self.start_layer.get();

        sizes.clearance = bds.min_clearance;
        sizes.min_clearance = bds.min_clearance;
        sizes.clearance_source = "board minimum clearance".to_string();

        let mut start_anchor = 0;
        let start_pos_int = V2::new(start_position.x as i32, start_position.y as i32);

        if let Some(item) = start_item.filter(|i| i.kind() == SEGMENT_T) {
            let anchor0_distance = start_pos_int.distance(item.anchor(0));
            let anchor1_distance = start_pos_int.distance(item.anchor(1));
            if anchor1_distance < anchor0_distance {
                start_anchor = 1;
            }
        }

        let dummy_track = |net: NetHandle, anchor: V2| {
            let mut segment = Segment::new(Seg::new(anchor, anchor), net);
            segment.base.layers = PnsLayerRange::new(start_layer, start_layer);
            Item::Segment(segment)
        };

        if let Some(item) = start_item {
            let dummy = dummy_track(item.net(), item.anchor(start_anchor));
            if self.query_dummy(ConstraintType::Clearance, &dummy, None, start_layer, &mut constraint)
                && constraint.value.min() >= bds.min_clearance
            {
                sizes.clearance = constraint.value.min();
                sizes.clearance_source = constraint.rule_name.clone();
            }
        }

        let mut track_width = bds.track_min_width;
        let mut found = false;
        sizes.width_source = "board minimum track width".to_string();

        let custom_width = self.custom_track_width.get();

        if self.use_connected_track_width && custom_width.is_none() {
            if let Some(item) = start_item {
                if let Some(w) = self.inherit_track_width(world, item, start_pos_int) {
                    track_width = w;
                    found = true;
                    sizes.width_source = "existing track".to_string();
                }
            }
        }

        if !found && custom_width.is_none() {
            if let Some(item) = start_item {
                let dummy = dummy_track(item.net(), item.anchor(start_anchor));
                if self.query_dummy(ConstraintType::Width, &dummy, None, start_layer, &mut constraint) {
                    track_width = track_width.max(constraint.value.opt());
                    found = true;
                    if track_width == constraint.value.opt() {
                        sizes.width_source = constraint.rule_name.clone();
                    }
                }
            }
        }

        if !found {
            let current = custom_width.unwrap_or_else(|| default.track_width.get());
            track_width = track_width.max(current);
            if custom_width.is_none() {
                sizes.width_source = "netclass 'Default'".to_string();
            } else if track_width == current {
                sizes.width_source = "user choice".to_string();
            }
        }

        sizes.track_width = track_width;
        sizes.board_min_track_width = bds.track_min_width;
        sizes.track_width_is_explicit = !self.use_connected_track_width || custom_width.is_some();

        let mut via_diameter = bds.vias_min_size;
        let mut via_drill = bds.min_through_drill;
        let item_net = start_item.map_or(NetHandle::NULL, |i| i.net());
        let dummy_via = Item::Via(Via::new(V2::ZERO, PnsLayerRange::default(), 0, 0, item_net, ViaType::Through));
        let coupled_net = start_item.map_or(NetHandle::NULL, |i| self.resolver.dp_coupled_net(i.net()));
        let coupled_via = Item::Via(Via::new(V2::ZERO, PnsLayerRange::default(), 0, 0, coupled_net, ViaType::Through));

        if start_item.is_some() {
            if self.query_dummy(ConstraintType::ViaDiameter, &dummy_via, None, start_layer, &mut constraint) {
                via_diameter = via_diameter.max(constraint.value.opt());
            }
            if self.query_dummy(ConstraintType::ViaHole, &dummy_via, None, start_layer, &mut constraint) {
                via_drill = via_drill.max(constraint.value.opt());
            }
        } else {
            via_diameter = default.via_diameter.get();
            via_drill = default.via_drill.get();
        }

        sizes.via_diameter = via_diameter;
        sizes.via_drill = via_drill;

        let mut diff_pair_width = bds.track_min_width;
        let mut diff_pair_gap = bds.min_clearance;
        let mut diff_pair_via_gap = bds.min_clearance;
        sizes.diff_pair_width_source = "board minimum track width".to_string();
        sizes.diff_pair_gap_source = "board minimum clearance".to_string();
        found = false;

        if self.use_connected_track_width {
            if let Some(item) = start_item {
                if let Some(w) = self.inherit_track_width(world, item, start_pos_int) {
                    diff_pair_width = w;
                    found = true;
                }
            }
        }

        if let Some(item) = start_item {
            let dummy = dummy_track(item.net(), item.anchor(0));
            let coupled = dummy_track(coupled_net, item.anchor(0));

            if !found && self.query_dummy(ConstraintType::Width, &dummy, Some(&coupled), start_layer, &mut constraint) {
                diff_pair_width = diff_pair_width.max(constraint.value.opt());
                if diff_pair_width == constraint.value.opt() {
                    sizes.diff_pair_width_source = constraint.rule_name.clone();
                }
            }

            if self.query_dummy(ConstraintType::DiffPairGap, &dummy, Some(&coupled), start_layer, &mut constraint) {
                diff_pair_gap = diff_pair_gap.max(constraint.value.opt());
                diff_pair_via_gap = diff_pair_via_gap.max(constraint.value.opt());
                if diff_pair_gap == constraint.value.opt() {
                    sizes.diff_pair_gap_source = constraint.rule_name.clone();
                }
            }
        } else {
            diff_pair_width = default.diff_pair_width.get();
            diff_pair_gap = default.diff_pair_gap.get();
            diff_pair_via_gap = default.diff_pair_via_gap.value.unwrap_or(diff_pair_gap);
            sizes.diff_pair_width_source = "user choice".to_string();
            sizes.diff_pair_gap_source = "user choice".to_string();
        }

        sizes.diff_pair_width = diff_pair_width;
        sizes.diff_pair_gap = diff_pair_gap;
        sizes.diff_pair_via_gap = diff_pair_via_gap;
        sizes.diff_pair_via_gap_same_as_trace_gap = false;

        let mut hole_to_hole_min = bds.hole_to_hole_min;
        if self.query_dummy(ConstraintType::HoleToHole, &dummy_via, Some(&dummy_via), -1, &mut constraint) {
            hole_to_hole_min = constraint.value.min();
        }
        sizes.hole_to_hole = hole_to_hole_min;

        if self.query_dummy(ConstraintType::HoleToHole, &dummy_via, Some(&coupled_via), -1, &mut constraint) {
            hole_to_hole_min = constraint.value.min();
        }
        sizes.diff_pair_hole_to_hole = hole_to_hole_min.max(sizes.hole_to_hole);

        let mut copper_to_hole = bds.hole_clearance;
        for ty in [ConstraintType::HoleClearance, ConstraintType::PhysicalHoleClearance] {
            if self.query_dummy(ty, &dummy_via, Some(&coupled_via), -1, &mut constraint) {
                copper_to_hole = copper_to_hole.max(constraint.value.min());
            }
            if self.query_dummy(ty, &coupled_via, Some(&dummy_via), -1, &mut constraint) {
                copper_to_hole = copper_to_hole.max(constraint.value.min());
            }
        }
        sizes.diff_pair_copper_to_hole = copper_to_hole;

        true
    }
}
