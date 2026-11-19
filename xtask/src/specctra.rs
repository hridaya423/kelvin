use std::fs;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

use kelvin_engine::pcb::board::Board;
use kelvin_engine::pcb::design_settings::BoardDesignSettings;
use kelvin_engine::pcb::text_vars::set_project;
use kelvin_engine::project::project_file::ProjectFile;
use kelvin_engine::specctra::export::export_board_to_specctra_file;

const ORACLE: &str = "D:/kelvin/oracle/specctra";

/// The oracle directories and the corpus roots that `tools/export_dsn.py` walked for them.
const SETS: [(&str, &str); 2] = [("dsn", "D:/kelvin/ref/kicad/demos"), ("dsn-qa", "D:/kelvin/ref/kicad/qa/data")];

/// The oracle file name that `tools/export_dsn.py` gives a board: its path under the root with `/` as `__` and
/// spaces as `_`.
fn oracle_stem(root: &Path, board: &Path) -> String {
    let relative = board.strip_prefix(root).unwrap_or(board).to_string_lossy().replace('\\', "/");
    relative.replace('/', "__").trim_end_matches(".kicad_pcb").replace(' ', "_")
}

fn boards_under(dir: &Path, found: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            boards_under(&path, found);
        } else if path.extension().is_some_and(|ext| ext == "kicad_pcb") {
            found.push(path);
        }
    }
}

/// The project that `SETTINGS_MANAGER::LoadProject` opens for the board: its `.kicad_pro`, else a migrated `.pro`.
fn project_of(board: &Path) -> Option<ProjectFile> {
    match fs::read_to_string(board.with_extension("kicad_pro")) {
        Ok(text) => ProjectFile::parse(&text).ok(),
        Err(_) => fs::read_to_string(board.with_extension("pro")).ok().map(|text| ProjectFile::migrate_from_legacy(&text)),
    }
}

/// `pcbnew.LoadBoard` without writing anything next to the board: the board, its project, and the design settings
/// that `BOARD::SetProject` loads.
fn load(path: &Path) -> Result<(Board, Option<ProjectFile>), String> {
    let text = fs::read_to_string(path).map_err(|error| error.to_string())?;
    let mut board = kelvin_engine::pcb::parse_board(&text).map_err(|error| error.to_string())?;
    set_project(&mut board, path);
    board.synchronize_properties();
    let project = project_of(path);
    board.design.max_error = BoardDesignSettings::load(project.as_ref(), &board).max_error;
    Ok((board, project))
}

/// The DSN text with `\n` line ends and the `pcb` line, which names the output path, left out.
fn comparable(text: &str) -> Vec<String> {
    text.replace("\r\n", "\n").lines().skip(1).map(str::to_string).collect()
}

/// `cargo xtask specctra-compare [filter]`: export each board of the DSN oracle and compare it line by line with
/// what `pcbnew.ExportSpecctraDSN` wrote.
pub fn compare(rest: &[&str]) -> ExitCode {
    let filter = rest.first().copied();
    let (mut equal, mut different, mut failed) = (0, 0, 0);
    for (oracle_dir, root) in SETS {
        let root = Path::new(root);
        let mut boards = Vec::new();
        boards_under(root, &mut boards);
        boards.sort();
        for board_path in boards {
            let stem = oracle_stem(root, &board_path);
            let oracle_path = Path::new(ORACLE).join(oracle_dir).join(format!("{stem}.dsn"));
            if !oracle_path.is_file() || filter.is_some_and(|filter| !stem.contains(filter)) {
                continue;
            }
            let started = Instant::now();
            let exported = catch_unwind(AssertUnwindSafe(|| {
                load(&board_path).map(|(board, project)| export_board_to_specctra_file(&board, project.as_ref(), &oracle_path.to_string_lossy()))
            }));
            let export = match exported {
                Ok(Ok(export)) => export,
                Ok(Err(error)) => {
                    println!("FAIL  {stem}: {error}");
                    failed += 1;
                    continue;
                }
                Err(_) => {
                    println!("PANIC {stem}");
                    failed += 1;
                    continue;
                }
            };
            let expected = comparable(&fs::read_to_string(&oracle_path).unwrap_or_default());
            let actual = comparable(&export.text);
            let seconds = started.elapsed().as_secs_f64();
            if expected == actual {
                println!("equal {stem} ({} lines, {seconds:.1} s)", expected.len());
                equal += 1;
                continue;
            }
            different += 1;
            let differing = expected.iter().zip(&actual).filter(|(e, a)| e != a).count() + expected.len().abs_diff(actual.len());
            println!("DIFF  {stem}: {differing} lines differ (oracle {} lines, kelvin {} lines, {seconds:.1} s)", expected.len(), actual.len());
            if let Some(line) = (0..expected.len().max(actual.len())).find(|&i| expected.get(i) != actual.get(i)) {
                println!("      line {}:\n      oracle: {}\n      kelvin: {}", line + 2, expected.get(line).map_or("<end>", String::as_str), actual.get(line).map_or("<end>", String::as_str));
            }
        }
    }
    println!("specctra-compare: {equal} equal, {different} different, {failed} failed");
    if different == 0 && failed == 0 { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}
