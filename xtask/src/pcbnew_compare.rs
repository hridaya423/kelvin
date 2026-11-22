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

pub fn gate(boards: &[&str]) -> ExitCode {
    let work = work_root().join(format!("pcbnew-compare-{}", std::process::id()));
    let result = (|| {
        fs::create_dir_all(&work).map_err(|error| error.to_string())?;
        let kelvin = kelvin_binary()?;
        let interpreter = kipy_python(&work)?;
        let (oracle, environment) = kicad_cli::python();
        let sources: Vec<PathBuf> = if boards.is_empty() { BOARDS.iter().map(|board| ref_root().join(board)).collect() } else { boards.iter().map(PathBuf::from).collect() };
        let mut command = Command::new(&interpreter);
        command.arg("-I").arg(SCRIPT).arg(&kelvin).arg(&oracle).args(&sources).envs(environment).env("TMP", &work).env("TEMP", &work);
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
