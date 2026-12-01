// Port of KiCad 10.0.8 pcbnew/drc/rule_editor/panel_drc_rule_editor_base.cpp, panel_drc_group_header.cpp, drc_re_condition_group_panel.cpp, the overlay panels of pcbnew/drc/rule_editor/ and common/dialogs/rule_editor_dialog_base.cpp: the fields, labels and buttons of the dialog in Kelvin's look.

use kelvin_engine::libeval::units::EdaUnits;
use kelvin_engine::pcb::drc::rule_editor::condition::{BoolOperator, ConditionType, ObjectTarget};
use kelvin_engine::pcb::drc::rule_editor::constraint_data::ViaStyleType;
use kelvin_engine::pcb::drc::rule_editor::enums::ConstraintName;
use kelvin_engine::pcb::drc::rule_editor::rule_tree::{Target, TreeNode, is_read_only};
use kelvin_engine::pcb::drc::rule_editor::validators::{NumericCtrlState, validate_numeric_text, wx_to_double};
use rune::{Color, Cursor, El, GrowthSpec, ScrollSpec, TextEdit, Tx, col, el, row, spacer, text};
use rune_kit::{Button, ButtonVariant, Checkbox, ControlSize, IconButton, IconButtonVariant, Select, SelectAppearance, TextArea, TextInput};

use super::bitmaps::{self, Overlay};
use super::{Draft, Fields, Matches, Prompt, RowDraft, RuleEditor, TITLE, draft_mut, edited, editor, switch_time_domain};
use crate::shell::chrome::{caps, glide, hovered};
use crate::shell::icons;
use crate::shell::{List, State};
use crate::theme::{Colors, radius, space, text as ty};

const WIDTH: f32 = 980.0;
const HEIGHT: f32 = 680.0;
const TREE_W: f32 = 290.0;
const HEADER_H: f32 = space::DIALOG_HEADER_H;
const FOOTER_H: f32 = space::DIALOG_FOOTER_H;
const INDENT: f32 = 14.0;
const LABEL_W: f32 = 200.0;
const INPUT_W: f32 = 120.0;
const PROMPT_W: f32 = 420.0;
const OVERLAY_INPUT_H: f32 = 28.0;
const OVERLAY_UNIT_GAP: f32 = 6.0;

fn units_label(units: EdaUnits) -> &'static str {
    match units {
        EdaUnits::Mils => "mils",
        EdaUnits::Inch => "in",
        _ => "mm",
    }
}

fn section(c: &Colors, title: &str, body: El) -> El {
    col().gap(8.0).child(text(title.to_owned()).font(ty::LABEL_STRONG).color(c.ink)).child(body)
}

fn labelled(c: &Colors, label: &str, field: El, units: Option<&str>) -> El {
    row().gap(8.0)
        .items_center()
        .child(text(label.to_owned()).font(ty::LABEL).color(c.ink).w(LABEL_W).max_lines(1).truncate())
        .child(field)
        .children(units.map(|u| text(u.to_owned()).font(ty::LABEL).color(c.ink_muted)))
}

fn toggle_menu(s: &mut State, key: &str) {
    let e = editor(s);
    e.menu = if e.menu.as_deref() == Some(key) { None } else { Some(key.to_owned()) };
}

#[allow(clippy::too_many_arguments)]
fn choice(
    e: &RuleEditor,
    key: String,
    options: &[&str],
    current: &str,
    width: f32,
    label: &str,
    disabled: bool,
    layer: &mut Vec<El>,
    pick: impl Fn(&mut State, usize) + Clone + 'static,
) -> El {
    let options_owned: Vec<String> = options.iter().map(|o| (*o).to_owned()).collect();
    let open = e.menu.as_deref() == Some(key.as_str());
    let toggle_key = key.clone();
    Select::new(key.clone(), options)
        .appearance(SelectAppearance::Field)
        .width(width)
        .current(Some(current))
        .label(label.to_owned())
        .open(open)
        .disabled(disabled)
        .on_toggle(move |s: &mut State| toggle_menu(s, &toggle_key))
        .on_close(|s: &mut State| editor(s).menu = None)
        .on_choose(move |s: &mut State, chosen, _| {
            editor(s).menu = None;
            if let Some(index) = options_owned.iter().position(|o| o == chosen) {
                pick(s, index);
                edited(s);
            }
        })
        .build(&e.kit, layer)
}

fn text_fields(fields: &Fields, title: &str) -> Vec<(String, TextEdit, Unit)> {
    let mut list = Vec::new();
    let mut add = |label: &str, edit: &TextEdit, unit: Unit| list.push((label.to_owned(), edit.clone(), unit));
    match fields {
        Fields::Numeric { value, integer } => add(title, value, if *integer { Unit::Count } else { Unit::Length }),
        Fields::AbsoluteLength { opt, tolerance, time_domain } => {
            let unit = if *time_domain { Unit::Time } else { Unit::Length };
            add("Optimum length", &opt.edit, unit);
            add("Tolerance \u{b1}", &tolerance.edit, unit);
        }
        Fields::MatchedLength { opt, tolerance, max_skew, .. } => {
            add("Optimum length", &opt.edit, Unit::Length);
            add("Tolerance \u{b1}", &tolerance.edit, Unit::Length);
            add("Maximum skew", &max_skew.edit, Unit::Length);
        }
        Fields::TextHeight { height, thickness } => {
            add("Minimum text height", &height.edit, Unit::Length);
            add("Minimum text thickness", &thickness.edit, Unit::Length);
        }
        Fields::RoutingWidth { opt, tolerance } => {
            add("Optimum width", &opt.edit, Unit::Length);
            add("Width tolerance \u{b1}", &tolerance.edit, Unit::Length);
        }
        Fields::DiffPair { opt_width, width_tolerance, opt_gap, gap_tolerance, max_uncoupled } => {
            add("Optimum width", &opt_width.edit, Unit::Length);
            add("Width tolerance \u{b1}", &width_tolerance.edit, Unit::Length);
            add("Optimum gap", &opt_gap.edit, Unit::Length);
            add("Gap tolerance \u{b1}", &gap_tolerance.edit, Unit::Length);
            add("Maximum uncoupled length", &max_uncoupled.edit, Unit::Length);
        }
        Fields::ViaStyle { min_diameter, max_diameter, min_hole, max_hole, .. } => {
            add("Minimum via diameter", &min_diameter.edit, Unit::Length);
            add("Maximum via diameter", &max_diameter.edit, Unit::Length);
            add("Minimum via hole", &min_hole.edit, Unit::Length);
            add("Maximum via hole", &max_hole.edit, Unit::Length);
        }
        Fields::Orientation { .. } | Fields::PermittedLayers { .. } | Fields::ViasUnderSmd { .. } | Fields::Custom { .. } | Fields::Bool { .. } => {}
    }
    list
}

#[derive(Clone, Copy)]
enum Unit {
    Length,
    Time,
    Count,
}

fn text_field_mut(fields: &mut Fields, index: usize) -> &mut TextEdit {
    match fields {
        Fields::Numeric { value, .. } => value,
        Fields::AbsoluteLength { opt, tolerance, .. } => &mut [opt, tolerance][index].edit,
        Fields::MatchedLength { opt, tolerance, max_skew, .. } => &mut [opt, tolerance, max_skew][index].edit,
        Fields::TextHeight { height, thickness } => &mut [height, thickness][index].edit,
        Fields::RoutingWidth { opt, tolerance } => &mut [opt, tolerance][index].edit,
        Fields::DiffPair { opt_width, width_tolerance, opt_gap, gap_tolerance, max_uncoupled } => {
            &mut [opt_width, width_tolerance, opt_gap, gap_tolerance, max_uncoupled][index].edit
        }
        Fields::ViaStyle { min_diameter, max_diameter, min_hole, max_hole, .. } => &mut [min_diameter, max_diameter, min_hole, max_hole][index].edit,
        Fields::Custom { text } => text,
        Fields::Orientation { .. } | Fields::PermittedLayers { .. } | Fields::ViasUnderSmd { .. } | Fields::Bool { .. } => {
            unreachable!("a panel without text fields")
        }
    }
}

pub(super) fn text_field_count(fields: &Fields) -> usize {
    text_fields(fields, "").len()
}

pub(super) fn check_box_count(fields: &Fields) -> usize {
    check_boxes(fields).len()
}

fn check_boxes(fields: &Fields) -> Vec<(&'static str, bool)> {
    match fields {
        Fields::AbsoluteLength { time_domain, .. } => vec![("Time domain (ps)", *time_domain)],
        Fields::MatchedLength { within_diff_pairs, .. } => vec![("Within diff pairs", *within_diff_pairs)],
        Fields::Orientation { allowed, all } => {
            vec![("Allow 0\u{b0}", allowed[0]), ("Allow 90\u{b0}", allowed[1]), ("Allow 180\u{b0}", allowed[2]), ("Allow 270\u{b0}", allowed[3]), ("Allow All", *all)]
        }
        Fields::PermittedLayers { top, bottom } => vec![("Allow top Layer", *top), ("Allow bottom Layer", *bottom)],
        Fields::ViasUnderSmd { disallow } => vec![
            ("Disallow Through Via", disallow[0]),
            ("Disallow Micro Via", disallow[1]),
            ("Disallow Blind Via", disallow[2]),
            ("Disallow Buried Via", disallow[3]),
        ],
        Fields::Bool { value } => vec![("Disallow", *value)],
        _ => Vec::new(),
    }
}

fn toggle_check(fields: &mut Fields, index: usize, units: EdaUnits) {
    match fields {
        Fields::AbsoluteLength { .. } => switch_time_domain(fields, units),
        Fields::MatchedLength { within_diff_pairs, .. } => *within_diff_pairs = !*within_diff_pairs,
        Fields::Orientation { allowed, all } if index == 4 => {
            *all = !*all;
            *allowed = [*all; 4];
        }
        Fields::Orientation { allowed, all } => {
            allowed[index] = !allowed[index];
            *all = allowed.iter().all(|&a| a);
        }
        Fields::PermittedLayers { top, bottom } => {
            let flag = if index == 0 { top } else { bottom };
            *flag = !*flag;
        }
        Fields::ViasUnderSmd { disallow } => disallow[index] = !disallow[index],
        Fields::Bool { value } => *value = !*value,
        _ => {}
    }
}

const VIA_TYPES: [(&str, ViaStyleType); 5] = [
    ("Any", ViaStyleType::Any),
    ("Through", ViaStyleType::Through),
    ("Micro", ViaStyleType::Micro),
    ("Blind", ViaStyleType::Blind),
    ("Buried", ViaStyleType::Buried),
];

fn overlay_panel(c: &Colors, e: &RuleEditor, d: &Draft, overlay: &Overlay, input: El, unit: Option<&str>) -> El {
    let image = e.images.load(overlay.image);
    if rune::is_headless() {
        let _ = image.wait();
    }
    let [width, height] = overlay.size.map(|side| side as f32);
    let top = overlay.y_center as f32 - OVERLAY_INPUT_H / 2.0;
    let unit = unit.map(|unit| text(unit).font(ty::LABEL).color(c.ink_muted).pin(Some(overlay.x_end as f32 + OVERLAY_UNIT_GAP), Some(top + 6.0), None, None));
    el().key(format!("rule-overlay-{}", d.id))
        .w(width)
        .h(height)
        .pixels(image.pixels())
        .child(input.pin(Some(overlay.x_start as f32), Some(top), None, None))
        .children(unit)
}

fn panel_overlay(e: &RuleEditor, d: &Draft, panel: &bitmaps::Panel, placed: Vec<El>) -> El {
    let image = e.images.load(panel.image);
    if rune::is_headless() {
        let _ = image.wait();
    }
    let reach = |slots: &[bitmaps::Slot]| slots.iter().map(|slot| slot.x_end + 90).max().unwrap_or(0);
    let low = |slots: &[bitmaps::Slot]| slots.iter().map(|slot| slot.y_center + 20).max().unwrap_or(0);
    let combo = panel.combo.as_ref().map(|slot| std::slice::from_ref(slot)).unwrap_or(&[]);
    let width = (panel.size[0] as i32).max(reach(panel.checks)).max(reach(combo));
    let height = (panel.size[1] as i32).max(low(panel.checks)).max(low(panel.text)).max(low(combo));
    el().key(format!("rule-overlay-{}", d.id))
        .w(width as f32)
        .h(height as f32)
        .child(el().w(panel.size[0] as f32).h(panel.size[1] as f32).pixels(image.pixels()).pin(Some(0.0), Some(0.0), None, None))
        .children(placed)
}

fn at_slot(item: El, slot: &bitmaps::Slot, height: f32) -> El {
    item.pin(Some(slot.x_start as f32), Some(slot.y_center as f32 - height / 2.0), None, None)
}

fn constraint_fields(c: &Colors, e: &RuleEditor, d: &Draft, layer: &mut Vec<El>) -> El {
    let k = &e.kit;
    let mut body = col().gap(10.0);
    let panel = bitmaps::panel(&d.fields);
    let mut placed: Vec<El> = Vec::new();
    let overlay = matches!(d.fields, Fields::Numeric { .. }).then(|| bitmaps::overlay(d.panel)).flatten();
    for (index, (label, edit, unit)) in text_fields(&d.fields, d.title.as_str()).into_iter().enumerate() {
        let units = match unit {
            Unit::Length => Some(units_label(e.units)),
            Unit::Time => Some("ps"),
            Unit::Count => None,
        };
        let invalid = e.fault.is_some()
            && match &d.fields {
                Fields::Numeric { integer, .. } => !matches!(validate_numeric_text(&edit.text, false, *integer), NumericCtrlState::Valid),
                _ => !wx_to_double(&edit.text).1,
            };
        let slot_width = panel.as_ref().and_then(|panel| panel.text.get(index)).map(|slot| (slot.x_end - slot.x_start) as f32);
        let input = TextInput::new(&edit)
            .width(Some(slot_width.or(overlay.as_ref().map(|overlay| (overlay.x_end - overlay.x_start) as f32)).unwrap_or(INPUT_W)))
            .label(label.clone())
            .invalid(invalid)
            .disabled(d.read_only)
            .on_edit(move |s: &mut State| text_field_mut(&mut draft_mut(s).fields, index))
            .on_change(|s: &mut State, _| edited(s))
            .on_submit(|s: &mut State, _| s.save_rule())
            .build(k)
            .key(format!("rule-field-{index}"));
        if let Some(slot) = panel.as_ref().and_then(|panel| panel.text.get(index)) {
            let top = slot.y_center as f32 - OVERLAY_INPUT_H / 2.0;
            if !slot.prefix.is_empty() {
                placed.push(text(slot.prefix).font(ty::LABEL).color(c.ink_muted).pin(Some(slot.x_start as f32 - 16.0), Some(top + 6.0), None, None));
            }
            if let Some(units) = units {
                placed.push(text(units).font(ty::LABEL).color(c.ink_muted).pin(Some(slot.x_end as f32 + OVERLAY_UNIT_GAP), Some(top + 6.0), None, None));
            }
            placed.push(at_slot(input, slot, OVERLAY_INPUT_H));
            continue;
        }
        body = match &overlay {
            Some(overlay) => body.child(overlay_panel(c, e, d, overlay, input, units)),
            None => body.child(labelled(c, &label, input, units)),
        };
    }
    if let Fields::ViaStyle { via_type, .. } = &d.fields {
        let current = VIA_TYPES.iter().find(|(_, t)| t == via_type).map_or("Any", |(name, _)| name);
        let names: Vec<&str> = VIA_TYPES.iter().map(|(name, _)| *name).collect();
        let combo_width = panel.as_ref().and_then(|panel| panel.combo.as_ref()).map_or(INPUT_W + 40.0, |slot| (slot.x_end - slot.x_start) as f32);
        let select = choice(e, "rule-via-type".into(), &names, current, combo_width, "Via type", d.read_only, layer, |s, index| {
            if let Fields::ViaStyle { via_type, .. } = &mut draft_mut(s).fields {
                *via_type = VIA_TYPES[index].1;
            }
        });
        match panel.as_ref().and_then(|panel| panel.combo.as_ref()) {
            Some(slot) => {
                placed.push(text(slot.prefix).font(ty::LABEL).color(c.ink_muted).pin(Some(slot.x_start as f32 - 64.0), Some(slot.y_center as f32 - 8.0), None, None));
                placed.push(at_slot(select, slot, OVERLAY_INPUT_H));
            }
            None => body = body.child(labelled(c, "Via type", select, None)),
        }
    }
    for (index, (label, checked)) in check_boxes(&d.fields).into_iter().enumerate() {
        let units = e.units;
        let check = Checkbox::new(checked)
            .label(label)
            .disabled(d.read_only)
            .on_toggle(move |s: &mut State| {
                toggle_check(&mut draft_mut(s).fields, index, units);
                edited(s);
            })
            .build(k)
            .key(format!("rule-check-{index}"));
        match panel.as_ref().and_then(|panel| panel.checks.get(index)) {
            Some(slot) => placed.push(at_slot(check, slot, 24.0)),
            None => body = body.child(check),
        }
    }
    if let Some(panel) = &panel {
        body = body.child(panel_overlay(e, d, panel, placed));
    }
    if let Fields::Custom { text: rule_text } = &d.fields {
        body = body.child(
            TextArea::new(rule_text)
                .label("Rule text")
                .rows(10)
                .width(None)
                .disabled(d.read_only)
                .on_edit(|s: &mut State| text_field_mut(&mut draft_mut(s).fields, 0))
                .on_change(|s: &mut State, _| edited(s))
                .build(k)
                .key("rule-custom-text"),
        );
    }
    body
}

fn condition_row(e: &RuleEditor, d: &Draft, index: usize, r: &RowDraft, layer: &mut Vec<El>) -> El {
    let k = &e.kit;
    let ops: Vec<&str> = BoolOperator::ALL.iter().map(|op| op.label()).collect();
    let targets: Vec<&str> = ObjectTarget::ALL.iter().map(|t| t.label()).collect();
    let kinds: Vec<&str> = ConditionType::ALL.iter().map(|t| t.label()).collect();
    let mut line = row().gap(6.0).items_center();
    if index > 0 {
        line = line.child(choice(e, format!("rule-cond-op-{index}"), &ops, r.op.label(), 96.0, "Operator", d.read_only, layer, move |s, pick| {
            draft_mut(s).rows[index].op = BoolOperator::ALL[pick];
        }));
    }
    if d.two_objects {
        line = line.child(choice(e, format!("rule-cond-target-{index}"), &targets, r.target.label(), 104.0, "Object", d.read_only, layer, move |s, pick| {
            draft_mut(s).rows[index].target = ObjectTarget::ALL[pick];
        }));
    }
    line = line.child(choice(e, format!("rule-cond-kind-{index}"), &kinds, r.kind.label(), 132.0, "Condition", d.read_only, layer, move |s, pick| {
        draft_mut(s).rows[index].choose(ConditionType::ALL[pick]);
    }));
    let listed = match r.kind {
        ConditionType::Net => Some(&e.choices.nets),
        ConditionType::Netclass => Some(&e.choices.netclasses),
        ConditionType::WithinArea => Some(&e.choices.areas),
        ConditionType::Any | ConditionType::Custom => None,
    };
    if let Some(listed) = listed {
        let mut names: Vec<&str> = listed.iter().map(String::as_str).collect();
        if !r.value.text.is_empty() && !names.contains(&r.value.text.as_str()) {
            names.insert(0, r.value.text.as_str());
        }
        let owned: Vec<String> = names.iter().map(|name| (*name).to_owned()).collect();
        line = line.child(choice(e, format!("rule-cond-value-{index}"), &names, &r.value.text, 240.0, r.kind.label(), d.read_only, layer, move |s, pick| {
            draft_mut(s).rows[index].value = TextEdit::new(owned[pick].clone());
        }));
    }
    if d.rows.len() > 1 && !d.read_only {
        line = line.child(spacer()).child(
            IconButton::new(&icons::REMOVE)
                .variant(IconButtonVariant::Ghost)
                .label("Remove this condition")
                .help("Remove this condition")
                .on_press(move |s: &mut State| {
                    draft_mut(s).rows.remove(index);
                    edited(s);
                })
                .build(k),
        );
    }
    let custom = (r.kind == ConditionType::Custom).then(|| {
        TextArea::new(&r.value)
            .rows(3)
            .width(None)
            .label("Custom Query")
            .disabled(d.read_only)
            .on_edit(move |s: &mut State| &mut draft_mut(s).rows[index].value)
            .on_change(|s: &mut State, _| edited(s))
            .build(k)
            .key(format!("rule-cond-query-{index}"))
    });
    col().key(format!("rule-cond-{index}")).gap(6.0).child(line).children(custom)
}

fn conditions(c: &Colors, e: &RuleEditor, d: &Draft, layer: &mut Vec<El>) -> El {
    let label = if d.two_objects { "Where conditions match:" } else { "Where object matches:" };
    let rows: Vec<El> = d.rows.iter().enumerate().map(|(index, r)| condition_row(e, d, index, r, layer)).collect();
    let add = (!d.read_only).then(|| {
        Button::new("Add condition")
            .icon(&icons::ADD)
            .variant(ButtonVariant::Ghost)
            .help("Add another condition")
            .on_press(|s: &mut State| {
                draft_mut(s).rows.push(RowDraft::new(BoolOperator::And, ObjectTarget::ObjectA, ConditionType::Any, TextEdit::new("")));
                edited(s);
            })
            .build(&e.kit)
    });
    col().gap(8.0).child(text(label).font(ty::LABEL).color(c.ink_muted)).children(rows).children(add.map(|a| row().child(a)))
}

fn rule_panel(s: &State, e: &RuleEditor, d: &Draft, layer: &mut Vec<El>) -> El {
    let c = &s.theme.c;
    let k = &e.kit;
    let name = TextInput::new(&d.name)
        .width(None)
        .label("Name")
        .disabled(d.read_only)
        .on_edit(|s: &mut State| &mut draft_mut(s).name)
        .on_change(|s: &mut State, _| edited(s))
        .build(k)
        .key("rule-name")
        .max_w(320.0);
    let comment = TextInput::new(&d.comment)
        .width(None)
        .label("Comment")
        .disabled(d.read_only)
        .on_edit(|s: &mut State| &mut draft_mut(s).comment)
        .on_change(|s: &mut State, _| edited(s))
        .build(k)
        .key("rule-comment")
        .max_w(480.0);
    let custom = d.panel == ConstraintName::CustomRule || d.read_only;
    let read_only = d.read_only.then(|| {
        text("KiCad's rule editor has no panel for this rule. Kelvin shows the rule as the file holds it and saves it unchanged.")
            .font(ty::LABEL)
            .color(c.ink_muted)
            .wrap()
    });
    let layers = (d.selector.shown() && !custom).then(|| {
        let board = s.engine.as_ref().and_then(|engine| engine.design().board.as_ref()).map(|(_, b)| b);
        let labels = board.map(|b| d.selector.labels(b)).unwrap_or_default();
        let names: Vec<&str> = labels.iter().map(String::as_str).collect();
        let current = names.get(d.layer).copied().unwrap_or("Any");
        let select = choice(e, "rule-layer".into(), &names, current, 220.0, "Layer", d.read_only, layer, |s, index| draft_mut(s).layer = index);
        section(c, "Layer", select)
    });
    col()
        .key(format!("rule-panel-{}", d.id))
        .gap(22.0)
        .child(col().gap(4.0).child(text(format!("{} Constraint", d.title)).font(ty::BODY_STRONG).color(c.ink)).children(read_only))
        .child(section(c, "Name", name))
        .child(section(c, "Comment", comment))
        .child(section(c, if d.read_only { "Rule text" } else { "Constraint" }, constraint_fields(c, e, d, layer)))
        .children((!custom).then(|| {
            let help = Button::new("Syntax help")
                .variant(ButtonVariant::Ghost)
                .control_size(ControlSize::Regular)
                .on_press(|s: &mut State| s.open_syntax_help(crate::syntax_help::Document::DrcRules))
                .build(&e.kit)
                .key("rule-syntax-help");
            col().gap(8.0).child(row().items_center().child(text("Conditions").font(ty::LABEL_STRONG).color(c.ink)).child(spacer()).child(help)).child(conditions(c, e, d, layer))
        }))
        .children(layers)
}

fn group_panel(s: &State, e: &RuleEditor, node: Option<TreeNode>) -> El {
    let c = &s.theme.c;
    let rows = e.tree.group_rows(node);
    let title = node.map_or("Design Rules", |n| n.name);
    let header = row()
        .h(space::ROW_H)
        .gap(12.0)
        .items_center()
        .border_sides([0.0, 0.0, 0.5, 0.0], c.rule)
        .child(text("Rule type").font(ty::MICRO).color(c.ink_muted).w(220.0))
        .child(text("Rule name").font(ty::MICRO).color(c.ink_muted).w(220.0))
        .child(text("Comment").font(ty::MICRO).color(c.ink_muted).grow(1.0).min_w(0.0));
    if rows.is_empty() {
        let message = match node {
            _ if e.tree.rules.is_empty() => format!(
                "{} has no custom rules yet. Choose a constraint in the tree, then press the plus button below the tree.",
                if e.file.is_empty() { "The board" } else { e.file.as_str() }
            ),
            Some(TreeNode { panel: Some(_), name, .. }) => format!("No {} rules yet. Press the plus button below the tree to add one.", name.to_lowercase()),
            _ => "No rules in this group yet. Choose a constraint in the tree, then press the plus button below the tree.".to_string(),
        };
        return col()
            .gap(8.0)
            .child(text(title).font(ty::BODY_STRONG).color(c.ink))
            .child(text(message).font(ty::BODY).color(c.ink_muted).max_w(480.0).wrap());
    }
    let count = rows.len();
    let body = col().key("rule-group-rows").growth(GrowthSpec::default()).virtual_rows(
        count,
        space::ROW_H,
        |_: &State, i| format!("rule-group-{i}").into(),
        move |s: &State, i| {
            let c = &s.theme.c;
            let Some(r) = rows.get(i) else { return el() };
            row()
                .h(space::ROW_H)
                .gap(12.0)
                .items_center()
                .child(text(r.rule_type).font(ty::LABEL).color(c.ink_muted).w(220.0).max_lines(1).truncate())
                .child(text(r.rule_name.clone()).font(ty::LABEL).color(c.ink).w(220.0).max_lines(1).truncate())
                .child(text(r.comment.clone()).font(ty::LABEL).color(c.ink_muted).grow(1.0).min_w(0.0).max_lines(1).truncate())
        },
    );
    col().gap(12.0).child(text(title).font(ty::BODY_STRONG).color(c.ink)).child(header).child(body)
}

fn tree_row(s: &State, i: usize) -> El {
    let c = &s.theme.c;
    let e = s.rule_editor.as_ref().expect("the rule editor is open");
    let Some(r) = e.rows.get(i) else { return el() };
    let target = r.target;
    let selected = e.selected == Some(target);
    let (font, color, marker) = match target {
        Target::Node(TreeNode { panel: None, .. }) => (ty::LABEL_STRONG, c.ink_muted, None),
        Target::Node(_) => (ty::LABEL, c.ink, None),
        Target::Rule(id) => {
            let pending = e.drafts.get(&id).is_some_and(|d| d.edited) || e.tree.rule(id).is_some_and(|rule| rule.data.base.is_new);
            (ty::LABEL, c.ink, pending.then_some(c.accent))
        }
    };
    let label = match target {
        Target::Rule(id) => e.drafts.get(&id).filter(|d| d.edited).map_or_else(|| r.label.clone(), |d| d.name.text.clone()),
        Target::Node(_) => r.label.clone(),
    };
    let count = match target {
        Target::Node(TreeNode { panel: Some(panel), .. }) => {
            let n = e.tree.rules.iter().filter(|(_, rule)| rule.panel_type == panel).count();
            (n > 0).then(|| text(n.to_string()).font(ty::FIGURE).color(c.ink_muted))
        }
        _ => None,
    };
    let read_only = matches!(target, Target::Node(TreeNode { panel: Some(panel), .. }) if is_read_only(panel));
    row()
        .h(space::ROW_H)
        .pl(space::ROW_PAD + r.depth as f32 * INDENT)
        .pr(space::ROW_PAD)
        .gap(8.0)
        .items_center()
        .radius(radius::ROW)
        .fill(if selected { c.active } else { Color::TRANSPARENT })
        .cursor(Cursor::Pointer)
        .press(c.pressed)
        .role("treeitem")
        .label(label.clone())
        .on_press(move |s: &mut State| s.select_rule_target(Some(target)))
        .child(text(label).font(font).color(if read_only { c.ink_muted } else { color }).max_lines(1).truncate().min_w(0.0).shrink())
        .children(marker.map(|m| el().size(6.0, 6.0).radius(radius::FULL).fill(m)))
        .child(spacer())
        .children(count)
}

fn reveal(s: &State, tx: &mut Tx) {
    if let Some(Target::Rule(id)) = s.rule_editor.as_ref().and_then(|e| e.selected) {
        tx.scroll_into_view(format!("rule-tree-rule-{id}"));
    }
}

fn tree(s: &State, e: &RuleEditor, c: &Colors) -> El {
    let k = &e.kit;
    let filter = TextInput::new(&e.filter)
        .placeholder("Type filter text")
        .label("Filter rules")
        .leading_icon(&rune_kit::glyphs::SEARCH)
        .width(None)
        .on_edit(|s: &mut State| &mut editor(s).filter)
        .on_change(|s: &mut State, _| editor(s).refresh_rows())
        .build(k)
        .key("rule-filter");
    let count = e.rows.len();
    let hover = hovered(s, List::RuleEditor);
    let rows = col().key("rule-tree-rows").growth(GrowthSpec::default()).virtual_rows(
        count,
        space::ROW_H,
        |s: &State, i| {
            let e = s.rule_editor.as_ref().expect("the rule editor is open");
            match e.rows.get(i).map(|r| r.target) {
                Some(Target::Rule(id)) => format!("rule-tree-rule-{id}").into(),
                Some(Target::Node(node)) => format!("rule-tree-node-{}", node.name).into(),
                None => format!("rule-tree-{i}").into(),
            }
        },
        tree_row,
    );
    let list = col().key("rule-tree").grow(1.0).min_h(0.0).px(radius::SHEET_INSET).scroll(ScrollSpec { stick_bottom: false }).child(glide(List::RuleEditor, hover, space::ROW_H, count, [rows], c));
    let can_add = match e.selected {
        Some(Target::Node(TreeNode { panel: Some(panel), .. })) => !is_read_only(panel),
        Some(Target::Rule(id)) => e.tree.rule(id).is_some_and(|rule| !is_read_only(rule.panel_type)),
        _ => false,
    };
    let is_rule = matches!(e.selected, Some(Target::Rule(_)));
    let can_copy = is_rule && can_add;
    let actions = row()
        .h(44.0)
        .px(12.0)
        .gap(4.0)
        .items_center()
        .border_sides([0.5, 0.0, 0.0, 0.0], c.rule)
        .child(IconButton::new(&icons::ADD).variant(IconButtonVariant::Ghost).label("New Rule").help("New Rule").disabled(!can_add).on_press_tx(|s: &mut State, tx| {
            s.add_rule();
            reveal(s, tx);
        }).build(k))
        .child(IconButton::new(&rune_kit::glyphs::COPY).variant(IconButtonVariant::Ghost).label("Copy Rule").help("Copy Rule").disabled(!can_copy).on_press_tx(|s: &mut State, tx| {
            s.duplicate_rule();
            reveal(s, tx);
        }).build(k))
        .child(spacer())
        .child(IconButton::new(&icons::REMOVE).variant(IconButtonVariant::Ghost).label("Delete Rule").help("Delete Rule").disabled(!is_rule).on_press(|s: &mut State| s.remove_rule()).build(k));
    col().grow(1.0).min_h(0.0).child(row().px(12.0).pb(8.0).child(filter)).child(list).child(actions)
}

fn footer(s: &State, e: &RuleEditor) -> El {
    let c = &s.theme.c;
    let k = &e.kit;
    let message = match (&e.fault, e.merged.first()) {
        (Some(fault), _) => Some((c.error, fault.trim_end().to_string())),
        (None, _) if e.note.is_some() => e.note.clone().map(|note| (c.accent, note)),
        (None, Some(name)) => Some((
            c.warning,
            if e.merged.len() == 1 {
                format!("Rules named \u{201c}{name}\u{201d} share their condition and layers, so saving writes them as one rule.")
            } else {
                format!("{} rule names share their condition and layers, so saving writes each set as one rule.", e.merged.len())
            },
        )),
        (None, None) => None,
    };
    let message = message.map(|(dot, line)| {
        row().key("rule-message")
            .gap(8.0)
            .items_center()
            .min_w(0.0)
            .shrink()
            .child(el().size(6.0, 6.0).radius(radius::FULL).fill(dot))
            .child(text(line).font(ty::LABEL).color(c.ink).max_lines(3).wrap())
    });
    let can_save = e.draft().is_some_and(|d| !d.read_only && (d.edited || e.tree.rule(d.id).is_some_and(|r| r.data.base.is_new)));
    row()
        .key("rule-footer")
        .h(FOOTER_H)
        .px(16.0)
        .gap(12.0)
        .items_center()
        .border_sides([0.5, 0.0, 0.0, 0.0], c.rule)
        .children(message)
        .child(spacer())
        .child(
            Button::new(match e.matches {
                None => "Show Matches".to_string(),
                Some(Matches::Count(count)) => format!("Show Matches ({count})"),
                Some(Matches::Failed) => "Show Matches (error)".to_string(),
            })
            .variant(ButtonVariant::Neutral)
            .disabled(!e.draft().is_some_and(|d| !d.read_only))
            .on_press(|s: &mut State| s.show_matches())
            .build(k),
        )
        .child(Button::new("Close").variant(ButtonVariant::Neutral).on_press(|s: &mut State| s.close_rule_editor()).build(k))
        .child(Button::new("Save").variant(ButtonVariant::Submit).disabled(!can_save).on_press(|s: &mut State| s.save_rule()).build(k).default_button())
}

fn prompt(s: &State, e: &RuleEditor, p: &Prompt) -> El {
    let c = &s.theme.c;
    let k = &e.kit;
    let (title, body, buttons): (&str, String, Vec<El>) = match p {
        Prompt::Delete(id) => {
            let id = *id;
            (
                "Confirmation",
                "Are you sure you want to delete?".to_string(),
                vec![
                    Button::new("Cancel").variant(ButtonVariant::Neutral).on_press(|s: &mut State| editor(s).prompt = None).build(k),
                    Button::new("Delete").variant(ButtonVariant::Danger).on_press(move |s: &mut State| s.delete_rule(id)).build(k),
                ],
            )
        }
        Prompt::Unsaved(names) => {
            let list: String = names.iter().map(|name| format!("  \u{2022} {name}\n")).collect();
            (
                "Save Changes?",
                format!("The following rules have unsaved changes:\n\n{list}\nDo you want to save your changes?"),
                vec![
                    Button::new("Cancel").variant(ButtonVariant::Neutral).on_press(|s: &mut State| editor(s).prompt = None).build(k),
                    Button::new("No").variant(ButtonVariant::Ghost).on_press(|s: &mut State| s.answer_unsaved(false)).build(k),
                    Button::new("Yes").variant(ButtonVariant::Submit).on_press(|s: &mut State| s.answer_unsaved(true)).build(k),
                ],
            )
        }
    };
    let card = col()
        .key("rule-prompt")
        .w(PROMPT_W)
        .padding(20.0)
        .gap(16.0)
        .fill(c.overlay)
        .radius(radius::PANEL)
        .border(0.5, c.edge)
        .shadow(16.0, 48.0, c.shadow)
        .role("alertdialog")
        .label(title)
        .child(text(title).font(ty::BODY_STRONG).color(c.ink))
        .child(text(body).font(ty::BODY).color(c.ink).wrap())
        .child(row().gap(8.0).child(spacer()).children(buttons));
    el().key("rule-prompt-scrim").pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).fill(c.scrim).center().child(card)
}

pub fn view(s: &State, e: &RuleEditor, window: [f32; 2]) -> El {
    let c = &s.theme.c;
    let w = WIDTH.min(window[0] - 2.0 * space::EDGE);
    let h = HEIGHT.min(window[1] - 2.0 * space::EDGE);
    let room = h - FOOTER_H;
    let mut layer = Vec::new();
    let content = match (e.selected, e.draft()) {
        (Some(Target::Rule(_)), Some(d)) => rule_panel(s, e, d, &mut layer),
        (Some(Target::Node(node)), _) => group_panel(s, e, Some(node)),
        _ => group_panel(s, e, None),
    };
    let tree_w = TREE_W.min(w * 0.4);
    let side = col()
        .w(tree_w)
        .h(room)
        .border_sides([0.0, 0.5, 0.0, 0.0], c.rule)
        .child(row().h(HEADER_H).px(16.0).gap(8.0).items_center().child(text(TITLE).font(ty::BODY_STRONG).color(c.ink)).child(spacer()).child(caps(c, &["Esc".into()])))
        .child(tree(s, e, c));
    let body = col()
        .key("rule-body")
        .grow(1.0)
        .min_w(0.0)
        .h(room)
        .child(
            col()
                .key("rule-scroll")
                .grow(1.0)
                .min_h(0.0)
                .px(24.0)
                .pt(20.0)
                .pb(24.0)
                .scroll(ScrollSpec { stick_bottom: false })
                .child(content),
        );
    let sheet = col()
        .key("rule-editor")
        .w(w)
        .h(h)
        .fill(c.raised)
        .radius(radius::SHEET)
        .border(0.5, c.edge)
        .shadow(24.0, 64.0, c.shadow)
        .clip_rounded(radius::SHEET)
        .role("dialog")
        .label(TITLE)
        .child(row().h(room).child(side).child(body))
        .child(footer(s, e));
    el().key("rule-editor-scrim")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .fill(c.scrim)
        .modal_tx(false, |s: &mut State, tx| {
            tx.instant();
            if let Some(e) = s.rule_editor.as_mut()
                && e.prompt.take().is_some()
            {
                return;
            }
            s.close_rule_editor();
        })
        .center()
        .child(sheet)
        .children(layer)
        .children(e.prompt.as_ref().map(|p| prompt(s, e, p)))
}
