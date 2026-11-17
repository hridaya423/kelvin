// Port of KiCad 10.0.8 pcbnew/drc/rule_editor/panel_drc_rule_editor.cpp (TransferDataToWindow, TransferDataFromWindow, ValidateInputs) and the overlay panels of pcbnew/drc/rule_editor/ (drc_re_*_overlay_panel.cpp, drc_re_custom_rule_panel.cpp): the values of one rule while the user edits them.

use kelvin_engine::libeval::units::{EdaDataType, EdaUnits, PCB_IU_SCALE, double_value_from_string_units};
use kelvin_engine::pcb::board::Board;
use kelvin_engine::pcb::drc::rule_editor::condition::{
    BoolOperator, ConditionRow, ConditionType, ObjectTarget, build_condition, constraint_needs_two_objects, parse_condition,
};
use kelvin_engine::pcb::drc::rule_editor::constraint_data::{ConstraintData, ConstraintKind, ViaStyleType};
use kelvin_engine::pcb::drc::rule_editor::enums::{ConstraintName, RuleGenerationContext};
use kelvin_engine::pcb::drc::rule_editor::layer_choice::LayerSelector;
use kelvin_engine::pcb::drc::rule_editor::utils::format_error_message;
use kelvin_engine::pcb::drc::rule_editor::validators::{NumericCtrlState, validate_numeric_text};
use kelvin_engine::properties::units::string_from_value;
use rune::TextEdit;

pub const CUSTOM_RULE_PLACEHOLDER: &str = "   (constraint clearance (min 0.2mm))";

/// A length or time field: the text the user sees in the user's units.
#[derive(Clone)]
pub struct Value {
    pub edit: TextEdit,
}

impl Value {
    fn length(mm: f64, units: EdaUnits) -> Value {
        let iu = f64::from(PCB_IU_SCALE.mm_to_iu(mm));
        Value { edit: TextEdit::new(&string_from_value(&PCB_IU_SCALE, units, iu, false, EdaDataType::Distance)) }
    }

    fn time(ps: f64) -> Value {
        Value { edit: TextEdit::new(&string_from_value(&PCB_IU_SCALE, EdaUnits::Ps, ps * PCB_IU_SCALE.iu_per_ps, false, EdaDataType::Time)) }
    }

    /// `UNIT_BINDER::GetDoubleValue` in millimetres.
    fn mm(&self, units: EdaUnits) -> f64 {
        double_value_from_string_units(&PCB_IU_SCALE, units, &self.edit.text, EdaDataType::Distance) / PCB_IU_SCALE.iu_per_mm
    }

    fn ps(&self) -> f64 {
        double_value_from_string_units(&PCB_IU_SCALE, EdaUnits::Ps, &self.edit.text, EdaDataType::Time) / PCB_IU_SCALE.iu_per_ps
    }
}

/// The fields of one overlay panel.
#[derive(Clone)]
pub enum Fields {
    Numeric { value: TextEdit, integer: bool },
    AbsoluteLength { opt: Value, tolerance: Value, time_domain: bool },
    MatchedLength { opt: Value, tolerance: Value, max_skew: Value, within_diff_pairs: bool },
    Orientation { allowed: [bool; 4], all: bool },
    TextHeight { height: Value, thickness: Value },
    PermittedLayers { top: bool, bottom: bool },
    RoutingWidth { opt: Value, tolerance: Value },
    DiffPair { opt_width: Value, width_tolerance: Value, opt_gap: Value, gap_tolerance: Value, max_uncoupled: Value },
    ViaStyle { min_diameter: Value, max_diameter: Value, min_hole: Value, max_hole: Value, via_type: ViaStyleType },
    ViasUnderSmd { disallow: [bool; 4] },
    Custom { text: TextEdit },
    Bool { value: bool },
}

/// One condition row while it is edited.
#[derive(Clone)]
pub struct RowDraft {
    pub op: BoolOperator,
    pub target: ObjectTarget,
    pub kind: ConditionType,
    pub value: TextEdit,
}

/// The panel of one rule: `PANEL_DRC_RULE_EDITOR` with its constraint panel.
#[derive(Clone)]
pub struct Draft {
    pub id: usize,
    pub panel: ConstraintName,
    pub title: String,
    pub name: TextEdit,
    pub comment: TextEdit,
    pub selector: LayerSelector,
    pub layer: usize,
    pub rows: Vec<RowDraft>,
    pub two_objects: bool,
    pub fields: Fields,
    pub read_only: bool,
    pub edited: bool,
}

impl Draft {
    /// `TransferDataToWindow` of the panel and of its constraint panel.
    pub fn load(id: usize, panel: ConstraintName, title: &str, data: &ConstraintData, board: &Board, units: EdaUnits, read_only: bool) -> Draft {
        let base = &data.base;
        let selector = LayerSelector::new(board, panel);
        let layer = selector.selection_of(&base.layers, &base.layer_source);
        let rows = parse_condition(&base.rule_condition)
            .into_iter()
            .map(|row| RowDraft { op: row.op, target: row.target, kind: row.kind, value: TextEdit::new(&row.value) })
            .collect();
        Draft {
            id,
            panel,
            title: title.to_string(),
            name: TextEdit::new(&base.rule_name),
            comment: TextEdit::new(&base.comment),
            selector,
            layer,
            rows,
            two_objects: constraint_needs_two_objects(panel),
            fields: if read_only { Fields::Custom { text: TextEdit::new(&base.original_rule_text) } } else { fields_of(&data.kind, units) },
            read_only,
            edited: false,
        }
    }

    pub fn condition_rows(&self) -> Vec<ConditionRow> {
        self.rows.iter().map(|row| ConditionRow { op: row.op, target: row.target, kind: row.kind, value: row.value.text.clone() }).collect()
    }

    /// `TransferDataFromWindow`: the edited values into the rule's data, with the rule text it generates.
    pub fn apply(&self, data: &mut ConstraintData, board: &Board, units: EdaUnits) {
        apply_fields(&self.fields, &mut data.kind, units);
        let custom = matches!(data.kind, ConstraintKind::CustomRule(_));
        let base = &mut data.base;
        base.rule_name = self.name.text.clone();
        base.comment = self.comment.text.clone();
        base.layers = self.selector.layers(self.layer);
        base.layer_source = self.selector.layer_source(self.layer, board);
        let condition = build_condition(&self.condition_rows(), self.two_objects);
        base.rule_condition = condition.clone();
        let context = RuleGenerationContext {
            rule_name: self.name.text.clone(),
            comment: self.comment.text.clone(),
            condition_expression: condition,
            layer_clause: self.selector.layer_clause(self.layer, board),
            constraint_code: base.constraint_code.clone(),
        };
        data.base.generated_rule = if custom { custom_rule_text(&context, &self.fields) } else { data.generate_rule(&context) };
    }

    /// `onSaveButtonClicked`'s checks: the unique name, then the constraint panel's `ValidateInputs`. Returns KiCad's
    /// numbered message when a check fails.
    pub fn validate(&self, name_unique: bool, data: &ConstraintData, board: &Board, units: EdaUnits) -> Option<String> {
        let mut message = String::new();
        let mut error_count = 0;
        if !name_unique {
            error_count += 1;
            message.push_str(&format_error_message(error_count, "Rule name must be unique."));
        }
        if let Fields::Numeric { value, integer } = &self.fields {
            let error = match validate_numeric_text(&value.text, false, *integer) {
                NumericCtrlState::Empty => Some("Value is required."),
                NumericCtrlState::NotNumeric => Some("Value must be a number."),
                NumericCtrlState::NotInteger => Some("Value must be a whole number."),
                NumericCtrlState::NotGreaterThanZero => Some("Value must be greater than 0."),
                NumericCtrlState::Valid => None,
            };
            if let Some(error) = error {
                message.push_str(&format_error_message(error_count + 1, error));
                return Some(message);
            }
        }
        let mut checked = data.clone();
        self.apply(&mut checked, board, units);
        let result = checked.validate();
        if !result.is_valid {
            for (index, error) in result.errors.iter().enumerate() {
                message.push_str(&format_error_message(error_count + index as i32 + 1, error));
            }
        }
        (!message.is_empty()).then_some(message)
    }
}

/// `DRC_RE_CUSTOM_RULE_PANEL::GenerateRule`.
fn custom_rule_text(context: &RuleGenerationContext, fields: &Fields) -> String {
    let Fields::Custom { text } = fields else { return String::new() };
    if text.text.trim_end().is_empty() {
        return String::new();
    }
    let mut rule = format!("(rule \"{}\"\n", context.rule_name.replace('"', "\\\""));
    for line in context.comment.split('\n').filter(|line| !line.is_empty()) {
        rule.push_str(&format!("\t# {line}\n"));
    }
    rule.push_str(&text.text);
    rule.push(')');
    rule
}

fn fields_of(kind: &ConstraintKind, units: EdaUnits) -> Fields {
    let length = |mm: f64| Value::length(mm, units);
    match kind {
        ConstraintKind::NumericInput(numeric) if numeric.is_integer_only() => {
            Fields::Numeric { value: TextEdit::new(&format!("{}", numeric.numeric_input_value as i32)), integer: true }
        }
        ConstraintKind::NumericInput(numeric) => Fields::Numeric { value: length(numeric.numeric_input_value).edit, integer: false },
        ConstraintKind::BoolInput(value) => Fields::Bool { value: *value },
        ConstraintKind::CustomRule(text) => {
            Fields::Custom { text: TextEdit::new(if text.is_empty() { CUSTOM_RULE_PLACEHOLDER } else { text }) }
        }
        ConstraintKind::AbsoluteLengthTwo(data) => {
            let shown = |v: f64| if data.is_time_domain { Value::time(v) } else { length(v) };
            Fields::AbsoluteLength { opt: shown(data.opt_length), tolerance: shown(data.tolerance), time_domain: data.is_time_domain }
        }
        ConstraintKind::MatchedLengthDiffPair(data) => Fields::MatchedLength {
            opt: length(data.length.opt_length),
            tolerance: length(data.length.tolerance),
            max_skew: length(data.max_skew),
            within_diff_pairs: data.within_diff_pairs,
        },
        ConstraintKind::AllowedOrientation(data) => Fields::Orientation {
            allowed: [data.allow_zero_degrees, data.allow_ninety_degrees, data.allow_one_eighty_degrees, data.allow_two_seventy_degrees],
            all: data.allow_all_degrees,
        },
        ConstraintKind::MinimumTextHeightThickness(data) => {
            Fields::TextHeight { height: length(data.min_text_height), thickness: length(data.min_text_thickness) }
        }
        ConstraintKind::PermittedLayers(data) => Fields::PermittedLayers { top: data.top_layer, bottom: data.bottom_layer },
        ConstraintKind::RoutingWidth(data) => Fields::RoutingWidth { opt: length(data.opt_width), tolerance: length(data.width_tolerance) },
        ConstraintKind::RoutingDiffPair(data) => Fields::DiffPair {
            opt_width: length(data.opt_width),
            width_tolerance: length(data.width_tolerance),
            opt_gap: length(data.opt_gap),
            gap_tolerance: length(data.gap_tolerance),
            max_uncoupled: length(data.max_uncoupled_length),
        },
        ConstraintKind::ViaStyle(data) => Fields::ViaStyle {
            min_diameter: length(data.min_via_diameter),
            max_diameter: length(data.max_via_diameter),
            min_hole: length(data.min_via_hole_size),
            max_hole: length(data.max_via_hole_size),
            via_type: data.via_type,
        },
        ConstraintKind::ViasUnderSmd(data) => Fields::ViasUnderSmd {
            disallow: [data.disallow_through_vias, data.disallow_micro_vias, data.disallow_blind_vias, data.disallow_buried_vias],
        },
    }
}

fn apply_fields(fields: &Fields, kind: &mut ConstraintKind, units: EdaUnits) {
    match (fields, kind) {
        (Fields::Numeric { value, integer: true }, ConstraintKind::NumericInput(numeric)) => {
            let typed = value.text.trim_matches(char::is_whitespace);
            numeric.numeric_input_value = kelvin_engine::pcb::drc::rule_editor::validators::wx_to_long(typed).unwrap_or(0) as f64;
        }
        (Fields::Numeric { value, integer: false }, ConstraintKind::NumericInput(numeric)) => {
            numeric.numeric_input_value = Value { edit: value.clone() }.mm(units);
        }
        (Fields::Bool { value }, ConstraintKind::BoolInput(data)) => *data = *value,
        (Fields::Custom { text }, ConstraintKind::CustomRule(data)) => *data = text.text.clone(),
        (Fields::AbsoluteLength { opt, tolerance, time_domain }, ConstraintKind::AbsoluteLengthTwo(data)) => {
            data.is_time_domain = *time_domain;
            let read = |v: &Value| if *time_domain { v.ps() } else { v.mm(units) };
            data.opt_length = read(opt);
            data.tolerance = read(tolerance);
        }
        (Fields::MatchedLength { opt, tolerance, max_skew, within_diff_pairs }, ConstraintKind::MatchedLengthDiffPair(data)) => {
            data.length.opt_length = opt.mm(units);
            data.length.tolerance = tolerance.mm(units);
            data.max_skew = max_skew.mm(units);
            data.within_diff_pairs = *within_diff_pairs;
        }
        (Fields::Orientation { allowed, .. }, ConstraintKind::AllowedOrientation(data)) => {
            data.allow_zero_degrees = allowed[0];
            data.allow_ninety_degrees = allowed[1];
            data.allow_one_eighty_degrees = allowed[2];
            data.allow_two_seventy_degrees = allowed[3];
            data.allow_all_degrees = allowed.iter().all(|&a| a);
        }
        (Fields::TextHeight { height, thickness }, ConstraintKind::MinimumTextHeightThickness(data)) => {
            data.min_text_height = height.mm(units);
            data.min_text_thickness = thickness.mm(units);
        }
        (Fields::PermittedLayers { top, bottom }, ConstraintKind::PermittedLayers(data)) => {
            data.top_layer = *top;
            data.bottom_layer = *bottom;
        }
        (Fields::RoutingWidth { opt, tolerance }, ConstraintKind::RoutingWidth(data)) => {
            data.opt_width = opt.mm(units);
            data.width_tolerance = tolerance.mm(units);
        }
        (Fields::DiffPair { opt_width, width_tolerance, opt_gap, gap_tolerance, max_uncoupled }, ConstraintKind::RoutingDiffPair(data)) => {
            data.opt_width = opt_width.mm(units);
            data.width_tolerance = width_tolerance.mm(units);
            data.opt_gap = opt_gap.mm(units);
            data.gap_tolerance = gap_tolerance.mm(units);
            data.max_uncoupled_length = max_uncoupled.mm(units);
        }
        (Fields::ViaStyle { min_diameter, max_diameter, min_hole, max_hole, via_type }, ConstraintKind::ViaStyle(data)) => {
            data.min_via_diameter = min_diameter.mm(units);
            data.max_via_diameter = max_diameter.mm(units);
            data.min_via_hole_size = min_hole.mm(units);
            data.max_via_hole_size = max_hole.mm(units);
            data.via_type = *via_type;
        }
        (Fields::ViasUnderSmd { disallow }, ConstraintKind::ViasUnderSmd(data)) => {
            data.disallow_through_vias = disallow[0];
            data.disallow_micro_vias = disallow[1];
            data.disallow_blind_vias = disallow[2];
            data.disallow_buried_vias = disallow[3];
        }
        _ => unreachable!("a panel's fields belong to its constraint data"),
    }
}

/// The time-domain switch of the absolute length panel converts the shown values: `TransferDataFromWindow` in the old
/// domain, then `TransferDataToWindow` in the new one.
pub fn switch_time_domain(fields: &mut Fields, units: EdaUnits) {
    let Fields::AbsoluteLength { opt, tolerance, time_domain } = fields else { return };
    let read = |v: &Value| if *time_domain { v.ps() } else { v.mm(units) };
    let (opt_value, tolerance_value) = (read(opt), read(tolerance));
    *time_domain = !*time_domain;
    let shown = |v: f64| if *time_domain { Value::time(v) } else { Value::length(v, units) };
    *opt = shown(opt_value);
    *tolerance = shown(tolerance_value);
}
