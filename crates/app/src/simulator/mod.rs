// Port of KiCad 10.0.8 eeschema/sim/simulator_frame.cpp: the simulator window with its command, Run Simulation, the signals that the run offers, the plot of the chosen signals, the console and the netlist.

pub(crate) mod plot;
pub mod scenes;
mod view;

use std::path::PathBuf;

use kelvin_engine::core::Call;
use kelvin_engine::kiid::Kiid;
use kelvin_engine::project::user_settings_dir;
use rune::TextEdit;
use rune_kit::Kit;
use serde_json::{Value, json};

pub use plot::Look;
pub use view::{DOCK_W, dock, view};

use crate::dialogs::session_only;
use crate::shell::{State, View};
use crate::theme::kit;

pub const TITLE: &str = "Simulator";
pub const NOT_FOUND: &str = kelvin_engine::sim::simulator::ngspice::NOT_FOUND;

fn path_file() -> Option<PathBuf> {
    user_settings_dir().filter(|_| !session_only()).map(|dir| dir.join("ngspice_path.txt"))
}

fn saved_path() -> String {
    path_file().and_then(|file| std::fs::read_to_string(file).ok()).map(|text| text.trim().to_owned()).unwrap_or_default()
}
pub const DEFAULT_TRACES: usize = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Panel {
    Side,
    Console,
    Legend,
    Dotted,
    Dark,
}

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
pub struct Tuner {
    pub reference: String,
    pub symbol: Option<Kiid>,
    pub value: f64,
    pub min: f64,
    pub max: f64,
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
    pub csv: Option<String>,
    pub problems: Vec<String>,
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
            csv: reply["csv"].as_str().map(str::to_owned),
            problems: reply["problems"].as_array().map(|items| items.iter().filter_map(|v| v.as_str().map(str::to_owned)).collect()).unwrap_or_default(),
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
    pub tuners: Vec<Tuner>,
    pub run: Option<Run>,
    pub error: Option<String>,
    pub path: String,
    pub path_input: TextEdit,
    pub missing: Option<String>,
    pub bottom: Bottom,
    pub look: Look,
    pub legend_docked: bool,
    pub side: bool,
    pub expanded: bool,
    pub console: bool,
    pub kit: Kit,
}

impl Simulator {
    pub fn shown_look(&self) -> Look {
        Look { legend: if self.expanded { self.look.legend } else { self.legend_docked }, ..self.look }
    }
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
        self.simulator = Some(Box::new(Simulator { command: TextEdit::new(""), chosen: Vec::new(), tuners: Vec::new(), run: None, error: None, path: saved_path(), path_input: TextEdit::new(&saved_path()), missing: None, bottom: Bottom::Console, look: Look { legend: true, ..Look::default() }, legend_docked: false, side: true, expanded: false, console: true, kit: kit(&self.theme.c) }));
        self.ui.palette_open = false;
        self.set_view(View::Schematic);
        self.simulator_check_ngspice();
    }

    pub fn simulator_check_ngspice(&mut self) {
        let Some(simulator) = self.simulator.as_ref() else { return };
        let reply = self.engine.as_ref().and_then(|engine| engine.query("sim.ngspice", &json!({ "path": simulator.path })).ok());
        let missing = reply.filter(|reply| reply["found"] != json!(true)).map(|reply| reply["problem"].as_str().unwrap_or(NOT_FOUND).to_owned());
        sim(self).missing = missing;
    }

    pub fn simulator_use_path(&mut self) {
        let path = sim(self).path_input.text.trim().to_owned();
        sim(self).path = path.clone();
        if let Some(file) = path_file() {
            let _ = std::fs::write(file, &path);
        }
        self.simulator_check_ngspice();
    }

    pub fn close_simulator(&mut self) {
        self.simulator = None;
    }

    pub fn simulator_run(&mut self) {
        self.simulator_check_ngspice();
        let Some(simulator) = self.simulator.as_ref().filter(|simulator| simulator.missing.is_none()) else { return };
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
        Some(engine.query("sim.run", &json!({ "command": command, "signals": signals, "tuners": self.simulator.as_ref().map(|simulator| simulator.tuners.iter().map(|t| format!("{}={}", t.reference, t.value)).collect::<Vec<_>>()).unwrap_or_default(), "ngspice": self.simulator.as_ref().map(|simulator| simulator.path.as_str()).unwrap_or_default() })).map_err(|error| error.to_string()))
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

    pub fn simulator_expand(&mut self, on: bool) {
        sim(self).expanded = on;
    }

    pub fn simulator_flip(&mut self, panel: Panel) {
        let simulator = sim(self);
        match panel {
            Panel::Side => simulator.side = !simulator.side,
            Panel::Console => simulator.console = !simulator.console,
            Panel::Legend if simulator.expanded => simulator.look.legend = !simulator.look.legend,
            Panel::Legend => simulator.legend_docked = !simulator.legend_docked,
            Panel::Dotted => simulator.look.dotted = !simulator.look.dotted,
            Panel::Dark => simulator.look.dark = !simulator.look.dark,
        }
    }

    pub fn simulator_probe(&mut self, signal: &str) {
        if sim(self).run.is_none() {
            self.simulator_run();
        }
        let simulator = sim(self);
        let Some(run) = simulator.run.as_ref() else { return };
        let offered: Vec<String> = run.signals.iter().filter(|name| name.as_str() == signal || name.strip_prefix(signal).is_some_and(|rest| rest.starts_with(" ("))).cloned().collect();
        if offered.is_empty() {
            self.toast(TITLE, &format!("{signal} is not a signal of this analysis."), false);
            return;
        }
        let added: Vec<String> = offered.into_iter().filter(|name| !simulator.chosen.contains(name)).collect();
        if added.is_empty() {
            return;
        }
        simulator.chosen.extend(added);
        self.simulator_run();
    }

    pub fn simulator_tune(&mut self, reference: &str, symbol: Option<Kiid>) {
        if sim(self).tuners.iter().any(|tuner| tuner.reference == reference) {
            return;
        }
        let Some(reply) = self.engine.as_ref().map(|engine| engine.query("sim.tuner", &json!({ "reference": reference }))) else { return };
        match reply {
            Ok(reply) => {
                let number = |key: &str| reply[key].as_f64().unwrap_or_default();
                sim(self).tuners.push(Tuner { reference: reference.to_owned(), symbol, value: number("value"), min: number("min"), max: number("max") });
                self.simulator_run();
            }
            Err(error) => self.toast(TITLE, error.to_string(), false),
        }
    }

    pub fn simulator_tuner_set(&mut self, reference: &str, value: f64) {
        if let Some(tuner) = sim(self).tuners.iter_mut().find(|tuner| tuner.reference == reference) {
            tuner.value = value;
        }
    }

    pub fn simulator_tuner_remove(&mut self, reference: &str) {
        sim(self).tuners.retain(|tuner| tuner.reference != reference);
        self.simulator_run();
    }

    pub fn simulator_tuner_save(&mut self, reference: &str) {
        let Some(tuner) = sim(self).tuners.iter().find(|tuner| tuner.reference == reference).cloned() else { return };
        if let Some(id) = tuner.symbol {
            self.engine_call(Call { command: "sim.update_tuner_value".into(), args: json!({ "id": id.to_string(), "value": format!("{}", tuner.value) }) });
        }
    }

    pub fn simulator_bottom(&mut self, bottom: Bottom) {
        sim(self).bottom = bottom;
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn an_ac_reply_becomes_decibels_and_degrees_on_two_axes_without_the_zero_frequency() {
        let reply = json!({
            "type": "AC", "command": ".ac dec 10 1 1meg", "analysis": "Small-Signal Analysis", "x_axis": "frequency",
            "signals": ["V(/out) (gain)", "V(/out) (phase)"],
            "traces": [
                { "signal": "V(/out) (gain)", "y_unit": "V", "x": [0.0, 10.0, 100.0], "y": [1.0, 0.1, 0.0] },
                { "signal": "V(/out) (phase)", "y_unit": "rad", "x": [0.0, 10.0, 100.0], "y": [0.0, std::f64::consts::PI, 0.5] },
            ],
        });
        let run = Run::from_json(&reply);
        let (gain, phase) = (&run.traces[0], &run.traces[1]);
        assert_eq!((gain.axis, phase.axis), (0, 1));
        assert_eq!(gain.x, vec![10.0, 100.0]);
        assert!((gain.y[0] + 20.0).abs() < 1e-9 && gain.y[1].is_nan());
        assert!((phase.y[0] - 180.0).abs() < 1e-9);
        assert_eq!((run.titles.x.as_str(), run.titles.y[0].as_str()), ("Frequency (Hz)", "Gain (dB)"));
    }

    #[test]
    fn a_dotted_line_alternates_three_units_drawn_and_four_units_gap() {
        let pieces = plot::dashed(&[[0.0, 0.0], [20.0, 0.0]]);
        let starts: Vec<f32> = pieces.iter().map(|piece| piece[0][0]).collect();
        assert_eq!(starts, vec![0.0, 7.0, 14.0]);
        assert!((pieces[0].last().unwrap()[0] - 3.0).abs() < 1e-4);
        assert!((pieces[2].last().unwrap()[0] - 17.0).abs() < 1e-4);
    }

    #[test]
    fn engineering_values_take_the_prefix_of_three_digits() {
        assert_eq!(plot::engineering(0.0025), "2.5m");
        assert_eq!(plot::engineering(-80.0), "-80");
        assert_eq!(plot::engineering(1_500_000.0), "1.5M");
        assert_eq!(plot::engineering(0.00000047), "470n");
    }
}
