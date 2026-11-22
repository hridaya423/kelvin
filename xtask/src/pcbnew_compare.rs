use std::path::PathBuf;
use std::process::{Command, ExitCode};
use std::{env, fs};

use crate::cli_jobs::kelvin_binary;
use crate::kicad_cli;
use crate::kipy::{kipy_python, work_root};
use crate::sch::ref_root;

const SCRIPT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/fixtures/pcbnew/compare.py");
const BOARDS: &[&str] = &[
    "demos/interf_u/interf_u.kicad_pcb",
    "demos/pic_programmer/pic_programmer.kicad_pcb",
    "demos/stickhub/StickHub.kicad_pcb",
    "demos/openair-max/One-Air-Max.kicad_pcb",
];

struct Options {
    cache: Option<PathBuf>,
    calls: Option<&'static str>,
    boards: Vec<PathBuf>,
}

fn options(arguments: &[&str]) -> Result<Options, String> {
    let mut parsed = Options { cache: None, calls: None, boards: Vec::new() };
    let mut remaining = arguments.iter();
    while let Some(argument) = remaining.next() {
        match *argument {
            "--cache" => parsed.cache = Some(PathBuf::from(remaining.next().ok_or("--cache needs a folder")?)),
            "--plugins" => parsed.calls = Some("plugin_calls.py"),
            board => parsed.boards.push(PathBuf::from(board)),
        }
    }
    if parsed.boards.is_empty() {
        parsed.boards = BOARDS.iter().map(|board| ref_root().join(board)).collect();
    }
    Ok(parsed)
}

pub fn gate(arguments: &[&str]) -> ExitCode {
    let work = work_root().join(format!("pcbnew-compare-{}", std::process::id()));
    let result = (|| {
        let options = options(arguments)?;
        fs::create_dir_all(&work).map_err(|error| error.to_string())?;
        let kelvin = kelvin_binary()?;
        let interpreter = kipy_python(&work)?;
        let (oracle, environment) = kicad_cli::python();
        let mut command = Command::new(&interpreter);
        command.arg("-I").arg(SCRIPT);
        if let Some(calls) = options.calls {
            command.arg("--calls").arg(calls);
        }
        command.arg(&kelvin).arg(&oracle).args(&options.boards).envs(environment).env("TMP", &work).env("TEMP", &work);
        match &options.cache {
            Some(folder) => command.env("KELVIN_PCBNEW_ORACLE_CACHE", folder),
            None => command.env_remove("KELVIN_PCBNEW_ORACLE_CACHE"),
        };
        if let Some(path) = env::var_os("PATH") {
            command.env("PATH", path);
        }
        let status = command.status().map_err(|error| format!("{}: {error}", interpreter.display()))?;
        Ok::<bool, String>(status.success())
    })();
    let _ = fs::remove_dir_all(&work);
    match result {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(message) => {
            eprintln!("pcbnew-compare: {message}");
            ExitCode::FAILURE
        }
    }
}
