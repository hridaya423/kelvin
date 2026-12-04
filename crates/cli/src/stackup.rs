use std::path::PathBuf;

use kelvin_engine::core::{Call, DocId, Engine};
use kelvin_engine::fab::stackup::{default_planes, widths, Line, Preset, PRESETS};
use serde_json::json;

use crate::cli::Outcome;
use crate::fab::failure;

const USAGE: &str = "usage: kelvin pcb stackup --list\n\
       kelvin pcb stackup [BOARD] --preset ID [--planes LAYER,LAYER] [--gap MM] [-o FILE.kicad_pcb]\n\
\n\
Lists the board house stackups, and for one of them the track widths for 50 ohm single and 90 and\n\
100 ohm differential lines on each signal layer, from KiCad's transmission line calculator at 1 GHz.\n\
With a BOARD the stackup is also written into the board's setup (in place, or to -o FILE).\n\
--planes names the reference planes; by default the two outer layers of a 2 layer board reference\n\
each other, and the second and next to last layers are planes otherwise. --gap is the space between\n\
the two tracks of a pair, 0.15 mm by default.";

const DEFAULT_GAP: i32 = 150_000;
const ASYMMETRIC: f64 = 0.2;

struct Options {
    board: Option<PathBuf>,
    output: Option<PathBuf>,
    preset: &'static Preset,
    planes: Vec<usize>,
    gap: i32,
}

fn planes(preset: &Preset, names: &str) -> Result<Vec<usize>, String> {
    names
        .split(',')
        .map(|name| (0..preset.copper.len()).find(|&index| preset.layer(index).name() == name.trim()).ok_or_else(|| format!("{} has no copper layer {name:?}", preset.id)))
        .collect()
}

fn options(args: &[String]) -> Result<Options, String> {
    let (mut board, mut output, mut preset, mut named, mut gap) = (None, None, None, None, DEFAULT_GAP);
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        let mut value = || args.next().ok_or_else(|| format!("{arg} needs a value"));
        match arg.as_str() {
            "--preset" => {
                let id = value()?;
                preset = Some(Preset::find(id).ok_or_else(|| format!("no stackup preset is named {id:?}, see --list"))?);
            }
            "--planes" => named = Some(value()?.clone()),
            "--gap" => {
                let text = value()?;
                let millimetres: f64 = text.parse().ok().filter(|gap| (0.01..=5.0).contains(gap)).ok_or_else(|| format!("--gap takes 0.01 to 5 mm, not {text:?}"))?;
                gap = (millimetres * 1e6).round() as i32;
            }
            "-o" | "--output" => output = Some(PathBuf::from(value()?)),
            other if other.starts_with('-') || board.is_some() => return Err(format!("unknown argument {other}")),
            other => board = Some(PathBuf::from(other)),
        }
    }
    let preset: &Preset = preset.ok_or("no preset given")?;
    let planes = match named {
        Some(names) => planes(preset, &names)?,
        None => default_planes(preset.copper.len()),
    };
    if output.is_some() && board.is_none() {
        return Err("-o needs a board".to_string());
    }
    Ok(Options { board, output, preset, planes, gap })
}

fn millimetres(iu: i32) -> String {
    format!("{:.4}", f64::from(iu) / 1e6)
}

fn width(found: Option<i32>) -> String {
    found.map_or_else(|| "not reachable".to_string(), |width| format!("{} mm", millimetres(width)))
}

fn listing() -> String {
    PRESETS.iter().map(|preset| format!("{:<15} {}\n", preset.id, preset.name)).collect()
}

fn table(preset: &Preset, planes: &[usize], gap: i32) -> String {
    let mut text = format!("{}\nsource: {}\n", preset.name, preset.source);
    if !preset.note.is_empty() {
        text.push_str(&format!("{}\n", preset.note));
    }
    text.push_str("\nstackup\n");
    for index in 0..preset.copper.len() {
        text.push_str(&format!("  {:<8} copper   {} mm\n", preset.layer(index).name(), millimetres(preset.copper[index])));
        if let Some(dielectric) = preset.between.get(index) {
            let kind = if dielectric.core { "core" } else { "prepreg" };
            text.push_str(&format!("           {kind:<8} {} mm  {}, Dk {}\n", millimetres(dielectric.thickness), dielectric.material, dielectric.epsilon_r));
        }
    }
    text.push_str(&format!("  board {} mm\n", millimetres(preset.thickness())));
    let named: Vec<String> = planes.iter().map(|&index| preset.layer(index).name()).collect();
    let references = if named.is_empty() { "each outer layer over the other".to_string() } else { format!("planes {}", named.join(", ")) };
    text.push_str(&format!("\nwidths ({references}; pair gap {} mm; 1 GHz; without solder mask)\n", millimetres(gap)));
    let mut asymmetric = false;
    let found = widths(preset, planes, gap);
    let unreferenced: Vec<usize> = (0..preset.copper.len()).filter(|index| !planes.contains(index) && found.iter().all(|layer| layer.index != *index)).collect();
    for layer in found {
        let name = preset.layer(layer.index).name();
        let line = match layer.line {
            Line::Microstrip { reference, height } => format!("microstrip over {}, {} mm", preset.layer(reference).name(), millimetres(height)),
            Line::Stripline { above, below, height_above, height_below } => {
                let difference = f64::from((height_above - height_below).abs()) / f64::from(height_above.max(height_below));
                let mark = if difference > ASYMMETRIC { " *" } else { "" };
                asymmetric |= difference > ASYMMETRIC;
                format!("stripline, {} {} mm and {} {} mm{mark}", preset.layer(above).name(), millimetres(height_above), preset.layer(below).name(), millimetres(height_below))
            }
        };
        text.push_str(&format!("  {name:<8} {line}, Dk {:.2}\n", layer.epsilon_r));
        text.push_str(&format!("             50 ohm single        {}\n", width(layer.single)));
        for pair in layer.differential {
            text.push_str(&format!("            {:>3} ohm differential  {}\n", pair.ohm, width(pair.width)));
        }
    }
    for index in unreferenced {
        text.push_str(&format!("  {:<8} no widths: an inner layer needs a plane above and below it\n", preset.layer(index).name()));
    }
    if asymmetric {
        text.push_str("  * off centre: the pair widths combine two centred solutions, as KiCad does for a single\n    stripline; confirm them with the house before ordering controlled impedance.\n");
    }
    text
}

pub fn run(args: &[String]) -> Outcome {
    if args.iter().any(|arg| arg == "--help" || arg == "-h") {
        return Outcome { stdout: format!("{USAGE}\n"), ..Outcome::default() };
    }
    if args == ["--list"] {
        return Outcome { stdout: listing(), ..Outcome::default() };
    }
    let options = match options(args) {
        Ok(options) => options,
        Err(message) => return failure(1, format!("{message}\n{USAGE}")),
    };
    let mut stdout = table(options.preset, &options.planes, options.gap);
    let Some(board) = &options.board else {
        return Outcome { stdout, ..Outcome::default() };
    };
    let mut engine = match Engine::open(board) {
        Ok(engine) => engine,
        Err(error) => return failure(3, format!("{}: {error}", board.display())),
    };
    let call = Call { command: "board_stackup.apply_preset".to_string(), args: json!({ "preset": options.preset.id }) };
    if let Err(error) = engine.apply_batch(&[call]) {
        return failure(1, error.error.to_string());
    }
    let output = options.output.as_ref().unwrap_or(board);
    if let Err(error) = std::fs::write(output, engine.design().render(DocId::Board)) {
        return failure(1, format!("{}: {error}", output.display()));
    }
    stdout.push_str(&format!("\nSaved {}\n", output.display()));
    Outcome { stdout, ..Outcome::default() }
}
