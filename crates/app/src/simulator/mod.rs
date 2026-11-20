// Port of KiCad 10.0.8 eeschema/sim/simulator_frame.cpp: the simulator window with its command, Run Simulation, the signals that the run offers, the plot of the chosen signals, the console and the netlist.

mod plot;
pub mod scenes;
mod view;

use rune::TextEdit;
use rune_kit::Kit;
use serde_json::{Value, json};

pub use view::view;

use crate::shell::State;
use crate::theme::kit;

pub const TITLE: &str = "Simulator";
const DEFAULT_TRACES: usize = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bottom {
    Console,
    Netlist,
    Points,
}

impl Bottom {
    pub fn label(self) -> &'static str {
        match self {
            Bottom::Console => "Console",
            Bottom::Netlist => "Netlist",
            Bottom::Points => "Operating point",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Trace {
    pub signal: String,
    pub axis: usize,
    pub x: Vec<f64>,
    pub y: Vec<f64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Titles {
    pub x: String,
    pub y: [String; 2],
}

#[derive(Clone, Debug, PartialEq)]
pub struct Run {
    pub command: String,
    pub analysis: String,
    pub x_axis: String,
    pub titles: Titles,
    pub signals: Vec<String>,
    pub traces: Vec<Trace>,
    pub log: Vec<String>,
    pub netlist: Vec<String>,
    pub points: Vec<(String, String)>,
}

fn magnitude_to_db(magnitude: f64) -> f64 {
    if magnitude > 0.0 { 20.0 * magnitude.log10() } else { f64::NAN }
}

fn trace_from_json(t: &Value, kind: &str) -> Trace {
    let signal = t["signal"].as_str().unwrap_or_default().to_owned();
    let numbers = |list: &Value| -> Vec<f64> { list.as_array().map(|items| items.iter().map(|v| v.as_f64().unwrap_or(f64::NAN)).collect()).unwrap_or_default() };
    let (mut x, mut y) = (numbers(&t["x"]), numbers(&t["y"]));
    let phase = signal.ends_with("(phase)");
    let current = signal.starts_with("I(");
    let power = signal.starts_with("P(");
    if matches!(kind, "AC" | "FFT") {
        for value in &mut y {
            *value = if phase { value.to_degrees() } else { magnitude_to_db(*value) };
        }
    }
    if matches!(kind, "AC" | "SP" | "NOISE" | "FFT") && x.first() == Some(&0.0) {
        x.remove(0);
        y.remove(0);
    }
    let axis = usize::from(phase || power || (kind != "AC" && current));
    Trace { signal, axis, x, y }
}

fn titles(kind: &str, traces: &[Trace]) -> Titles {
    let x = match kind {
        "AC" | "SP" | "NOISE" | "FFT" => "Frequency (Hz)",
        "TRAN" => "Time (s)",
        "DC" => "Sweep",
        _ => "",
    };
    let first = |axis: usize| traces.iter().find(|t| t.axis == axis).map(|t| t.signal.as_str());
    let left = match (kind, first(0)) {
        ("AC", _) => "Gain (dB)",
        ("FFT", _) => "Intensity (dB)",
        (_, Some(signal)) if signal.starts_with("I(") => "Current (A)",
        (_, Some(_)) => "Voltage (V)",
        _ => "",
    };
    let right = match (kind, first(1)) {
        ("AC" | "SP", Some(_)) => "Phase (\u{b0})",
        (_, Some(signal)) if signal.starts_with("P(") => "Power (W)",
        (_, Some(signal)) if signal.ends_with("(phase)") => "Phase (\u{b0})",
        (_, Some(_)) => "Current (A)",
        _ => "",
    };
    Titles { x: x.to_owned(), y: [left.to_owned(), right.to_owned()] }
}

impl Run {
    fn from_json(reply: &Value) -> Run {
        let kind = reply["type"].as_str().unwrap_or_default();
        let traces: Vec<Trace> = reply["traces"].as_array().map(|items| items.iter().map(|t| trace_from_json(t, kind)).collect()).unwrap_or_default();
        let text = |key: &str| reply[key].as_str().unwrap_or_default().to_owned();
        let lines = |key: &str| reply[key].as_str().unwrap_or_default().lines().map(str::to_owned).collect::<Vec<_>>();
        Run {
            titles: titles(kind, &traces),
            command: text("command"),
            analysis: text("analysis"),
            x_axis: text("x_axis"),
            signals: reply["signals"].as_array().map(|items| items.iter().filter_map(|v| v.as_str().map(str::to_owned)).collect()).unwrap_or_default(),
            traces,
            log: lines("log"),
            netlist: lines("netlist"),
            points: reply["operating_points"]
                .as_array()
                .map(|items| items.iter().map(|p| (p["signal"].as_str().unwrap_or_default().to_owned(), p["text"].as_str().unwrap_or_default().to_owned())).collect())
                .unwrap_or_default(),
        }
    }
}

pub struct Simulator {
    pub command: TextEdit,
    pub chosen: Vec<String>,
    pub run: Option<Run>,
    pub error: Option<String>,
    pub bottom: Bottom,
    pub kit: Kit,
}

pub fn sim(s: &mut State) -> &mut Simulator {
    s.simulator.as_mut().expect("the simulator is open while its view shows")
}

impl State {
    pub fn open_simulator(&mut self) {
        if self.engine.as_ref().is_none_or(|engine| engine.design().schematic.is_none()) {
            self.toast(TITLE, "Open a project with a schematic first.", false);
            return;
        }
        self.simulator = Some(Simulator { command: TextEdit::new(""), chosen: Vec::new(), run: None, error: None, bottom: Bottom::Console, kit: kit(&self.theme.c) });
        self.ui.palette_open = false;
    }

    pub fn close_simulator(&mut self) {
        self.simulator = None;
    }

    pub fn simulator_run(&mut self) {
        let Some(simulator) = self.simulator.as_ref() else { return };
        let (command, chosen) = (simulator.command.text.clone(), simulator.chosen.clone());
        let mut reply = self.simulator_query(&command, &chosen);
        if let Some(Ok(first)) = reply.as_ref()
            && chosen.is_empty()
        {
            let offered = Run::from_json(first).signals;
            let defaults: Vec<String> = offered.into_iter().filter(|signal| signal.starts_with("V(")).take(DEFAULT_TRACES).collect();
            if !defaults.is_empty() {
                reply = self.simulator_query(&command, &defaults);
                sim(self).chosen = defaults;
            }
        }
        let Some(reply) = reply else { return };
        let simulator = sim(self);
        match reply {
            Ok(reply) => {
                let run = Run::from_json(&reply);
                simulator.bottom = if run.points.is_empty() { simulator.bottom } else { Bottom::Points };
                simulator.run = Some(run);
                simulator.error = None;
            }
            Err(message) => {
                simulator.run = None;
                simulator.error = Some(message);
            }
        }
    }

    fn simulator_query(&self, command: &str, signals: &[String]) -> Option<Result<Value, String>> {
        let engine = self.engine.as_ref()?;
        Some(engine.query("sim.run", &json!({ "command": command, "signals": signals })).map_err(|error| error.to_string()))
    }

    pub fn simulator_toggle(&mut self, signal: &str) {
        let simulator = sim(self);
        match simulator.chosen.iter().position(|chosen| chosen == signal) {
            Some(at) => {
                simulator.chosen.remove(at);
                if let Some(run) = simulator.run.as_mut() {
                    run.traces.retain(|trace| trace.signal != signal);
                }
            }
            None => {
                simulator.chosen.push(signal.to_owned());
                self.simulator_run();
            }
        }
    }

    pub fn simulator_bottom(&mut self, bottom: Bottom) {
        sim(self).bottom = bottom;
    }
}
