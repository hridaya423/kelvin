// Port of KiCad 10.0.8 common/widgets/unit_binder.cpp (GetValue, SetValue, IsNull) and
// common/widgets/margin_offset_binder.cpp for the fields of the setup pages.

use kelvin_engine::libeval::numeric::NumericEvaluator;
use kelvin_engine::libeval::units::{EdaDataType, EdaUnits, IuScale, PCB_IU_SCALE, SCH_IU_SCALE, double_value_from_string_units, format_g};
use kelvin_engine::properties::units::{string_from_value, value_from_string};
use rune::{El, TextEdit, row, text};
use rune_kit::{Kit, TextInput};

use crate::shell::State;
use crate::theme::{Colors, text as ty};

pub const LABEL_W: f32 = 220.0;
pub const INPUT_W: f32 = 110.0;

/// A length as the field shows it. Text that the user did not touch keeps the exact value it came from, so a page
/// that is opened and applied without a change writes nothing new.
pub struct Length {
    pub edit: TextEdit,
    shown: String,
    value: Option<i64>,
    kind: EdaDataType,
    scale: &'static IuScale,
}

pub fn units_label(units: EdaUnits) -> &'static str {
    match units {
        EdaUnits::Mils => "mils",
        EdaUnits::Inch => "in",
        _ => "mm",
    }
}

impl Length {
    pub fn new(value: Option<i64>, units: EdaUnits) -> Length {
        Length::of(value, units, EdaDataType::Distance)
    }

    /// A value of another data type in the units of that type, as a delay in ps/cm.
    pub fn of(value: Option<i64>, units: EdaUnits, kind: EdaDataType) -> Length {
        Length::scaled(value, units, kind, &PCB_IU_SCALE)
    }

    /// A schematic length, in 100 nm units.
    pub fn schematic(value: Option<i64>, units: EdaUnits) -> Length {
        Length::scaled(value, units, EdaDataType::Distance, &SCH_IU_SCALE)
    }

    fn scaled(value: Option<i64>, units: EdaUnits, kind: EdaDataType, scale: &'static IuScale) -> Length {
        let shown = value.map_or_else(String::new, |v| string_from_value(scale, units, v as f64, false, kind));
        Length { edit: TextEdit::new(&shown), shown, value, kind, scale }
    }

    pub fn changed(&self) -> bool {
        self.edit.text != self.shown
    }

    /// `UNIT_BINDER::GetValue`: the evaluated text in the user's units; None for an empty field.
    pub fn get(&self, units: EdaUnits) -> Option<i64> {
        let typed = self.edit.text.trim();
        if self.edit.text == self.shown {
            return self.value;
        }
        if typed.is_empty() {
            return None;
        }
        let mut evaluator = NumericEvaluator::new(units);
        let value = if evaluator.process(typed) { evaluator.result().to_string() } else { typed.to_string() };
        Some(value_from_string(self.scale, units, &value, self.kind))
    }
}

/// A number as a `wxSpinCtrlDouble` with no decimals, or a `UNIT_BINDER` in percent, shows it. `SetValue` clamps to
/// the range; text that does not read keeps the last value.
pub struct Number {
    pub edit: TextEdit,
    shown: String,
    value: f64,
    range: (f64, f64),
}

impl Number {
    pub fn new(value: f64, range: (f64, f64)) -> Number {
        let value = value.clamp(range.0, range.1);
        let shown = format!("{value:.0}");
        Number { edit: TextEdit::new(&shown), shown, value, range }
    }

    pub fn get(&self) -> f64 {
        if self.edit.text == self.shown {
            return self.value;
        }
        let mut evaluator = NumericEvaluator::new(EdaUnits::Unscaled);
        let typed = self.edit.text.trim();
        let text = if evaluator.process(typed) { evaluator.result().to_string() } else { typed.to_string() };
        text.parse::<f64>().map_or(self.value, |value| value.clamp(self.range.0, self.range.1))
    }
}

/// A unitless number as `StringFromValue( unityScale, EDA_UNITS::UNSCALED, … )` writes it and
/// `DoubleValueFromString` reads it, or a fraction in percent as `EDA_UNITS::PERCENT` writes it.
pub struct Ratio {
    pub edit: TextEdit,
    shown: String,
    value: f64,
    units: EdaUnits,
}

const UNITY: IuScale = IuScale::new(1.0);

impl Ratio {
    pub fn new(value: f64) -> Ratio {
        let shown = string_from_value(&UNITY, EdaUnits::Unscaled, value, false, EdaDataType::Distance);
        Ratio { edit: TextEdit::new(&shown), shown, value, units: EdaUnits::Unscaled }
    }

    pub fn percent(fraction: f64) -> Ratio {
        let shown = string_from_value(&UNITY, EdaUnits::Percent, fraction * 100.0, false, EdaDataType::Distance);
        Ratio { edit: TextEdit::new(&shown), shown, value: fraction, units: EdaUnits::Percent }
    }

    pub fn get(&self) -> f64 {
        if self.edit.text == self.shown {
            return self.value;
        }
        let value = double_value_from_string_units(&UNITY, self.units, &self.edit.text, EdaDataType::Distance);
        if self.units == EdaUnits::Percent { value / 100.0 } else { value }
    }
}

/// `MARGIN_OFFSET_BINDER`: an absolute offset, a percentage, or both in one field, as "-0.1 - 5%".
pub struct Margin {
    pub edit: TextEdit,
    shown: String,
    offset: Option<i64>,
    ratio: Option<f64>,
}

impl Margin {
    pub fn new(offset: Option<i64>, ratio: Option<f64>, units: EdaUnits) -> Margin {
        let shown = format_margin(offset, ratio, units);
        Margin { edit: TextEdit::new(&shown), shown, offset, ratio }
    }

    pub fn get(&self, units: EdaUnits) -> (Option<i64>, Option<f64>) {
        if self.edit.text == self.shown {
            return (self.offset, self.ratio);
        }
        parse_margin(&self.edit.text, units)
    }
}

/// `MARGIN_OFFSET_BINDER::formatValue`.
fn format_margin(offset: Option<i64>, ratio: Option<f64>, units: EdaUnits) -> String {
    let mut result = match offset {
        Some(offset) if offset != 0 => string_from_value(&PCB_IU_SCALE, units, offset as f64, false, EdaDataType::Distance),
        _ => String::new(),
    };
    if let Some(ratio) = ratio.filter(|ratio| ratio.abs() > 1e-9) {
        let percent = ratio * 100.0;
        if result.is_empty() {
            result = format!("{}%", format_g(percent, 4));
        } else if percent >= 0.0 {
            result += &format!(" + {}%", format_g(percent, 4));
        } else {
            result += &format!(" - {}%", format_g(-percent, 4));
        }
    }
    result
}

/// `MARGIN_OFFSET_BINDER::parseInput`: a sign between terms splits them; a term ending in `%` adds to the ratio and
/// any other term that evaluates adds to the offset.
fn parse_margin(input: &str, units: EdaUnits) -> (Option<i64>, Option<f64>) {
    let mut normalized = String::new();
    let mut last_was_operator = true;
    for ch in input.trim().chars() {
        if (ch == '+' || ch == '-') && !last_was_operator {
            normalized.push(' ');
            normalized.push(ch);
            normalized.push(' ');
            last_was_operator = true;
        } else {
            normalized.push(ch);
            last_was_operator = ch == '+' || ch == '-';
        }
    }
    let (mut offset, mut ratio) = (0.0, 0.0);
    let (mut has_offset, mut has_ratio) = (false, false);
    let mut sign = 1.0;
    for term in normalized.split(' ').map(str::trim).filter(|term| !term.is_empty()) {
        match term {
            "+" => {
                sign = 1.0;
                continue;
            }
            "-" => {
                sign = -1.0;
                continue;
            }
            _ => {}
        }
        if let Some(number) = term.strip_suffix('%') {
            if let Ok(value) = number.trim().parse::<f64>() {
                ratio += sign * value / 100.0;
                has_ratio = true;
            }
        } else {
            let mut evaluator = NumericEvaluator::new(units);
            if evaluator.process(term) && evaluator.result().parse::<f64>().is_ok() {
                offset += sign * value_from_string(&PCB_IU_SCALE, units, term, EdaDataType::Distance) as f64;
                has_offset = true;
            }
        }
        sign = 1.0;
    }
    (has_offset.then_some(offset as i64), has_ratio.then_some(ratio))
}

pub fn input(k: &Kit, edit: &TextEdit, key: String, invalid: bool, width: f32, on_edit: impl for<'a> Fn(&'a mut State) -> &'a mut TextEdit + 'static) -> El {
    TextInput::new(edit).width(Some(width)).invalid(invalid).label(key.clone()).on_edit(on_edit).build(k).key(key)
}

/// A label, its field, and the units after it, as the rows of the Constraints page lay them out.
pub fn labelled(c: &Colors, label: &str, field: El, units: Option<&str>) -> El {
    labelled_at(c, label, LABEL_W, field, units)
}

pub fn labelled_at(c: &Colors, label: &str, width: f32, field: El, units: Option<&str>) -> El {
    row().gap(8.0)
        .items_center()
        .child(text(label.to_owned()).font(ty::LABEL).color(c.ink).w(width).max_lines(1).truncate())
        .child(field)
        .children(units.map(|u| text(u.to_owned()).font(ty::LABEL).color(c.ink_muted)))
}
