use std::path::PathBuf;

use kelvin_engine::fab::bundle::{build, Options};
use kelvin_engine::fab::house::House;

use crate::cli::Outcome;

const USAGE: &str = "usage: kelvin pcb fab BOARD --preset jlcpcb|pcbway|oshpark [-o DIR] [--no-refill] [--smd-only] [--no-drc]\n\
\n\
Writes the files a board house asks for: Gerbers and drill files (also zipped), BOM and placement CSV,\n\
a preflight sheet that renders every produced layer, and a report. The default DIR is fab/<preset> next to the board.\n\
Zones are refilled in memory before plotting and checking unless --no-refill is given.\n\
Each preflight row reads pass, info (a fact, not a check), warn or FAIL. DRC errors under the project's own\n\
rules and anything under the house's published limits are FAIL.\n\
Exit code 0: no row failed. Exit code 5: the files were written and at least one row failed.";

pub(crate) fn failure(code: i32, message: String) -> Outcome {
    Outcome { code, stderr: format!("{message}\n"), ..Outcome::default() }
}

fn options(args: &[String]) -> Result<Options, String> {
    let (mut board, mut preset, mut out) = (None, None, None);
    let (mut check_zones, mut smd_only, mut drc) = (true, false, true);
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        let mut value = || args.next().cloned().ok_or_else(|| format!("{arg} needs a value"));
        match arg.as_str() {
            "--preset" => preset = Some(value()?),
            "-o" | "--output" => out = Some(PathBuf::from(value()?)),
            "--no-refill" => check_zones = false,
            "--smd-only" => smd_only = true,
            "--no-drc" => drc = false,
            other if other.starts_with('-') || board.is_some() => return Err(format!("unknown argument {other}")),
            other => board = Some(PathBuf::from(other)),
        }
    }
    let board = board.ok_or("no board given")?;
    let preset = preset.ok_or("--preset is required")?;
    let house = House::from_id(&preset).ok_or_else(|| format!("unknown preset {preset}"))?;
    let out = out.unwrap_or_else(|| board.parent().unwrap_or_else(|| std::path::Path::new("")).join("fab").join(house.id()));
    Ok(Options { house, board, out, check_zones, smd_only, drc })
}

pub fn run(args: &[String]) -> Outcome {
    if args.iter().any(|arg| arg == "--help" || arg == "-h") {
        return Outcome { stdout: format!("{USAGE}\n"), ..Outcome::default() };
    }
    let options = match options(args) {
        Ok(options) => options,
        Err(message) => return failure(1, format!("{message}\n{USAGE}")),
    };
    if !options.board.is_file() {
        return failure(3, format!("{}: no such board", options.board.display()));
    }
    let bundle = match build(&options) {
        Ok(bundle) => bundle,
        Err(error) => return failure(1, error.to_string()),
    };
    let mut stdout = format!("{} ({} files)\n", bundle.zip.display(), bundle.zipped.len());
    for name in &bundle.zipped {
        stdout.push_str(&format!("  {name}\n"));
    }
    stdout.push_str(&format!("{} ({} lines)\n", bundle.bom.display(), bundle.assembly.bom_lines));
    stdout.push_str(&format!("{} ({} placements)\n", bundle.cpl.display(), bundle.assembly.placements));
    stdout.push_str(&format!("{}\n{}\n", bundle.preflight.display(), bundle.report.display()));
    for check in &bundle.checks {
        stdout.push_str(&format!("{}  {}: {}\n", check.level.word(), check.title, check.detail));
    }
    Outcome { code: if bundle.failures() > 0 { 5 } else { 0 }, stdout, ..Outcome::default() }
}

#[cfg(test)]
mod tests {
    use kelvin_engine::jobs::Job;
    use kelvin_engine::pcb::layer::{Lset, EDGE_CUTS, F_MASK, F_PASTE, F_SILKS};

    use super::*;
    use crate::cli::execute_to_job;

    #[test]
    fn each_preset_is_a_set_of_kicad_cli_options() {
        let directory = std::env::temp_dir().join(format!("kelvin-fab-preset-{}", std::process::id()));
        std::fs::create_dir_all(&directory).unwrap();
        let board = directory.join("preset.kicad_pcb");
        std::fs::write(&board, "(kicad_pcb)").unwrap();
        let output = directory.join("out");
        let argv = |args: Vec<String>| std::iter::once("kicad-cli".to_string()).chain(args).collect::<Vec<_>>();
        for house in House::ALL {
            let layers = house.layers(Lset::all_cu_mask(4).or(Lset::of(&[F_PASTE, F_SILKS, F_MASK, EDGE_CUTS])));
            for refill in [false, true] {
                let (outcome, job) = execute_to_job(&argv(house.gerber_cli_args(&board, &layers, &output, refill)));
                assert_eq!(job, Some(Job::ExportPcbGerbers(house.gerber_job(&board, &layers, &output, refill))), "{}: {}", house.id(), outcome.stderr);
            }
            let (outcome, job) = execute_to_job(&argv(house.drill_cli_args(&board, &output)));
            assert_eq!(job, Some(Job::ExportPcbDrill(house.drill_job(&board, &output))), "{}: {}", house.id(), outcome.stderr);
        }
        std::fs::remove_dir_all(&directory).unwrap();
    }
}
