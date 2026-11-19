// Port of KiCad 10.0.8 eeschema/sim/simulator_frame_ui.cpp (prepareMultiRunState, calculateMultiRunSteps,
// recordMultiRunData and the multi-run part of updateTrace) and eeschema/widgets/tuner_slider.cpp (the range of a new
// tuner), without the sliders.

use std::time::Duration;

use crate::sch::netlist::Netlist;
use crate::sch::netlist::spice::SpiceExporter;
use crate::sim::SimError;
use crate::sim::spice_value::{PFX_NONE, SpiceValue};
use crate::sim::types::Type;
use crate::sim::value;

use super::frame::{Simulation, Trace, simulate, trace_data};
use super::measure::RunExtras;
use super::ngspice::Ngspice;
use super::plot_tab::{PlotTrace, set_trace_data};

/// `ADVANCED_CFG::m_SimulatorMultiRunCombinationLimit`.
const SIMULATOR_MULTI_RUN_COMBINATION_LIMIT: usize = 12;

/// A `TUNER_SLIDER` in `RUN_MODE::MULTI`: its symbol, its range, and its step count.
#[derive(Debug, Clone, PartialEq)]
pub struct MultiRunTuner {
    pub reference: String,
    pub min: f64,
    pub max: f64,
    pub step_count: i32,
}

/// `TUNER_SLIDER::TUNER_SLIDER`: a new tuner of `reference` with its 5 steps, over 0 to 1 for a potentiometer and over
/// half to twice the tuned value otherwise.
pub fn new_multi_run_tuner(netlist: &Netlist, reference: &str) -> Result<MultiRunTuner, SimError> {
    let mut exporter = SpiceExporter::new(netlist, false);
    exporter.read_schematic_and_libraries();
    let (_, model) = exporter
        .items()
        .iter()
        .find(|(item, _)| item.ref_name == reference)
        .ok_or_else(|| SimError(format!("{reference} not found")))?;
    let tuner_param = model.get_tuner_param().ok_or_else(|| {
        SimError(format!(
            "{reference} has simulation model of type '{} {}'.\n\nOnly passive R, L, C models and voltage and current sources may be tuned.",
            model.get_device_info().field_value,
            model.get_type_info().field_value
        ))
    })?;
    let (min, max) = if model.get_type() == Type::RPot {
        (SpiceValue::new(0.0, PFX_NONE), SpiceValue::new(1.0, PFX_NONE))
    } else {
        let tuned = SpiceValue::parse(&value::to_spice(&tuner_param.value));
        (SpiceValue::new(0.5, PFX_NONE) * tuned, SpiceValue::new(2.0, PFX_NONE) * tuned)
    };
    Ok(MultiRunTuner { reference: reference.to_string(), min: min.to_double(), max: max.to_double(), step_count: 5 })
}

/// `SIMULATOR_FRAME_UI::calculateMultiRunSteps`: each combination of the tuners' values, the last tuner changing
/// fastest, up to the combination limit. A step holds the value of each tuner by reference.
pub fn calculate_multi_run_steps(tuners: &[MultiRunTuner]) -> Vec<Vec<(String, f64)>> {
    let tuner_values: Vec<Vec<f64>> = tuners
        .iter()
        .map(|tuner| {
            let step_count = tuner.step_count.max(2);
            let increment = (tuner.max - tuner.min) / f64::from(step_count - 1);
            (0..step_count).map(|ii| tuner.min + increment * f64::from(ii)).collect()
        })
        .collect();
    let mut steps = Vec::new();
    let mut current_values = vec![0.0; tuners.len()];
    generate(tuners, &tuner_values, 0, &mut current_values, &mut steps);
    steps
}

fn generate(tuners: &[MultiRunTuner], tuner_values: &[Vec<f64>], depth: usize, current_values: &mut [f64], steps: &mut Vec<Vec<(String, f64)>>) {
    if steps.len() >= SIMULATOR_MULTI_RUN_COMBINATION_LIMIT {
        return;
    }
    if depth == tuners.len() {
        steps.push(tuners.iter().zip(current_values.iter()).map(|(tuner, value)| (tuner.reference.clone(), *value)).collect());
        return;
    }
    for &value in &tuner_values[depth] {
        current_values[depth] = value;
        generate(tuners, tuner_values, depth + 1, current_values, steps);
        if steps.len() >= SIMULATOR_MULTI_RUN_COMBINATION_LIMIT {
            return;
        }
    }
}

/// The runs of one Run Simulation: with multi-run tuners, one run per step with the step's values over the tuned
/// values (`m_tunerOverrides`), as `OnSimFinished` queues them; else one run.
#[derive(Debug, Clone, PartialEq)]
pub struct MultiRun {
    pub steps: Vec<Vec<(String, f64)>>,
    pub runs: Vec<Simulation>,
}

pub fn simulate_multi_run(
    netlist: &Netlist,
    ngspice: &Ngspice,
    command: &str,
    options: u32,
    extras: &RunExtras,
    tuners: &[MultiRunTuner],
    timeout: Option<Duration>,
) -> Result<MultiRun, SimError> {
    let steps = if tuners.is_empty() { Vec::new() } else { calculate_multi_run_steps(tuners) };
    let mut runs = Vec::new();
    for step in &steps {
        let mut overridden = extras.clone();
        overridden.tuners.extend(step.iter().cloned());
        runs.push(simulate(netlist, ngspice, command, options, &overridden, timeout)?);
    }
    if steps.is_empty() {
        runs.push(simulate(netlist, ngspice, command, options, extras, timeout)?);
    }
    Ok(MultiRun { steps, runs })
}

impl MultiRun {
    /// The run whose results the console, the measurements and the operating points show.
    pub fn last(&self) -> &Simulation {
        self.runs.last().expect("a multi-run holds a run")
    }

    /// `SIMULATOR_FRAME_UI::updateTrace` after the last step: the data of every step whose x axis has as many points
    /// as the first recorded step's, one sweep per step on the first step's x values, each labelled with the values of
    /// the step of its index; without steps, the trace of the one run.
    pub fn trace(&self, vector: &str, trace_type: u32) -> Result<PlotTrace, SimError> {
        let last = self.last();
        if self.steps.is_empty() {
            return Ok(set_trace_data(last.sim_type, trace_data(last, vector, trace_type)?));
        }
        let mut recorded: Option<(Trace, Vec<Vec<f64>>)> = None;
        for run in &self.runs {
            let Ok(data) = trace_data(run, vector, trace_type) else { continue };
            if data.x.is_empty() {
                continue;
            }
            match &mut recorded {
                None => recorded = Some((data.clone(), vec![data.y])),
                Some((first, y_values)) if first.x.len() == data.x.len() => y_values.push(data.y),
                Some(_) => {}
            }
        }
        let Some((mut data, y_values)) = recorded else {
            return Ok(set_trace_data(last.sim_type, trace_data(last, vector, trace_type)?));
        };
        let sweep_size = data.x.len();
        let runs: Vec<Vec<f64>> = y_values.into_iter().filter(|run_y| run_y.len() == sweep_size).collect();
        if runs.is_empty() {
            return Err(SimError(format!("The steps of the multi-run give '{vector}' no data.")));
        }
        data.x = runs.iter().flat_map(|_| data.x.iter().copied()).collect();
        data.y = runs.concat();
        data.sweep_count = runs.len();
        data.sweep_size = sweep_size;
        let multi_run_labels = self.steps.iter().take(runs.len()).map(|step| step_label(step)).collect();
        Ok(PlotTrace { multi_run_labels, ..set_trace_data(last.sim_type, data) })
    }
}

/// The label of a step's sweep: `REF=value` for each tuner, in the order of the tuners.
fn step_label(step: &[(String, f64)]) -> String {
    step.iter().map(|(reference, value)| format!("{reference}={}", SpiceValue::new(*value, PFX_NONE).to_spice_string())).collect::<Vec<_>>().join(", ")
}
