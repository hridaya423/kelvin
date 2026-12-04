use std::path::{Path, PathBuf};
use std::time::Instant;

use kelvin_engine::pcb::export::{Reporter, Severity};
use kelvin_engine::pcb::plot::jobs::get_board;
use kelvin_engine::project::Project;
use kelvin_render::export::{self, Input, Options, Summary};

use crate::cli::Outcome;

const GLB_USAGE: &str = "usage: kelvin pcb export glb --studio [-o FILE] [-f] [--no-components] [--no-synth] [--no-paste] [--include-dnp] [--px-per-mm N] BOARD";
const LISTED_MISSING: usize = 20;

fn failure(message: String) -> Outcome {
    Outcome { code: 1, stderr: format!("{message}\n"), ..Outcome::default() }
}

struct Request {
    board: PathBuf,
    output: PathBuf,
    options: Options,
}

fn parse(args: &[String], extension: &str, usage: &str) -> Result<Request, String> {
    let (mut board, mut output, mut force, mut options) = (None, None, false, Options::default());
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        match arg.as_str() {
            "--studio" => {}
            "-h" | "--help" => return Err(usage.into()),
            "-o" | "--output" => output = Some(PathBuf::from(rest.next().ok_or(usage)?)),
            "-f" | "--force" => force = true,
            "--no-components" => options.components = false,
            "--no-synth" => options.synthesize = false,
            "--no-paste" => options.paste = false,
            "--include-dnp" => options.include_dnp = true,
            "--px-per-mm" => {
                let value: f64 = rest.next().and_then(|text| text.parse().ok()).ok_or(usage)?;
                if !(1.0..=400.0).contains(&value) {
                    return Err("--px-per-mm takes a number from 1 to 400".into());
                }
                options.pixels_per_mm = value;
            }
            flag if flag.starts_with('-') => return Err(format!("unknown argument {flag}\n{usage}")),
            path if board.is_none() => board = Some(PathBuf::from(path)),
            _ => return Err(format!("only one board can be exported\n{usage}")),
        }
    }
    let board = board.ok_or(usage)?;
    let output = output.unwrap_or_else(|| PathBuf::from(board.file_name().unwrap_or_default()).with_extension(extension));
    if output.exists() && !force {
        return Err(format!("{} exists already; add --force to replace it", output.display()));
    }
    Ok(Request { board, output, options })
}

fn describe(output: &Path, summary: &Summary, seconds: f64) -> String {
    let [width, height, thickness] = summary.size_mm;
    let mut text = format!(
        "Wrote {}\n  file       {:.2} MB, {} triangles, {} nodes, {} meshes, {} materials\n  board      {width:.2} x {height:.2} x {thickness:.2} mm, textures {} x {}\n  parts      {} placed: {} models, {} synthesized\n  time       {seconds:.2} s\n",
        output.display(),
        summary.bytes as f64 / 1e6,
        summary.triangles,
        summary.nodes,
        summary.meshes,
        summary.materials,
        summary.texture[0],
        summary.texture[1],
        summary.parts,
        summary.models,
        summary.synthesized,
    );
    if !summary.missing.is_empty() {
        text.push_str(&format!("  no body    {} footprints name a model that was not found\n", summary.missing.len()));
        for line in summary.missing.iter().take(LISTED_MISSING) {
            text.push_str(&format!("             {line}\n"));
        }
        if summary.missing.len() > LISTED_MISSING {
            text.push_str(&format!("             and {} more\n", summary.missing.len() - LISTED_MISSING));
        }
    }
    text
}

pub fn run_glb(args: &[String]) -> Outcome {
    let request = match parse(args, "glb", GLB_USAGE) {
        Ok(request) => request,
        Err(message) => return failure(message),
    };
    let started = Instant::now();
    let mut reporter = Reporter::default();
    let path = request.board.to_string_lossy().into_owned();
    let Some(loaded) = get_board(&path, &mut reporter) else { return failure(format!("cannot read {path}")) };
    let project = Project::open(&loaded.file.path.with_extension("kicad_pro")).ok();
    let directory = loaded.file.path.parent().unwrap_or(Path::new("."));
    let name = loaded.file.name();
    let input = Input { board: &loaded.board, project: project.as_ref(), directory, name: &name };
    let (bytes, summary) = match export::glb(&input, &request.options, &mut reporter) {
        Ok(written) => written,
        Err(error) => return failure(format!("{path}: {error}")),
    };
    if let Err(error) = std::fs::write(&request.output, bytes) {
        return failure(format!("cannot write {}: {error}", request.output.display()));
    }
    let warnings: String = reporter.messages.iter().filter(|(severity, _)| matches!(severity, Severity::Warning | Severity::Error)).map(|(_, message)| format!("{message}\n")).collect();
    Outcome { stdout: describe(&request.output, &summary, started.elapsed().as_secs_f64()), stderr: warnings, ..Outcome::default() }
}
