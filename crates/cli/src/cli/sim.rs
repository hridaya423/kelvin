use std::collections::BTreeMap;
use std::path::Path;
use std::time::Duration;

use kelvin_engine::sch::netlist::spice::OPTION_DEFAULT_FLAGS;
use kelvin_engine::sch::netlist::with_netlist;
use kelvin_engine::sim::simulator::frame::{Simulation, op_point_text, op_points, simulate, sort_signals, trace_data, vector_name_from_signal_name};
use kelvin_engine::sim::simulator::measure::RunExtras;
use kelvin_engine::sim::simulator::ngspice::Ngspice;
use kelvin_engine::sim::simulator::plot_tab::{PlotTrace, export_csv, set_trace_data, trace_id};
use kelvin_engine::sim::simulator::{SimType, type_to_name};
use kelvin_engine::sim::spice_value::{PFX_NONE, SpiceValue};

use super::Outcome;
use super::common::{ERR_ARGS, ERR_INVALID_INPUT_FILE, ERR_UNKNOWN, EXIT_OK};

const USAGE: &str = "Usage: kelvin sch sim [--help] [--command COMMAND] [--options OPTIONS] [--signal SIGNAL]... [--output OUTPUT_FILE] INPUT_FILE";

const HELP: &str = "Runs the simulation of a schematic with ngspice, as KiCad's simulator does

Positional arguments:
  INPUT_FILE                 Input file

Optional arguments:
  -h, --help                 Shows help message and exits
  --command COMMAND          Simulation command, such as '.tran 1u 10m'; default: the schematic's directives
  --options OPTIONS          Netlist option bits of KiCad's simulator [default: 2544]
  --signal SIGNAL            A signal to export, such as 'V(/out)'; repeat for more. Writes the plot as KiCad's
                             'Export Current Plot as CSV' does
  -o, --output OUTPUT_FILE   Output file for the CSV text; default: standard output
  --timeout SECONDS          Seconds to wait for ngspice [default: 600]";

struct SimArgs {
    input: String,
    command: String,
    options: u32,
    signals: Vec<String>,
    output: Option<String>,
    timeout: u64,
}

fn parse(argv: &[String]) -> Result<Option<SimArgs>, String> {
    let mut args = SimArgs { input: String::new(), command: String::new(), options: OPTION_DEFAULT_FLAGS, signals: Vec::new(), output: None, timeout: 600 };
    let mut rest = argv.iter();
    while let Some(arg) = rest.next() {
        let mut value = || rest.next().cloned().ok_or_else(|| format!("{arg}: expected one argument"));
        match arg.as_str() {
            "-h" | "--help" => return Ok(None),
            "--command" => args.command = value()?,
            "--options" => args.options = value()?.parse().map_err(|_| "--options: expected a number".to_string())?,
            "--signal" => args.signals.push(value()?),
            "-o" | "--output" => args.output = Some(value()?),
            "--timeout" => args.timeout = value()?.parse().map_err(|_| "--timeout: expected a number".to_string())?,
            other if other.starts_with('-') => return Err(format!("Unknown argument: {other}")),
            other if args.input.is_empty() => args.input = other.to_string(),
            other => return Err(format!("Unknown argument: {other}")),
        }
    }
    if args.input.is_empty() {
        return Err("INPUT_FILE: 1 argument(s) expected. 0 provided.".to_string());
    }
    Ok(Some(args))
}

/// The console text of `SIMULATOR_FRAME_UI::OnSimRefresh` after a final run.
fn report(simulation: &Simulation) -> String {
    let mut text = format!("{}\n", type_to_name(simulation.sim_type, false));
    match simulation.sim_type {
        SimType::Op => {
            text.push_str("\n\nSimulation results:\n\n");
            for point in op_points(&simulation.results) {
                let padding = if point.signal.chars().count() < 25 { 25 - point.signal.chars().count() } else { 1 };
                text.push_str(&format!("{}:{}{}\n", point.signal, " ".repeat(padding), op_point_text(&point)));
            }
        }
        SimType::Noise => {
            text.push_str("\n\nSimulation results:\n\n");
            for (vector, value) in &simulation.integrated_noise {
                text.push_str(&format!("{vector}: {}V\n", SpiceValue::new(*value, PFX_NONE).to_spice_string()));
            }
        }
        _ => {
            let mut signals = simulation.signals.clone();
            sort_signals(&mut signals);
            for signal in signals {
                text.push_str(&signal);
                text.push('\n');
            }
        }
    }
    text
}

fn csv(simulation: &Simulation, signals: &[String]) -> Result<String, String> {
    let mut traces: BTreeMap<String, PlotTrace> = BTreeMap::new();
    for signal in signals {
        let (vector, trace_type) = vector_name_from_signal_name(signal, simulation.sim_type, &simulation.command, &BTreeMap::new());
        let data = trace_data(simulation, &vector, trace_type).map_err(|error| error.0)?;
        traces.insert(trace_id(&vector, data.trace_type), set_trace_data(simulation.sim_type, data));
    }
    export_csv(&simulation.results.get_x_axis(simulation.sim_type), &traces).ok_or_else(|| "no signal to export".to_string())
}

/// `kelvin sch sim`: a Kelvin command; `kicad-cli` has no simulation command.
pub fn run(argv: &[String]) -> Outcome {
    let mut out = Outcome::default();
    let args = match parse(argv) {
        Ok(Some(args)) => args,
        Ok(None) => {
            out.out(&format!("{USAGE}\n\n{HELP}"));
            return out;
        }
        Err(error) => {
            out.err(&error);
            out.err(USAGE);
            out.code = ERR_ARGS;
            return out;
        }
    };
    let ngspice = match Ngspice::locate() {
        Ok(ngspice) => ngspice,
        Err(error) => {
            out.err(&error.0);
            out.code = ERR_UNKNOWN;
            return out;
        }
    };
    if !Path::new(&args.input).is_file() {
        out.err(&format!("Schematic file does not exist or is not accessible: {}", args.input));
        out.code = ERR_INVALID_INPUT_FILE;
        return out;
    }
    let timeout = Some(Duration::from_secs(args.timeout.max(1)));
    let result = with_netlist(Path::new(&args.input), |netlist| {
        let simulation = simulate(netlist, &ngspice, &args.command, args.options, &RunExtras::default(), timeout).map_err(|error| error.0)?;
        if args.signals.is_empty() { Ok(report(&simulation)) } else { csv(&simulation, &args.signals) }
    });
    match (result, &args.output) {
        (Ok(text), Some(path)) => {
            if let Err(error) = std::fs::write(path, text) {
                out.err(&format!("Failed to write {path}: {error}"));
                out.code = ERR_UNKNOWN;
                return out;
            }
            out.code = EXIT_OK;
        }
        (Ok(text), None) => {
            out.stdout.push_str(&text);
            out.code = EXIT_OK;
        }
        (Err(error), _) => {
            out.err(&error);
            out.code = ERR_UNKNOWN;
        }
    }
    out
}
