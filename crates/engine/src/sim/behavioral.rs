// Port of KiCad 10.0.8 eeschema/sim/sim_model_behavioral.cpp.

use std::sync::Arc;

use super::generator::{SpiceGenerator, SpiceItem};
use super::model::{Category, ParamInfo, SimModel};
use super::types::Type;
use super::value::{self, Notation, ValueType};

fn make_params(name: &str, description: &str, unit: &str) -> ParamInfo {
    ParamInfo {
        name: name.to_string(),
        value_type: ValueType::String,
        unit: unit.to_string(),
        category: Category::Principal,
        description: description.to_string(),
        ..ParamInfo::default()
    }
}

pub fn param_infos(model_type: Type) -> Vec<Arc<ParamInfo>> {
    let info = match model_type {
        Type::RBehavioral => make_params("r", "Expression for resistance", "Ω"),
        Type::CBehavioral => make_params("c", "Expression for capacitance", "F"),
        Type::LBehavioral => make_params("l", "Expression for inductance", "H"),
        Type::VBehavioral => make_params("v", "Expression for voltage", "V"),
        _ => make_params("i", "Expression for current", "A"),
    };
    vec![Arc::new(info)]
}

/// `SIM_MODEL_BEHAVIORAL::parseValueField`.
pub fn parse_value_field(model: &mut SimModel, value_field: &str) -> bool {
    if !value_field.contains('=') {
        return false;
    }
    let expr = value_field.replacen('=', "", 1);
    model.set_param_value(0, expr.trim(), Notation::Si);
    true
}

/// `SPICE_GENERATOR_BEHAVIORAL::ItemLine`.
pub fn item_line(generator: &SpiceGenerator, item: &SpiceItem) -> String {
    let mut item = item.clone();
    let expression = value::to_spice(&generator.model.get_param(0).value);
    item.model_name = match generator.model.get_type() {
        Type::VBehavioral => format!("V={expression}"),
        Type::IBehavioral => format!("I={expression}"),
        _ => expression,
    };
    generator.base_item_line(&item)
}
