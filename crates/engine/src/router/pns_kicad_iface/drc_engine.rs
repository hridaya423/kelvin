// Port of KiCad 10.0.8 pcbnew/drc/drc_engine.cpp (loadImplicitRules, EvalRules and MatchDpSuffix, for a board without custom rules).

use crate::libeval::drc_rule::{DrcConstraintType, MinOptMax};
use crate::pcb::track::ViaType;

const MAXIMUM_CLEARANCE: i32 = 500_000_000;

#[derive(Clone, Debug, PartialEq)]
pub struct DesignSettings {
    pub min_clearance: i32,
    pub track_min_width: i32,
    pub vias_min_size: i32,
    pub min_through_drill: i32,
    pub micro_vias_min_size: i32,
    pub micro_vias_min_drill: i32,
    pub hole_to_hole_min: i32,
    pub hole_clearance: i32,
    pub copper_edge_clearance: i32,
    pub max_error: i32,
    pub use_connected_track_width: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct NetClass {
    pub name: String,
    pub clearance: Option<i32>,
    pub track_width: Option<i32>,
    pub via_diameter: Option<i32>,
    pub via_drill: Option<i32>,
    pub uvia_diameter: Option<i32>,
    pub uvia_drill: Option<i32>,
    pub diff_pair_width: Option<i32>,
    pub diff_pair_gap: Option<i32>,
    pub diff_pair_via_gap: Option<i32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ItemType {
    Pad,
    Track,
    Arc,
    Via(ViaType),
    Shape,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EvalItem {
    pub ty: ItemType,
    pub net: i32,
    pub on_copper: bool,
    pub has_drilled_hole: bool,
    pub local_clearance: Option<i32>,
    pub clearance_overrides: Option<i32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Condition {
    Always,
    Barcode,
    MicroVia,
    ExactNetclass(usize),
    ExactNetclassInDiffPair(usize),
    ExactNetclassCoupledDiffPair(usize),
    ExactNetclassNotMicroVia(usize),
    ExactNetclassMicroVia(usize),
}

#[derive(Clone, Debug)]
struct EngineConstraint {
    ty: DrcConstraintType,
    value: MinOptMax<i32>,
    condition: Condition,
    net_class: bool,
}

#[derive(Clone, Debug)]
pub struct DrcEngine {
    pub settings: DesignSettings,
    pub classes: Vec<NetClass>,
    pub net_names: Vec<String>,
    pub net_classes: Vec<usize>,
    constraints: Vec<EngineConstraint>,
    has_diff_pair_clearance_overrides: bool,
}

fn constraint(ty: DrcConstraintType, min: Option<i32>, opt: Option<i32>, condition: Condition, net_class: bool) -> EngineConstraint {
    let mut value = MinOptMax::default();
    if let Some(min) = min {
        value.set_min(min);
    }
    if let Some(opt) = opt {
        value.set_opt(opt);
    }
    EngineConstraint { ty, value, condition, net_class }
}

pub fn match_dp_suffix(net_name: &str) -> (i32, String, String) {
    let mut rv = 0;
    let mut count = 0;
    let mut complement = String::new();
    let chars: Vec<char> = net_name.chars().collect();

    for &ch in chars.iter().rev() {
        if rv != 0 {
            break;
        }
        count += 1;
        if ch.is_ascii_digit() || ch == '_' {
            continue;
        } else if ch == '+' {
            complement = "-".to_string();
            rv = 1;
        } else if ch == '-' {
            complement = "+".to_string();
            rv = -1;
        } else if ch == 'N' {
            complement = "P".to_string();
            rv = -1;
        } else if ch == 'P' {
            complement = "N".to_string();
            rv = 1;
        } else {
            count -= 1;
            break;
        }
    }

    let mut base = String::new();
    if rv != 0 && count >= 1 {
        base = chars[..chars.len() - count].iter().collect();
        let tail: String = chars[chars.len() - (count - 1)..].iter().collect();
        complement = format!("{base}{complement}{tail}");
    }

    (rv, complement, base)
}

impl DrcEngine {
    pub fn new(settings: DesignSettings, classes: Vec<NetClass>, net_names: Vec<String>, net_classes: Vec<usize>) -> DrcEngine {
        let mut engine = DrcEngine {
            settings,
            classes,
            net_names,
            net_classes,
            constraints: Vec::new(),
            has_diff_pair_clearance_overrides: false,
        };
        engine.load_implicit_rules();
        engine
    }

    fn load_implicit_rules(&mut self) {
        use DrcConstraintType as T;
        let bds = self.settings.clone();

        self.constraints.push(constraint(T::TrackWidth, Some(bds.track_min_width), None, Condition::Always, false));
        self.constraints.push(constraint(T::HoleSize, Some(bds.min_through_drill), None, Condition::Always, false));
        self.constraints.push(constraint(T::ViaDiameter, Some(bds.vias_min_size), None, Condition::Always, false));
        self.constraints.push(constraint(T::HoleToHole, Some(bds.hole_to_hole_min), None, Condition::Always, false));
        self.constraints.push(constraint(T::HoleClearance, Some(bds.hole_clearance), None, Condition::Always, false));
        self.constraints.push(constraint(T::EdgeClearance, Some(bds.copper_edge_clearance), None, Condition::Always, false));
        self.constraints.push(constraint(T::HoleSize, Some(bds.micro_vias_min_drill), None, Condition::MicroVia, false));
        self.constraints.push(constraint(T::ViaDiameter, Some(bds.micro_vias_min_size), None, Condition::MicroVia, false));
        self.constraints.push(constraint(T::PhysicalClearance, Some(1_000_000), None, Condition::Barcode, false));

        let mut clearance_rules = Vec::new();
        let mut item_specific_rules = Vec::new();

        for (index, nc) in self.classes.iter().enumerate() {
            if let Some(clearance) = nc.clearance {
                clearance_rules.push(constraint(T::Clearance, Some(clearance), None, Condition::ExactNetclass(index), true));
            }
            if let Some(width) = nc.track_width {
                clearance_rules.push(constraint(T::TrackWidth, Some(bds.track_min_width), Some(width), Condition::ExactNetclass(index), true));
            }
            if let Some(width) = nc.diff_pair_width {
                item_specific_rules.push(constraint(
                    T::TrackWidth,
                    Some(bds.track_min_width),
                    Some(width),
                    Condition::ExactNetclassInDiffPair(index),
                    true,
                ));
            }
            if let Some(gap) = nc.diff_pair_gap {
                item_specific_rules.push(constraint(T::DiffPairGap, Some(bds.min_clearance), Some(gap), Condition::ExactNetclass(index), true));

                if nc.clearance.is_some_and(|clearance| gap < clearance) {
                    item_specific_rules.push(constraint(T::Clearance, Some(gap), None, Condition::ExactNetclassCoupledDiffPair(index), true));
                    self.has_diff_pair_clearance_overrides = true;
                }
            }
            if let Some(diameter) = nc.via_diameter {
                item_specific_rules.push(constraint(
                    T::ViaDiameter,
                    Some(bds.vias_min_size),
                    Some(diameter),
                    Condition::ExactNetclassNotMicroVia(index),
                    true,
                ));
            }
            if let Some(drill) = nc.via_drill {
                item_specific_rules.push(constraint(
                    T::HoleSize,
                    Some(bds.min_through_drill),
                    Some(drill),
                    Condition::ExactNetclassNotMicroVia(index),
                    true,
                ));
            }
            if let Some(diameter) = nc.uvia_diameter {
                item_specific_rules.push(constraint(T::ViaDiameter, Some(diameter), None, Condition::ExactNetclassMicroVia(index), true));
            }
            if let Some(drill) = nc.uvia_drill {
                item_specific_rules.push(constraint(
                    T::HoleSize,
                    Some(bds.micro_vias_min_drill),
                    Some(drill),
                    Condition::ExactNetclassMicroVia(index),
                    true,
                ));
            }
        }

        clearance_rules.sort_by_key(|c| c.value.min());
        self.constraints.extend(clearance_rules);
        self.constraints.extend(item_specific_rules);
    }

    pub fn net_name(&self, net: i32) -> &str {
        usize::try_from(net).ok().and_then(|n| self.net_names.get(n)).map_or("", String::as_str)
    }

    pub fn net_class(&self, net: i32) -> usize {
        usize::try_from(net).ok().and_then(|n| self.net_classes.get(n)).copied().unwrap_or(0)
    }

    pub fn find_net(&self, name: &str) -> Option<i32> {
        self.net_names.iter().position(|n| n == name).map(|n| n as i32)
    }

    fn in_diff_pair(&self, item: &EvalItem) -> bool {
        let (polarity, coupled, _) = match_dp_suffix(self.net_name(item.net));
        polarity != 0 && self.find_net(&coupled).is_some()
    }

    fn is_coupled_diff_pair(&self, a: &EvalItem, b: Option<&EvalItem>, ty: DrcConstraintType) -> bool {
        let (polarity, coupled, _) = match_dp_suffix(self.net_name(a.net));
        if polarity == 0 {
            return false;
        }
        if matches!(ty, DrcConstraintType::DiffPairGap | DrcConstraintType::Length | DrcConstraintType::Skew)
            && self.find_net(&coupled).is_some()
        {
            return true;
        }
        b.is_some_and(|b| self.net_name(b.net) == coupled)
    }

    fn condition_for(&self, condition: Condition, a: &EvalItem, b: Option<&EvalItem>, ty: DrcConstraintType) -> bool {
        let is_micro = a.ty == ItemType::Via(ViaType::Micro);
        let is_other_via = matches!(a.ty, ItemType::Via(t) if t != ViaType::Micro);
        match condition {
            Condition::Always => true,
            Condition::Barcode => false,
            Condition::MicroVia => is_micro,
            Condition::ExactNetclass(nc) => self.net_class(a.net) == nc,
            Condition::ExactNetclassInDiffPair(nc) => self.net_class(a.net) == nc && self.in_diff_pair(a),
            Condition::ExactNetclassCoupledDiffPair(nc) => self.net_class(a.net) == nc && self.is_coupled_diff_pair(a, b, ty),
            Condition::ExactNetclassNotMicroVia(nc) => self.net_class(a.net) == nc && is_other_via,
            Condition::ExactNetclassMicroVia(nc) => self.net_class(a.net) == nc && is_micro,
        }
    }

    fn check_condition(&self, condition: Condition, a: &EvalItem, b: Option<&EvalItem>, ty: DrcConstraintType) -> bool {
        match b {
            None => self.condition_for(condition, a, None, ty),
            Some(b) => self.condition_for(condition, a, Some(b), ty) || self.condition_for(condition, b, Some(a), ty),
        }
    }

    fn class_clearance(&self, net: i32) -> Option<i32> {
        self.classes[self.net_class(net)].clearance
    }

    pub fn eval_rules(&self, ty: DrcConstraintType, a: &EvalItem, b: Option<&EvalItem>) -> MinOptMax<i32> {
        use DrcConstraintType as T;
        let bds = &self.settings;
        let a_is_non_copper = !a.on_copper;
        let b_is_non_copper = b.is_some_and(|b| !b.on_copper);
        let mut value = MinOptMax::default();

        if ty == T::Clearance || ty == T::HoleClearance {
            let override_a = if b_is_non_copper { None } else { a.clearance_overrides };
            let override_b = if a_is_non_copper { None } else { b.and_then(|b| b.clearance_overrides) };

            if override_a.is_some() || override_b.is_some() {
                let mut override_val = override_a.unwrap_or(0);
                if let Some(ob) = override_b {
                    if ob > override_val {
                        override_val = ob;
                    }
                }

                if override_val != 0 {
                    if ty == T::Clearance {
                        override_val = override_val.max(bds.min_clearance);
                    } else {
                        override_val = override_val.max(bds.hole_clearance);
                    }
                    value.set_min(override_val);
                    return value;
                }
            }
        }

        if ty == T::Clearance && !self.has_diff_pair_clearance_overrides && !a_is_non_copper && !b_is_non_copper {
            let mut clearance = self.class_clearance(a.net).unwrap_or(0);
            if let Some(cb) = b.and_then(|b| self.class_clearance(b.net)) {
                clearance = clearance.max(cb);
            }
            if clearance > 0 {
                value.set_min(clearance);
            }
        } else {
            for c in self.constraints.iter().filter(|c| c.ty == ty) {
                if c.net_class {
                    if c.ty == T::Clearance && (a_is_non_copper || b_is_non_copper) {
                        continue;
                    }
                    if !self.check_condition(c.condition, a, b, ty) {
                        continue;
                    }
                }

                if c.ty == T::Clearance && (a_is_non_copper || b_is_non_copper) {
                    continue;
                }

                if c.ty == T::HoleToHole && !a.has_drilled_hole && !b.is_some_and(|b| b.has_drilled_hole) {
                    continue;
                }

                if !c.net_class && c.condition != Condition::Always && !self.check_condition(c.condition, a, b, ty) {
                    continue;
                }

                if c.value.has_min() {
                    value.set_min(c.value.min());
                }
                if c.value.has_opt() {
                    value.set_opt(c.value.opt());
                }
                if c.value.has_max() {
                    value.set_max(c.value.max());
                }
                if matches!(
                    c.ty,
                    T::Clearance | T::HoleClearance | T::EdgeClearance | T::PhysicalClearance | T::PhysicalHoleClearance
                ) && value.min() > MAXIMUM_CLEARANCE
                {
                    value.set_min(MAXIMUM_CLEARANCE);
                }
            }
        }

        match ty {
            T::Clearance => {
                let mut clearance = value.min();
                for local in [a.local_clearance, b.and_then(|b| b.local_clearance)].into_iter().flatten() {
                    if local > clearance {
                        clearance = local;
                        value.set_min(clearance);
                    }
                }
                if !a_is_non_copper && !b_is_non_copper && clearance < bds.min_clearance {
                    value.set_min(bds.min_clearance);
                }
            }
            T::DiffPairGap => {
                if value.min() < bds.min_clearance {
                    value.set_min(bds.min_clearance);
                }
            }
            _ => {}
        }

        value
    }

    pub fn query_worst_constraint(&self, ty: DrcConstraintType) -> i32 {
        self.constraints.iter().filter(|c| c.ty == ty).map(|c| c.value.min()).filter(|&m| m > 0).max().unwrap_or(0)
    }

    pub fn get_biggest_clearance_value(&self) -> i32 {
        use DrcConstraintType as T;
        let bds = &self.settings;
        let mut biggest = bds.min_clearance.max(bds.hole_clearance);
        biggest = biggest.max(bds.hole_to_hole_min);
        biggest = biggest.max(bds.copper_edge_clearance);
        for ty in [T::Clearance, T::PhysicalClearance, T::PhysicalHoleClearance, T::HoleClearance, T::EdgeClearance, T::HoleToHole] {
            biggest = biggest.max(self.query_worst_constraint(ty));
        }
        biggest
    }
}
