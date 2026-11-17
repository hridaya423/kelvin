// Port of KiCad 10.0.8 pcbnew/router/pns_kicad_iface.cpp (PNS_PCBNEW_RULE_RESOLVER).

use std::collections::BTreeMap;

use crate::geom::V2;
use crate::kiid::Kiid;
use crate::libeval::drc_rule::DrcConstraintType;
use crate::pcb::track::ViaType;
use crate::settings::layer_ids::PCB_LAYER_ID_COUNT;

use super::drc_engine::{match_dp_suffix, DrcEngine, EvalItem, ItemType};
use crate::router::pns_item::{ItemRef, NetHandle, ARC_T, HOLE_T, LINE_T, SEGMENT_T, VIA_T};
use crate::router::pns_layerset::PnsLayerRange;
use crate::router::pns_node::{Constraint, ConstraintType, RuleResolver};

const PCBNEW_LAYER_ID_START: i32 = 0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ParentItem {
    pub eval: EvalItem,
    pub edge: bool,
    pub non_plated_slot: bool,
}

pub struct PcbnewRuleResolver {
    pub drc: DrcEngine,
    pub parents: BTreeMap<Kiid, ParentItem>,
    clearance_epsilon: i32,
}

pub fn net_code(net: NetHandle) -> i32 {
    match net.0 {
        0 => -1,
        1 => 0,
        h => h as i32 - 2,
    }
}

pub fn net_handle(code: i32) -> NetHandle {
    NetHandle((code + 2) as usize)
}

fn is_hole(item: Option<ItemRef<'_>>) -> bool {
    item.is_some_and(|i| i.of_kind(HOLE_T))
}

impl PcbnewRuleResolver {
    pub fn new(drc: DrcEngine, parents: BTreeMap<Kiid, ParentItem>, clearance_epsilon: i32) -> PcbnewRuleResolver {
        PcbnewRuleResolver { drc, parents, clearance_epsilon }
    }

    fn parent_of(&self, uuid: Kiid) -> &ParentItem {
        self.parents.get(&uuid).expect("every synced board item has an entry")
    }

    fn hole_parent(&self, item: ItemRef<'_>) -> Option<&ParentItem> {
        item.parent().or_else(|| item.parent_pad_via().and_then(|pv| pv.parent())).map(|p| self.parent_of(p.uuid))
    }

    fn is_copper(&self, item: Option<ItemRef<'_>>) -> bool {
        item.is_some_and(|i| i.parent().is_none_or(|p| self.parent_of(p.uuid).eval.on_copper))
    }

    fn is_edge(&self, item: Option<ItemRef<'_>>) -> bool {
        item.and_then(|i| i.board_item()).is_some_and(|p| self.parent_of(p.uuid).edge)
    }

    fn net_name_of(&self, net: NetHandle) -> String {
        if net.is_null() { String::new() } else { self.drc.net_name(net_code(net)).to_string() }
    }

    fn find_net(&self, name: &str) -> NetHandle {
        self.drc.find_net(name).map_or(NetHandle::NULL, net_handle)
    }

    fn get_board_item(&self, item: ItemRef<'_>) -> Option<EvalItem> {
        let net = net_code(item.net()).max(0);
        let ty = match item.kind() {
            ARC_T => ItemType::Arc,
            VIA_T | HOLE_T => ItemType::Via(ViaType::Through),
            SEGMENT_T | LINE_T => ItemType::Track,
            _ => return None,
        };
        let has_drilled_hole = matches!(ty, ItemType::Via(_));
        Some(EvalItem { ty, net, on_copper: true, has_drilled_hole, local_clearance: None, clearance_overrides: None })
    }

    fn eval_item(&self, item: ItemRef<'_>) -> Option<EvalItem> {
        match item.board_item() {
            Some(parent) => Some(self.parent_of(parent.uuid).eval),
            None => self.get_board_item(item),
        }
    }

    fn query(&self, ty: ConstraintType, a: Option<&EvalItem>, b: Option<&EvalItem>, constraint: &mut Constraint) -> bool {
        let host_type = match ty {
            ConstraintType::Clearance => DrcConstraintType::Clearance,
            ConstraintType::Width => DrcConstraintType::TrackWidth,
            ConstraintType::DiffPairGap => DrcConstraintType::DiffPairGap,
            ConstraintType::Length => DrcConstraintType::Length,
            ConstraintType::DiffPairSkew => DrcConstraintType::Skew,
            ConstraintType::MaxUncoupled => DrcConstraintType::MaxUncoupled,
            ConstraintType::ViaDiameter => DrcConstraintType::ViaDiameter,
            ConstraintType::ViaHole => DrcConstraintType::HoleSize,
            ConstraintType::HoleClearance => DrcConstraintType::HoleClearance,
            ConstraintType::EdgeClearance => DrcConstraintType::EdgeClearance,
            ConstraintType::HoleToHole => DrcConstraintType::HoleToHole,
            ConstraintType::PhysicalClearance => DrcConstraintType::PhysicalClearance,
            ConstraintType::PhysicalHoleClearance => DrcConstraintType::PhysicalHoleClearance,
        };

        let Some(a) = a else { return false };

        constraint.value = self.drc.eval_rules(host_type, a, b);
        constraint.ty = ty;
        constraint.is_time_domain = false;
        true
    }

    fn query_max(&self, ty: ConstraintType, a: Option<&EvalItem>, b: Option<&EvalItem>, constraint: &mut Constraint, rv: &mut i32) {
        if self.query(ty, a, b, constraint) && constraint.value.min() > *rv {
            *rv = constraint.value.min();
        }
    }
}

impl RuleResolver for PcbnewRuleResolver {
    fn clearance(&self, a: ItemRef<'_>, b: Option<ItemRef<'_>>, use_clearance_epsilon: bool) -> i32 {
        let mut constraint = Constraint::default();
        let mut rv = 0;

        let layers = match b {
            None => a.layers(),
            Some(b) if self.is_edge(Some(a)) => b.layers(),
            Some(b) if self.is_edge(Some(b)) => a.layers(),
            Some(b) => a.layers().intersection(&b.layers()),
        };
        let layers = layers.intersection(&PnsLayerRange::new(PCBNEW_LAYER_ID_START, PCB_LAYER_ID_COUNT - 1));

        let same_net = b.is_some_and(|b| !a.net().is_null() && a.net() == b.net());
        let free_pad = b.is_some_and(|b| a.is_free_pad() || b.is_free_pad());

        let ea = self.eval_item(a);
        let eb = b.and_then(|b| self.eval_item(b));
        let (ea, eb) = (ea.as_ref(), eb.as_ref());

        let has_common_layer = layers.start() <= layers.end();

        if has_common_layer {
            if self.is_drilled_hole(a) && b.is_some_and(|b| self.is_drilled_hole(b)) {
                self.query_max(ConstraintType::HoleToHole, ea, eb, &mut constraint, &mut rv);
            } else if (is_hole(Some(a)) || is_hole(b)) && !same_net {
                self.query_max(ConstraintType::HoleClearance, ea, eb, &mut constraint, &mut rv);
            }

            if self.is_copper(Some(a)) && (b.is_none() || self.is_copper(b)) && !same_net && !free_pad {
                self.query_max(ConstraintType::Clearance, ea, eb, &mut constraint, &mut rv);
            }

            if self.is_edge(Some(a))
                || self.is_non_plated_slot(a)
                || self.is_edge(b)
                || b.is_some_and(|b| self.is_non_plated_slot(b))
            {
                self.query_max(ConstraintType::EdgeClearance, ea, eb, &mut constraint, &mut rv);
            }

            if is_hole(Some(a)) || is_hole(b) {
                self.query_max(ConstraintType::PhysicalHoleClearance, ea, eb, &mut constraint, &mut rv);
            }

            self.query_max(ConstraintType::PhysicalClearance, ea, eb, &mut constraint, &mut rv);
        }

        if (same_net || free_pad) && rv == 0 {
            rv = -1;
        }

        if use_clearance_epsilon && rv > 0 {
            rv = (rv - self.clearance_epsilon).max(0);
        }

        rv
    }

    fn dp_coupled_net(&self, net: NetHandle) -> NetHandle {
        if net.is_null() {
            return NetHandle::NULL;
        }
        let (polarity, coupled, _) = match_dp_suffix(&self.net_name_of(net));
        if polarity != 0 { self.find_net(&coupled) } else { NetHandle::NULL }
    }

    fn dp_net_polarity(&self, net: NetHandle) -> i32 {
        match_dp_suffix(&self.net_name_of(net)).0
    }

    fn dp_net_pair(&self, item: ItemRef<'_>, net_p: &mut NetHandle, net_n: &mut NetHandle) -> bool {
        if item.net().is_null() {
            return false;
        }

        let mut name_p = self.net_name_of(item.net());
        let (r, coupled, _) = match_dp_suffix(&name_p);
        let name_n = match r {
            0 => return false,
            1 => coupled,
            _ => std::mem::replace(&mut name_p, coupled),
        };

        let info_p = self.find_net(&name_p);
        let info_n = self.find_net(&name_n);

        if info_p.is_null() || info_n.is_null() {
            return false;
        }

        *net_p = info_p;
        *net_n = info_n;
        true
    }

    fn net_code(&self, net: NetHandle) -> i32 {
        net_code(net)
    }

    fn net_name(&self, net: NetHandle) -> String {
        self.net_name_of(net)
    }

    fn is_in_net_tie(&self, _a: ItemRef<'_>) -> bool {
        false
    }

    fn is_net_tie_exclusion(&self, _item: ItemRef<'_>, _collision_pos: V2, _colliding_item: ItemRef<'_>) -> bool {
        false
    }

    fn is_drilled_hole(&self, item: ItemRef<'_>) -> bool {
        is_hole(Some(item)) && self.hole_parent(item).is_some_and(|p| p.eval.has_drilled_hole)
    }

    fn is_non_plated_slot(&self, item: ItemRef<'_>) -> bool {
        is_hole(Some(item)) && self.hole_parent(item).is_some_and(|p| p.non_plated_slot)
    }

    fn is_keepout(&self, _obstacle: ItemRef<'_>, _item: ItemRef<'_>, _enforce: &mut bool) -> bool {
        false
    }

    fn query_constraint(
        &self,
        ty: ConstraintType,
        item_a: Option<ItemRef<'_>>,
        item_b: Option<ItemRef<'_>>,
        _layer: i32,
        constraint: &mut Constraint,
    ) -> bool {
        let a = item_a.and_then(|a| self.eval_item(a));
        let b = item_b.and_then(|b| self.eval_item(b));
        self.query(ty, a.as_ref(), b.as_ref(), constraint)
    }

    fn clearance_epsilon(&self) -> i32 {
        self.clearance_epsilon
    }
}
