// Port of KiCad 10.0.8 pcbnew/drc/rule_editor/drc_rule_editor_utils.cpp (the code maps, the panel kinds, ParseRules, SaveRules, and the layer filtering).

use std::io;
use std::path::Path;

use super::constraint_data::{ConstraintData, ConstraintKind, NumericInput, RoutingWidth, ViaStyle, ViaStyleType};
use super::enums::{ConstraintName, LayerCategory, RuleGenerationContext};
use super::{Rule, parse_rules_text};
use crate::libeval::drc_rule::DrcConstraintType;
use crate::pcb::board::Board;
use crate::settings::json_settings::atomic_write;

const CODE_MAP: [(ConstraintName, &str); 28] = [
    (ConstraintName::MinimumClearance, "clearance"),
    (ConstraintName::CreepageDistance, "creepage"),
    (ConstraintName::MinimumConnectionWidth, "connection_width"),
    (ConstraintName::CopperToHoleClearance, "hole_clearance"),
    (ConstraintName::MinimumThermalReliefSpokeCount, "min_resolved_spokes"),
    (ConstraintName::MinimumAnnularWidth, "annular_width"),
    (ConstraintName::CopperToEdgeClearance, "edge_clearance"),
    (ConstraintName::CourtyardClearance, "courtyard_clearance"),
    (ConstraintName::PhysicalClearance, "physical_clearance"),
    (ConstraintName::MinimumDrillSize, "hole_size"),
    (ConstraintName::HoleSize, "hole_size"),
    (ConstraintName::HoleToHoleDistance, "hole_to_hole"),
    (ConstraintName::MinimumViaDiameter, "via_diameter"),
    (ConstraintName::ViaStyle, "via_style"),
    (ConstraintName::MinimumTextHeightAndThickness, "text_height"),
    (ConstraintName::SilkToSilkClearance, "silk_clearance"),
    (ConstraintName::SilkToSoldermaskClearance, "silk_clearance"),
    (ConstraintName::MinimumSoldermaskSliver, "solder_mask_sliver"),
    (ConstraintName::SoldermaskExpansion, "solder_mask_expansion"),
    (ConstraintName::SolderpasteExpansion, "solder_paste_abs_margin"),
    (ConstraintName::MatchedLengthDiffPair, "length"),
    (ConstraintName::RoutingDiffPair, "diff_pair_gap"),
    (ConstraintName::RoutingWidth, "track_width"),
    (ConstraintName::MaximumViaCount, "via_count"),
    (ConstraintName::AbsoluteLength, "length"),
    (ConstraintName::PermittedLayers, "permitted_layers"),
    (ConstraintName::AllowedOrientation, "allowed_orientation"),
    (ConstraintName::ViasUnderSmd, "disallow_via"),
];

fn constraint_code_from_type(ty: DrcConstraintType) -> &'static str {
    use DrcConstraintType as C;
    match ty {
        C::Clearance => "clearance",
        C::EdgeClearance => "edge_clearance",
        C::HoleClearance => "hole_clearance",
        C::HoleToHole => "hole_to_hole",
        C::HoleSize => "hole_size",
        C::TrackWidth => "track_width",
        C::AnnularWidth => "annular_width",
        C::ViaDiameter => "via_diameter",
        C::Disallow => "disallow",
        C::CourtyardClearance => "courtyard_clearance",
        C::SilkClearance => "silk_clearance",
        C::TextHeight => "text_height",
        C::TextThickness => "text_thickness",
        C::TrackAngle => "track_angle",
        C::TrackSegmentLength => "track_segment_length",
        C::ConnectionWidth => "connection_width",
        C::ViaDangling => "via_dangling",
        C::ZoneConnection => "zone_connection",
        C::ThermalReliefGap => "thermal_relief_gap",
        C::ThermalSpokeWidth => "thermal_spoke_width",
        C::MinResolvedSpokes => "min_resolved_spokes",
        C::SolderMaskExpansion => "solder_mask_expansion",
        C::SolderPasteAbsMargin => "solder_paste_abs_margin",
        C::SolderPasteRelMargin => "solder_paste_rel_margin",
        C::Length => "length",
        C::Skew => "skew",
        C::ViaCount => "via_count",
        C::DiffPairGap => "diff_pair_gap",
        C::MaxUncoupled => "diff_pair_uncoupled",
        C::PhysicalClearance => "physical_clearance",
        C::PhysicalHoleClearance => "physical_hole_clearance",
        C::BridgedMask => "bridged_mask",
        C::SolderMaskSliver => "solder_mask_sliver",
        C::Assertion => "assertion",
        _ => "",
    }
}

pub fn get_constraint_code(constraint_type: ConstraintName) -> &'static str {
    CODE_MAP.iter().find(|(ty, _)| *ty == constraint_type).map_or("", |(_, code)| code)
}

/// `GetConstraintTypeFromCode`. Three codes name two panels each; the first panel in the code map wins (see the
/// progress file, "Decisions").
pub fn get_constraint_type_from_code(code: &str) -> Option<ConstraintName> {
    CODE_MAP.iter().find(|(_, c)| *c == code).map(|(ty, _)| *ty)
}

pub fn is_numeric_input_type(constraint_type: ConstraintName) -> bool {
    use ConstraintName as P;
    matches!(
        constraint_type,
        P::CopperToEdgeClearance
            | P::CopperToHoleClearance
            | P::CourtyardClearance
            | P::PhysicalClearance
            | P::CreepageDistance
            | P::HoleSize
            | P::HoleToHoleDistance
            | P::MatchedLengthDiffPair
            | P::MaximumViaCount
            | P::MinimumAnnularWidth
            | P::MinimumClearance
            | P::MinimumConnectionWidth
            | P::MinimumSoldermaskSliver
            | P::MinimumThermalReliefSpokeCount
            | P::MinimumDrillSize
            | P::MinimumViaDiameter
            | P::SilkToSilkClearance
            | P::SilkToSoldermaskClearance
            | P::SoldermaskExpansion
            | P::SolderpasteExpansion
    )
}

/// `CreateNumericConstraintData`: the numeric data of a panel. A panel without its own numeric class gets the plain
/// numeric data.
pub fn create_numeric_constraint_data(constraint_type: ConstraintName) -> NumericInput {
    use ConstraintName as P;
    let panel = match constraint_type {
        P::CopperToEdgeClearance
        | P::CopperToHoleClearance
        | P::CourtyardClearance
        | P::PhysicalClearance
        | P::CreepageDistance
        | P::HoleSize
        | P::HoleToHoleDistance
        | P::MaximumViaCount
        | P::MinimumAnnularWidth
        | P::MinimumClearance
        | P::MinimumConnectionWidth
        | P::MinimumSoldermaskSliver
        | P::MinimumThermalReliefSpokeCount
        | P::MinimumDrillSize
        | P::MinimumViaDiameter
        | P::SilkToSilkClearance
        | P::SilkToSoldermaskClearance
        | P::SoldermaskExpansion
        | P::SolderpasteExpansion => Some(constraint_type),
        _ => None,
    };
    NumericInput { panel, numeric_input_value: 0.0 }
}

pub fn format_error_message(error_count: i32, error_message: &str) -> String {
    format!("{error_count}. {error_message}\n")
}

/// A `RuleConverter` of `DRC_RULE_EDITOR_UTILS`.
pub type RuleConverter = Box<dyn Fn(&Rule) -> Option<ConstraintData>>;

fn generic_converter(rule: &Rule) -> Option<ConstraintData> {
    let constraint = rule.constraints.first()?;
    let code = constraint_code_from_type(constraint.ty);
    if code.is_empty() {
        return None;
    }
    let ty = get_constraint_type_from_code(code)?;

    if is_numeric_input_type(ty) {
        let mut numeric = create_numeric_constraint_data(ty);
        numeric.numeric_input_value = f64::from(constraint.value.min()) / 1000000.0;
        let mut data = ConstraintData::new(&rule.name, ConstraintKind::NumericInput(numeric));
        data.base.constraint_code = code.to_string();
        return Some(data);
    }

    if code == "track_width" {
        let min_w = f64::from(constraint.value.min()) / 1000000.0;
        let opt_w = f64::from(constraint.value.opt()) / 1000000.0;
        let max_w = f64::from(constraint.value.max()) / 1000000.0;
        let tol = if opt_w > 0.0 { (opt_w - min_w).max(max_w - opt_w) } else { 0.0 };
        let mut data = ConstraintData::new(&rule.name, ConstraintKind::RoutingWidth(RoutingWidth { opt_width: opt_w, width_tolerance: tol }));
        data.base.constraint_code = code.to_string();
        return Some(data);
    }

    None
}

fn via_style_converter(rule: &Rule) -> Option<ConstraintData> {
    let dia = rule.find_constraint(DrcConstraintType::ViaDiameter)?;
    let hole = rule.find_constraint(DrcConstraintType::HoleSize)?;

    let mut via_type = ViaStyleType::Any;
    if let Some(condition) = &rule.condition {
        let expr = condition.expression();
        if expr.contains("'Micro'") {
            via_type = ViaStyleType::Micro;
        } else if expr.contains("'Through'") {
            via_type = ViaStyleType::Through;
        } else if expr.contains("'Blind'") {
            via_type = ViaStyleType::Blind;
        } else if expr.contains("'Buried'") {
            via_type = ViaStyleType::Buried;
        }
    }

    let via = ViaStyle {
        min_via_diameter: f64::from(dia.value.min()) / 1000000.0,
        max_via_diameter: f64::from(dia.value.max()) / 1000000.0,
        min_via_hole_size: f64::from(hole.value.min()) / 1000000.0,
        max_via_hole_size: f64::from(hole.value.max()) / 1000000.0,
        via_type,
    };
    let mut data = ConstraintData::new(&rule.name, ConstraintKind::ViaStyle(via));
    data.base.constraint_code = "via_style".to_string();
    Some(data)
}

/// The converters of `RegisterDefaultConverters`, in lookup order: each registration goes to the front.
pub fn default_rule_converters() -> Vec<RuleConverter> {
    vec![Box::new(via_style_converter), Box::new(generic_converter)]
}

/// `DRC_RULE_EDITOR_UTILS::ParseRules` with the converters it consults in order.
pub fn parse_rules(rules: &str, converters: &[RuleConverter]) -> Vec<ConstraintData> {
    let mut rules_text = rules.to_string();
    if !rules_text.contains("(version") {
        rules_text.insert_str(0, "(version 1)\n");
    }

    let parsed_rules = parse_rules_text(&rules_text, "Rule Editor Source").unwrap_or_default();

    parsed_rules
        .iter()
        .map(|rule| {
            let mut data = converters.iter().find_map(|converter| converter(rule)).unwrap_or_else(|| {
                ConstraintData::new(&rule.name, ConstraintKind::CustomRule(format!("(rule \"{}\" ...)", rule.name)))
            });
            if let Some(condition) = &rule.condition {
                data.base.rule_condition = condition.expression().to_string();
            }
            data
        })
        .collect()
}

/// `DRC_RULE_EDITOR_UTILS::SaveRules`.
pub fn save_rules(filename: &Path, rules: &[ConstraintData], board: Option<&Board>) -> io::Result<()> {
    let mut content = "(version 1)\n".to_string();

    for data in rules {
        let mut context = RuleGenerationContext {
            rule_name: data.base.rule_name.clone(),
            comment: data.base.comment.clone(),
            condition_expression: data.base.rule_condition.clone(),
            constraint_code: data.base.constraint_code.clone(),
            ..RuleGenerationContext::default()
        };

        if let Some(board) = board.filter(|_| !data.base.layers.is_empty()) {
            let mut layer_str = "(layer".to_string();
            for layer in &data.base.layers {
                layer_str.push_str(&format!(" \"{}\"", board.layer_name(*layer)));
            }
            layer_str.push(')');
            context.layer_clause = layer_str;
        }

        content.push_str(&data.generate_rule(&context));
        content.push('\n');
    }

    atomic_write(filename, content.as_bytes())
}

pub fn get_layer_category_for_constraint(constraint_type: ConstraintName) -> LayerCategory {
    use ConstraintName as P;
    match constraint_type {
        P::MinimumClearance
        | P::CreepageDistance
        | P::CopperToHoleClearance
        | P::CopperToEdgeClearance
        | P::ViaStyle
        | P::MinimumViaDiameter
        | P::MinimumAnnularWidth
        | P::MinimumConnectionWidth
        | P::RoutingWidth
        | P::RoutingDiffPair
        | P::MinimumThermalReliefSpokeCount
        | P::MatchedLengthDiffPair
        | P::AbsoluteLength => LayerCategory::CopperOnly,
        P::SilkToSilkClearance => LayerCategory::SilkscreenOnly,
        P::MinimumSoldermaskSliver | P::SoldermaskExpansion => LayerCategory::SoldermaskOnly,
        P::SolderpasteExpansion => LayerCategory::SolderpasteOnly,
        P::CourtyardClearance | P::SilkToSoldermaskClearance | P::ViasUnderSmd | P::AllowedOrientation => LayerCategory::TopBottomAny,
        P::PhysicalClearance | P::HoleSize | P::HoleToHoleDistance | P::MinimumDrillSize | P::MinimumTextHeightAndThickness => {
            LayerCategory::GeneralAnyLayer
        }
        P::MaximumViaCount | P::PermittedLayers | P::CustomRule => LayerCategory::NoLayerSelector,
    }
}

pub fn translate_top_bottom_layer(constraint_type: ConstraintName, is_top: bool) -> String {
    match constraint_type {
        ConstraintName::CourtyardClearance => format!("(layer \"{}\")", if is_top { "F.CrtYd" } else { "B.CrtYd" }),
        ConstraintName::SilkToSoldermaskClearance => format!(
            "(condition \"A.Layer == '{}' && B.Layer == '{}'\")",
            if is_top { "F.SilkS" } else { "B.SilkS" },
            if is_top { "F.Mask" } else { "B.Mask" }
        ),
        ConstraintName::ViasUnderSmd | ConstraintName::AllowedOrientation => {
            format!("(layer \"{}\")", if is_top { "F.Cu" } else { "B.Cu" })
        }
        _ => String::new(),
    }
}
