use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::time::{Duration, Instant};
use std::{env, fs, thread};

use kelvin_engine::pcb::{self, footprint::LibId};

const CURRENT_VERSION: &str = "(version 20260206)";
const KICAD_CLI_TIMEOUT: Duration = Duration::from_secs(600);

enum Outcome {
    Identical,
    Different(String),
    Error(String),
}

/// Re-saves every corpus board and footprint and compares the result with what KiCad 10 writes.
pub fn pcb_roundtrip(filter: Option<&str>) -> ExitCode {
    let ref_root = PathBuf::from(env::var("KELVIN_REF").expect("KELVIN_REF is set in .cargo/config.toml")).join("kicad");
    let oracle_root = PathBuf::from(env::var("KELVIN_ORACLE").expect("KELVIN_ORACLE is set in .cargo/config.toml")).join("upgrade");
    let (mut identical, mut different, mut errors) = (0, Vec::new(), Vec::new());
    for path in super::corpus(&["kicad_pcb", "kicad_mod"]) {
        let relative = path.strip_prefix(&ref_root).expect("corpus files are under the reference root").to_path_buf();
        let shown = relative.to_string_lossy().replace('\\', "/");
        if filter.is_some_and(|f| !shown.contains(f)) {
            continue;
        }
        match check(&path, &relative, &oracle_root) {
            Outcome::Identical => identical += 1,
            Outcome::Different(reason) => different.push((shown, reason)),
            Outcome::Error(reason) => errors.push((shown, reason)),
        }
    }
    println!("identical: {identical}, different: {}, error: {}", different.len(), errors.len());
    for (path, reason) in &different {
        println!("DIFF {path}: {reason}");
    }
    for (path, reason) in &errors {
        println!("ERROR {path}: {reason}");
    }
    if different.is_empty() && errors.is_empty() { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}

fn check(path: &Path, relative: &Path, oracle_root: &Path) -> Outcome {
    let source = match fs::read(path) {
        Ok(bytes) => String::from_utf8_lossy(&bytes).into_owned(),
        Err(e) => return Outcome::Error(e.to_string()),
    };
    let is_board = path.extension().is_some_and(|e| e == "kicad_pcb");
    let expected = if source.contains(CURRENT_VERSION) && source.contains("(generator_version \"10.0\")") {
        source.clone()
    } else {
        match upgraded(path, relative, oracle_root, is_board) {
            Ok(text) => text,
            Err(e) => return Outcome::Error(format!("kicad-cli: {e}")),
        }
    };
    let started = Instant::now();
    let written = if is_board {
        match pcb::parse_board(&source) {
            Ok(board) => {
                let parsed = started.elapsed();
                let text = pcb::write_board(&board);
                if source.len() > 10_000_000 {
                    println!("TIME {}: parse {:?}, write {:?}", relative.display(), parsed, started.elapsed() - parsed);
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
    let (expected, written) = (mask_new_uuids(&expected, &known), mask_new_uuids(&written, &known));
    if expected == written {
        return Outcome::Identical;
    }
    let line = expected.lines().zip(written.lines()).position(|(a, b)| a != b).unwrap_or_else(|| expected.lines().count().min(written.lines().count()));
    let want = expected.lines().nth(line).unwrap_or("<end>");
    let got = written.lines().nth(line).unwrap_or("<end>");
    Outcome::Different(format!("line {}: want `{}` got `{}`", line + 1, want.trim(), got.trim()))
}

fn uuids(text: &str) -> impl Iterator<Item = &str> {
    text.match_indices("(uuid \"").map(move |(at, m)| {
        let rest = &text[at + m.len()..];
        &rest[..rest.find('"').unwrap_or(0)]
    })
}

/// Replaces each UUID that the source does not contain: KiCad makes those at random while it loads.
fn mask_new_uuids(text: &str, known: &HashSet<&str>) -> String {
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

/// What `kicad-cli pcb upgrade` or `fp upgrade` writes for the file, cached under the oracle directory.
fn upgraded(path: &Path, relative: &Path, oracle_root: &Path, is_board: bool) -> Result<String, String> {
    let copy = oracle_root.join(relative);
    let done = copy.with_extension(format!("{}.done", copy.extension().expect("an extension").to_string_lossy()));
    let result = if is_board { copy.clone() } else { copy.with_extension("out").join(copy.file_name().expect("a file name")) };
    if !done.exists() {
        let dir = copy.parent().expect("a parent directory");
        fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        fs::copy(path, &copy).map_err(|e| e.to_string())?;
        let cli = env::var("KICAD_CLI").expect("KICAD_CLI is set in .cargo/config.toml");
        let mut command = Command::new(cli);
        if is_board {
            let stem = path.file_stem().expect("a file name");
            for sibling in ["kicad_pro", "kicad_prl", "kicad_dru"] {
                let from = path.with_extension(sibling);
                if from.exists() {
                    fs::copy(&from, dir.join(stem).with_extension(sibling)).map_err(|e| e.to_string())?;
                }
            }
            command.args(["pcb", "upgrade", "--force"]).arg(&copy);
        } else {
            let out_dir = copy.with_extension("out");
            fs::create_dir_all(&out_dir).map_err(|e| e.to_string())?;
            command.args(["fp", "upgrade", "--force", "--output"]).arg(&out_dir).arg(&copy);
        }
        run_with_timeout(command)?;
        fs::write(&done, "").map_err(|e| e.to_string())?;
    }
    let bytes = fs::read(&result).map_err(|e| format!("{}: {e}", result.display()))?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

fn run_with_timeout(mut command: Command) -> Result<(), String> {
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
