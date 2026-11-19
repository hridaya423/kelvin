// The project gate of the Eagle import (`project.import`). `kicad-cli` imports no Eagle project, so the gate checks that
// the project is consistent in itself: every file that the import writes re-saves byte-identical through `kicad-cli`,
// every footprint of the board and every footprint assignment of the schematic resolves through the project's table to a
// file of the cache library, and Kelvin opens the project without a load error. With both a schematic and a board,
// `kicad-cli pcb drc --schematic-parity` then reports the footprint link and library issues of the project.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::time::Duration;

use serde_json::{json, Value};

use kelvin_engine::core::Engine;
use kelvin_engine::core::project::project_op;
use kelvin_engine::import::common::string_utils::replace_illegal_file_name_chars;
use kelvin_engine::pcb::parse_board;
use kelvin_engine::project::library_table::{LibraryTable, LibraryTableType};
use kelvin_engine::sch::screen::SchItem;
use kelvin_engine::sch::field::FieldId;
use kelvin_engine::sch::parse_schematic;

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

/// `kicad-cli fp upgrade --force` of a private copy of a `.pretty` folder: each footprint file must stay as it is.
fn fp_resave(library: &Path, private: &Path) -> Vec<String> {
    let copy = private.join(library.file_name().expect("a library folder has a name"));
    let _ = fs::remove_dir_all(&copy);
    fs::create_dir_all(&copy).expect("create a private directory");
    let mut problems = Vec::new();
    let files: Vec<PathBuf> = fs::read_dir(library).into_iter().flatten().flatten().map(|entry| entry.path()).collect();
    for file in &files {
        fs::copy(file, copy.join(file.file_name().expect("a file has a name"))).expect("copy a footprint");
    }
    let mut command = Command::new(kicad_cli());
    command.args(["fp", "upgrade", "--force"]).arg(&copy).stdout(Stdio::null()).stderr(Stdio::null());
    if !crate::run_with_timeout(&mut command, Duration::from_secs(600)) {
        return vec!["kicad-cli fp upgrade timed out".to_string()];
    }
    for file in &files {
        let name = file.file_name().expect("a file has a name");
        let resaved = read_text(&copy.join(name));
        if let Some((line, ours, theirs)) = crate::import_easyeda::first_line_difference(&read_text(file), &resaved) {
            problems.push(format!("KiCad's re-save of {} differs at line {line}: ours {ours:?}, KiCad {theirs:?}", name.to_string_lossy()));
        }
    }
    problems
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
        let kinds = ["schematics", "board", "footprint_library", "symbol_library"].map(|key| !result[key].is_null());
        let log_lines = result["log"].as_array().map_or(0, Vec::len);
        for report in result["reports"].as_array().into_iter().flatten() {
            problems.push(format!("import report: {report}"));
        }

        let resave = private.join("kicad-resave");
        let mut pages = 0;
        for page in result["schematics"].as_array().into_iter().flatten() {
            let page = PathBuf::from(page.as_str().unwrap_or_default());
            let page_name = page.file_name().and_then(|n| n.to_str()).unwrap_or_default().to_string();
            let text = read_text(&page);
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
        if let Some((board, text)) = &board_text {
            let file = board.file_name().and_then(|n| n.to_str()).unwrap_or_default().to_string();
            problems.extend(kicad_resave("pcb", &resave.join("pcb"), &file, text, text));
        }
        let cache = result["footprint_cache"].as_str().unwrap_or_default();
        if let Some(library) = result["footprint_library"].as_str() {
            problems.extend(fp_resave(Path::new(library), &resave.join("fp")));
        }

        let table = LibraryTable::read(&private.join("fp-lib-table"), LibraryTableType::Footprint).ok();
        let resolved = |nickname: &str, item: &str| table.as_ref().is_some_and(|table| resolves(table, &private, nickname, item));
        let mut footprints = 0;
        if let Some((_, text)) = &board_text {
            match parse_board(text) {
                Ok(board) => {
                    for footprint in &board.footprints {
                        footprints += 1;
                        if footprint.fpid.library != cache || !resolved(&footprint.fpid.library, &footprint.fpid.item) {
                            problems.push(format!("board footprint {:?} does not resolve", footprint.fpid.format()));
                        }
                    }
                }
                Err(error) => problems.push(format!("Kelvin cannot read the board: {error}")),
            }
        }
        let mut assignments = 0;
        for page in result["schematics"].as_array().into_iter().flatten() {
            match parse_schematic(&read_text(Path::new(page.as_str().unwrap_or_default()))) {
                Ok(screen) => {
                    for item in &screen.items {
                        let SchItem::Symbol(symbol) = item else { continue };
                        let text = symbol.fields.iter().find(|field| field.id == FieldId::Footprint).map(|field| field.text.text.clone()).unwrap_or_default();
                        if text.is_empty() {
                            continue;
                        }
                        assignments += 1;
                        let (nickname, item) = text.split_once(':').unwrap_or(("", &text));
                        if nickname != cache || !resolved(nickname, item) {
                            problems.push(format!("footprint assignment {text:?} does not resolve"));
                        }
                    }
                }
                Err(error) => problems.push(format!("Kelvin cannot read a page: {error}")),
            }
        }

        match Engine::open(&project_file) {
            Ok(engine) => problems.extend(engine.load_errors().into_iter().map(|error| format!("Kelvin opens the project with an error: {error}"))),
            Err(error) => problems.push(format!("Kelvin cannot open the project: {error}")),
        }

        let mut parity = String::from("not run");
        if let (true, Some((board, _))) = (kinds[0] && kinds[1], &board_text) {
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
                "{name}: pass; pages {pages}, assignments {assignments}, board footprints {footprints}, cache saved {}, log lines {log_lines}, DRC {parity}",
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
