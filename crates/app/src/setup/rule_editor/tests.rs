use std::path::Path;

use kelvin_engine::libeval::units::{EdaDataType, EdaUnits, PCB_IU_SCALE, double_value_from_string_units};
use kelvin_engine::pcb::drc::rule_editor::enums::ConstraintName;
use kelvin_engine::pcb::drc::rule_editor::rule_tree::Target;
use rune::TextEdit;
use serde_json::json;

use super::{Fields, RowDraft, draft_mut, editor};
use crate::shell::State;

const PIC: &str = "D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro";

fn board() -> Option<State> {
    let path = Path::new(PIC);
    if !path.is_file() {
        return None;
    }
    let mut s = State::blank();
    s.install(crate::shell::open::open(path, s.look(), None).unwrap());
    s.ui.view = crate::shell::View::Board;
    Some(s)
}

fn mm(text: &str) -> f64 {
    double_value_from_string_units(&PCB_IU_SCALE, EdaUnits::Mm, text, EdaDataType::Distance) / PCB_IU_SCALE.iu_per_mm
}

fn edit(text: &str) -> TextEdit {
    TextEdit::new(text)
}

fn numbers(fields: &Fields) -> Vec<f64> {
    let flag = |on: &bool| f64::from(u8::from(*on));
    match fields {
        Fields::Numeric { value, integer: true } => vec![value.text.trim().parse().unwrap()],
        Fields::Numeric { value, integer: false } => vec![mm(&value.text)],
        Fields::AbsoluteLength { opt, tolerance, .. } => vec![mm(&opt.edit.text), mm(&tolerance.edit.text)],
        Fields::MatchedLength { opt, tolerance, max_skew, within_diff_pairs } => {
            vec![mm(&opt.edit.text), mm(&tolerance.edit.text), mm(&max_skew.edit.text), flag(within_diff_pairs)]
        }
        Fields::Orientation { allowed, .. } => allowed.iter().map(flag).collect(),
        Fields::TextHeight { height, thickness } => vec![mm(&height.edit.text), mm(&thickness.edit.text)],
        Fields::PermittedLayers { top, bottom } => vec![flag(top), flag(bottom)],
        Fields::RoutingWidth { opt, tolerance } => vec![mm(&opt.edit.text), mm(&tolerance.edit.text)],
        Fields::DiffPair { opt_width, width_tolerance, opt_gap, gap_tolerance, max_uncoupled } => {
            [opt_width, width_tolerance, opt_gap, gap_tolerance, max_uncoupled].into_iter().map(|v| mm(&v.edit.text)).collect()
        }
        Fields::ViaStyle { min_diameter, max_diameter, min_hole, max_hole, .. } => {
            [min_diameter, max_diameter, min_hole, max_hole].into_iter().map(|v| mm(&v.edit.text)).collect()
        }
        Fields::ViasUnderSmd { disallow } => disallow.iter().map(flag).collect(),
        Fields::Custom { .. } | Fields::Bool { .. } => vec![],
    }
}

struct Case {
    panel: ConstraintName,
    fill: fn(&mut Fields),
    expected: Vec<f64>,
}

fn cases() -> Vec<Case> {
    vec![
        Case { panel: ConstraintName::MinimumClearance, fill: |f| if let Fields::Numeric { value, .. } = f { *value = edit("0.37") }, expected: vec![0.37] },
        Case {
            panel: ConstraintName::RoutingWidth,
            fill: |f| {
                if let Fields::RoutingWidth { opt, tolerance } = f {
                    opt.edit = edit("0.41mm");
                    tolerance.edit = edit("0.05mm");
                }
            },
            expected: vec![0.41, 0.05],
        },
        Case {
            panel: ConstraintName::RoutingDiffPair,
            fill: |f| {
                if let Fields::DiffPair { opt_width, width_tolerance, opt_gap, gap_tolerance, max_uncoupled } = f {
                    opt_width.edit = edit("0.21mm");
                    width_tolerance.edit = edit("0.03mm");
                    opt_gap.edit = edit("0.19mm");
                    gap_tolerance.edit = edit("0.02mm");
                    max_uncoupled.edit = edit("7.3mm");
                }
            },
            expected: vec![0.21, 0.03, 0.19, 0.02, 7.3],
        },
        Case {
            panel: ConstraintName::ViaStyle,
            fill: |f| {
                if let Fields::ViaStyle { min_diameter, max_diameter, min_hole, max_hole, .. } = f {
                    min_diameter.edit = edit("0.61mm");
                    max_diameter.edit = edit("0.93mm");
                    min_hole.edit = edit("0.31mm");
                    max_hole.edit = edit("0.47mm");
                }
            },
            expected: vec![0.61, 0.93, 0.31, 0.47],
        },
        Case {
            panel: ConstraintName::AbsoluteLength,
            fill: |f| {
                if let Fields::AbsoluteLength { opt, tolerance, time_domain } = f {
                    *time_domain = false;
                    opt.edit = edit("42.5mm");
                    tolerance.edit = edit("0.15mm");
                }
            },
            expected: vec![42.5, 0.15],
        },
        Case {
            panel: ConstraintName::MatchedLengthDiffPair,
            fill: |f| {
                if let Fields::MatchedLength { opt, tolerance, max_skew, within_diff_pairs } = f {
                    opt.edit = edit("33.3mm");
                    tolerance.edit = edit("0.2mm");
                    max_skew.edit = edit("0.17mm");
                    *within_diff_pairs = true;
                }
            },
            expected: vec![33.3, 0.2, 0.17, 1.0],
        },
        Case {
            panel: ConstraintName::AllowedOrientation,
            fill: |f| {
                if let Fields::Orientation { allowed, .. } = f {
                    *allowed = [true, false, true, false];
                }
            },
            expected: vec![1.0, 0.0, 1.0, 0.0],
        },
        Case {
            panel: ConstraintName::PermittedLayers,
            fill: |f| {
                if let Fields::PermittedLayers { top, bottom } = f {
                    *top = true;
                    *bottom = false;
                }
            },
            expected: vec![1.0, 0.0],
        },
        Case {
            panel: ConstraintName::ViasUnderSmd,
            fill: |f| {
                if let Fields::ViasUnderSmd { disallow } = f {
                    *disallow = [true, false, true, false];
                }
            },
            expected: vec![1.0, 0.0, 1.0, 0.0],
        },
        Case {
            panel: ConstraintName::MinimumTextHeightAndThickness,
            fill: |f| {
                if let Fields::TextHeight { height, thickness } = f {
                    height.edit = edit("1.27mm");
                    thickness.edit = edit("0.17mm");
                }
            },
            expected: vec![1.27, 0.17],
        },
        Case { panel: ConstraintName::MinimumThermalReliefSpokeCount, fill: |f| if let Fields::Numeric { value, .. } = f { *value = edit("3") }, expected: vec![3.0] },
    ]
}

fn rule_text(s: &State) -> String {
    s.engine.as_ref().unwrap().query("drc_rules", &json!({})).unwrap()["text"].as_str().unwrap().to_string()
}

#[test]
fn every_panel_kind_saves_the_values_that_were_typed_and_reads_them_back_from_the_rules_file() {
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    s.open_rule_editor();
    let cases = cases();
    let mut faults = Vec::new();
    for (index, case) in cases.iter().enumerate() {
        let node = editor(&mut s).tree.node_of(case.panel).unwrap();
        s.select_rule_target(Some(Target::Node(node)));
        s.add_rule();
        let name = format!("panel_{index}");
        let draft = draft_mut(&mut s);
        draft.name = edit(&name);
        (case.fill)(&mut draft.fields);
        s.save_rule();
        if let Some(fault) = editor(&mut s).fault.take() {
            faults.push(format!("{:?}: {fault}", case.panel));
        }
    }
    assert!(faults.is_empty(), "a panel refused its values: {faults:?}");
    let text = rule_text(&s);
    for index in 0..cases.len() {
        assert!(text.contains(&format!("(rule panel_{index}\n")), "the file holds the rule of panel {index}: {text}");
    }
    s.rule_editor = None;
    s.open_rule_editor();
    for (index, case) in cases.iter().enumerate() {
        let name = format!("panel_{index}");
        let id = editor(&mut s).tree.rules.iter().find(|(_, rule)| rule.data.base.rule_name == name).map(|(id, _)| *id).unwrap_or_else(|| panic!("{name} loads again"));
        s.select_rule_target(Some(Target::Rule(id)));
        let loaded = numbers(&draft_mut(&mut s).fields);
        assert_eq!(loaded.len(), case.expected.len(), "{:?}", case.panel);
        for (got, want) in loaded.iter().zip(&case.expected) {
            assert!((got - want).abs() < 1e-6, "{:?}: read back {loaded:?}, typed {:?}", case.panel, case.expected);
        }
    }
}

#[test]
fn a_custom_rule_is_saved_as_typed_and_a_rule_with_a_condition_keeps_its_condition() {
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    s.open_rule_editor();
    let node = editor(&mut s).tree.node_of(ConstraintName::CustomRule).unwrap();
    s.select_rule_target(Some(Target::Node(node)));
    s.add_rule();
    let draft = draft_mut(&mut s);
    draft.name = edit("custom_panel");
    draft.fields = Fields::Custom { text: edit("   (constraint clearance (min 0.21mm))") };
    s.save_rule();
    assert!(editor(&mut s).fault.is_none());
    let node = editor(&mut s).tree.node_of(ConstraintName::MinimumClearance).unwrap();
    s.select_rule_target(Some(Target::Node(node)));
    s.add_rule();
    let draft = draft_mut(&mut s);
    draft.name = edit("pads_only");
    draft.rows = vec![RowDraft::new(
        kelvin_engine::pcb::drc::rule_editor::condition::BoolOperator::And,
        kelvin_engine::pcb::drc::rule_editor::condition::ObjectTarget::ObjectA,
        kelvin_engine::pcb::drc::rule_editor::condition::ConditionType::Custom,
        edit("A.Type == 'Pad'"),
    )];
    if let Fields::Numeric { value, .. } = &mut draft.fields {
        *value = edit("0.23");
    }
    s.save_rule();
    assert!(editor(&mut s).fault.is_none());
    let text = rule_text(&s);
    assert!(text.contains("custom_panel") && text.contains("(min 0.21mm)"), "{text}");
    assert!(text.contains("pads_only") && text.contains("A.Type == 'Pad'") && text.contains("0.23mm"), "{text}");
}

#[test]
fn the_selectors_of_a_condition_row_list_the_nets_the_net_classes_and_the_rule_areas_of_the_board() {
    use kelvin_engine::pcb::drc::rule_editor::condition::{BoolOperator, ConditionType, ObjectTarget};
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    s.open_rule_editor();
    let choices = &editor(&mut s).choices;
    assert!(choices.nets.iter().any(|net| net == "GND") && choices.nets.len() > 10, "the nets of the board: {:?}", choices.nets.len());
    let sorted: Vec<String> = { let mut copy = choices.nets.clone(); copy.sort_by(|a, b| a.to_lowercase().cmp(&b.to_lowercase())); copy };
    assert_eq!(choices.nets, sorted);
    assert_eq!(choices.netclasses.first().map(String::as_str), Some("Default"));
    let node = editor(&mut s).tree.node_of(ConstraintName::MinimumClearance).unwrap();
    s.select_rule_target(Some(Target::Node(node)));
    s.add_rule();
    let draft = draft_mut(&mut s);
    draft.name = edit("on_gnd");
    draft.rows = vec![RowDraft::new(BoolOperator::And, ObjectTarget::ObjectA, ConditionType::Net, edit("GND"))];
    if let Fields::Numeric { value, .. } = &mut draft.fields {
        *value = edit("0.23");
    }
    s.save_rule();
    assert!(editor(&mut s).fault.is_none());
    assert!(rule_text(&s).contains("A.NetName == 'GND'"), "{}", rule_text(&s));
}

#[test]
fn a_value_that_is_not_a_number_is_refused_with_a_message_and_nothing_is_written() {
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    s.open_rule_editor();
    let node = editor(&mut s).tree.node_of(ConstraintName::MinimumClearance).unwrap();
    s.select_rule_target(Some(Target::Node(node)));
    s.add_rule();
    let draft = draft_mut(&mut s);
    draft.name = edit("bad_value");
    if let Fields::Numeric { value, .. } = &mut draft.fields {
        *value = edit("abc");
    }
    let before = rule_text(&s);
    s.save_rule();
    assert!(editor(&mut s).fault.as_ref().is_some_and(|message| !message.is_empty()), "the dialog names the fault");
    assert_eq!(rule_text(&s), before, "a refused rule writes nothing");
}

#[test]
fn the_tree_adds_copies_removes_and_filters_rules_and_close_asks_about_unsaved_edits() {
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    s.open_rule_editor();
    let start = editor(&mut s).tree.rules.len();
    let node = editor(&mut s).tree.node_of(ConstraintName::MinimumClearance).unwrap();
    s.select_rule_target(Some(Target::Node(node)));
    s.add_rule();
    assert_eq!(editor(&mut s).tree.rules.len(), start + 1, "the plus button adds a rule under the selected node");
    let draft = draft_mut(&mut s);
    draft.name = edit("keep_me");
    if let Fields::Numeric { value, .. } = &mut draft.fields {
        *value = edit("0.3");
    }
    s.save_rule();
    assert!(editor(&mut s).fault.is_none());
    s.duplicate_rule();
    assert_eq!(editor(&mut s).tree.rules.len(), start + 2, "the copy button adds a copy of the selected rule");
    s.remove_rule();
    assert_eq!(editor(&mut s).tree.rules.len(), start + 1, "a rule that was never saved goes without a question");
    let saved = editor(&mut s).tree.rules.iter().find(|(_, rule)| rule.data.base.rule_name == "keep_me").map(|(id, _)| *id).unwrap();
    s.select_rule_target(Some(Target::Rule(saved)));
    s.remove_rule();
    assert!(matches!(editor(&mut s).prompt, Some(super::Prompt::Delete(id)) if id == saved), "a saved rule asks first");
    assert_eq!(editor(&mut s).tree.rules.len(), start + 1);
    s.delete_rule(saved);
    assert_eq!(editor(&mut s).tree.rules.len(), start, "the answer Yes deletes it");
    assert!(!rule_text(&s).contains("keep_me"), "and writes the rules without it");

    let all = editor(&mut s).rows.len();
    let e = editor(&mut s);
    e.filter = edit("via");
    e.refresh_rows();
    assert!(e.rows.len() < all && e.rows.iter().any(|row| row.label.to_lowercase().contains("via")), "the filter keeps the rows that match");

    e.filter = edit("");
    e.refresh_rows();
    s.select_rule_target(Some(Target::Node(node)));
    s.add_rule();
    if let Fields::Numeric { value, .. } = &mut draft_mut(&mut s).fields {
        *value = edit("0.4");
    }
    s.save_rule();
    assert!(editor(&mut s).fault.is_none());
    super::edited(&mut s);
    s.close_rule_editor();
    assert!(matches!(editor(&mut s).prompt, Some(super::Prompt::Unsaved(_))), "Close asks while a rule has unsaved edits");
    s.answer_unsaved(false);
    assert!(s.rule_editor.is_none(), "No closes the dialog");
}

#[test]
fn an_unsaved_edit_of_a_rule_survives_a_change_of_the_selected_rule() {
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    s.open_rule_editor();
    let node = editor(&mut s).tree.node_of(ConstraintName::MinimumClearance).unwrap();
    s.select_rule_target(Some(Target::Node(node)));
    s.add_rule();
    let first = match editor(&mut s).selected {
        Some(Target::Rule(id)) => id,
        other => panic!("the new rule is selected, not {other:?}"),
    };
    draft_mut(&mut s).name = edit("typed_but_not_saved");
    s.select_rule_target(Some(Target::Node(node)));
    s.add_rule();
    assert!(matches!(editor(&mut s).selected, Some(Target::Rule(id)) if id != first));
    s.select_rule_target(Some(Target::Rule(first)));
    assert_eq!(draft_mut(&mut s).name.text, "typed_but_not_saved", "KiCad builds a new panel at each selection and loses the edit");
}

#[test]
fn the_syntax_help_of_the_rule_editor_lists_the_clause_the_items_the_functions_and_the_examples() {
    use crate::syntax_help::{Document, Line};
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    s.open_rule_editor();
    s.open_syntax_help(Document::DrcRules);
    let help = s.syntax_help.as_ref().expect("the window opens");
    assert_eq!(help.document.title(), "Syntax Help");
    let lines = help.document.lines();
    let headings: Vec<&str> = lines.iter().filter_map(|line| if let Line::Heading(words) = line { Some(*words) } else { None }).collect();
    assert_eq!(headings, ["Clause", "Items", "Examples", "Notes", "Graphical Rule Editor", "Properties", "Expression functions", "More Examples", "Documentation"]);
    let code = |needle: &str| lines.iter().any(|line| matches!(line, Line::Code(block) if block.contains(needle)));
    assert!(code("(condition \"<expression>\")") && code("A.hasNetclass('HV')") && code("A.enclosedByArea('<zone_name>')") && code("(rule \"copper keepout\""));
    let bullets = lines.iter().filter(|line| matches!(line, Line::Bullet(words) if words.starts_with("A ") || words.starts_with("B ") || words.starts_with("L "))).count();
    assert_eq!(bullets, 3, "the items A, B and L");
}

#[test]
fn every_numeric_panel_has_its_bitmap_with_the_field_inside_it() {
    use super::bitmaps::overlay;
    let numeric = [
        ConstraintName::MinimumClearance,
        ConstraintName::CopperToEdgeClearance,
        ConstraintName::CourtyardClearance,
        ConstraintName::PhysicalClearance,
        ConstraintName::CreepageDistance,
        ConstraintName::MinimumConnectionWidth,
        ConstraintName::CopperToHoleClearance,
        ConstraintName::MinimumThermalReliefSpokeCount,
        ConstraintName::MinimumAnnularWidth,
        ConstraintName::HoleSize,
        ConstraintName::MinimumDrillSize,
        ConstraintName::HoleToHoleDistance,
        ConstraintName::SilkToSilkClearance,
        ConstraintName::SilkToSoldermaskClearance,
        ConstraintName::MinimumSoldermaskSliver,
        ConstraintName::SoldermaskExpansion,
        ConstraintName::SolderpasteExpansion,
        ConstraintName::MaximumViaCount,
        ConstraintName::MinimumViaDiameter,
    ];
    for name in numeric {
        let found = overlay(name).unwrap_or_else(|| panic!("{name:?} has no bitmap"));
        assert_eq!(&found.image[..8], b"\x89PNG\r\n\x1a\n", "{name:?}");
        let side = |at: usize| u32::from_be_bytes(found.image[at..at + 4].try_into().unwrap());
        assert_eq!([side(16), side(20)], found.size, "{name:?}");
        assert!(0 <= found.x_start && found.x_start < found.x_end && (found.x_start as u32) < found.size[0], "{name:?}");
        assert!(0 < found.y_center && (found.y_center as u32) < found.size[1], "{name:?}");
    }
}

fn empty() -> super::draft::Value {
    super::draft::Value { edit: TextEdit::new("") }
}

#[test]
fn every_other_panel_has_its_bitmap_with_its_fields_at_the_positions_of_kicad() {
    use super::bitmaps::panel;
    use kelvin_engine::pcb::drc::rule_editor::constraint_data::ViaStyleType;
    let kinds = [
        Fields::AbsoluteLength { opt: empty(), tolerance: empty(), time_domain: false },
        Fields::MatchedLength { opt: empty(), tolerance: empty(), max_skew: empty(), within_diff_pairs: false },
        Fields::TextHeight { height: empty(), thickness: empty() },
        Fields::RoutingWidth { opt: empty(), tolerance: empty() },
        Fields::DiffPair { opt_width: empty(), width_tolerance: empty(), opt_gap: empty(), gap_tolerance: empty(), max_uncoupled: empty() },
        Fields::ViaStyle { min_diameter: empty(), max_diameter: empty(), min_hole: empty(), max_hole: empty(), via_type: ViaStyleType::Any },
        Fields::ViasUnderSmd { disallow: [false; 4] },
        Fields::Orientation { allowed: [true; 4], all: true },
        Fields::PermittedLayers { top: true, bottom: true },
        Fields::Bool { value: false },
    ];
    for fields in kinds {
        let found = panel(&fields).expect("a panel with a bitmap");
        assert_eq!(&found.image[..8], b"\x89PNG\r\n\x1a\n");
        let side = |at: usize| u32::from_be_bytes(found.image[at..at + 4].try_into().unwrap());
        assert_eq!([side(16), side(20)], found.size);
        assert!(found.text.iter().all(|slot| slot.x_start < slot.x_end));
        assert_eq!(found.text.len(), super::view::text_field_count(&fields));
        assert_eq!(found.checks.len(), super::view::check_box_count(&fields));
    }
}

#[test]
fn show_matches_brightens_the_matches_after_the_selection_goes_and_an_empty_focus_clears_them() {
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    super::scenes::matches(&mut s);
    let count = s.focus_items.len();
    assert!(count > 0, "the pads of the board match");
    let lit = s.pcb.as_ref().unwrap().highlighted_count();
    assert!(lit >= count);
    s.set_selection(std::collections::HashSet::new());
    assert_eq!(s.pcb.as_ref().unwrap().highlighted_count(), lit, "the matches stay brightened without the selection");
    s.focus_on_items(Vec::new());
    assert_eq!(s.pcb.as_ref().unwrap().highlighted_count(), 0);
}

#[test]
fn the_area_selector_lists_the_named_rule_areas_of_the_board_and_a_pick_writes_the_area_condition() {
    use kelvin_engine::core::Call;
    use kelvin_engine::pcb::drc::rule_editor::condition::{BoolOperator, ConditionType, ObjectTarget};
    let Some(mut s) = board() else { return crate::test_skip::skipped() };
    let square = json!([[0, 0], [5_000_000, 0], [5_000_000, 5_000_000], [0, 5_000_000]]);
    for name in ["Keepout B", "Keepout A"] {
        s.engine_call(Call { command: "board.add_rule_area".into(), args: json!({ "layer": "F.Cu", "points": square, "name": name }) });
    }
    s.engine_call(Call { command: "board.add_rule_area".into(), args: json!({ "layer": "F.Cu", "points": square }) });
    s.open_rule_editor();
    assert_eq!(editor(&mut s).choices.areas, ["Keepout A", "Keepout B"], "the named rule areas in order, the unnamed one left out");
    let node = editor(&mut s).tree.node_of(ConstraintName::MinimumClearance).unwrap();
    s.select_rule_target(Some(Target::Node(node)));
    s.add_rule();
    let draft = draft_mut(&mut s);
    draft.name = edit("in_area");
    draft.rows = vec![RowDraft::new(BoolOperator::And, ObjectTarget::ObjectA, ConditionType::WithinArea, edit("Keepout A"))];
    if let Fields::Numeric { value, .. } = &mut draft.fields {
        *value = edit("0.23");
    }
    s.save_rule();
    assert!(editor(&mut s).fault.is_none());
    assert!(rule_text(&s).contains("A.intersectsArea('Keepout A')"), "{}", rule_text(&s));
}

#[test]
fn a_condition_row_keeps_the_value_of_each_kind_while_the_kind_changes() {
    use kelvin_engine::pcb::drc::rule_editor::condition::{BoolOperator, ConditionType, ObjectTarget};
    let mut row = RowDraft::new(BoolOperator::And, ObjectTarget::ObjectA, ConditionType::Net, edit("GND"));
    row.choose(ConditionType::Netclass);
    assert_eq!(row.value.text, "");
    row.value = edit("Power");
    row.choose(ConditionType::Custom);
    assert_eq!(row.value.text, "");
    row.choose(ConditionType::Net);
    assert_eq!(row.value.text, "GND");
    row.choose(ConditionType::Netclass);
    assert_eq!(row.value.text, "Power");
}
