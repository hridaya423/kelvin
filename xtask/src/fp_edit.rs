use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::time::Instant;
use std::{env, fs};

use kelvin_engine::core::{Call, Engine};
use serde_json::{Value, json};

use crate::core::{Rng, hash};
use crate::pcb::run_with_timeout;

const LIBRARIES: [&str; 10] = [
    "Resistor_SMD",
    "Package_SO",
    "Package_DFN_QFN",
    "Connector_PinHeader_2.54mm",
    "Capacitor_THT",
    "Package_BGA",
    "MountingHole",
    "TestPoint",
    "Diode_SMD",
    "Package_TO_SOT_THT",
];

fn stock_root() -> PathBuf {
    let cli = PathBuf::from(env::var("KICAD_CLI").expect("KICAD_CLI is set in .cargo/config.toml"));
    cli.parent().and_then(Path::parent).expect("kicad-cli sits in KiCad's bin directory").join("share/kicad/footprints")
}

/// KiCad opens its output in text mode, so the Windows build writes CRLF.
fn read(path: &Path) -> Result<String, String> {
    let bytes = fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(String::from_utf8_lossy(&bytes).replace("\r\n", "\n"))
}

/// Every `stride`-th footprint of each library, in name order.
fn sample(stride: usize) -> Vec<PathBuf> {
    let mut chosen = Vec::new();
    for library in LIBRARIES {
        let Ok(entries) = fs::read_dir(stock_root().join(format!("{library}.pretty"))) else { continue };
        let mut files: Vec<PathBuf> = entries.flatten().map(|entry| entry.path()).filter(|path| path.extension().is_some_and(|e| e == "kicad_mod")).collect();
        files.sort();
        chosen.extend(files.into_iter().step_by(stride.max(1)));
    }
    chosen
}

fn call(command: &str, args: Value) -> Call {
    Call { command: command.to_string(), args }
}

/// A random edit of the open footprint `document` by one of the slice 1 commands.
fn random_call(engine: &Engine, document: &str, rng: &mut Rng) -> Option<Call> {
    let design = engine.design();
    let footprint = design.footprint(design.document(document).ok()?);
    let pads: Vec<String> = footprint.pads.iter().map(|pad| pad.uuid.to_string()).collect();
    let mut children = pads.clone();
    children.extend(footprint.drawings.iter().map(|drawing| drawing.uuid().to_string()));
    children.extend(footprint.fields.iter().map(|field| field.text.uuid.to_string()));
    let offset = |rng: &mut Rng| (rng.below(41) as i64 - 20) * 100_000;
    let some = |rng: &mut Rng, ids: &[String]| -> Vec<String> {
        let mut picked: Vec<String> = (0..1 + rng.below(ids.len().min(3))).map(|_| ids[rng.below(ids.len())].clone()).collect();
        picked.sort();
        picked.dedup();
        picked
    };
    let direction = |rng: &mut Rng| ["left_right", "top_bottom"][rng.below(2)];
    let with_center = |rng: &mut Rng, mut args: Value| {
        if args["ids"].as_array().is_some_and(|ids| ids.len() > 1) {
            args["center"] = json!([offset(rng), offset(rng)]);
        }
        args
    };
    let kind = rng.below(10);
    if (kind > 0 && children.is_empty()) || ((kind == 1 || kind >= 7) && pads.is_empty()) {
        return None;
    }
    Some(match kind {
        0 => call("footprint.place_pad", json!({ "document": document, "at": [offset(rng), offset(rng)] })),
        1 => {
            let prefix = ["", "A"][rng.below(2)];
            call("footprint.renumber_pads", json!({ "ids": some(rng, &pads), "start": 1 + rng.below(3), "prefix": prefix }))
        }
        2 => call("footprint_item.move", json!({ "ids": some(rng, &children), "dx": offset(rng), "dy": offset(rng) })),
        3 => {
            let angle = [90.0, -90.0, 45.0, 30.0][rng.below(4)];
            let args = json!({ "ids": some(rng, &children), "angle": angle });
            call("footprint_item.rotate", with_center(rng, args))
        }
        4 => {
            let args = json!({ "ids": some(rng, &children), "direction": direction(rng) });
            call("footprint_item.flip", with_center(rng, args))
        }
        5 => {
            let args = json!({ "ids": some(rng, &children), "flip": direction(rng) });
            call("footprint_item.mirror", with_center(rng, args))
        }
        6 => call("footprint_item.duplicate", json!({ "ids": some(rng, &children), "dx": offset(rng), "increment": rng.below(2) == 1 })),
        7 => call("footprint_item.delete", json!({ "ids": some(rng, &pads) })),
        8 => call("footprint.push_pad_settings", json!({ "id": pads[rng.below(pads.len())], "same_shape": rng.below(2) == 1 })),
        _ => call("footprint.copy_pad_settings", json!({ "id": pads[rng.below(pads.len())] })),
    })
}

#[derive(Default)]
struct Tally {
    footprints: usize,
    calls: usize,
    refused: BTreeMap<String, usize>,
    unchanged: usize,
    equal: usize,
    /// KiCad's re-save equals what the port's own reader and writer make of the saved file: a load normalizes what an
    /// edit left, such as a text angle of -180 after two flips (`PCB_TEXT::Rotate` in the parser calls
    /// `Normalize180`; `Flip` and the writer keep the angle). Each case is listed with its first line, to be checked
    /// against KiCad's command: one that normalizes would hide a port difference here.
    reloaded: Vec<String>,
    different: Vec<String>,
    errors: Vec<String>,
}

/// Opens `source` in a fresh project under `dir`, runs a random sequence of edits, saves, and has KiCad re-save the
/// library: the two files must be equal.
fn check(source: &Path, dir: &Path, rng: &mut Rng, tally: &mut Tally) -> Result<(), String> {
    let name = source.file_stem().and_then(|stem| stem.to_str()).ok_or("a footprint file name")?.to_string();
    let _ = fs::remove_dir_all(dir);
    let library = dir.join("test.pretty");
    fs::create_dir_all(&library).map_err(|e| e.to_string())?;
    let text = fs::read(source).map_err(|e| e.to_string())?;
    fs::write(library.join(format!("{name}.kicad_mod")), text).map_err(|e| e.to_string())?;
    fs::write(dir.join("p.kicad_pro"), "{}").map_err(|e| e.to_string())?;
    let table = "(fp_lib_table (version 7) (lib (name \"Test\") (type \"KiCad\") (uri \"${KIPRJMOD}/test.pretty\") (options \"\") (descr \"\")))";
    fs::write(dir.join("fp-lib-table"), table).map_err(|e| e.to_string())?;
    let mut engine = Engine::open(&dir.join("p.kicad_pro")).map_err(|e| e.to_string())?;
    let document = format!("Test:{name}");
    engine.apply_batch(&[call("footprint.edit", json!({ "footprint": document }))]).map_err(|e| format!("does not open: {e:?}"))?;
    let mut calls = Vec::new();
    for _ in 0..1 + rng.below(6) {
        let Some(next) = random_call(&engine, &document, rng) else { continue };
        tally.calls += 1;
        let pasted = next.command == "footprint.copy_pad_settings";
        let mut batch = vec![next.clone()];
        if pasted {
            let design = engine.design();
            let footprint = design.footprint(design.document(&document).map_err(|e| e.to_string())?);
            let targets: Vec<String> = footprint.pads.iter().map(|pad| pad.uuid.to_string()).take(2).collect();
            batch.push(call("footprint.apply_pad_settings", json!({ "ids": targets })));
        }
        match engine.apply_batch(&batch) {
            Ok(_) => calls.extend(batch.iter().map(|call| format!("{} {}", call.command, call.args))),
            Err(error) => *tally.refused.entry(format!("{}: {}", next.command, error.error)).or_default() += 1,
        }
    }
    let written = engine.save().map_err(|e| format!("does not save: {e}"))?;
    if written.is_empty() {
        tally.unchanged += 1;
        return Ok(());
    }
    let saved = library.join(format!("{name}.kicad_mod"));
    let ours = read(&saved)?;
    let out = dir.join("kicad.pretty");
    let mut command = Command::new(env::var("KICAD_CLI").expect("KICAD_CLI is set in .cargo/config.toml"));
    command.args(["fp", "upgrade", "--force", "-o"]).arg(&out).arg(&library);
    run_with_timeout(command).map_err(|e| format!("kicad-cli fp upgrade: {e}"))?;
    let theirs = read(&out.join(format!("{name}.kicad_mod")))?;
    if ours == theirs {
        tally.equal += 1;
        return Ok(());
    }
    let line = ours.lines().zip(theirs.lines()).position(|(a, b)| a != b).map_or(0, |line| line + 1);
    let shown = |text: &str| text.lines().nth(line.saturating_sub(1)).unwrap_or_default().trim().to_string();
    let difference = format!("{name}: line {line}: ours {:?}, KiCad {:?}; calls {calls:?}", shown(&ours), shown(&theirs));
    if kelvin_engine::pcb::parse_footprint(&ours).is_ok_and(|footprint| kelvin_engine::pcb::write_footprint(&footprint) == theirs) {
        tally.reloaded.push(difference);
    } else {
        tally.different.push(difference);
    }
    Ok(())
}

/// The footprint-editor gate: random edits of stock footprints by the slice 1 commands, saved, against
/// `kicad-cli fp upgrade --force` of the saved library. Arguments: the seed and the stride through each library.
pub fn oracle(args: &[&str]) -> ExitCode {
    let numbers: Vec<u64> = args.iter().map(|arg| arg.parse().expect("seed and stride are numbers")).collect();
    let seed = numbers.first().copied().unwrap_or(1);
    let stride = numbers.get(1).map_or(10, |&stride| stride as usize);
    let work = PathBuf::from(env::var("KELVIN_ORACLE").expect("KELVIN_ORACLE is set in .cargo/config.toml")).join("fp-edit");
    let mut tally = Tally::default();
    let started = Instant::now();
    for (index, source) in sample(stride).iter().enumerate() {
        let shown = source.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
        let mut rng = Rng::new(seed ^ hash(&shown));
        tally.footprints += 1;
        if let Err(error) = check(source, &work.join(format!("{index:04}")), &mut rng, &mut tally) {
            tally.errors.push(format!("{shown}: {error}"));
        }
    }
    for line in &tally.reloaded {
        println!("RELOADED {line}");
    }
    for line in tally.different.iter().chain(&tally.errors) {
        println!("{line}");
    }
    for (reason, count) in &tally.refused {
        println!("refused {count}: {reason}");
    }
    println!(
        "fp-edit-oracle: footprints {}, calls {} ({} refused), equal {}, equal after a reload {}, unchanged {}, different {}, errors {}; {:.1} s",
        tally.footprints,
        tally.calls,
        tally.refused.values().sum::<usize>(),
        tally.equal,
        tally.reloaded.len(),
        tally.unchanged,
        tally.different.len(),
        tally.errors.len(),
        started.elapsed().as_secs_f64()
    );
    if tally.different.is_empty() && tally.errors.is_empty() { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}
