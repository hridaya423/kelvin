// Port of KiCad 10.0.8 qa/tests/spice/test_sim_model_ngspice.cpp.

use crate::sim::model::Dir;
use crate::sim::ngspice::model_info;
use crate::sim::ngspice_data::{MODELS, ModelType};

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

#[test]
fn param_count() {
    for data in MODELS {
        let info = model_info(data.model_type).unwrap();
        let expected = match data.model_type {
            ModelType::None => continue,
            ModelType::Diode => (76, 30),
            ModelType::Bjt => (152, 53),
            ModelType::Vbic => (117, 45),
            ModelType::Hicum2 => (149, 61),
            ModelType::Jfet => (34, 28),
            ModelType::Jfet2 => (46, 30),
            ModelType::Mes => (22, 25),
            ModelType::Mesa => (71, 30),
            ModelType::Hfet1 => (68, 28),
            ModelType::Hfet2 => (40, 28),
            ModelType::Vdmos => (69, 36),
            ModelType::Mos1 => (35, 76),
            ModelType::Mos2 => (42, 76),
            ModelType::Mos3 => (48, 81),
            ModelType::Bsim1 => (81, 14),
            ModelType::Bsim2 => (137, 14),
            ModelType::Mos6 => (42, 78),
            ModelType::Bsim3 => (429, 46),
            ModelType::Mos9 => (48, 81),
            ModelType::B4soi => (915, 74),
            ModelType::Bsim4 => (892, 84),
            ModelType::B3soifd => (393, 27),
            ModelType::B3soidd => (393, 27),
            ModelType::B3soipd => (470, 36),
            ModelType::Hisim2 => (486, 59),
            ModelType::Hisimhv1 => (610, 72),
            ModelType::Hisimhv2 => (730, 74),
        };
        assert_eq!((info.model_params.len(), info.instance_params.len()), expected, "model {}", data.name);
    }
}
