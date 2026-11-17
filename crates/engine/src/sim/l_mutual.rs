// Port of KiCad 10.0.8 eeschema/sim/sim_model_l_mutual.cpp.

use std::sync::Arc;

use super::generator::SpiceGenerator;
use super::model::{Category, ParamInfo};
use super::value::{self, ValueType};

pub fn param_infos() -> Vec<Arc<ParamInfo>> {
    let make = |name: &str, value_type: ValueType, unit: &str, description: &str| {
        Arc::new(ParamInfo {
            name: name.to_string(),
            value_type,
            unit: unit.to_string(),
            category: Category::Principal,
            description: description.to_string(),
            is_spice_instance_param: true,
            ..ParamInfo::default()
        })
    };
    vec![
        make("l1", ValueType::String, "(Reference)", "Inductor 1"),
        make("l2", ValueType::String, "(Reference)", "Inductor 2"),
        make("k", ValueType::Float, "", "Coupling coefficient"),
    ]
}

/// `SPICE_GENERATOR_L_MUTUAL::ItemParams`.
pub fn item_params(generator: &SpiceGenerator) -> String {
    let model = generator.model;
    let mut result = String::new();
    for ii in 0..model.get_param_count() {
        let param = model.get_param(ii);
        if param.info.is_spice_instance_param {
            result.push(' ');
            result.push_str(&value::to_spice(&param.value));
        }
    }
    result
}
