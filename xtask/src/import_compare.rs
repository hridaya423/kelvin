//! `cargo xtask import-compare <format> [filter]`: imports every corpus file that the format's plugin reads, with
//! `kicad-cli pcb import` and with Kelvin, and compares the saved boards, the JSON reports, the console output, the
//! exit codes, and the design rules file that an import may write next to its input.
//!
//! KiCad gives every imported item a random uuid, and the board writer orders footprints, zones, and graphics by uuid.
//! The comparison therefore masks uuids and compares the children of the board and of each footprint as multisets.
//! The console of kicad-cli on Windows ends its lines with CR LF; the comparison reads them as LF. A `wxLog` message
//! starts with the time of the run, which the comparison masks.
//! Group members are uuids, so only their count is compared. A render cache is compared by its text and angle: its
//! glyph points come from the font engine, which the `font-hinting` stream compares.
//! A plugin is named by its letters and digits (`eagle`, `easyedajlcedastd`); one that `kicad-cli` reaches only by
//! detection runs with `--format auto`.
//! KiCad's output is cached under `$KELVIN_ORACLE/import-<format>`; delete a file's directory there to refresh it.

use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::time::Duration;
use std::{env, fs};

use kelvin_engine::import::common::pcbnew_jobs_handler::PLUGINS;
use kelvin_engine::sexpr::{self, Node};
use serde_json::Value;

const OUTPUTS: [&str; 5] = ["board.kicad_pcb", "report.json", "stdout.txt", "stderr.txt", "code.txt"];
const INPUT_TOKEN: &str = "<input>";
const OUTPUT_TOKEN: &str = "<output>";
const RULES_FILE: &str = "rules.kicad_dru";

pub fn compare(args: &[&str]) -> ExitCode {
    let Some(format) = args.first() else {
        eprintln!("usage: cargo xtask import-compare <format> [filter]");
        return ExitCode::FAILURE;
    };
    let Some(plugin) = PLUGINS.iter().find(|p| slug(p.name) == slug(format)) else {
        eprintln!("no ported importer for format '{format}'");
        return ExitCode::FAILURE;
    };
    let format = &slug(plugin.name);
    let cli_format = plugin.format.json_value().as_str().expect("a format has a name").to_string();
    let filter = args.get(1);
    let ref_root = PathBuf::from(env::var("KELVIN_REF").expect("KELVIN_REF is set in .cargo/config.toml")).join("kicad");
    let root = PathBuf::from(env::var("KELVIN_ORACLE").expect("KELVIN_ORACLE is set in .cargo/config.toml")).join(format!("import-{format}"));
    let files: Vec<PathBuf> = corpus_files(&ref_root)
        .into_iter()
        .filter(|path| (plugin.can_read_board)(path))
        .filter(|path| filter.is_none_or(|f| path.to_string_lossy().replace('\\', "/").contains(f)))
        .collect();
    let (mut equal, mut failed) = (0, Vec::new());
    for path in &files {
        let relative = path.strip_prefix(&ref_root).expect("corpus files are under the reference root");
        let shown = relative.to_string_lossy().replace('\\', "/");
        let oracle = root.join("kicad").join(relative);
        if !OUTPUTS.iter().all(|name| oracle.join(name).exists()) && !run_kicad(&cli_format, path, &oracle, &root.join("work")) {
            failed.push(format!("{shown}: kicad-cli did not finish"));
            continue;
        }
        let ours = root.join("kelvin").join(relative);
        run_kelvin(&cli_format, path, &ours, &root.join("work-kelvin"));
        let differences = differences(&oracle, &ours, &root.join("diff").join(relative));
        if differences.is_empty() {
            equal += 1;
        } else {
            failed.push(format!("{shown}:\n    {}", differences.join("\n    ")));
        }
    }
    println!("import-compare {format}: equal {equal} of {}", files.len());
    for failure in &failed {
        println!("FAIL {failure}");
    }
    if failed.is_empty() { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}

/// A plugin name as a command argument and a directory name: its letters and digits, in lower case.
fn slug(name: &str) -> String {
    name.chars().filter(char::is_ascii_alphanumeric).map(|c| c.to_ascii_lowercase()).collect()
}

fn corpus_files(ref_root: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    let mut pending = vec![ref_root.join("demos"), ref_root.join("qa/data")];
    while let Some(dir) = pending.pop() {
        for entry in fs::read_dir(&dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display())).flatten() {
            let path = entry.path();
            if path.is_dir() {
                pending.push(path);
            } else {
                files.push(path);
            }
        }
    }
    files.sort();
    files
}

/// Copies the input into an empty work directory, so that the rules file an import writes beside it can be found.
fn stage_input(input: &Path, work: &Path) -> PathBuf {
    let _ = fs::remove_dir_all(work);
    fs::create_dir_all(work).expect("create work directory");
    let staged = work.join(input.file_name().expect("an input file has a name"));
    fs::copy(input, &staged).expect("copy input file");
    staged
}

fn import_args(format: &str, input: &Path, out: &Path) -> Vec<String> {
    let path = |p: PathBuf| p.to_string_lossy().into_owned();
    vec![
        "pcb".into(),
        "import".into(),
        "--format".into(),
        format.into(),
        "--report-format".into(),
        "json".into(),
        "--report-file".into(),
        path(out.join("report.json")),
        "-o".into(),
        path(out.join("board.kicad_pcb")),
        path(input.to_path_buf()),
    ]
}

/// Replaces the run's paths, as either tool prints them, with fixed tokens.
fn mask_paths(text: &str, input: &Path, out: &Path) -> String {
    let board = out.join("board.kicad_pcb");
    let mut text = text.replace("
", "
");
    for (path, token) in [(board.as_path(), OUTPUT_TOKEN), (input, INPUT_TOKEN)] {
        let shown = path.to_string_lossy().into_owned();
        text = text.replace(&shown, token).replace(&shown.replace('/', "\\"), token);
    }
    text
}

fn store_outputs(out: &Path, input: &Path, code: i32, stdout: &str, stderr: &str) {
    fs::write(out.join("stdout.txt"), mask_paths(stdout, input, out)).expect("write stdout");
    fs::write(out.join("stderr.txt"), mask_paths(stderr, input, out)).expect("write stderr");
    fs::write(out.join("code.txt"), code.to_string()).expect("write exit code");
    let _ = fs::remove_file(out.join(RULES_FILE));
    if let Ok(rules) = fs::read(input.with_extension("kicad_dru")) {
        fs::write(out.join(RULES_FILE), rules).expect("write rules");
    }
    for name in ["board.kicad_pcb", "report.json"] {
        if !out.join(name).exists() {
            fs::write(out.join(name), "").expect("write empty output");
        }
    }
}

fn run_kicad(format: &str, input: &Path, out: &Path, work: &Path) -> bool {
    let staged = stage_input(input, work);
    let _ = fs::remove_dir_all(out);
    fs::create_dir_all(out).expect("create oracle directory");
    let cli = env::var("KICAD_CLI").expect("KICAD_CLI is set in .cargo/config.toml");
    let (stdout, stderr) = (work.join("stdout.log"), work.join("stderr.log"));
    let mut command = Command::new(cli);
    command.args(import_args(format, &staged, out));
    command.stdin(Stdio::null());
    command.stdout(fs::File::create(&stdout).expect("create stdout log"));
    command.stderr(fs::File::create(&stderr).expect("create stderr log"));
    let Some(code) = run_with_timeout(&mut command, Duration::from_secs(300)) else {
        let _ = fs::remove_dir_all(work);
        return false;
    };
    let read = |p: &Path| String::from_utf8_lossy(&fs::read(p).unwrap_or_default()).into_owned();
    store_outputs(out, &staged, code, &read(&stdout), &read(&stderr));
    let _ = fs::remove_dir_all(work);
    true
}

fn run_with_timeout(command: &mut Command, limit: Duration) -> Option<i32> {
    let mut child = command.spawn().ok()?;
    let started = std::time::Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return Some(status.code().unwrap_or(-1)),
            Ok(None) if started.elapsed() < limit => std::thread::sleep(Duration::from_millis(200)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    }
}

fn run_kelvin(format: &str, input: &Path, out: &Path, work: &Path) {
    let staged = stage_input(input, work);
    let _ = fs::remove_dir_all(out);
    fs::create_dir_all(out).expect("create output directory");
    let argv: Vec<String> = std::iter::once("kelvin".to_string()).chain(import_args(format, &staged, out)).collect();
    match std::panic::catch_unwind(|| kelvin_cli::cli::execute(&argv)) {
        Ok(outcome) => store_outputs(out, &staged, outcome.code, &outcome.stdout, &outcome.stderr),
        Err(_) => store_outputs(out, &staged, -1, "", "panicked\n"),
    }
    let _ = fs::remove_dir_all(work);
}

/// Replaces the `HH:MM:SS: ` that `wxLog` puts before each message with a fixed token.
fn mask_log_times(text: &str) -> String {
    let stamped = |line: &str| {
        let bytes = line.as_bytes();
        bytes.len() >= 10
            && [0, 1, 3, 4, 6, 7].iter().all(|&i| bytes[i].is_ascii_digit())
            && bytes[2] == b':'
            && bytes[5] == b':'
            && &bytes[8..10] == b": "
    };
    text.split_inclusive('\n').map(|line| if stamped(line) { format!("<time>{}", &line[8..]) } else { line.to_string() }).collect()
}

fn differences(oracle: &Path, ours: &Path, diff_dir: &Path) -> Vec<String> {
    let read = |dir: &Path, name: &str| String::from_utf8_lossy(&fs::read(dir.join(name)).unwrap_or_default()).into_owned();
    let mut found = Vec::new();
    for name in ["code.txt", "stdout.txt", "stderr.txt", RULES_FILE] {
        let (theirs, mine) = (mask_log_times(&read(oracle, name).replace("\r\n", "\n")), mask_log_times(&read(ours, name)));
        if theirs != mine {
            found.push(format!("{name}: kicad {theirs:?}, kelvin {mine:?}"));
        }
    }
    let json = |text: String| serde_json::from_str::<Value>(&text).unwrap_or(Value::String(text));
    if json(read(oracle, "report.json")) != json(read(ours, "report.json")) {
        found.push("report.json differs".to_string());
    }
    let (theirs, mine) = (canonical_board(&read(oracle, "board.kicad_pcb")), canonical_board(&read(ours, "board.kicad_pcb")));
    if theirs != mine {
        let _ = fs::create_dir_all(diff_dir);
        let _ = fs::write(diff_dir.join("kicad.txt"), theirs.join("\n"));
        let _ = fs::write(diff_dir.join("kelvin.txt"), mine.join("\n"));
        let (only_theirs, only_mine) = multiset_difference(&theirs, &mine);
        found.push(format!(
            "board: {} lines only in kicad, {} only in kelvin; canonical forms in {}",
            only_theirs.len(),
            only_mine.len(),
            diff_dir.display()
        ));
        for line in only_theirs.iter().take(3) {
            found.push(format!("  kicad:  {}", shorten(line)));
        }
        for line in only_mine.iter().take(3) {
            found.push(format!("  kelvin: {}", shorten(line)));
        }
    }
    found
}

fn shorten(line: &str) -> String {
    if line.chars().count() <= 300 { line.to_string() } else { format!("{}...", line.chars().take(300).collect::<String>()) }
}

fn multiset_difference(a: &[String], b: &[String]) -> (Vec<String>, Vec<String>) {
    let (mut a, mut b) = (a.to_vec(), b.to_vec());
    a.sort();
    b.sort();
    let (mut only_a, mut only_b) = (Vec::new(), Vec::new());
    let (mut i, mut j) = (0, 0);
    while i < a.len() || j < b.len() {
        match (a.get(i), b.get(j)) {
            (Some(x), Some(y)) if x == y => (i, j) = (i + 1, j + 1),
            (Some(x), Some(y)) if x < y => {
                only_a.push(x.clone());
                i += 1;
            }
            (Some(_), Some(y)) => {
                only_b.push(y.clone());
                j += 1;
            }
            (Some(x), None) => {
                only_a.push(x.clone());
                i += 1;
            }
            (None, Some(y)) => {
                only_b.push(y.clone());
                j += 1;
            }
            (None, None) => unreachable!(),
        }
    }
    (only_a, only_b)
}

/// One line per child of the board, sorted; a footprint is one line whose children are sorted.
fn canonical_board(text: &str) -> Vec<String> {
    let Ok(root) = sexpr::parse(text) else { return vec![text.to_string()] };
    let board = if root.name() == "kicad_pcb" { &root } else { root.child("kicad_pcb").unwrap_or(&root) };
    let mut lines: Vec<String> = board.args().iter().map(canonical).collect();
    lines.sort();
    lines
}

fn canonical(node: &Node) -> String {
    match node {
        Node::Atom(atom) if atom.quoted => format!("\"{}\"", atom.raw),
        Node::Atom(atom) => atom.raw.to_string(),
        Node::List(list) if matches!(list.name(), "uuid" | "tstamp") => format!("({} *)", list.name()),
        Node::List(list) if list.name() == "members" => format!("(members{})", " *".repeat(list.args().len())),
        Node::List(list) if list.name() == "render_cache" => {
            format!("(render_cache {})", list.args().iter().take(2).map(canonical).collect::<Vec<_>>().join(" "))
        }
        Node::List(list) => {
            let mut items: Vec<String> = list.args().iter().map(canonical).collect();
            if list.name() == "footprint" {
                items.sort();
            }
            format!("({} {})", list.name(), items.join(" "))
        }
    }
}
