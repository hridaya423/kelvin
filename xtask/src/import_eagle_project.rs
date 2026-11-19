// The project gate of the Eagle import (`project.import`). `kicad-cli` imports no Eagle project, so the gate checks that
// the project is consistent in itself and with the parts that KiCad does import. The schematic pages and the symbol
// library re-save byte-identical through `kicad-cli`. The board equals the board of `kicad-cli pcb import` once the
// uuids masked and the library nickname of the footprints removed, as `import-compare` does: KiCad's own import output is not a fixed point of its
// reload (it re-sorts the tracks, and an item on a layer that the source does not map is saved on `UNDEFINED`, which
// `kicad-cli` refuses to read), so the board cannot be compared with its re-save. Every footprint of the board and
// every footprint assignment of a schematic that comes with a board resolve through the project's table to a file of
// the cache library, and Kelvin opens the project. A board without items on `UNDEFINED` is then run through
// `kicad-cli pcb drc --schematic-parity`, which reports the footprint link and library issues.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::time::Duration;

use serde_json::{json, Value};

use kelvin_engine::core::project::project_op;
use kelvin_engine::core::Engine;
use kelvin_engine::import::common::string_utils::replace_illegal_file_name_chars;
use kelvin_engine::pcb::{parse_footprint, write_footprint};
use kelvin_engine::project::library_table::{LibraryTable, LibraryTableType};
use kelvin_engine::sch::field::FieldId;
use kelvin_engine::sch::parse_schematic;
use kelvin_engine::sch::screen::SchItem;

use crate::import_compare::{canonical_children, multiset_difference, shorten};
use crate::import_eagle::{kicad_cli, kicad_resave, ref_root, safe_name, work_root, CORPUS_DIRS};

/// One project of the corpus: the Eagle files that share a name. The schematic leads when both exist.
fn corpus() -> Vec<PathBuf> {
    let mut inputs: BTreeMap<PathBuf, PathBuf> = BTreeMap::new();
    let mut dirs: Vec<PathBuf> = CORPUS_DIRS.iter().map(|dir| ref_root().join(dir)).collect();
    while let Some(dir) = dirs.pop() {
        let Ok(entries) = fs::read_dir(&dir) else { continue };
        for path in entries.flatten().map(|entry| entry.path()) {
            let extension = path.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase);
            match extension.as_deref() {
                _ if path.is_dir() => dirs.push(path),
                Some("sch") => {
                    inputs.insert(path.with_extension(""), path);
                }
                Some("brd") => {
                    inputs.entry(path.with_extension("")).or_insert(path);
                }
                _ => {}
            }
        }
    }
    inputs.into_values().collect()
}

fn read_text(path: &Path) -> String {
    fs::read_to_string(path).unwrap_or_default()
}

const UNDEFINED_LAYER_ITEM: &str = "(layer \"UNDEFINED\")";

/// The footprint files of a cache folder that Kelvin reads back and writes byte-identical, and the number that
/// `kicad-cli fp upgrade --force` changes. Both reload an imported footprint with normalizations (a closed polygon loses
/// its last point), so the counts are information, not a check. A file with an item on `UNDEFINED` is not read back:
/// KiCad's reader refuses it too.
fn fp_check(library: &Path, private: &Path) -> (usize, usize, Vec<String>) {
    let copy = private.join(library.file_name().expect("a library folder has a name"));
    let _ = fs::remove_dir_all(&copy);
    fs::create_dir_all(&copy).expect("create a private directory");
    let files: Vec<PathBuf> = fs::read_dir(library).into_iter().flatten().flatten().map(|entry| entry.path()).collect();
    for file in &files {
        fs::copy(file, copy.join(file.file_name().expect("a file has a name"))).expect("copy a footprint");
    }
    let mut problems = Vec::new();
    let mut command = Command::new(kicad_cli());
    command.args(["fp", "upgrade", "--force"]).arg(&copy).stdout(Stdio::null()).stderr(Stdio::null());
    if !crate::run_with_timeout(&mut command, Duration::from_secs(600)) {
        problems.push("kicad-cli fp upgrade timed out".to_string());
    }
    let (mut read_back, mut normalized) = (0, 0);
    for file in &files {
        let name = file.file_name().expect("a file has a name").to_string_lossy().into_owned();
        let text = read_text(file);
        if text.contains(UNDEFINED_LAYER_ITEM) {
            continue;
        }
        match parse_footprint(&text) {
            Ok(footprint) => read_back += usize::from(write_footprint(&footprint) == text),
            Err(error) => problems.push(format!("Kelvin cannot read {name}: {error}")),
        }
        if read_text(&copy.join(&name)) != text {
            normalized += 1;
        }
    }
    (read_back, normalized, problems)
}

/// `kicad-cli pcb import --format eagle` of a private copy of the board, compared as `import-compare` does: the children
/// of the board as a multiset, with uuids masked.
fn board_difference(input: &Path, ours: &str, cache: &str, private: &Path) -> Option<String> {
    fs::create_dir_all(private).expect("create a private directory");
    let copy = private.join("source.brd");
    fs::copy(input, &copy).expect("copy the board");
    let theirs = private.join("oracle.kicad_pcb");
    let _ = fs::remove_file(&theirs);
    let mut command = Command::new(kicad_cli());
    command.args(["pcb", "import", "--format", "eagle", "-o"]).arg(&theirs).arg(&copy).stdout(Stdio::null()).stderr(Stdio::null());
    if !crate::run_with_timeout(&mut command, Duration::from_secs(600)) {
        return Some("kicad-cli pcb import timed out".to_string());
    }
    let ours = ours.replace(&format!("(footprint \"{cache}:"), "(footprint \"");
    let (only_theirs, only_ours) = multiset_difference(&canonical_children(&read_text(&theirs)), &canonical_children(&ours));
    if only_theirs.is_empty() && only_ours.is_empty() {
        return None;
    }
    let first = |lines: &[String]| lines.first().map(|line| shorten(line)).unwrap_or_default();
    Some(format!(
        "the board differs from KiCad's import: {} items only in KiCad, {} only in ours; KiCad {:?}, ours {:?}",
        only_theirs.len(),
        only_ours.len(),
        first(&only_theirs),
        first(&only_ours)
    ))
}

/// The names of the footprints of a board file, which stand at the first level of the file.
fn board_footprints(text: &str) -> Vec<String> {
    text.lines().filter_map(|line| line.strip_prefix("\t(footprint \"")).filter_map(|rest| rest.split('"').next().map(str::to_string)).collect()
}

/// The footprint of `nickname:item` as the project's table resolves it: the file of the cache folder.
fn resolves(table: &LibraryTable, dir: &Path, nickname: &str, item: &str) -> bool {
    let Some(row) = table.row(nickname) else { return false };
    let Some(folder) = row.uri.strip_prefix("${KIPRJMOD}/") else { return false };
    dir.join(folder).join(format!("{}.kicad_mod", replace_illegal_file_name_chars(item, '_'))).is_file()
}

/// `kicad-cli pcb drc --schematic-parity` of the project: the number of violations by type.
fn parity_counts(board: &Path, private: &Path) -> Result<BTreeMap<String, usize>, String> {
    let out = private.join("drc.json");
    let _ = fs::remove_file(&out);
    let mut command = Command::new(kicad_cli());
    command.args(["pcb", "drc", "--format", "json", "--severity-all", "--schematic-parity", "--output"]).arg(&out).arg(board);
    command.stdout(Stdio::null()).stderr(Stdio::null());
    if !crate::run_with_timeout(&mut command, Duration::from_secs(600)) {
        return Err("kicad-cli pcb drc timed out".to_string());
    }
    let report: Value = serde_json::from_str(&read_text(&out)).map_err(|error| format!("the DRC report is not JSON: {error}"))?;
    let mut counts = BTreeMap::new();
    for list in ["violations", "schematic_parity", "unconnected_items"] {
        for violation in report.get(list).and_then(Value::as_array).into_iter().flatten() {
            let kind = violation.get("type").and_then(Value::as_str).unwrap_or("unknown").to_string();
            *counts.entry(kind).or_insert(0) += 1;
        }
    }
    Ok(counts)
}

pub fn project_compare(filter: Option<&str>) -> ExitCode {
    let (mut passed, mut failed) = (0, 0);
    for input in corpus() {
        let name = input.file_stem().and_then(|n| n.to_str()).unwrap_or_default().to_string();
        if filter.is_some_and(|f| !name.contains(f)) {
            continue;
        }
        let private = work_root().join("project").join(safe_name(&name));
        let _ = fs::remove_dir_all(&private);
        let project_file = private.join(format!("{name}.kicad_pro"));
        let mut problems = Vec::new();
        let args = json!({ "format": "eagle", "input": input, "path": project_file, "create_folder": false });
        let result = match project_op("project.import", &args) {
            Ok(result) => result,
            Err(error) => {
                failed += 1;
                println!("{name}: FAIL: the import fails: {error}");
                continue;
            }
        };
        let log_lines = result["log"].as_array().map_or(0, Vec::len);
        for report in result["reports"].as_array().into_iter().flatten() {
            problems.push(format!("import report: {report}"));
        }

        let resave = private.join("kicad-resave");
        let mut pages = 0;
        let page_files: Vec<PathBuf> = result["schematics"].as_array().into_iter().flatten().map(|page| PathBuf::from(page.as_str().unwrap_or_default())).collect();
        for page in &page_files {
            let page_name = page.file_name().and_then(|n| n.to_str()).unwrap_or_default().to_string();
            let text = read_text(page);
            let expected: String = text.lines().filter(|line| *line != "\t(embedded_fonts no)").map(|line| format!("{line}\n")).collect();
            let dir = resave.join(format!("sch-{pages}"));
            fs::create_dir_all(&dir).expect("create a private directory");
            fs::write(dir.join(format!("{name}.kicad_pro")), "{}\n").expect("write the project file");
            problems.extend(kicad_resave("sch", &dir, &page_name, &text, &expected));
            pages += 1;
        }
        if let Some(library) = result["symbol_library"].as_str() {
            let library = PathBuf::from(library);
            let file = library.file_name().and_then(|n| n.to_str()).unwrap_or_default().to_string();
            let text = read_text(&library);
            problems.extend(kicad_resave("sym", &resave.join("sym"), &file, &text, &text));
        }
        let board_text = result["board"].as_str().map(|board| (PathBuf::from(board), read_text(Path::new(board))));
        let cache = result["footprint_cache"].as_str().unwrap_or_default();
        if let Some((_, text)) = &board_text {
            problems.extend(board_difference(&input.with_extension("brd"), text, cache, &resave.join("pcb")));
        }
        let undefined_layers = board_text.as_ref().is_some_and(|(_, text)| text.contains(UNDEFINED_LAYER_ITEM));
        let (mut cache_files, mut normalized) = (0, 0);
        if let Some(library) = result["footprint_library"].as_str() {
            let (read_back, changed, fp_problems) = fp_check(Path::new(library), &resave.join("fp"));
            (cache_files, normalized) = (read_back, changed);
            problems.extend(fp_problems);
        }

        let table = LibraryTable::read(&private.join("fp-lib-table"), LibraryTableType::Footprint).ok();
        let resolved = |nickname: &str, item: &str| table.as_ref().is_some_and(|table| resolves(table, &private, nickname, item));
        let mut footprints = 0;
        if let Some((_, text)) = &board_text {
            for footprint in board_footprints(text) {
                footprints += 1;
                let (nickname, item) = footprint.split_once(':').unwrap_or(("", &footprint));
                if nickname != cache || !resolved(nickname, item) {
                    problems.push(format!("board footprint {footprint:?} does not resolve"));
                }
            }
        }
        let mut assignments = 0;
        for page in &page_files {
            match parse_schematic(&read_text(page)) {
                Ok(screen) => {
                    for item in &screen.items {
                        let SchItem::Symbol(symbol) = item else { continue };
                        let text = symbol.fields.iter().find(|field| field.id == FieldId::Footprint).map(|field| field.text.text.clone()).unwrap_or_default();
                        if text.is_empty() {
                            continue;
                        }
                        assignments += 1;
                        let (nickname, item) = text.split_once(':').unwrap_or(("", &text));
                        if nickname != cache || (board_text.is_some() && !resolved(nickname, item)) {
                            problems.push(format!("footprint assignment {text:?} does not resolve"));
                        }
                    }
                }
                Err(error) => problems.push(format!("Kelvin cannot read a page: {error}")),
            }
        }

        match Engine::open(&project_file) {
            Ok(engine) => problems.extend(
                engine
                    .load_errors()
                    .into_iter()
                    .filter(|error| !(undefined_layers && error.contains("found on undefined layers")))
                    .map(|error| format!("Kelvin opens the project with an error: {error}")),
            ),
            Err(error) => problems.push(format!("Kelvin cannot open the project: {error}")),
        }

        let mut parity = if undefined_layers { "not run, items on UNDEFINED".to_string() } else { "not run".to_string() };
        if let (false, true, Some((board, _))) = (undefined_layers, !page_files.is_empty(), &board_text) {
            match parity_counts(board, &resave) {
                Ok(counts) => {
                    for kind in ["lib_footprint_issues", "footprint_link_issues"] {
                        if counts.get(kind).is_some_and(|&count| count > 0) {
                            problems.push(format!("KiCad's DRC reports {} {kind}", counts[kind]));
                        }
                    }
                    parity = format!("{counts:?}");
                }
                Err(error) => problems.push(error),
            }
        }

        if problems.is_empty() {
            passed += 1;
            println!(
                "{name}: pass; pages {pages}, assignments {assignments}, board footprints {footprints}, cache saved {}, cache files that Kelvin re-saves unchanged {cache_files}, KiCad normalizes {normalized}, log lines {log_lines}, DRC {parity}",
                result["footprints_saved_to_cache"]
            );
        } else {
            failed += 1;
            println!("{name}: FAIL");
            for problem in problems {
                println!("  {problem}");
            }
        }
    }
    println!("import-eagle project: {passed} pass, {failed} failed");
    if failed == 0 { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}
