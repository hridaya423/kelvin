use std::fmt::Write as _;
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
use kelvin_engine::specctra::import::import_specctra_session;
use kelvin_engine::specctra::model::{Point, ShapeDescriptor};
use kelvin_engine::specctra::tokens::T;
use kelvin_engine::specctra::SpecctraDb;

const ORACLE: &str = "D:/kelvin/oracle/specctra";

/// The oracle directories and the corpus roots that `tools/export_dsn.py` walked for them.
const SETS: [(&str, &str); 2] = [("dsn", "D:/kelvin/ref/kicad/demos"), ("dsn-qa", "D:/kelvin/ref/kicad/qa/data")];

/// A board of the DSN oracle.
struct Case {
    stem: String,
    root: &'static str,
    board: PathBuf,
    dsn: PathBuf,
}

/// The oracle file name that `tools/export_dsn.py` gives a board: its path under the root with `/` as `__` and
/// spaces as `_`.
fn oracle_stem(root: &Path, board: &Path) -> String {
    relative(root, board).replace('/', "__").trim_end_matches(".kicad_pcb").replace(' ', "_")
}

fn relative(root: &Path, board: &Path) -> String {
    board.strip_prefix(root).unwrap_or(board).to_string_lossy().replace('\\', "/")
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

/// The boards that have a DSN oracle file, whose stem contains `filter`.
fn cases(filter: Option<&str>) -> Vec<Case> {
    let mut cases = Vec::new();
    for (oracle_dir, root) in SETS {
        let mut boards = Vec::new();
        boards_under(Path::new(root), &mut boards);
        boards.sort();
        for board in boards {
            let stem = oracle_stem(Path::new(root), &board);
            let dsn = Path::new(ORACLE).join(oracle_dir).join(format!("{stem}.dsn"));
            if dsn.is_file() && filter.is_none_or(|filter| stem.contains(filter)) {
                cases.push(Case { stem, root, board, dsn });
            }
        }
    }
    cases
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

fn first_difference(expected: &[String], actual: &[String]) {
    if let Some(line) = (0..expected.len().max(actual.len())).find(|&i| expected.get(i) != actual.get(i)) {
        println!("      line {}:\n      oracle: {}\n      kelvin: {}", line + 1, expected.get(line).map_or("<end>", String::as_str), actual.get(line).map_or("<end>", String::as_str));
    }
}

/// `cargo xtask specctra-compare [filter]`: export each board of the DSN oracle and compare it line by line with
/// what `pcbnew.ExportSpecctraDSN` wrote.
pub fn compare(rest: &[&str]) -> ExitCode {
    let (mut equal, mut different, mut failed) = (0, 0, 0);
    for case in cases(rest.first().copied()) {
        let started = Instant::now();
        let exported = catch_unwind(AssertUnwindSafe(|| {
            load(&case.board).map(|(board, project)| export_board_to_specctra_file(&board, project.as_ref(), &case.dsn.to_string_lossy()))
        }));
        let export = match exported {
            Ok(Ok(export)) => export,
            Ok(Err(error)) => {
                println!("FAIL  {}: {error}", case.stem);
                failed += 1;
                continue;
            }
            Err(_) => {
                println!("PANIC {}", case.stem);
                failed += 1;
                continue;
            }
        };
        let expected = comparable(&fs::read_to_string(&case.dsn).unwrap_or_default());
        let actual = comparable(&export.text);
        let seconds = started.elapsed().as_secs_f64();
        if expected == actual {
            println!("equal {} ({} lines, {seconds:.1} s)", case.stem, expected.len());
            equal += 1;
            continue;
        }
        different += 1;
        let differing = expected.iter().zip(&actual).filter(|(e, a)| e != a).count() + expected.len().abs_diff(actual.len());
        println!("DIFF  {}: {differing} lines differ (oracle {} lines, kelvin {} lines, {seconds:.1} s)", case.stem, expected.len(), actual.len());
        first_difference(&expected, &actual);
    }
    println!("specctra-compare: {equal} equal, {different} different, {failed} failed");
    if different == 0 && failed == 0 { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}

fn quoted(text: &str) -> String {
    format!("\"{text}\"")
}

/// A DSN length in micrometres as session units of `(resolution um 10)`, on the integer grid a router writes.
fn session_units(value: f64) -> i64 {
    (value * 10.0).round() as i64
}

fn session_point(point: &Point) -> String {
    format!("{} {}", session_units(point.x), session_units(point.y))
}

/// The session that a router would return for `dsn`: the placement, with the first place moved to the other side
/// and turned by 90 degrees, and the `route` wires and vias of the wiring, grouped by net in order of appearance.
/// `fix` items stay out, as a router does not return them.
fn make_session(stem: &str, dsn: &str) -> Result<String, String> {
    let mut db = SpecctraDb::default();
    db.load_pcb(dsn).map_err(|error| error.to_string())?;
    let pcb = db.pcb.as_ref().ok_or("no pcb")?;
    let mut out = String::new();
    let _ = writeln!(out, "(session {}\n  (base_design {})\n  (placement\n    (resolution um 10)", quoted(&format!("{stem}.ses")), quoted(&format!("{stem}.dsn")));
    let mut first = true;
    for component in pcb.placement.iter().flat_map(|placement| &placement.components) {
        let _ = writeln!(out, "    (component {}", quoted(&component.image_id));
        for place in &component.places {
            let (mut side, mut rotation) = (place.side, place.rotation);
            if first {
                side = if side == T::front { T::back } else { T::front };
                rotation = (rotation + 90.0) % 360.0;
                first = false;
            }
            let _ = writeln!(out, "      (place {} {} {} {rotation})", quoted(&place.component_id), session_point(&place.vertex), side.text());
        }
        out += "    )\n";
    }
    out += "  )\n  (routes\n    (resolution um 10)\n    (library_out\n";
    let library = pcb.library.as_ref().ok_or("no library")?;
    let via_ids = pcb.structure.as_ref().and_then(|structure| structure.via.as_ref()).map_or(&[][..], |via| via.padstacks.as_slice());
    for via in via_ids.iter().filter_map(|id| library.find_padstack(id)) {
        let _ = writeln!(out, "      (padstack {}", quoted(&via.padstack_id));
        for shape in &via.kids {
            if let Some(ShapeDescriptor::Circle(circle)) = &shape.shape {
                let _ = writeln!(out, "        (shape\n          (circle {} {} 0 0)\n        )", quoted(&circle.layer_id), session_units(circle.diameter));
            }
        }
        out += "        (attach off)\n      )\n";
    }
    out += "    )\n    (network_out\n";
    let wiring = pcb.wiring.as_ref().ok_or("no wiring")?;
    let mut nets: Vec<&str> = Vec::new();
    for net in wiring.wires.iter().filter(|wire| wire.wire_type != T::fix).map(|wire| wire.net_id.as_str()).chain(wiring.wire_vias.iter().filter(|via| via.via_type != T::fix).map(|via| via.net_id.as_str())) {
        if !nets.contains(&net) {
            nets.push(net);
        }
    }
    for net in nets {
        let _ = writeln!(out, "      (net {}", quoted(net));
        for wire in wiring.wires.iter().filter(|wire| wire.wire_type != T::fix && wire.net_id == net) {
            if let Some(ShapeDescriptor::Path(path)) = &wire.shape {
                let _ = writeln!(out, "        (wire\n          (path {} {}", quoted(&path.layer_id), session_units(path.aperture_width));
                for point in &path.points {
                    let _ = writeln!(out, "            {}", session_point(point));
                }
                out += "          )\n        )\n";
            }
        }
        for via in wiring.wire_vias.iter().filter(|via| via.via_type != T::fix && via.net_id == net) {
            for vertex in &via.vertexes {
                let _ = writeln!(out, "        (via {} {})", quoted(&via.padstack_id), session_point(vertex));
            }
        }
        out += "      )\n";
    }
    out += "    )\n  )\n)\n";
    Ok(out)
}

/// `cargo xtask specctra-ses-make [filter]`: write `ses/<stem>.ses` for each board of the DSN oracle, and
/// `ses/boards.txt`, the corpus root and relative board path of each, for `tools/import_ses.py`.
pub fn ses_make(rest: &[&str]) -> ExitCode {
    let dir = Path::new(ORACLE).join("ses");
    if let Err(error) = fs::create_dir_all(&dir) {
        println!("cannot create {}: {error}", dir.display());
        return ExitCode::FAILURE;
    }
    let mut list = String::new();
    let mut failed = 0;
    for case in cases(rest.first().copied()) {
        let session = fs::read_to_string(&case.dsn).map_err(|error| error.to_string()).and_then(|dsn| make_session(&case.stem, &dsn));
        match session.and_then(|text| fs::write(dir.join(format!("{}.ses", case.stem)), text).map_err(|error| error.to_string())) {
            Ok(()) => {
                let _ = writeln!(list, "{}|{}", case.root, relative(Path::new(case.root), &case.board));
                println!("wrote {}.ses", case.stem);
            }
            Err(error) => {
                println!("FAIL  {}: {error}", case.stem);
                failed += 1;
            }
        }
    }
    if fs::write(dir.join("boards.txt"), list).is_err() {
        failed += 1;
    }
    if failed == 0 { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}

/// The uuids that a board text holds.
fn uuids_of(text: &str) -> std::collections::HashSet<&str> {
    text.split("(uuid \"").skip(1).filter_map(|rest| rest.split('"').next()).collect()
}

/// A line with the value of its `(uuid "...")` removed when `known` lacks it: KiCad and Kelvin both give an item that
/// the source board does not hold (an imported track, a mandatory field of a footprint) a new random uuid.
fn mask_new_uuid<'a>(line: &'a str, known: &std::collections::HashSet<&str>) -> std::borrow::Cow<'a, str> {
    match line.split_once("(uuid \"") {
        Some((before, rest)) => match rest.split_once('"') {
            Some((id, after)) if !known.contains(id) => format!("{before}(uuid{after}").into(),
            _ => line.into(),
        },
        None => line.into(),
    }
}

/// A saved board as lines without its tracks and vias, and those items as a sorted list of blocks, with each new uuid
/// masked: the import gives new items random uuids, and the writer orders items of one net, layer and type by uuid.
/// The zones are sorted too: KiCad writes them in no stable order (a plain `LoadBoard` and `SaveBoard` of
/// `complex_hierarchy` wrote an order that is neither the file's nor the import run's).
fn canonical_board(text: &str, source: &str) -> (Vec<String>, Vec<String>) {
    let known = uuids_of(source);
    let mut rest = Vec::new();
    let mut tracks = Vec::new();
    let mut zones = Vec::new();
    let mut block: Option<(Vec<String>, bool)> = None;
    for line in text.lines().map(|line| line.trim_end_matches('\r')) {
        let masked = mask_new_uuid(line, &known).into_owned();
        if let Some((lines, is_zone)) = &mut block {
            lines.push(masked);
            if line == "\t)" {
                (if *is_zone { &mut zones } else { &mut tracks }).push(lines.join("\n"));
                block = None;
            }
        } else if line == "\t(zone" {
            block = Some((vec![masked], true));
        } else if ["\t(segment", "\t(arc", "\t(via"].contains(&line) {
            block = Some((vec![masked], false));
        } else {
            rest.push(masked);
        }
    }
    tracks.sort();
    zones.sort();
    rest.extend(zones);
    (rest, tracks)
}

/// `cargo xtask specctra-ses-compare [filter]`: import each `ses/<stem>.ses` into its board and compare the written
/// board with what `pcbnew.ImportSpecctraSES` and `pcbnew.SaveBoard` wrote (`ses-board/<stem>.kicad_pcb`).
pub fn ses_compare(rest: &[&str]) -> ExitCode {
    let (mut equal, mut different, mut failed, mut no_oracle) = (0, 0, 0, 0);
    for case in cases(rest.first().copied()) {
        let ses = Path::new(ORACLE).join("ses").join(format!("{}.ses", case.stem));
        let oracle = Path::new(ORACLE).join("ses-board").join(format!("{}.kicad_pcb", case.stem));
        let (Ok(session), Ok(expected)) = (fs::read_to_string(&ses), fs::read_to_string(&oracle)) else {
            println!("none  {}: no session or no KiCad board", case.stem);
            no_oracle += 1;
            continue;
        };
        let started = Instant::now();
        let imported = catch_unwind(AssertUnwindSafe(|| {
            let (mut board, project) = load(&case.board)?;
            let skipped = import_specctra_session(&mut board, project.as_ref(), &session).map_err(|error| error.to_string())?;
            Ok::<_, String>((kelvin_engine::pcb::write_board(&board), skipped))
        }));
        let (written, skipped) = match imported {
            Ok(Ok(result)) => result,
            Ok(Err(error)) => {
                println!("FAIL  {}: {error}", case.stem);
                failed += 1;
                continue;
            }
            Err(_) => {
                println!("PANIC {}", case.stem);
                failed += 1;
                continue;
            }
        };
        let seconds = started.elapsed().as_secs_f64();
        if let Some(dir) = std::env::var_os("SPECCTRA_SES_DUMP") {
            let _ = fs::write(Path::new(&dir).join(format!("{}.kicad_pcb", case.stem)), &written);
        }
        let source = fs::read_to_string(&case.board).unwrap_or_default();
        let (expected_rest, expected_tracks) = canonical_board(&expected, &source);
        let (actual_rest, actual_tracks) = canonical_board(&written, &source);
        if expected_rest == actual_rest && expected_tracks == actual_tracks {
            println!("equal {} ({} tracks and vias, {skipped} skipped, {seconds:.1} s)", case.stem, expected_tracks.len());
            equal += 1;
            continue;
        }
        different += 1;
        let missing = expected_tracks.iter().filter(|block| !actual_tracks.contains(block)).count();
        let extra = actual_tracks.iter().filter(|block| !expected_tracks.contains(block)).count();
        println!(
            "DIFF  {}: tracks oracle {} kelvin {} ({missing} only in KiCad, {extra} only in Kelvin); other lines oracle {} kelvin {}",
            case.stem,
            expected_tracks.len(),
            actual_tracks.len(),
            expected_rest.len(),
            actual_rest.len()
        );
        first_difference(&expected_rest, &actual_rest);
        if let Some(block) = expected_tracks.iter().find(|block| !actual_tracks.contains(block)) {
            println!("      first track only in KiCad:\n{block}");
        }
        if let Some(block) = actual_tracks.iter().find(|block| !expected_tracks.contains(block)) {
            println!("      first track only in Kelvin:\n{block}");
        }
    }
    println!("specctra-ses-compare: {equal} equal, {different} different, {failed} failed, {no_oracle} without oracle");
    if different == 0 && failed == 0 { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}
