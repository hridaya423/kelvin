use std::time::Duration;

use serde_json::{Value, json};

use crate::core::{ArgDef, ArgKind, Args, CommandError, Engine};
use crate::sch::eeschema_helpers::{LoadedSchematic, load_schematic_with};
use crate::sch::netlist::with_loaded;

use super::frame::{OpPoint, Simulation, op_point_text, op_points, simulate, sort_signals, trace_data, vector_name_from_signal_name};
use super::measure::RunExtras;
use super::ngspice::Ngspice;
use super::{trace, type_to_name};

pub(super) const DEFAULT_OPTIONS: &str = "2544";

pub const SIM_ARGS: [ArgDef; 3] = [
    ArgDef::new(
        "command",
        ArgKind::Text,
        "The simulation command, such as '.tran 1u 10m' or '.ac dec 10 1 1meg'. Empty: the simulation directives of the \
         schematic. An FFT command ('linearize v(out)\\nfft v(out)') runs on the schematic's .tran directive.",
    )
    .default("\"\""),
    ArgDef::new(
        "options",
        ArgKind::Integer,
        "The netlist options of NETLIST_EXPORTER_SPICE as bits: 0x10 adjust include paths, 0x40 save all voltages, 0x80 \
         save all currents, 0x100 save all dissipations, 0x400 schematic simulation command, 0x800 save all events.",
    )
    .default(DEFAULT_OPTIONS),
    ArgDef::new("timeout", ArgKind::Integer, "Seconds to wait for ngspice.").default("600"),
];

pub const TRACE_ARGS: [ArgDef; 4] = [
    SIM_ARGS[0],
    SIM_ARGS[1],
    SIM_ARGS[2],
    ArgDef::new("signal", ArgKind::Text, "A signal as sim.signals names it, such as 'V(/out)' or 'V(/out) (gain)'.").required(),
];

/// The schematic that the engine holds, with the fix-ups of `LoadSchematic` applied to a copy.
fn loaded_schematic(engine: &Engine) -> Result<LoadedSchematic, CommandError> {
    let design = engine.design();
    let schematic = design.schematic.as_ref().ok_or_else(|| CommandError::Refused("the project has no schematic".to_string()))?;
    let root_file = schematic.screens[schematic.top_levels[0].screen].file.clone();
    load_schematic_with(&root_file, |_, _| Ok(schematic.clone())).map_err(|error| CommandError::Text(error.to_string()))
}

fn run_simulation(engine: &Engine, args: &Args) -> Result<Simulation, CommandError> {
    let ngspice = Ngspice::locate().map_err(|error| CommandError::Refused(error.0))?;
    let loaded = loaded_schematic(engine)?;
    let options = u32::try_from(args.int("options")).map_err(|_| CommandError::argument("options", "must be a positive 32-bit number".to_string()))?;
    let timeout = Some(Duration::from_secs(args.int("timeout").max(1) as u64));
    with_loaded(&loaded, |netlist| simulate(netlist, &ngspice, args.text("command"), options, &RunExtras::default(), timeout).map_err(|error| error.0))
        .map_err(CommandError::Text)
}

fn op_point_json(point: &OpPoint) -> Value {
    json!({ "signal": point.signal, "vector": point.vector, "value": point.value, "text": op_point_text(point) })
}

pub fn sim_run(engine: &Engine, args: &Args) -> Result<Value, CommandError> {
    let simulation = run_simulation(engine, args)?;
    let results = &simulation.results;
    let mut signals = simulation.signals.clone();
    sort_signals(&mut signals);
    let operating_points: Vec<Value> = if simulation.sim_type == super::SimType::Op { op_points(results).iter().map(op_point_json).collect() } else { Vec::new() };
    let plot = results.plot(&results.current_plot);
    Ok(json!({
        "command": simulation.command,
        "type": type_to_name(simulation.sim_type, true),
        "analysis": type_to_name(simulation.sim_type, false),
        "plot": results.current_plot,
        "plot_name": plot.map(|plot| plot.raw.plot_name.clone()),
        "points": plot.and_then(|plot| plot.raw.vectors.first()).map(|vector| vector.data.len()),
        "x_axis": results.get_x_axis(simulation.sim_type),
        "vectors": results.all_vectors(),
        "signals": signals,
        "operating_points": operating_points,
        "integrated_noise": simulation.integrated_noise.iter().map(|(vector, value)| json!({ "vector": vector, "value": value })).collect::<Vec<_>>(),
        "netlist": simulation.netlist,
        "log": results.log,
    }))
}

pub fn sim_signals(engine: &Engine, args: &Args) -> Result<Value, CommandError> {
    let simulation = run_simulation(engine, args)?;
    let mut signals = simulation.signals.clone();
    sort_signals(&mut signals);
    Ok(json!({ "command": simulation.command, "type": type_to_name(simulation.sim_type, true), "signals": signals }))
}

pub fn sim_trace(engine: &Engine, args: &Args) -> Result<Value, CommandError> {
    let simulation = run_simulation(engine, args)?;
    let signal = args.text("signal");
    let (vector, trace_type) = vector_name_from_signal_name(signal, simulation.sim_type, &simulation.command, &Default::default());
    let data = trace_data(&simulation, &vector, trace_type).map_err(|error| CommandError::Text(error.0))?;
    let y_unit = match data.trace_type & trace::Y_AXIS_MASK {
        t if t & trace::AC_PHASE != 0 => "rad",
        t if t & trace::VOLTAGE != 0 => "V",
        t if t & trace::CURRENT != 0 => "A",
        t if t & trace::POWER != 0 => "W",
        _ => "",
    };
    Ok(json!({
        "command": simulation.command,
        "type": type_to_name(simulation.sim_type, true),
        "signal": signal,
        "vector": data.vector,
        "x_axis": simulation.results.get_x_axis(simulation.sim_type),
        "y_unit": y_unit,
        "sweeps": data.sweep_count,
        "sweep_size": (data.sweep_size != usize::MAX).then_some(data.sweep_size),
        "x": data.x,
        "y": data.y,
    }))
}
