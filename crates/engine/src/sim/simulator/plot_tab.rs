// Port of KiCad 10.0.8 eeschema/sim/sim_plot_tab.cpp and sim_plot_tab.h (TRACE, getTraceId, the data part of
// SetTraceData and of updateAxes) and eeschema/tools/simulator_control.cpp (ExportPlotAsCSV), without the window.

use std::collections::BTreeMap;

use crate::sim::value::format_g;

use super::frame::Trace;
use super::{SimType, magnitude_to_db, trace};

/// A `TRACE` with the values the plot shows.
#[derive(Debug, Clone, PartialEq)]
pub struct PlotTrace {
    pub name: String,
    pub trace_type: u32,
    pub x: Vec<f64>,
    pub y: Vec<f64>,
    pub sweep_count: usize,
    pub sweep_size: usize,
}

impl PlotTrace {
    /// `TRACE::GetDisplayName`.
    pub fn display_name(&self) -> String {
        if self.trace_type & trace::AC_GAIN != 0 {
            format!("{} (gain)", self.name)
        } else if self.trace_type & trace::AC_PHASE != 0 {
            format!("{} (phase)", self.name)
        } else {
            self.name.clone()
        }
    }
}

/// `SIM_PLOT_TAB::getTraceId`: the key of a trace in the tab's map.
pub fn trace_id(vector: &str, trace_type: u32) -> String {
    format!("{vector}{}", trace_type & trace::Y_AXIS_MASK)
}

/// `SIM_PLOT_TAB::updateAxes`: the analyses whose x axis is logarithmic.
pub fn log_x_axis(sim_type: SimType) -> bool {
    matches!(sim_type, SimType::Ac | SimType::Sp | SimType::Noise | SimType::Fft)
}

/// `SIM_PLOT_TAB::SetTraceData`: a logarithmic axis drops a first point at zero; an AC or FFT gain is in dB and a
/// phase in degrees.
pub fn set_trace_data(sim_type: SimType, data: Trace) -> PlotTrace {
    let Trace { vector, trace_type, mut x, mut y, sweep_count, sweep_size } = data;
    if log_x_axis(sim_type) && x.first() == Some(&0.0) {
        x.remove(0);
        y.remove(0);
    }
    if matches!(sim_type, SimType::Ac | SimType::Fft) {
        if trace_type & trace::AC_PHASE != 0 {
            y.iter_mut().for_each(|pt| *pt = *pt * 180.0 / std::f64::consts::PI);
        } else {
            y.iter_mut().for_each(|pt| *pt = magnitude_to_db(*pt));
        }
    }
    PlotTrace { name: vector, trace_type, x, y, sweep_count, sweep_size }
}

/// `SIMULATOR_CONTROL::ExportPlotAsCSV`: the traces of a tab, by trace id, as `;`-separated rows of `%g` values.
pub fn export_csv(x_axis_name: &str, traces: &BTreeMap<String, PlotTrace>) -> Option<String> {
    const SEPARATOR: char = ';';
    let first = traces.values().next()?;
    let mut out = format!("{x_axis_name}{SEPARATOR}");
    for trace in traces.values() {
        out.push_str(&format!("{}{SEPARATOR}", trace.display_name()));
    }
    out.push_str("\r\n");
    for row in 0..first.x.len() {
        out.push_str(&format!("{}{SEPARATOR}", format_g(first.x[row])));
        for trace in traces.values() {
            let value = trace.y.get(row).copied().unwrap_or(f64::NAN);
            out.push_str(&format!("{}{SEPARATOR}", format_g(value)));
        }
        out.push_str("\r\n");
    }
    Some(out)
}
