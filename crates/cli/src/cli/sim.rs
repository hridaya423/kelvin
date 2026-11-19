use std::collections::BTreeMap;
use std::path::Path;
use std::time::Duration;

use kelvin_engine::sch::netlist::spice::OPTION_DEFAULT_FLAGS;
use kelvin_engine::sch::netlist::{Netlist, with_netlist};
use kelvin_engine::sim::simulator::frame::{Simulation, op_point_text, op_points, sort_signals, vector_name_from_signal_name};
use kelvin_engine::sim::simulator::measure::RunExtras;
use kelvin_engine::sim::simulator::multi_run::{MultiRun, MultiRunTuner, new_multi_run_tuner, simulate_multi_run};
use kelvin_engine::sim::simulator::ngspice::Ngspice;
use kelvin_engine::sim::simulator::plot_tab::{PlotTrace, export_csv, trace_id};
use kelvin_engine::sim::simulator::workbook::{Workbook, init_workbook};
use kelvin_engine::sim::simulator::{SimType, type_to_name};
use kelvin_engine::sim::spice_value::{PFX_NONE, SpiceValue};

use super::Outcome;
use super::common::{ERR_ARGS, ERR_INVALID_INPUT_FILE, ERR_UNKNOWN, EXIT_OK};

const USAGE: &str = "Usage: kelvin sch sim [--help] [--command COMMAND] [--options OPTIONS] [--signal SIGNAL]... [--workbook FILE] \
                     [--tune REF=VALUE]... [--multi-run REF[=MIN:MAX:STEPS]]... [--fourier SIGNAL FUNDAMENTAL]... \
                     [--output OUTPUT_FILE] [--timeout SECONDS] INPUT_FILE";

const HELP: &str = "Runs the simulation of a schematic with ngspice, as KiCad's simulator does

Positional arguments:
  INPUT_FILE                    Input file

Optional arguments:
  -h, --help                    Shows help message and exits
  --command COMMAND             Simulation command, such as '.tran 1u 10m'. Without it, each analysis tab of the
                                workbook runs: the project's workbook, else one tab with the schematic's directives
  --options OPTIONS             Netlist option bits of KiCad's simulator, with --command [default: 2544]
  --signal SIGNAL               A signal to export with --command, such as 'V(/out)'; repeat for more. Writes the
                                plot as KiCad's 'Export Current Plot as CSV' does
  --workbook FILE               The workbook (.wbk) whose tabs run, in place of the project's
  --tune REF=VALUE              A tuned value for the symbol REF, such as 'R1=4.7k'; repeat for more
  --multi-run REF[=MIN:MAX:STEPS]
                                Runs once for each value of the symbol REF from MIN to MAX in STEPS steps, such as
                                'R1=1k:10k:4'; repeat for more, up to 12 runs. Without a range: half to twice the
                                value (0 to 1 for a potentiometer) in 5 steps
  --fourier SIGNAL FUNDAMENTAL  A Fourier analysis of SIGNAL at the fundamental frequency, such as 'V(/out) 1k'
  -o, --output OUTPUT_FILE      Output file; default: standard output
  --timeout SECONDS             Seconds to wait for ngspice [default: 600]";

struct SimArgs {
    input: String,
    command: String,
    options: u32,
    signals: Vec<String>,
    workbook: Option<String>,
    tuners: Vec<(String, f64)>,
    multi_run: Vec<(String, Option<(f64, f64, i32)>)>,
    fourier: Vec<(String, String)>,
    output: Option<String>,
    timeout: u64,
}

fn parse(argv: &[String]) -> Result<Option<SimArgs>, String> {
    let mut args = SimArgs {
        input: String::new(),
        command: String::new(),
        options: OPTION_DEFAULT_FLAGS,
        signals: Vec::new(),
        workbook: None,
        tuners: Vec::new(),
        multi_run: Vec::new(),
        fourier: Vec::new(),
        output: None,
        timeout: 600,
    };
    let mut rest = argv.iter();
    while let Some(arg) = rest.next() {
        let mut value = || rest.next().cloned().ok_or_else(|| format!("{arg}: expected one argument"));
        match arg.as_str() {
            "-h" | "--help" => return Ok(None),
            "--command" => args.command = value()?,
            "--options" => args.options = value()?.parse().map_err(|_| "--options: expected a number".to_string())?,
            "--signal" => args.signals.push(value()?),
            "--workbook" => args.workbook = Some(value()?),
            "--tune" => {
                let tune = value()?;
                let (reference, tuned) = tune.split_once('=').ok_or_else(|| format!("--tune: expected REF=VALUE, not '{tune}'"))?;
                args.tuners.push((reference.to_string(), SpiceValue::parse(tuned).to_double()));
            }
            "--multi-run" => {
                let tune = value()?;
                let multi_run = match tune.split_once('=') {
                    None => (tune, None),
                    Some((reference, range)) => {
                        let parts: Vec<&str> = range.split(':').collect();
                        let [min, max, steps] = parts[..] else {
                            return Err(format!("--multi-run: expected REF=MIN:MAX:STEPS, not '{tune}'"));
                        };
                        let steps: i32 = steps.parse().map_err(|_| format!("--multi-run: expected a number of steps, not '{steps}'"))?;
                        let range = (SpiceValue::parse(min).to_double(), SpiceValue::parse(max).to_double(), steps.clamp(2, 100));
                        (reference.to_string(), Some(range))
                    }
                };
                args.multi_run.push(multi_run);
            }
            "--fourier" => {
                let signal = value()?;
                let fundamental = value().map_err(|_| "--fourier: expected two arguments".to_string())?;
                args.fourier.push((signal, fundamental));
            }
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
    if !args.signals.is_empty() && args.command.is_empty() {
        return Err("--signal: needs --command".to_string());
    }
    Ok(Some(args))
}

/// The console text of `SIMULATOR_FRAME_UI::OnSimRefresh` after a final run, then the Fourier analyses of the log.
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
    for message in &simulation.tuner_messages {
        text.push_str(&format!("Could not apply tuned value(s): {message}\n"));
    }
    if let Some(at) = simulation.results.log.find("Fourier analysis for") {
        text.push('\n');
        text.push_str(&simulation.results.log[at..]);
    }
    text
}

fn csv(multi: &MultiRun, signals: &[String]) -> Result<String, String> {
    let simulation = multi.last();
    let mut traces: BTreeMap<String, PlotTrace> = BTreeMap::new();
    for signal in signals {
        let (vector, trace_type) = vector_name_from_signal_name(signal, simulation.sim_type, &simulation.command, &BTreeMap::new());
        let data = multi.trace(&vector, trace_type).map_err(|error| error.0)?;
        traces.insert(trace_id(&vector, data.trace_type), data);
    }
    export_csv(&simulation.results.get_x_axis(simulation.sim_type), &traces).ok_or_else(|| "no signal to export".to_string())
}

/// The multi-run tuners of `--multi-run`: each as `AddTuner` makes it, with the range of the argument.
fn multi_run_tuners(netlist: &Netlist, args: &SimArgs) -> Result<Vec<MultiRunTuner>, String> {
    args.multi_run
        .iter()
        .map(|(reference, range)| {
            let mut tuner = new_multi_run_tuner(netlist, reference).map_err(|error| error.0)?;
            if let Some((min, max, step_count)) = *range {
                (tuner.min, tuner.max, tuner.step_count) = (min, max, step_count);
            }
            Ok(tuner)
        })
        .collect()
}

/// Each tab of the workbook runs in turn, under KiCad's page title, with its measurements after the report.
fn run_workbook(netlist: &Netlist, ngspice: &Ngspice, args: &SimArgs, timeout: Option<Duration>) -> Result<String, String> {
    let multi_run = multi_run_tuners(netlist, args)?;
    let mut text = String::new();
    let mut workbook = match &args.workbook {
        Some(file) => {
            let mut workbook = Workbook::default();
            let contents = std::fs::read_to_string(file).map_err(|error| format!("Failed to read {file}: {error}"))?;
            workbook.load(&contents).map_err(|error| error.0)?;
            workbook
        }
        None => {
            let (workbook, message) = init_workbook(netlist);
            if let Some(message) = message {
                text.push_str(&format!("{message}\n"));
            }
            workbook
        }
    };
    if workbook.tabs.is_empty() {
        return Err("The schematic has no simulation command and the project has no workbook.".to_string());
    }
    for index in 0..workbook.tabs.len() {
        let run = workbook.run_tab(netlist, ngspice, index, &args.tuners, &multi_run, &args.fourier, timeout).map_err(|error| error.0)?;
        text.push_str(&format!("Analysis {} - {}\n", index + 1, type_to_name(run.simulation.sim_type, true)));
        text.push_str(&report(&run.simulation));
        let measurements = workbook.tabs[index].plot.iter().flat_map(|plot| plot.measurements.iter());
        for ((expression, _), value) in measurements.zip(&run.measurements).filter(|((expression, _), _)| !expression.is_empty()) {
            text.push_str(&format!("{expression} = {value}\n"));
        }
        for cursor in &run.cursors {
            text.push_str(&format!("Cursor {}: {}: {}, {}\n", cursor.name, cursor.signal, cursor.x, cursor.y));
        }
        text.push('\n');
    }
    Ok(text)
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
        if args.command.is_empty() {
            return run_workbook(netlist, &ngspice, &args, timeout);
        }
        let extras = RunExtras { tuners: args.tuners.clone(), fourier: args.fourier.clone(), ..RunExtras::default() };
        let multi_run = multi_run_tuners(netlist, &args)?;
        let multi = simulate_multi_run(netlist, &ngspice, &args.command, args.options, &extras, &multi_run, timeout).map_err(|error| error.0)?;
        if args.signals.is_empty() { Ok(report(multi.last())) } else { csv(&multi, &args.signals) }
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
