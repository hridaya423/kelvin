// Port of KiCad 10.0.8 kicad/kicad_cli.cpp (command registration and `PGM_KICAD::OnPgmRun`) and
// kicad/cli/command_version.cpp.

pub mod api;
pub mod argparse;
pub mod common;
mod export3d;
pub mod jobset_run;
mod misc;
mod pcb;
pub mod pcb_render;
pub mod pcb_studio;
mod sch;
mod sch_jobs;
mod sim;
pub mod schema;
#[cfg(test)]
mod tests;

use std::fmt;

use kelvin_engine::jobs::{Export3dFormat, Job};

use argparse::{Action, Arg, Command, Parsed};
pub use common::{Args, Failure};
use common::{ERR_ARGS, ERR_NOT_IMPLEMENTED, EXIT_OK};

pub type JobBuilder = fn(&mut Args) -> Result<Job, Failure>;

pub const PROGRAM_NAME: &str = "kicad-cli";
const HELP_DESCRIPTION: &str = "Shows help message and exits";

#[derive(Debug, Default, Clone, PartialEq)]
pub struct Outcome {
    pub code: i32,
    pub stdout: String,
    pub stderr: String,
    pub jobset_log: Vec<jobset_run::DestinationRunLog>,
}

impl Outcome {
    fn out(&mut self, text: &str) {
        self.stdout.push_str(text);
        if !text.ends_with('\n') {
            self.stdout.push('\n');
        }
    }

    fn err(&mut self, text: &str) {
        self.stderr.push_str(text);
        self.stderr.push('\n');
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum CliError {
    NotImplemented(&'static str),
    Failed(i32, String),
}

impl CliError {
    pub fn code(&self) -> i32 {
        match self {
            CliError::NotImplemented(_) => ERR_NOT_IMPLEMENTED,
            CliError::Failed(code, _) => *code,
        }
    }
}

impl fmt::Display for CliError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CliError::NotImplemented(path) => write!(f, "not implemented yet: {path}"),
            CliError::Failed(_, message) => f.write_str(message),
        }
    }
}

impl std::error::Error for CliError {}

pub fn command_path(job: &Job) -> &'static str {
    match job {
        Job::PcbDrc(_) => "pcb drc",
        Job::PcbImport(_) => "pcb import",
        Job::PcbRender(_) => "pcb render",
        Job::PcbUpgrade(_) => "pcb upgrade",
        Job::ExportPcbDrill(_) => "pcb export drill",
        Job::ExportPcbDxf(_) => "pcb export dxf",
        Job::ExportPcbGerbers(_) => "pcb export gerbers",
        Job::ExportPcbHpgl(_) => "pcb export hpgl",
        Job::ExportPcbGencad(_) => "pcb export gencad",
        Job::ExportPcbIpc2581(_) => "pcb export ipc2581",
        Job::ExportPcbIpcd356(_) => "pcb export ipcd356",
        Job::ExportPcbOdb(_) => "pcb export odb",
        Job::ExportPcbPdf(_) => "pcb export pdf",
        Job::ExportPcbPos(_) => "pcb export pos",
        Job::ExportPcbPs(_) => "pcb export ps",
        Job::ExportPcbStats(_) => "pcb export stats",
        Job::ExportPcbSvg(_) => "pcb export svg",
        Job::ExportPcb3d(job) => match job.format {
            Export3dFormat::Pdf => "pcb export 3dpdf",
            Export3dFormat::Brep => "pcb export brep",
            Export3dFormat::Glb => "pcb export glb",
            Export3dFormat::Ply => "pcb export ply",
            Export3dFormat::Step => "pcb export step",
            Export3dFormat::Stl => "pcb export stl",
            Export3dFormat::Stpz => "pcb export stpz",
            Export3dFormat::U3d => "pcb export u3d",
            Export3dFormat::Vrml => "pcb export vrml",
            Export3dFormat::Xao => "pcb export xao",
            Export3dFormat::Unknown => "pcb export",
        },
        Job::SchErc(_) => "sch erc",
        Job::SchUpgrade(_) => "sch upgrade",
        Job::ExportSchBom(_) => "sch export bom",
        Job::ExportSchNetlist(_) => "sch export netlist",
        Job::ExportSchPythonBom(_) => "sch export python-bom",
        Job::ExportSchPlot(job) => match job.plot.plot_format {
            kelvin_engine::jobs::SchPlotFormat::Dxf => "sch export dxf",
            kelvin_engine::jobs::SchPlotFormat::Hpgl => "sch export hpgl",
            kelvin_engine::jobs::SchPlotFormat::Pdf => "sch export pdf",
            kelvin_engine::jobs::SchPlotFormat::Post => "sch export ps",
            kelvin_engine::jobs::SchPlotFormat::Svg => "sch export svg",
        },
        Job::FpExportSvg(_) => "fp export svg",
        Job::FpUpgrade(_) => "fp upgrade",
        Job::SymExportSvg(_) => "sym export svg",
        Job::SymUpgrade(_) => "sym upgrade",
        Job::JobsetRun(_) => "jobset run",
        Job::SpecialCopyFiles(_) | Job::SpecialExecute(_) | Job::Unknown(_) => "jobset run",
    }
}

pub fn run(job: &Job, out: &mut Outcome) -> Result<i32, CliError> {
    match job {
        Job::ExportSchNetlist(job) => sch_jobs::export_netlist(job, out),
        Job::ExportSchPythonBom(job) => sch_jobs::export_python_bom(job, out),
        Job::SchErc(job) => sch_jobs::erc(job, out),
        Job::ExportSchPlot(plot)
            if matches!(
                plot.plot.plot_format,
                kelvin_engine::jobs::SchPlotFormat::Svg | kelvin_engine::jobs::SchPlotFormat::Post | kelvin_engine::jobs::SchPlotFormat::Dxf
                    | kelvin_engine::jobs::SchPlotFormat::Pdf
            ) =>
        {
            use kelvin_engine::sch::plot::job::{SchPlotError, run_export};
            match run_export(plot) {
                Ok((plotted, errors)) => {
                    for path in plotted {
                        out.out(&format!("Plotted to '{path}'."));
                    }
                    out.out("Done.");
                    if errors.is_empty() { Ok(EXIT_OK) } else { Err(CliError::Failed(common::ERR_UNKNOWN, errors.join("\n"))) }
                }
                Err(SchPlotError::Load(_)) => Err(CliError::Failed(common::ERR_INVALID_INPUT_FILE, "Failed to load schematic".into())),
                Err(error) => Err(CliError::Failed(common::ERR_UNKNOWN, error.to_string())),
            }
        }
        Job::SymExportSvg(svg) => {
            use kelvin_engine::sch::plot::sym_export::{SymExportError, run_sym_export_svg};
            match run_sym_export_svg(svg) {
                Ok(_) => Ok(EXIT_OK),
                Err(error @ SymExportError::NoSymbol) => Err(CliError::Failed(common::ERR_ARGS, error.to_string())),
                Err(error @ SymExportError::Open { .. }) => Err(CliError::Failed(common::ERR_INVALID_INPUT_FILE, error.to_string())),
                Err(error) => Err(CliError::Failed(common::ERR_UNKNOWN, error.to_string())),
            }
        }
        _ => Err(CliError::NotImplemented(command_path(job))),
    }
}

pub fn tree() -> Command {
    let (drc, import, pcb_upgrade) = pcb::pcb_commands();
    let mut export = pcb::export_commands();
    export.extend(export3d::export_3d_commands());
    let pcb = Command::group(
        "pcb",
        "PCB",
        vec![
            drc,
            Command::group("export", "Export utilities (Gerbers, drill, position files, etc)", export),
            import,
            misc::render(),
            pcb_upgrade,
        ],
    );
    let (erc, sch_export, sch_upgrade) = sch::sch_commands();
    let sch = Command::group("sch", "Schematics", vec![erc, sch_export, sch_upgrade]);
    let (fp_export, fp_upgrade) = misc::fp_commands();
    let fp = Command::group("fp", "Footprint and Footprint Libraries", vec![fp_export, fp_upgrade]);
    let (sym_export, sym_upgrade) = misc::sym_commands();
    let sym = Command::group("sym", "Symbol and Symbol Libraries", vec![sym_export, sym_upgrade]);
    let jobset = Command::group("jobset", "Jobset", misc::jobset_commands());
    Command {
        name: PROGRAM_NAME,
        description: String::new(),
        arguments: vec![
            Arg::flag(&["-v", "--version"], "prints version information and exits"),
            Arg::flag(&["-h", "--help"], HELP_DESCRIPTION),
        ],
        subcommands: vec![jobset, fp, pcb, sch, sym, misc::version()],
        action: Action::Group,
    }
}

fn parser_path(chain: &[&Command], depth: usize) -> String {
    if depth == 0 { chain[0].name.to_string() } else { format!("{} {}", chain[depth - 1].name, chain[depth].name) }
}

fn looks_like_negative_vector_value(value: &str) -> bool {
    value.starts_with('-') && value.contains(',') && value[1..].chars().all(|c| c.is_ascii_digit() || matches!(c, '.' | ',' | '-' | '+'))
}

fn preprocess_args(argv: &[String]) -> Vec<String> {
    let mut result = Vec::with_capacity(argv.len());
    let mut index = 0;
    while index < argv.len() {
        let current = &argv[index];
        if matches!(current.as_str(), "--rotate" | "--pan" | "--pivot") && index + 1 < argv.len() {
            let next = &argv[index + 1];
            if looks_like_negative_vector_value(next) {
                result.push(format!("{current}='{next}'"));
                index += 2;
                continue;
            }
        }
        result.push(current.clone());
        index += 1;
    }
    result
}

fn is_used(command: &Command, parsed: &Parsed, name: &str) -> bool {
    command.arguments.iter().position(|a| a.names.contains(&name)).is_some_and(|index| parsed.states[index].used)
}

fn print_version(format: &str, out: &mut Outcome) {
    match format {
        "plain" => out.out(env!("CARGO_PKG_VERSION")),
        "commit" => out.out(option_env!("KELVIN_COMMIT_HASH").unwrap_or("unknown")),
        "about" => out.out(&format!(
            "Application: kelvin\nVersion: {}\nPort of: KiCad 10.0.8\nLicence: GPL-3.0-or-later",
            env!("CARGO_PKG_VERSION")
        )),
        _ => {
            out.err("Invalid format");
            out.code = ERR_ARGS;
            return;
        }
    }
    out.code = EXIT_OK;
}

fn perform(command: &Command, parsed: &Parsed, path: &str, out: &mut Outcome) -> Result<Job, Failure> {
    let mut args = Args::resolve(command, parsed, path)?;
    let Action::Job(build) = command.action else {
        unreachable!("only job commands are performed")
    };
    let result = build(&mut args);
    for line in &args.stdout {
        out.out(line);
    }
    for line in &args.stderr {
        out.err(line);
    }
    result
}

fn fail(failure: &Failure, out: &mut Outcome) {
    if let Some(message) = &failure.message {
        out.err(message);
    }
    out.code = failure.code;
}

fn parse_failure(root: &Command, argv: &[String], error: argparse::ParseError, out: &mut Outcome) {
    let requested_help = argv.iter().any(|arg| arg == "-h" || arg == "--help");
    if !requested_help {
        out.out(&error.message);
    }
    let mut command = root;
    let mut path = PROGRAM_NAME.to_string();
    for name in error.chain.iter().skip(1) {
        let parent = command.name;
        command = command.find(name).expect("a parse error names commands of the tree");
        path = format!("{parent} {}", command.name);
    }
    out.out(&command.help(&path));
    out.code = if requested_help { EXIT_OK } else { ERR_ARGS };
}

pub fn execute(argv: &[String]) -> Outcome {
    if argv.get(1).is_some_and(|group| group == "sch") && argv.get(2).is_some_and(|command| command == "sim") {
        return sim::run(&argv[3..]);
    }
    let (outcome, job) = execute_to_job(argv);
    match job {
        Some(job) => finish(outcome, &job),
        None => outcome,
    }
}

pub fn finish(mut out: Outcome, job: &Job) -> Outcome {
    if let Job::JobsetRun(jobset) = job {
        out.code = jobset_run::run(jobset, &mut out);
        return out;
    }
    let mut job = job.clone();
    if let Some(input) = kelvin_engine::jobs::project_files::input_file(&job).map(str::to_string) {
        kelvin_engine::jobs::project_files::open_project(&input);
        let project = std::path::absolute(&input).unwrap_or_else(|_| input.into());
        if let Some(base) = job.base_mut() {
            base.path_variables = kelvin_engine::jobs::project_path_variables(&project, &base.var_overrides);
        }
    }
    out.code = run_job(&job, &mut out);
    out
}

fn run_job(job: &Job, out: &mut Outcome) -> i32 {
    if let Some(result) = kelvin_engine::pcb::export::jobs::run(job)
        .or_else(|| kelvin_engine::pcb::plot::jobs::run(job))
        .or_else(|| kelvin_engine::pcb::drc::job::run(job))
        .or_else(|| kelvin_engine::import::common::pcbnew_jobs_handler::run(job))
        .or_else(|| kelvin_engine::import::common::eeschema_jobs_handler::run(job))
        .or_else(|| kelvin_engine::jobs::upgrade::run(job))
        .or_else(|| kelvin_engine::jobs::sch_bom::run(job))
        .or_else(|| pcb_render::run(job))
    {
        for (severity, message) in &result.reporter.messages {
            let target = if *severity == kelvin_engine::pcb::export::Severity::Error { &mut out.stderr } else { &mut out.stdout };
            target.push_str(message);
            if !message.ends_with('\n') {
                target.push('\n');
            }
        }
        return result.code;
    }
    match run(job, out) {
        Ok(code) => code,
        Err(error) => {
            out.err(&error.to_string());
            error.code()
        }
    }
}

pub fn execute_to_job(argv: &[String]) -> (Outcome, Option<Job>) {
    let root = tree();
    let mut out = Outcome::default();
    let processed = preprocess_args(argv);
    let result = match argparse::parse(&root, &processed) {
        Ok(result) => result,
        Err(error) => {
            parse_failure(&root, argv, error, &mut out);
            return (out, None);
        }
    };
    if is_used(&root, &result.parsed[0], "--help") {
        out.out(&root.help(PROGRAM_NAME));
        return (out, None);
    }
    if is_used(&root, &result.parsed[0], "--version") {
        print_version("plain", &mut out);
        return (out, None);
    }
    let depth = result.chain.len() - 1;
    if depth == 0 {
        out.out(&root.help(PROGRAM_NAME));
        out.code = ERR_ARGS;
        return (out, None);
    }
    let command = result.chain[depth];
    let parsed = &result.parsed[depth];
    let path = parser_path(&result.chain, depth);
    if is_used(command, parsed, "--help") {
        out.out(&command.help(&path));
        return (out, None);
    }
    match command.action {
        Action::Group => {
            out.out(&command.help(&path));
            (out, None)
        }
        Action::Version => {
            let format = command.arguments.iter().position(|a| a.key() == "--format").map(|i| &parsed.states[i]);
            print_version(format.and_then(|state| state.values.first()).map_or("plain", String::as_str), &mut out);
            (out, None)
        }
        Action::Job(_) => match perform(command, parsed, &path, &mut out) {
            Ok(job) => (out, Some(job)),
            Err(failure) => {
                fail(&failure, &mut out);
                (out, None)
            }
        },
    }
}

pub fn job_from_argv(argv: &[String]) -> Result<Job, Failure> {
    let (out, job) = execute_to_job(argv);
    job.ok_or_else(|| Failure { code: out.code, message: Some(format!("{}{}", out.stdout, out.stderr).trim_end().to_string()) })
}

pub fn shell_docs() -> Vec<kelvin_engine::ax::Doc> {
    fn walk(command: &Command, prefix: &mut Vec<&'static str>, docs: &mut Vec<kelvin_engine::ax::Doc>) {
        for sub in &command.subcommands {
            prefix.push(sub.name);
            if matches!(sub.action, Action::Job(_)) {
                let line = format!("kelvin {}", prefix.join(" "));
                docs.push(kelvin_engine::ax::Doc { about: format!("{}. A shell command: `{line} --help` lists its options.", sub.description.trim_end_matches('.')), name: line, via: "shell", args: Vec::new() });
            }
            walk(sub, prefix, docs);
            prefix.pop();
        }
    }
    let mut docs = Vec::new();
    walk(&tree(), &mut Vec::new(), &mut docs);
    docs
}

pub fn job_command_paths() -> Vec<Vec<&'static str>> {
    fn walk(command: &Command, prefix: &mut Vec<&'static str>, paths: &mut Vec<Vec<&'static str>>) {
        for sub in &command.subcommands {
            prefix.push(sub.name);
            if matches!(sub.action, Action::Job(_)) {
                paths.push(prefix.clone());
            }
            walk(sub, prefix, paths);
            prefix.pop();
        }
    }
    let mut paths = Vec::new();
    walk(&tree(), &mut Vec::new(), &mut paths);
    paths
}
