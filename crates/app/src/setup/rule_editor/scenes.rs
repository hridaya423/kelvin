use kelvin_engine::pcb::drc::rule_editor::condition::{BoolOperator, ConditionType, ObjectTarget};
use kelvin_engine::pcb::drc::rule_editor::enums::ConstraintName;
use kelvin_engine::pcb::drc::rule_editor::rule_tree::Target;
use rune::TextEdit;

use super::{Fields, RowDraft, editor};
use crate::shell::State;

fn select_first_rule(s: &mut State, panel: Option<ConstraintName>) -> bool {
    s.open_rule_editor();
    let Some(e) = s.rule_editor.as_ref() else { return false };
    let Some(id) = e.tree.rules.iter().find(|(_, rule)| panel.is_none_or(|p| rule.panel_type == p)).map(|(id, _)| *id) else { return false };
    s.select_rule_target(Some(Target::Rule(id)));
    true
}

fn new_rule(s: &mut State, panel: ConstraintName) {
    s.open_rule_editor();
    let Some(node) = s.rule_editor.as_ref().and_then(|e| e.tree.node_of(panel)) else { return };
    s.select_rule_target(Some(Target::Node(node)));
    s.add_rule();
}

pub fn open(s: &mut State) {
    s.open_rule_editor();
}

pub fn net_selector(s: &mut State) {
    new_rule(s, ConstraintName::MinimumClearance);
    if let Some(Target::Rule(id)) = s.rule_editor.as_ref().and_then(|e| e.selected)
        && let Some(draft) = editor(s).drafts.get_mut(&id)
    {
        draft.rows = vec![RowDraft { op: BoolOperator::And, target: ObjectTarget::ObjectA, kind: ConditionType::Net, value: TextEdit::new("GND") }];
    }
    editor(s).menu = Some("rule-cond-value-0".to_owned());
}

pub fn syntax_help(s: &mut State) {
    new_rule(s, ConstraintName::MinimumClearance);
    s.open_syntax_help(crate::syntax_help::Document::DrcRules);
}

pub fn group(s: &mut State) {
    s.open_rule_editor();
    let Some(node) = s.rule_editor.as_ref().and_then(|e| e.tree.node_of(ConstraintName::MinimumClearance)) else { return };
    s.select_rule_target(Some(Target::Node(node)));
}

pub fn first_rule(s: &mut State) {
    select_first_rule(s, None);
}

pub fn hole_size(s: &mut State) {
    select_first_rule(s, Some(ConstraintName::HoleSize));
}

pub fn matches(s: &mut State) {
    if !select_first_rule(s, None) {
        new_rule(s, ConstraintName::MinimumClearance);
        if let Some(Target::Rule(id)) = s.rule_editor.as_ref().and_then(|e| e.selected)
            && let Some(draft) = editor(s).drafts.get_mut(&id)
        {
            draft.rows = vec![RowDraft { op: BoolOperator::And, target: ObjectTarget::ObjectA, kind: ConditionType::Custom, value: TextEdit::new("A.Type == 'Pad'") }];
        }
    }
    s.show_matches();
}

pub fn filter(s: &mut State) {
    s.open_rule_editor();
    let e = editor(s);
    e.filter = TextEdit::new("via");
    e.refresh_rows();
}

pub fn error(s: &mut State) {
    new_rule(s, ConstraintName::MinimumClearance);
    if let Some(Target::Rule(id)) = s.rule_editor.as_ref().and_then(|e| e.selected)
        && let Some(draft) = editor(s).drafts.get_mut(&id)
        && let Fields::Numeric { value, .. } = &mut draft.fields
    {
        *value = TextEdit::new("abc");
    }
    s.save_rule();
}

pub fn delete(s: &mut State) {
    if select_first_rule(s, None) {
        s.remove_rule();
    }
}

pub fn unsaved(s: &mut State) {
    if select_first_rule(s, None) {
        let e = editor(s);
        if let Some(Target::Rule(id)) = e.selected
            && let Some(draft) = e.drafts.get_mut(&id)
        {
            draft.comment = TextEdit::new("Edited in the scene");
            draft.edited = true;
        }
        s.close_rule_editor();
    }
}

pub fn new_numeric(s: &mut State, name: &str) {
    let panel = match name {
        "CopperToEdgeClearance" => ConstraintName::CopperToEdgeClearance,
        "CourtyardClearance" => ConstraintName::CourtyardClearance,
        "PhysicalClearance" => ConstraintName::PhysicalClearance,
        "CreepageDistance" => ConstraintName::CreepageDistance,
        "MinimumConnectionWidth" => ConstraintName::MinimumConnectionWidth,
        "CopperToHoleClearance" => ConstraintName::CopperToHoleClearance,
        "MinimumThermalReliefSpokeCount" => ConstraintName::MinimumThermalReliefSpokeCount,
        "MinimumAnnularWidth" => ConstraintName::MinimumAnnularWidth,
        "MinimumDrillSize" => ConstraintName::MinimumDrillSize,
        "HoleToHoleDistance" => ConstraintName::HoleToHoleDistance,
        "SilkToSilkClearance" => ConstraintName::SilkToSilkClearance,
        "SilkToSoldermaskClearance" => ConstraintName::SilkToSoldermaskClearance,
        "MinimumSoldermaskSliver" => ConstraintName::MinimumSoldermaskSliver,
        "SoldermaskExpansion" => ConstraintName::SoldermaskExpansion,
        "SolderpasteExpansion" => ConstraintName::SolderpasteExpansion,
        "MaximumViaCount" => ConstraintName::MaximumViaCount,
        "ViaStyle" => ConstraintName::ViaStyle,
        "MinimumTextHeightAndThickness" => ConstraintName::MinimumTextHeightAndThickness,
        "MatchedLengthDiffPair" => ConstraintName::MatchedLengthDiffPair,
        "RoutingDiffPair" => ConstraintName::RoutingDiffPair,
        "RoutingWidth" => ConstraintName::RoutingWidth,
        "AbsoluteLength" => ConstraintName::AbsoluteLength,
        "PermittedLayers" => ConstraintName::PermittedLayers,
        "AllowedOrientation" => ConstraintName::AllowedOrientation,
        "ViasUnderSmd" => ConstraintName::ViasUnderSmd,
        _ => return,
    };
    new_rule(s, panel);
}

pub fn new_clearance(s: &mut State) {
    new_rule(s, ConstraintName::MinimumClearance);
}

pub fn new_width(s: &mut State) {
    new_rule(s, ConstraintName::RoutingWidth);
}

pub fn new_diff_pair(s: &mut State) {
    new_rule(s, ConstraintName::RoutingDiffPair);
}

pub fn new_via_style(s: &mut State) {
    new_rule(s, ConstraintName::ViaStyle);
}

pub fn new_length(s: &mut State) {
    new_rule(s, ConstraintName::AbsoluteLength);
}

pub fn new_matched_length(s: &mut State) {
    new_rule(s, ConstraintName::MatchedLengthDiffPair);
}

pub fn new_orientation(s: &mut State) {
    new_rule(s, ConstraintName::AllowedOrientation);
}

pub fn new_permitted_layers(s: &mut State) {
    new_rule(s, ConstraintName::PermittedLayers);
}

pub fn new_vias_under_smd(s: &mut State) {
    new_rule(s, ConstraintName::ViasUnderSmd);
}

pub fn new_text_height(s: &mut State) {
    new_rule(s, ConstraintName::MinimumTextHeightAndThickness);
}

pub fn new_spoke_count(s: &mut State) {
    new_rule(s, ConstraintName::MinimumThermalReliefSpokeCount);
}

pub fn new_custom(s: &mut State) {
    new_rule(s, ConstraintName::CustomRule);
}

pub fn menu(s: &mut State) {
    if select_first_rule(s, None) {
        editor(s).menu = Some("rule-cond-kind-0".into());
    }
}
