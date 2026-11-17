// Port of KiCad 10.0.8 pcbnew/drc/drc_engine.cpp (EvalRules, EvalZoneConnection, EvalClearanceBatch,
// ProcessAssertions, IsNetADiffPair, IsNetTieExclusion, GetCachedOwnClearance). The reporter path of EvalRules
// only writes text, so it is left out.

use std::collections::HashMap;

use crate::geom::vector2d::V2;
use crate::libeval::drc_rule::{
    DrcConstraintType, DrcImplicitSource, ZoneConnection, DRC_DISALLOW_BLIND_VIAS, DRC_DISALLOW_BURIED_VIAS,
    DRC_DISALLOW_FOOTPRINTS, DRC_DISALLOW_GRAPHICS, DRC_DISALLOW_HOLES, DRC_DISALLOW_MICRO_VIAS, DRC_DISALLOW_PADS,
    DRC_DISALLOW_TEXTS, DRC_DISALLOW_THROUGH_VIAS, DRC_DISALLOW_TRACKS, DRC_DISALLOW_ZONES,
};
use crate::properties::ItemRef;

use super::super::expr::functions::{via_is_blind, via_is_buried};
use super::super::expr::item::ItemId;
use super::super::expr::{evaluate_for, ExprBoard};
use super::super::item::*;
use super::super::layer::{Lset, PcbLayerId, B_CRTYD, F_CRTYD, PCB_LAYER_ID_COUNT};
use super::super::pad::PadAttrib;
use super::super::track::ViaType;
use super::super::units::{ki_round, mm_to_iu};
use super::dp_suffix::match_dp_suffix;
use super::engine::{Constraint, DrcEngine, EngineConstraint};
use super::item_props::*;

/// `MAXIMUM_CLEARANCE`.
pub(crate) fn maximum_clearance() -> i32 {
    mm_to_iu(500.0)
}

fn is_clearance_type(ty: DrcConstraintType) -> bool {
    use DrcConstraintType::*;
    matches!(
        ty,
        Clearance | CourtyardClearance | SilkClearance | HoleClearance | EdgeClearance | PhysicalClearance | PhysicalHoleClearance
    )
}

/// `DRC_CLEARANCE_BATCH`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ClearanceBatch {
    pub clearance: i32,
    pub hole_clearance: i32,
    pub hole_to_hole: i32,
    pub edge_clearance: i32,
    pub physical_clearance: i32,
}

/// One `EvalRules` call: the items, the layer and the constraint that the rules build.
struct Eval<'e, 'b> {
    engine: &'e DrcEngine,
    board: &'b ExprBoard<'b>,
    ty: DrcConstraintType,
    a: Option<ItemId>,
    b: Option<ItemId>,
    layer: PcbLayerId,
    hole_proxy: Option<ItemId>,
    a_is_non_copper: bool,
    b_is_non_copper: bool,
    condition_cache: HashMap<&'e str, bool>,
    constraint: Constraint,
}

impl<'e> Eval<'e, '_> {
    fn check_condition(&mut self, c: &'e EngineConstraint) -> bool {
        let Some(condition) = self.engine.condition(c) else { return true };
        let expression = condition.expression();
        if let Some(&matched) = self.condition_cache.get(expression) {
            return matched;
        }
        let ty = self.engine.source_constraint(c).ty as i32;
        let matched = evaluate_for(condition, self.board, self.a, self.b, ty, self.layer, self.hole_proxy);
        self.condition_cache.insert(expression, matched);
        matched
    }

    fn apply_constraint(&mut self, c: &EngineConstraint) {
        let source = self.engine.source_constraint(c);
        let value = &mut self.constraint.value;
        if source.value.has_min() {
            self.constraint.implicit_min = self.engine.rules[c.rule].is_implicit();
            value.set_min(source.value.min());
        }
        if source.value.has_opt() {
            value.set_opt(source.value.opt());
        }
        if source.value.has_max() {
            value.set_max(source.value.max());
        }
        if is_clearance_type(source.ty) && value.min() > maximum_clearance() {
            value.set_min(maximum_clearance());
        }
        self.constraint.disallow_flags = source.disallow_flags;
        self.constraint.zone_connection = source.zone_connection;
        self.constraint.parent_rule = Some(c.rule);
        self.constraint.options = source.options();
    }

    /// The `DISALLOW_CONSTRAINT` tests of `processConstraint`: false when the rule cannot apply to `a`.
    fn disallow_applies(&self, c: &EngineConstraint, a: ItemId) -> bool {
        let board = self.board.board;
        if let Some(zone) = c.implicit_keepout_zone {
            if zone.parent_footprint().map(|fp| ItemId::Footprint(fp as u32)) == Some(a) {
                return false;
            }
        }
        let mask = if self.hole_proxy == Some(a) {
            DRC_DISALLOW_HOLES
        } else if let ItemRef::Via(via) = a.view(board) {
            if via.via_type == ViaType::Micro {
                DRC_DISALLOW_MICRO_VIAS
            } else if via_is_blind(via) {
                DRC_DISALLOW_BLIND_VIAS
            } else if via_is_buried(via) {
                DRC_DISALLOW_BURIED_VIAS
            } else {
                DRC_DISALLOW_THROUGH_VIAS
            }
        } else {
            match a.kicad_type(board) {
                PCB_TRACE_T | PCB_ARC_T => DRC_DISALLOW_TRACKS,
                PCB_PAD_T => DRC_DISALLOW_PADS,
                PCB_FOOTPRINT_T => DRC_DISALLOW_FOOTPRINTS,
                PCB_SHAPE_T | PCB_BARCODE_T => DRC_DISALLOW_GRAPHICS,
                PCB_FIELD_T | PCB_TEXT_T | PCB_TEXTBOX_T | PCB_TABLE_T => DRC_DISALLOW_TEXTS,
                PCB_ZONE_T if is_teardrop_area(board, a) => DRC_DISALLOW_TRACKS,
                PCB_ZONE_T => DRC_DISALLOW_ZONES,
                _ => 0,
            }
        };
        if self.engine.source_constraint(c).disallow_flags & mask == 0 {
            return false;
        }
        let mut item_layers = a.layer_set(board);
        if let ItemId::Footprint(index) = a {
            if !self.board.courtyard(index as usize, F_CRTYD).is_empty() {
                item_layers = item_layers.or(Lset::front_mask());
            }
            if !self.board.courtyard(index as usize, B_CRTYD).is_empty() {
                item_layers = item_layers.or(Lset::back_mask());
            }
        }
        c.layer_test.and(item_layers).any()
    }

    /// `processConstraint` of `EvalRules`.
    fn process_constraint(&mut self, c: &'e EngineConstraint) {
        let rule = &self.engine.rules[c.rule];
        let source_ty = self.engine.source_constraint(c).ty;
        let net_class_rule = rule.implicit_source == DrcImplicitSource::NetClass;
        if net_class_rule {
            if source_ty == DrcConstraintType::Clearance && (self.a_is_non_copper || self.b_is_non_copper) {
                return;
            }
            if !self.check_condition(c) {
                return;
            }
        }
        if source_ty == DrcConstraintType::Clearance {
            if self.a_is_non_copper || self.b_is_non_copper {
                return;
            }
        } else if source_ty == DrcConstraintType::Disallow {
            let a = self.a.expect("a disallow test names an item");
            if !self.disallow_applies(c, a) {
                return;
            }
        }
        let board = self.board.board;
        let is_pcb_layer = self.layer.0 >= 0 && self.layer.0 < PCB_LAYER_ID_COUNT;
        if (is_pcb_layer && !c.layer_test.contains(self.layer)) || board.enabled_layers.and(c.layer_test).count() == 0 {
            return;
        }
        if source_ty == DrcConstraintType::HoleToHole {
            let drilled = |item: Option<ItemId>| item.is_some_and(|item| has_drilled_hole(board, item));
            if !drilled(self.a) && !drilled(self.b) {
                return;
            }
        }
        if self.engine.condition(c).is_none() || net_class_rule || self.check_condition(c) {
            self.apply_constraint(c);
        }
    }

    fn process_all(&mut self) {
        let engine = self.engine;
        for c in engine.constraints(self.ty) {
            self.process_constraint(c);
        }
    }

    fn has_explicit_parent_rule(&self) -> bool {
        self.constraint.parent_rule.is_some_and(|rule| !self.engine.rules[rule].is_implicit())
    }

    fn set_local(&mut self, name: &str, min: i32) {
        self.constraint.parent_rule = None;
        self.constraint.name = name.to_string();
        self.constraint.value.set_min(min);
    }
}

impl DrcEngine {
    /// `DRC_ENGINE::EvalRules` for `a` and `b` on `layer`.
    pub fn eval_rules(
        &self,
        board: &ExprBoard,
        ty: DrcConstraintType,
        a: Option<ItemId>,
        b: Option<ItemId>,
        layer: PcbLayerId,
    ) -> Constraint {
        self.eval(board, ty, a, b, layer, None)
    }

    /// `DRC_ENGINE::EvalRules` for `a` while it carries the `HOLE_PROXY` flag, as the disallow test sets it.
    pub fn eval_hole_proxy_rules(&self, board: &ExprBoard, ty: DrcConstraintType, a: ItemId, layer: PcbLayerId) -> Constraint {
        self.eval(board, ty, Some(a), None, layer, Some(a))
    }

    fn eval(
        &self,
        board: &ExprBoard,
        ty: DrcConstraintType,
        a: Option<ItemId>,
        b: Option<ItemId>,
        layer: PcbLayerId,
        hole_proxy: Option<ItemId>,
    ) -> Constraint {
        use DrcConstraintType::*;
        let bb = board.board;
        let bds = board.design;
        let ac = a.filter(|&a| is_connected(bb, a));
        let bc = b.filter(|&b| is_connected(bb, b));
        let non_copper = |item: Option<ItemId>| item.is_some_and(|i| !is_on_copper_layer(bb, i) || is_keepout_zone(bb, i));
        let a_is_non_copper = non_copper(a);
        let b_is_non_copper = non_copper(b);

        let pad_types =
            matches!(ty, ZoneConnection | ThermalReliefGap | ThermalSpokeWidth | SolderMaskExpansion | SolderPasteAbsMargin | SolderPasteRelMargin);
        let mut pad = None;
        let mut zone = None;
        if pad_types {
            for item in [a, b].into_iter().flatten() {
                match item.kicad_type(bb) {
                    PCB_PAD_T => pad = Some(item),
                    PCB_ZONE_T => zone = Some(item),
                    _ => {}
                }
            }
        }
        let parent_footprint = pad.and_then(ItemId::parent_footprint);
        let pad_data = pad.and_then(|pad| pad_of(bb, pad));
        let zone_data = zone.and_then(|zone| zone_of(bb, zone));

        let mut constraint = Constraint::new(ty);
        let footprints = [a.and_then(ItemId::parent_footprint), b.and_then(ItemId::parent_footprint)];

        if ty == Clearance
            && ((ac.is_none() ^ bc.is_none()) || (footprints[0] == footprints[1] && footprints[0].is_some()))
            && !a_is_non_copper
            && !b_is_non_copper
        {
            let children = [a, b];
            let alternates = [bc, ac];
            for ii in 0..2 {
                let (Some(footprint), Some(child), Some(alternate)) = (footprints[ii], children[ii], alternates[ii]) else { continue };
                let net = alternate.net(bb).expect("a connected item has a net");
                if board.net_tie_cache(footprint).get(&child).is_some_and(|nets| nets.contains(&net)) {
                    constraint.name = "net tie".to_string();
                    constraint.value.set_min(0);
                    return constraint;
                }
            }
        }

        match ty {
            Clearance | HoleClearance => {
                let override_a = ac.filter(|_| !b_is_non_copper).and_then(|a| clearance_overrides(bb, a));
                let override_b = bc.filter(|_| !a_is_non_copper).and_then(|b| clearance_overrides(bb, b));
                if override_a.is_some() || override_b.is_some() {
                    let (mut override_val, mut msg) = override_a.unwrap_or((0, String::new()));
                    if let Some((value, source)) = override_b.filter(|&(value, _)| value > override_val) {
                        override_val = value;
                        msg = source;
                    }
                    if override_val != 0 {
                        if ty == Clearance && override_val < bds.min_clearance {
                            override_val = bds.min_clearance;
                            msg = "board minimum".to_string();
                        } else if ty == HoleClearance && override_val < bds.hole_clearance {
                            override_val = bds.hole_clearance;
                            msg = "board minimum hole".to_string();
                        }
                        constraint.name = msg;
                        constraint.value.set_min(override_val);
                        return constraint;
                    }
                }
            }
            ZoneConnection => {
                if let Some((_, pad)) = pad_data {
                    let local = pad_local_zone_connection(pad);
                    if local != crate::libeval::drc_rule::ZoneConnection::Inherited {
                        constraint.name = "pad".to_string();
                        constraint.zone_connection = local;
                        return constraint;
                    }
                }
            }
            ThermalReliefGap => {
                if let Some(gap) = pad_data.and_then(|(_, pad)| pad.padstack.copper_layer(super::super::layer::F_CU).thermal_gap) {
                    if gap > 0 {
                        constraint.name = "pad".to_string();
                        constraint.value.set_min(gap);
                        return constraint;
                    }
                }
            }
            ThermalSpokeWidth => {
                let spoke = pad_data.and_then(|(_, pad)| pad.padstack.copper_layer(super::super::layer::F_CU).thermal_spoke_width);
                if let Some(mut spoke) = spoke.filter(|&spoke| spoke > 0) {
                    if let Some(zone) = zone_data.filter(|zone| zone.min_thickness > spoke) {
                        spoke = zone.min_thickness;
                    }
                    constraint.name = "pad".to_string();
                    constraint.value.set_min(spoke);
                    return constraint;
                }
            }
            SolderMaskExpansion => {
                let mut margin = match pad {
                    Some(pad) => local_solder_mask_margin(bb, pad),
                    None => a.and_then(|a| local_solder_mask_margin(bb, a)),
                };
                if margin.is_none() {
                    margin = pad_data.and_then(|(fp, _)| fp.solder_mask_margin);
                }
                if let Some(margin) = margin {
                    constraint.value.set_opt(margin);
                    return constraint;
                }
            }
            SolderPasteAbsMargin => {
                let margin = pad_data.and_then(|(fp, pad)| pad.padstack.solder_paste_margin.or(fp.solder_paste_margin));
                if let Some(margin) = margin {
                    constraint.value.set_opt(margin);
                    return constraint;
                }
            }
            SolderPasteRelMargin => {
                let ratio = pad_data.and_then(|(fp, pad)| pad.padstack.solder_paste_margin_ratio.or(fp.solder_paste_margin_ratio));
                if let Some(ratio) = ratio {
                    constraint.value.set_opt(ki_round(ratio * 1000.0));
                    return constraint;
                }
            }
            _ => {}
        }

        let mut eval = Eval {
            engine: self,
            board,
            ty,
            a,
            b,
            layer,
            hole_proxy,
            a_is_non_copper,
            b_is_non_copper,
            condition_cache: HashMap::new(),
            constraint,
        };

        if ty == Clearance
            && !self.has_explicit_clearance_rules
            && !self.has_diff_pair_clearance_overrides
            && !a_is_non_copper
            && !b_is_non_copper
        {
            let class_clearance = |item: Option<ItemId>| {
                item.and_then(|item| self.netclass_clearances.get(&board.effective_net_class(item).name()).copied())
            };
            let mut clearance = class_clearance(ac).unwrap_or(0);
            if let Some(b_clearance) = class_clearance(bc) {
                clearance = clearance.max(b_clearance);
            }
            if clearance > 0 {
                eval.constraint.value.set_min(clearance);
                eval.constraint.implicit_min = true;
            }
        } else {
            eval.process_all();
        }

        if eval.has_explicit_parent_rule() {
            return eval.constraint;
        }

        if let (Some(pad), Some(footprint)) = (pad, parent_footprint) {
            let footprint = ItemId::Footprint(footprint as u32);
            if eval.a == Some(pad) {
                eval.a = Some(footprint);
            } else {
                eval.b = Some(footprint);
            }
            eval.condition_cache.clear();
            if self.has_rules_for_constraint_type(ty) {
                eval.process_all();
                if eval.has_explicit_parent_rule() {
                    return eval.constraint;
                }
            }
            let board_setup = match ty {
                SolderMaskExpansion => Some(bds.solder_mask_expansion),
                SolderPasteAbsMargin => Some(bds.solder_paste_margin),
                SolderPasteRelMargin => Some(ki_round(bds.solder_paste_margin_ratio * 1000.0)),
                _ => None,
            };
            if let Some(value) = board_setup {
                eval.constraint.parent_rule = None;
                eval.constraint.name = "board setup".to_string();
                eval.constraint.value.set_opt(value);
                return eval.constraint;
            }
        }

        match ty {
            Clearance => {
                let mut clearance = eval.constraint.value.min();
                for item in [ac, bc].into_iter().flatten() {
                    if let Some((local, source)) = local_clearance(bb, item) {
                        if local > clearance {
                            clearance = local;
                            eval.set_local(&source, clearance);
                        }
                    }
                }
                if !a_is_non_copper && !b_is_non_copper && clearance < bds.min_clearance {
                    eval.set_local("board minimum", bds.min_clearance);
                }
                return eval.constraint;
            }
            DiffPairGap => {
                if eval.constraint.value.min() < bds.min_clearance {
                    eval.set_local("board minimum", bds.min_clearance);
                }
                return eval.constraint;
            }
            ZoneConnection => {
                if let Some((fp, _)) = pad_data {
                    let local = zone_connection_of(fp.zone_connection);
                    if local != crate::libeval::drc_rule::ZoneConnection::Inherited {
                        eval.constraint.parent_rule = None;
                        eval.constraint.name = "footprint".to_string();
                        eval.constraint.zone_connection = local;
                        return eval.constraint;
                    }
                }
                if let Some(zone) = zone_data {
                    eval.constraint.parent_rule = None;
                    eval.constraint.name = "zone".to_string();
                    eval.constraint.zone_connection = zone_pad_connection(zone);
                    return eval.constraint;
                }
            }
            ThermalReliefGap | ThermalSpokeWidth => {
                if let Some(zone) = zone_data {
                    let local = if ty == ThermalReliefGap { zone.thermal_gap } else { zone.thermal_spoke_width };
                    eval.set_local("zone", local);
                    return eval.constraint;
                }
            }
            _ => {}
        }

        if eval.constraint.parent_rule.is_none() {
            eval.constraint.ty = Null;
            eval.constraint.disallow_flags = 0;
        }
        eval.constraint
    }

    /// `DRC_ENGINE::EvalZoneConnection`.
    pub fn eval_zone_connection(&self, board: &ExprBoard, a: ItemId, b: ItemId, layer: PcbLayerId) -> Constraint {
        let mut constraint = self.eval_rules(board, DrcConstraintType::ZoneConnection, Some(a), Some(b), layer);
        if constraint.zone_connection == ZoneConnection::ThtThermal {
            let pad = [a, b].into_iter().find(|item| item.kicad_type(board.board) == PCB_PAD_T);
            let pth = pad.and_then(|pad| pad_of(board.board, pad)).is_some_and(|(_, pad)| pad.attribute == PadAttrib::Pth);
            constraint.zone_connection = if pth { ZoneConnection::Thermal } else { ZoneConnection::Full };
        }
        constraint
    }

    /// `DRC_ENGINE::EvalClearanceBatch`.
    pub fn eval_clearance_batch(&self, board: &ExprBoard, a: ItemId, b: ItemId, layer: PcbLayerId) -> ClearanceBatch {
        let min = |ty| {
            let c = self.eval_rules(board, ty, Some(a), Some(b), layer);
            if c.value.has_min() { c.value.min() } else { 0 }
        };
        use DrcConstraintType::*;
        ClearanceBatch {
            clearance: min(Clearance),
            hole_clearance: min(HoleClearance),
            hole_to_hole: min(HoleToHole),
            edge_clearance: min(EdgeClearance),
            physical_clearance: min(PhysicalClearance),
        }
    }

    /// `DRC_ENGINE::ProcessAssertions`. KiCad reports a layer mismatch of the rule but still tests the assertion; the
    /// port keeps that.
    pub fn process_assertions(&self, board: &ExprBoard, a: ItemId, mut failure: impl FnMut(&Constraint)) {
        let layer = a.layer(board.board);
        let ty = DrcConstraintType::Assertion as i32;
        for c in self.constraints(DrcConstraintType::Assertion) {
            let applies = self.condition(c).is_none_or(|condition| evaluate_for(condition, board, Some(a), None, ty, layer, None));
            if !applies {
                continue;
            }
            let test = self.source_constraint(c).test.as_ref().expect("an assertion has a test");
            if !evaluate_for(test, board, Some(a), None, ty, layer, None) {
                failure(&self.constraint_of(c));
            }
        }
    }

    /// `DRC_ENGINE::GetCachedOwnClearance`: the clearance rules give `item` alone on `layer`, the hole clearance for
    /// an NPTH pad.
    pub fn cached_own_clearance(&self, board: &ExprBoard, item: ItemId, layer: PcbLayerId) -> i32 {
        let key = (item.uuid(board.board), layer);
        if let Some(&clearance) = self.own_clearance_cache.borrow().get(&key) {
            return clearance;
        }
        let npth = pad_of(board.board, item).is_some_and(|(_, pad)| pad.attribute == PadAttrib::Npth);
        let ty = if npth { DrcConstraintType::HoleClearance } else { DrcConstraintType::Clearance };
        let constraint = self.eval_rules(board, ty, Some(item), None, layer);
        let clearance = if constraint.value.has_min() { constraint.value.min() } else { 0 };
        self.own_clearance_cache.borrow_mut().entry(key).or_insert(clearance);
        clearance
    }
}

/// `DRC_ENGINE::IsNetADiffPair`: the positive and the negative net code of the pair that `net` belongs to.
pub fn is_net_a_diff_pair(board: &ExprBoard, net: i32) -> Option<(i32, i32)> {
    let nets = &board.board.nets;
    let (polarity, coupled, _) = match_dp_suffix(nets.get(net as usize)?);
    if polarity == 0 {
        return None;
    }
    let coupled = nets.iter().position(|name| *name == coupled)? as i32;
    Some(if polarity > 0 { (net, coupled) } else { (coupled, net) })
}

/// `DRC_ENGINE::IsNetTieExclusion`: whether a collision at `position` of a track of `track_net` on `layer` with
/// `colliding` lies where the track enters a net-tie pad of the same net.
pub fn is_net_tie_exclusion(board: &ExprBoard, track_net: i32, layer: PcbLayerId, position: V2, colliding: ItemId) -> bool {
    let Some(footprint) = colliding.parent_footprint() else { return false };
    let fp = &board.board.footprints[footprint];
    if !fp.net_tie_pad_groups.iter().any(|group| !group.is_empty()) {
        return false;
    }
    let groups = map_pad_numbers_to_net_tie_groups(fp);
    fp.pads.iter().enumerate().any(|(index, pad)| {
        groups.get(&pad.number).copied().unwrap_or(-1) >= 0
            && pad.net == track_net
            && board
                .effective_shape(ItemId::Pad { footprint: footprint as u32, pad: index as u32 }, layer)
                .as_ref()
                .collide_point(position, board.drc_epsilon(), None, None)
    })
}
