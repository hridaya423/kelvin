// The schematic gate of the EasyEDA plugins. `kicad-cli` imports no EasyEDA schematic, so each import is checked by
// Kelvin's re-save, by the item counts of its source, and by a `kicad-cli sch upgrade` re-save. The board importers
// use the shared gate, `cargo xtask import-compare`.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::time::Duration;

const CORPUS_DIRS: &[&str] = &["kicad/qa/data/pcbnew/plugins/easyeda", "kicad/qa/data/pcbnew/plugins/easyedapro"];

fn ref_root() -> PathBuf {
    PathBuf::from(env::var("KELVIN_REF").expect("KELVIN_REF is set in .cargo/config.toml"))
}

fn work_root() -> PathBuf {
    PathBuf::from(env::var("KELVIN_ORACLE").expect("KELVIN_ORACLE is set in .cargo/config.toml")).join("import-easyeda")
}

fn kicad_cli() -> String {
    env::var("KICAD_CLI").expect("KICAD_CLI is set in .cargo/config.toml")
}

/// The files of the corpus that a board importer may read.
fn corpus() -> Vec<PathBuf> {
    let mut files = Vec::new();
    for dir in CORPUS_DIRS {
        let Ok(entries) = fs::read_dir(ref_root().join(dir)) else { continue };
        for entry in entries.flatten() {
            let path = entry.path();
            let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
            if path.is_file() && matches!(ext.as_str(), "json" | "zip" | "epro" | "efoo") {
                files.push(path);
            }
        }
    }
    files.sort();
    files
}

fn key(path: &Path) -> String {
    let parent = path.parent().and_then(|p| p.file_name()).and_then(|n| n.to_str()).unwrap_or("");
    let stem = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
    format!("{parent}/{stem}")
}

fn safe_name(key: &str) -> String {
    key.chars().map(|c| if c.is_ascii_alphanumeric() || c == '.' || c == '-' { c } else { '_' }).collect()
}

pub fn run(args: &[&str]) -> ExitCode {
    match args {
        ["sch", rest @ ..] => sch_compare(rest.first().copied()),
        _ => {
            eprintln!("usage: cargo xtask import-easyeda sch [filter]");
            ExitCode::FAILURE
        }
    }
}

/// The item counts that the source shapes give: symbols, labels, wires, junctions, no-connects, texts, rectangles.
type ItemCounts = [usize; 7];

fn source_counts(file: &Path) -> Result<ItemCounts, String> {
    use kelvin_engine::import::easyeda::{sch, structs};
    let bytes = fs::read(file).map_err(|error| error.to_string())?;
    let found = sch::find_sch_file_in_stream(&file.to_string_lossy(), &bytes).map_err(|error| error.0)?;
    let found = found.ok_or("no schematic")?;
    let mut counts = [0; 7];
    for sub in structs::document_schematics(&found.json).map_err(|error| error.0)?.unwrap_or_default() {
        let data = structs::Document::from_json(sub.data_str.as_ref().unwrap_or(&serde_json::Value::Null)).map_err(|error| error.0)?;
        for shape in &data.shape {
            let first = shape.split("#@$").next().unwrap_or("");
            let fields: Vec<&str> = first.split('~').collect();
            match fields[0] {
                "LIB" => counts[0] += 1,
                "F" if fields.get(1) == Some(&"part_netLabel_netPort") => counts[1] += 1,
                "F" => counts[0] += 1,
                "N" => counts[1] += 1,
                "W" => {
                    let numbers: Vec<&str> = fields.get(1).map_or(Vec::new(), |points| points.split(' ').collect());
                    let mut points: Vec<(&str, &str)> = numbers.chunks_exact(2).map(|pair| (pair[0], pair[1])).collect();
                    points.dedup();
                    counts[2] += points.len().saturating_sub(1);
                }
                "J" => counts[3] += 1,
                "O" => counts[4] += 1,
                "T" => counts[5] += 1,
                "R" => counts[6] += 1,
                _ => {}
            }
        }
    }
    Ok(counts)
}

fn screen_counts(screen: &kelvin_engine::sch::Screen) -> ItemCounts {
    use kelvin_engine::sch::screen::SchItem;
    let mut counts = [0; 7];
    for item in &screen.items {
        let slot = match item {
            SchItem::Symbol(_) => 0,
            SchItem::Label(_) => 1,
            SchItem::Line(_) => 2,
            SchItem::Junction(_) => 3,
            SchItem::NoConnect(_) => 4,
            SchItem::Text(_) => 5,
            SchItem::Shape(_) => 6,
            _ => continue,
        };
        counts[slot] += 1;
    }
    counts
}

/// The first line where two texts differ, with its number.
pub(crate) fn first_line_difference(ours: &str, theirs: &str) -> Option<(usize, String, String)> {
    let (a, b): (Vec<&str>, Vec<&str>) = (ours.lines().collect(), theirs.lines().collect());
    (0..a.len().max(b.len()))
        .find(|&i| a.get(i) != b.get(i))
        .map(|i| (i + 1, a.get(i).unwrap_or(&"<end>").to_string(), b.get(i).unwrap_or(&"<end>").to_string()))
}

/// The schematic gate. `kicad-cli` imports no EasyEDA schematic, so each import that KiCad's `CanReadSchematicFile`
/// accepts is checked three ways: its saved text reads back and saves byte-identical in Kelvin; its item counts equal
/// the counts of the source shapes; and `kicad-cli sch upgrade --force` on a private copy re-saves it byte-identical.
/// That re-save never writes the top-level `(embedded_fonts ...)`: the sheet it saves is not the schematic's first
/// top-level sheet (`sch_io_kicad_sexpr.cpp:537`), so the line is removed from Kelvin's text first.
fn sch_compare(filter: Option<&str>) -> ExitCode {
    use kelvin_engine::import::easyeda::sch;
    let out_dir = work_root().join("sch");
    let (mut passed, mut refused, mut failed) = (0, 0, 0);
    for file in corpus() {
        let key = key(&file);
        if filter.is_some_and(|f| !key.contains(f)) {
            continue;
        }
        if !sch::can_read_schematic_file(&file) {
            refused += 1;
            println!("{key}: not a schematic");
            continue;
        }
        let screen = match sch::load_schematic_file(&file) {
            Ok(screen) => screen,
            Err(error) => {
                failed += 1;
                println!("{key}: FAIL: the import fails: {}", error.0);
                continue;
            }
        };
        let text = kelvin_engine::sch::write_schematic(&screen);
        let mut problems = Vec::new();
        match kelvin_engine::sch::parse_schematic(&text) {
            Ok(reread) => {
                if let Some((line, a, b)) = first_line_difference(&text, &kelvin_engine::sch::write_schematic(&reread)) {
                    problems.push(format!("Kelvin's re-save differs at line {line}: {a:?} / {b:?}"));
                }
            }
            Err(error) => problems.push(format!("Kelvin cannot read its output: {error}")),
        }
        let (ours, source) = (screen_counts(&screen), source_counts(&file));
        match &source {
            Ok(source) if *source == ours => {}
            Ok(source) => problems.push(format!("item counts {ours:?}, source {source:?}")),
            Err(error) => problems.push(format!("source counts: {error}")),
        }
        let private = out_dir.join(safe_name(&key));
        fs::create_dir_all(&private).expect("create a private directory");
        let ours_path = private.join("import.kicad_sch");
        let resave_path = private.join("resave.kicad_sch");
        fs::write(&ours_path, &text).expect("write our schematic");
        fs::write(&resave_path, &text).expect("write the copy for KiCad");
        let written = fs::metadata(&resave_path).and_then(|meta| meta.modified()).ok();
        let log = private.join("resave.log");
        let mut command = Command::new(kicad_cli());
        command.args(["sch", "upgrade", "--force"]).arg(&resave_path);
        command.stdout(Stdio::from(fs::File::create(&log).expect("create the log"))).stderr(Stdio::null());
        if !crate::run_with_timeout(&mut command, Duration::from_secs(600)) {
            problems.push("kicad-cli timed out".into());
        } else if fs::metadata(&resave_path).and_then(|meta| meta.modified()).ok() == written {
            let output = fs::read_to_string(&log).unwrap_or_default();
            problems.push(format!("KiCad did not re-save the file: {}", output.trim()));
        } else {
            let resaved = fs::read_to_string(&resave_path).unwrap_or_default();
            let expected: String =
                text.lines().filter(|line| *line != "\t(embedded_fonts no)").map(|line| format!("{line}\n")).collect();
            if let Some((line, a, b)) = first_line_difference(&expected, &resaved) {
                problems.push(format!("KiCad's re-save differs at line {line}: ours {a:?}, KiCad {b:?}"));
            }
        }
        if problems.is_empty() {
            passed += 1;
            println!("{key}: pass; items {ours:?}");
        } else {
            failed += 1;
            println!("{key}: FAIL");
            for problem in problems {
                println!("  {problem}");
            }
        }
    }
    println!("import-easyeda sch: {passed} pass, {refused} not a schematic, {failed} failed");
    if failed == 0 { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}
