// Port of KiCad 10.0.8 common/widgets/unit_binder.cpp (GetValue, SetValue, IsNull) for the length fields of the setup
// pages.

use kelvin_engine::libeval::numeric::NumericEvaluator;
use kelvin_engine::libeval::units::{EdaDataType, EdaUnits, PCB_IU_SCALE};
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
        let shown = value.map_or_else(String::new, |v| string_from_value(&PCB_IU_SCALE, units, v as f64, false, EdaDataType::Distance));
        Length { edit: TextEdit::new(&shown), shown, value }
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
        Some(value_from_string(&PCB_IU_SCALE, units, &value, EdaDataType::Distance))
    }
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
