// Port of KiCad 10.0.8 qa/tests/spice/test_sim_model_ngspice.cpp.

use crate::sim::model::Dir;
use crate::sim::ngspice::model_info;
use crate::sim::ngspice_data::MODELS;

#[test]
fn param_duplicates() {
    for data in MODELS {
        let info = model_info(data.model_type).unwrap();
        let (model_params, instance_params) = (&info.model_params, &info.instance_params);
        for model_param in model_params {
            let context = format!("model {} param {}", data.name, model_param.name);
            assert!(!model_params.iter().any(|other| model_param.id != other.id && model_param.name == other.name), "{context}");
            assert!(!instance_params.iter().any(|instance| model_param.name == instance.name), "{context}");
            if let Some(stem) = model_param.name.strip_suffix('_') {
                assert!(instance_params.iter().any(|instance| instance.name == stem), "{context}");
            }
        }
        for instance_param in instance_params {
            assert!(
                !instance_params.iter().any(|other| instance_param.id != other.id
                    && instance_param.dir != Dir::Out
                    && other.dir != Dir::Out
                    && instance_param.name == other.name),
                "model {} instance param {}",
                data.name,
                instance_param.name
            );
        }
    }
}
