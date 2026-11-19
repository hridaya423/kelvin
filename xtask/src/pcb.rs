use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::time::{Duration, Instant};
use std::{env, fs, thread};

use kelvin_engine::pcb::{self, footprint::LibId};

pub(crate) const CURRENT_VERSION: &str = "(version 20260206)";
const KICAD_CLI_TIMEOUT: Duration = Duration::from_secs(600);

pub(crate) enum Outcome {
    Identical,
    PointerOrder,
    Resaved,
    Rejected(String),
    Different(String),
    Error(String),
}

/// Re-saves every corpus board and footprint and compares the result with what KiCad 10 writes.
pub fn pcb_roundtrip(filter: Option<&str>) -> ExitCode {
    let ref_root = PathBuf::from(env::var("KELVIN_REF").expect("KELVIN_REF is set in .cargo/config.toml")).join("kicad");
    let oracle_root = PathBuf::from(env::var("KELVIN_ORACLE").expect("KELVIN_ORACLE is set in .cargo/config.toml")).join("upgrade/pcb-io");
    let (mut identical, mut resaved, mut rejected, mut different, mut errors) = (0, Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let mut pointer_order = Vec::new();
    let mut seen = 0;
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/pcb");
    let filters: Vec<&str> = filter.map_or_else(Vec::new, |f| f.split(',').collect());
    let stock_only = !filters.is_empty() && filters.iter().all(|f| f.starts_with("stock/"));
    let mut files = if stock_only { Vec::new() } else { super::corpus(&["kicad_pcb", "kicad_mod"]) };
    files.extend(fs::read_dir(&fixtures).into_iter().flatten().flatten().map(|entry| entry.path()));
    let libraries = env::var("KELVIN_PCB_LIBRARIES").ok().map(PathBuf::from);
    if let Some(root) = &libraries {
        files.extend(footprint_files(root));
    }
    for path in files {
        let relative = match path.strip_prefix(&ref_root) {
            Ok(relative) => relative.to_path_buf(),
            Err(_) => match libraries.as_ref().and_then(|root| path.strip_prefix(root).ok()) {
                Some(inside) => PathBuf::from("stock").join(inside),
                None => PathBuf::from("fixtures").join(path.file_name().expect("a file name")),
            },
        };
        let shown = relative.to_string_lossy().replace('\\', "/");
        if !filters.is_empty() && !filters.iter().any(|f| shown.contains(f)) {
            continue;
        }
        seen += 1;
        if seen % 500 == 0 {
            eprintln!("{seen} files, at {shown}");
        }
        match check(&path, &relative, &oracle_root) {
            Outcome::Identical => identical += 1,
            Outcome::PointerOrder => {
                identical += 1;
                pointer_order.push(shown);
            }
            Outcome::Resaved => resaved.push(shown),
            Outcome::Rejected(reason) => rejected.push((shown, reason)),
            Outcome::Different(reason) => different.push((shown, reason)),
            Outcome::Error(reason) => errors.push((shown, reason)),
        }
    }
    println!(
        "identical: {identical} (of which {} up to the order that KiCad takes from heap addresses), identical to the kicad-cli re-save only: {}, rejected by both: {}, different: {}, error: {}",
        pointer_order.len(),
        resaved.len(),
        rejected.len(),
        different.len(),
        errors.len()
    );
    for path in &pointer_order {
        println!("POINTER-ORDER {path}");
    }
    for path in &resaved {
        println!("RESAVED {path}");
    }
    for (path, reason) in &rejected {
        println!("REJECTED {path}: {reason}");
    }
    for (path, reason) in &different {
        println!("DIFF {path}: {reason}");
    }
    for (path, reason) in &errors {
        println!("ERROR {path}: {reason}");
    }
    if different.is_empty() && errors.is_empty() { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}

pub(crate) fn check(path: &Path, relative: &Path, oracle_root: &Path) -> Outcome {
    let source = match fs::read(path) {
        Ok(bytes) => String::from_utf8_lossy(&bytes).replace("\r\n", "\n"),
        Err(e) => return Outcome::Error(e.to_string()),
    };
    let is_board = path.extension().is_some_and(|e| e == "kicad_pcb");
    let current = source.contains(CURRENT_VERSION) && source.contains("(generator_version \"10.0\")");
    let expected = if current {
        source.clone()
    } else {
        match upgraded(path, relative, oracle_root, is_board) {
            Ok(text) => text,
            Err(e) => {
                let ours = if is_board { pcb::parse_board(&source).err() } else { pcb::parse_footprint(&source).err() };
                return match ours {
                    Some(ours) => Outcome::Rejected(format!("kicad-cli: {e}; ours: {ours}")),
                    None => Outcome::Error(format!("kicad-cli rejects the file ({e}), but our reader accepts it")),
                };
            }
        }
    };
    let started = Instant::now();
    let written = if is_board {
        match pcb::parse_board(&source) {
            Ok(mut board) => {
                let parsed = started.elapsed();
                pcb::connectivity::build_connectivity(&mut board);
                let connected = started.elapsed();
                let text = pcb::write_board(&board);
                if source.len() > 10_000_000 {
                    let (built, written) = (connected - parsed, started.elapsed() - connected);
                    println!("TIME {}: parse {parsed:?}, connectivity {built:?}, write {written:?}", relative.display());
                }
                text
            }
            Err(e) => return Outcome::Error(e.to_string()),
        }
    } else {
        match pcb::parse_footprint(&source) {
            Ok(mut footprint) => {
                let stem = path.file_stem().expect("a file name").to_string_lossy().into_owned();
                footprint.fpid = LibId { library: String::new(), item: stem };
                pcb::write_footprint(&footprint)
            }
            Err(e) => return Outcome::Error(e.to_string()),
        }
    };
    let known: HashSet<&str> = uuids(&source).collect();
    let (mut expected, written) = (mask_new_uuids(&expected, &known), mask_new_uuids(&written, &known));
    if expected == written {
        return Outcome::Identical;
    }
    if current && env::var_os("KELVIN_PCB_NO_ORACLE").is_none() {
        if let Ok(resave) = upgraded(path, relative, oracle_root, is_board) {
            expected = mask_new_uuids(&resave, &known);
            if expected == written {
                return Outcome::Resaved;
            }
        }
    }
    if is_board && same_but_pointer_order(&expected, &written) {
        return Outcome::PointerOrder;
    }
    if let Ok(dir) = env::var("KELVIN_PCB_DIFF_DIR") {
        let name = relative.to_string_lossy().replace(['\\', '/'], "__");
        let _ = fs::create_dir_all(&dir);
        let _ = fs::write(Path::new(&dir).join(format!("{name}.want")), &expected);
        let _ = fs::write(Path::new(&dir).join(format!("{name}.got")), &written);
    }
    let (want_lines, got_lines): (Vec<&str>, Vec<&str>) = (expected.split('\n').collect(), written.split('\n').collect());
    let line = want_lines.iter().zip(&got_lines).position(|(a, b)| a != b).unwrap_or(want_lines.len().min(got_lines.len()));
    let shown = |lines: &[&str]| lines.get(line).map_or("<end>".to_string(), |l| format!("{l:?}"));
    Outcome::Different(format!("line {}: want {} got {}", line + 1, shown(&want_lines), shown(&got_lines)))
}

/// Every `.kicad_mod` under a directory, as the stock libraries are laid out.
fn footprint_files(root: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    let mut pending = vec![root.to_path_buf()];
    while let Some(dir) = pending.pop() {
        for entry in fs::read_dir(&dir).into_iter().flatten().flatten() {
            let path = entry.path();
            if path.is_dir() {
                pending.push(path);
            } else if path.extension().is_some_and(|e| e == "kicad_mod") {
                files.push(path);
            }
        }
    }
    files.sort();
    files
}

/// The top-level items of a board text, each with its first line's indentation: `BOARD_ITEM::ptr_cmp` ends in a
/// pointer compare for items with the same type, layers and uuid, and KiCad's order then follows heap addresses. The
/// texts count as equal when they hold the same items and only footprints, zones, and tracks stand in another order. An
/// item that the file gives no uuid gets a random one on load, which orders it at random.
fn same_but_pointer_order(expected: &str, written: &str) -> bool {
    let blocks = |text: &str| -> Vec<String> {
        let mut blocks: Vec<String> = Vec::new();
        for line in text.split_inclusive('\n') {
            if line.starts_with("\t(") || blocks.is_empty() {
                blocks.push(String::new());
            }
            blocks.last_mut().expect("a block was pushed").push_str(line);
        }
        blocks
    };
    let (want, got) = (blocks(expected), blocks(written));
    if want.len() != got.len() {
        return false;
    }
    let reordered = |block: &String| ["\t(footprint ", "\t(zone", "\t(segment", "\t(via", "\t(arc"].iter().any(|kind| block.starts_with(kind));
    for (a, b) in want.iter().zip(&got) {
        if a != b && !(reordered(a) && reordered(b)) {
            return false;
        }
    }
    let (mut want, mut got) = (want, got);
    want.sort();
    got.sort();
    want == got
}

pub(crate) fn uuids(text: &str) -> impl Iterator<Item = &str> {
    text.match_indices("(uuid \"").map(move |(at, m)| {
        let rest = &text[at + m.len()..];
        &rest[..rest.find('"').unwrap_or(0)]
    })
}

/// Replaces each UUID that the source does not contain: KiCad makes those at random while it loads.
pub(crate) fn mask_new_uuids(text: &str, known: &HashSet<&str>) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find("(uuid \"") {
        let start = at + "(uuid \"".len();
        let end = start + rest[start..].find('"').unwrap_or(0);
        out.push_str(&rest[..start]);
        let id = &rest[start..end];
        if known.contains(id) || id.starts_with("00000000-0000-0000-0000-") {
            out.push_str(id);
        } else {
            out.push('*');
        }
        rest = &rest[end..];
    }
    out.push_str(rest);
    out
}

/// What `kicad-cli pcb upgrade` or `fp upgrade` writes for the file. Every run works on a private copy, because
/// two KiCad processes on one project wait on its lock file, and the result is cached with a `.done` marker that
/// holds KiCad's failure, if any.
pub(crate) fn upgraded(path: &Path, relative: &Path, oracle_root: &Path, is_board: bool) -> Result<String, String> {
    if is_board {
        let copy = oracle_root.join(relative);
        let mut files = vec![path.to_path_buf()];
        files.extend(["kicad_pro", "kicad_prl", "kicad_dru"].map(|e| path.with_extension(e)).into_iter().filter(|p| p.exists()));
        run_cached(&suffixed(&copy, ".done"), &files, copy.parent().expect("a parent directory"), |cli| {
            cli.args(["pcb", "upgrade", "--force"]).arg(&copy);
        })?;
        return read(&copy);
    }
    let name = path.file_name().expect("a file name");
    let source_library = path.parent().expect("a library directory");
    let library = oracle_root.join(relative.parent().expect("a library directory"));
    let footprints: Vec<PathBuf> = fs::read_dir(source_library)
        .map_err(|e| e.to_string())?
        .flatten()
        .map(|entry| entry.path())
        .filter(|p| p.extension().is_some_and(|e| e == "kicad_mod"))
        .collect();
    let whole = upgrade_library(&library, &footprints);
    let saved = suffixed(&library, ".out").join(name);
    if whole.is_ok() && saved.exists() {
        return read(&saved);
    }
    let single = suffixed(&library, ".one").join(path.file_stem().expect("a file name"));
    upgrade_library(&single, &[path.to_path_buf()])?;
    read(&suffixed(&single, ".out").join(name))
}

/// `fp upgrade` loads a whole library and fails if one file in it fails, so a failed library is retried file by file.
fn upgrade_library(library: &Path, footprints: &[PathBuf]) -> Result<(), String> {
    let out = suffixed(library, ".out");
    run_cached(&suffixed(library, ".done"), footprints, library, |cli| {
        let _ = fs::remove_dir_all(&out);
        cli.args(["fp", "upgrade", "--force", "--output"]).arg(&out).arg(library);
    })
}

fn run_cached(done: &Path, files: &[PathBuf], into: &Path, args: impl FnOnce(&mut Command)) -> Result<(), String> {
    if let Ok(failure) = fs::read_to_string(done) {
        return if failure.is_empty() { Ok(()) } else { Err(failure) };
    }
    fs::create_dir_all(into).map_err(|e| e.to_string())?;
    for file in files {
        fs::copy(file, into.join(file.file_name().expect("a file name"))).map_err(|e| e.to_string())?;
    }
    let mut command = Command::new(env::var("KICAD_CLI").expect("KICAD_CLI is set in .cargo/config.toml"));
    args(&mut command);
    let result = run_with_timeout(command);
    fs::write(done, result.as_ref().err().map_or("", String::as_str)).map_err(|e| e.to_string())?;
    result
}

fn suffixed(path: &Path, suffix: &str) -> PathBuf {
    let mut text = path.as_os_str().to_owned();
    text.push(suffix);
    PathBuf::from(text)
}

/// KiCad opens its output in text mode, so the Windows build writes CRLF where every other build writes LF.
fn read(path: &Path) -> Result<String, String> {
    let bytes = fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(String::from_utf8_lossy(&bytes).replace("\r\n", "\n"))
}

pub(crate) fn run_with_timeout(mut command: Command) -> Result<(), String> {
    let mut child = command.stdout(Stdio::null()).stderr(Stdio::null()).spawn().map_err(|e| e.to_string())?;
    let started = Instant::now();
    loop {
        if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
            return if status.success() { Ok(()) } else { Err(format!("exit status {status}")) };
        }
        if started.elapsed() > KICAD_CLI_TIMEOUT {
            let _ = child.kill();
            let _ = child.wait();
            return Err("timed out".into());
        }
        thread::sleep(Duration::from_millis(100));
    }
}
