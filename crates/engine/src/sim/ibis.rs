// Port of KiCad 10.0.8 eeschema/sim/sim_model_ibis.cpp and eeschema/sim/sim_library_ibis.cpp.

use std::sync::Arc;

use super::library::SimLibrary;
use super::model::{Category, IbisData, Kind, ParamInfo, SimModel, SimModelPin};
use super::types::Type;
use super::value::ValueType;
use super::{Reporter, Severity};

pub const PIN_FIELD: &str = "Sim.Ibis.Pin";
pub const MODEL_FIELD: &str = "Sim.Ibis.Model";
pub const DIFF_FIELD: &str = "Sim.Ibis.Diff";

fn info(name: &str, value_type: ValueType, unit: &str, category: Category, default: &str, description: &str, enum_values: &[&str]) -> Arc<ParamInfo> {
    Arc::new(ParamInfo {
        name: name.to_string(),
        value_type,
        unit: unit.to_string(),
        category,
        default_value: default.to_string(),
        description: description.to_string(),
        enum_values: enum_values.iter().map(|v| v.to_string()).collect(),
        ..ParamInfo::default()
    })
}

/// `SIM_MODEL_IBIS::makeParamInfos`.
fn param_infos(model_type: Type) -> Vec<Arc<ParamInfo>> {
    let corners = ["typ", "min", "max"];
    let string = ValueType::String;
    let principal = Category::Principal;
    let waveform = Category::Waveform;
    let mut infos = vec![
        info("vcc", string, "", principal, "typ", "Power supply", &corners),
        info("rpin", string, "", principal, "typ", "Parasitic pin resistance", &corners),
        info("lpin", string, "", principal, "typ", "Parasitic pin inductance", &corners),
        info("cpin", string, "", principal, "typ", "Parasitic pin capacitance", &corners),
    ];
    match model_type {
        Type::KibisDriverDc => infos.push(info("dc", string, "", waveform, "hi-Z", "DC Value", &["hi-Z", "low", "high"])),
        Type::KibisDriverRect => infos.extend([
            info("ton", ValueType::Float, "s", waveform, "", "ON time", &[]),
            info("toff", ValueType::Float, "s", waveform, "", "OFF time", &[]),
            info("td", ValueType::Float, "s", waveform, "0", "Delay", &[]),
            info("n", ValueType::Int, "", waveform, "1", "Number of cycles", &[]),
        ]),
        Type::KibisDriverPrbs => infos.extend([
            info("f0", ValueType::Float, "Hz", waveform, "", "Bitrate", &[]),
            info("td", ValueType::Float, "s", waveform, "", "Delay", &[]),
            info("n", ValueType::Int, "", waveform, "", "Number of bits", &[]),
        ]),
        _ => {}
    }
    infos
}

/// `SIM_MODEL_IBIS( aType )`.
pub fn create(model_type: Type) -> SimModel {
    let data = IbisData { enable_diff: false, source_model: None, ibis_models: Vec::new(), ibis_pins: Vec::new(), component_name: String::new() };
    let mut model = SimModel::with_kind(Kind::Ibis(Box::new(data)), model_type, param_infos(model_type));
    switch_single_ended_diff(&mut model, false);
    model
}

/// `SIM_MODEL_IBIS::SwitchSingleEndedDiff`.
pub fn switch_single_ended_diff(model: &mut SimModel, diff: bool) {
    model.clear_pins();
    if diff {
        model.add_pin(SimModelPin::new("GND", "1"));
        model.add_pin(SimModelPin::new("+", "2"));
        model.add_pin(SimModelPin::new("-", "3"));
    } else {
        model.add_pin(SimModelPin::new("GND", "1"));
        model.add_pin(SimModelPin::new("IN/OUT", "2"));
    }
}

/// `SIM_LIBRARY_IBIS::ReadFile`. The IBIS parser (`kibis/ibis_parser.cpp`) is not ported, so every IBIS library
/// reads as invalid.
pub fn read_library(library: &mut SimLibrary, reporter: &mut Reporter) {
    reporter.report(&format!("Invalid IBIS file '{}'", library.file_path), Severity::Error);
}
