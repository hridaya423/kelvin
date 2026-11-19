//! `cargo xtask import-compare <format> [filter]`: imports every corpus file that the format's plugins read, with
//! kicad-cli and with Kelvin, and compares the results. The hand-written inputs in `xtask/fixtures/import` join the
//! corpus, for code that no corpus file reaches. A board goes through `pcb import`: the comparison covers the
//! saved board, the JSON report, the console output, the exit code, and the design rules file that an import may write
//! next to its input. A footprint library goes through `fp upgrade --output <dir>.pretty`: the comparison covers the
//! console output, the exit code, and every footprint file of the new library. A symbol library goes through
//! `sym upgrade --output <file>.kicad_sym`: the comparison covers the console output, the exit code, and the new library
//! file, byte for byte. A footprint library's results are kept under its path with `.fp` appended and a symbol
//! library's with `.sym`, because one file can be a board and a library.
//!
//! KiCad gives every imported item a random uuid, and the board writer orders footprints, zones, and graphics by uuid.
//! The comparison therefore masks uuids and compares the children of the board and of each footprint as multisets.
//! The console of kicad-cli on Windows ends its lines with CR LF; the comparison reads them as LF. A `wxLog` message
//! starts with the time of the run, which the comparison masks.
//! A random (version 4) uuid inside a string is masked; a uuid that an importer derives from its source is compared.
//! Group members are sorted. Render caches come from two font rasterisers: the comparison keeps their text, angle
//! and polygon sizes, and their points must agree within `RENDER_CACHE_TOLERANCE` millimetres.
//! A plugin is named by its letters and digits (`eagle`, `easyedajlcedastd`) or by its `--format` value; one that
//! `kicad-cli` reaches only by detection runs with `--format auto`.
//! A case where kicad-cli dies of an access violation counts apart: its exit code is not compared, and Kelvin's library
//! must hold every footprint file that kicad-cli wrote before it died, equal.
//! KiCad's output is cached under `$KELVIN_ORACLE/import-<format>`; delete a file's directory there to refresh it.

use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::time::Duration;
use std::{env, fs};

use kelvin_engine::import::common::eeschema_jobs_handler::SYMBOL_LIBRARY_PLUGINS;
use kelvin_engine::import::common::pcbnew_jobs_handler::{ImportPlugin, LIBRARY_PLUGINS, PLUGINS};
use kelvin_engine::jobs::ImportFormat;
use kelvin_engine::sexpr::{self, List, Node};
use serde_json::Value;

const CONSOLE: [&str; 3] = ["stdout.txt", "stderr.txt", "code.txt"];
/// The exit code of kicad-cli on Windows when it dies of an access violation (0xC0000005).
const KICAD_CRASH: &str = "-1073741819";
const BOARD: &str = "board.kicad_pcb";
const REPORT: &str = "report.json";
const LIBRARY: &str = "lib.pretty";
const SYMBOL_LIBRARY: &str = "lib.kicad_sym";
const RULES_FILE: &str = "rules.kicad_dru";
const INPUT_TOKEN: &str = "<input>";
const OUTPUT_TOKEN: &str = "<output>";
const RENDER_CACHE_TOLERANCE: f64 = 0.025;

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Board,
    Library,
    SymbolLibrary,
}

pub fn compare(args: &[&str]) -> ExitCode {
    let Some(format) = args.first() else {
        eprintln!("usage: cargo xtask import-compare <format> [filter]");
        return ExitCode::FAILURE;
    };
    let named = |p: &&ImportPlugin| {
        slug(p.name) == slug(format) || (p.format != ImportFormat::Auto && p.format.json_value().as_str() == Some(*format))
    };
    let plugin = PLUGINS.iter().find(named);
    let symbol_library = match plugin {
        Some(plugin) => SYMBOL_LIBRARY_PLUGINS.iter().find(|p| p.name == plugin.name),
        None => SYMBOL_LIBRARY_PLUGINS.iter().find(|p| slug(p.name) == slug(format)),
    };
    let Some(name) = plugin.map(|p| p.name).or(symbol_library.map(|p| p.name)) else {
        eprintln!("no ported importer for format '{format}'");
        return ExitCode::FAILURE;
    };
    let format = &slug(name);
    let library = LIBRARY_PLUGINS.iter().find(|p| p.name == name);
    let cli_format = plugin.map_or(String::new(), |p| p.format.json_value().as_str().expect("a format has a name").to_string());
    let filter = args.get(1);
    let ref_root = PathBuf::from(env::var("KELVIN_REF").expect("KELVIN_REF is set in .cargo/config.toml")).join("kicad");
    let root = PathBuf::from(env::var("KELVIN_ORACLE").expect("KELVIN_ORACLE is set in .cargo/config.toml")).join(format!("import-{format}"));
    let cases: Vec<(PathBuf, Kind)> = corpus_files(&ref_root)
        .into_iter()
        .filter(|path| filter.is_none_or(|f| path.to_string_lossy().replace('\\', "/").contains(f)))
        .flat_map(|path| {
            let mut kinds = Vec::new();
            if plugin.is_some_and(|p| (p.can_read_board)(&path)) {
                kinds.push((path.clone(), Kind::Board));
            }
            if library.is_some_and(|l| (l.can_read_library)(&path)) {
                kinds.push((path.clone(), Kind::Library));
            }
            if symbol_library.is_some_and(|l| (l.can_read_library)(&path)) {
                kinds.push((path, Kind::SymbolLibrary));
            }
            kinds
        })
        .collect();
    let (mut equal, mut failed, mut crashed_cases) = (0, Vec::new(), Vec::new());
    for (path, kind) in &cases {
        let mut relative = path
            .strip_prefix(&ref_root)
            .or_else(|_| path.strip_prefix(env!("CARGO_MANIFEST_DIR")))
            .expect("corpus files are under the reference root or the fixtures")
            .as_os_str()
            .to_owned();
        match kind {
            Kind::Board => {}
            Kind::Library => relative.push(".fp"),
            Kind::SymbolLibrary => relative.push(".sym"),
        }
        let relative = Path::new(&relative);
        let shown = relative.to_string_lossy().replace('\\', "/");
        let oracle = root.join("kicad").join(relative);
        if !CONSOLE.iter().all(|name| oracle.join(name).exists()) && !run_kicad(&cli_format, *kind, path, &oracle, &root.join("work")) {
            failed.push(format!("{shown}: kicad-cli did not finish"));
            continue;
        }
        let ours = root.join("kelvin").join(relative);
        run_kelvin(&cli_format, *kind, path, &ours, &root.join("work-kelvin"));
        let crashed = read_text(&oracle.join("code.txt")).trim() == KICAD_CRASH;
        let differences = differences(*kind, &oracle, &ours, &root.join("diff").join(relative), crashed);
        if differences.is_empty() && crashed {
            crashed_cases.push(shown);
        } else if differences.is_empty() {
            equal += 1;
        } else {
            failed.push(format!("{shown}:\n    {}", differences.join("\n    ")));
        }
    }
    let count = |k: Kind| cases.iter().filter(|(_, kind)| *kind == k).count();
    println!(
        "import-compare {format}: equal {equal} of {} ({} boards, {} footprint libraries, {} symbol libraries)",
        cases.len(),
        count(Kind::Board),
        count(Kind::Library),
        count(Kind::SymbolLibrary)
    );
    if !crashed_cases.is_empty() {
        println!("kicad-cli crashed on {}; Kelvin's output holds everything it wrote before:", crashed_cases.len());
    }
    for case in &crashed_cases {
        println!("CRASH {case}");
    }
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
    let mut pending = vec![ref_root.join("demos"), ref_root.join("qa/data"), Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/import")];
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

/// Copies the input into an empty work directory, so that the rules file an import writes beside it can be found. A
/// symbol library takes the `.csa` files of its folder along: a CADSTAR parts library reads the schematic archive
/// beside it (`SCH_IO_CADSTAR_ARCHIVE::ensureLoadedLibrary`).
fn stage_input(kind: Kind, input: &Path, work: &Path) -> PathBuf {
    let _ = fs::remove_dir_all(work);
    fs::create_dir_all(work).expect("create work directory");
    let staged = work.join(input.file_name().expect("an input file has a name"));
    fs::copy(input, &staged).expect("copy input file");
    if kind == Kind::SymbolLibrary {
        let folder = input.parent().expect("an input file has a folder");
        for entry in fs::read_dir(folder).expect("read input folder").flatten() {
            let path = entry.path();
            if path.is_file() && path.extension().is_some_and(|e| e.eq_ignore_ascii_case("csa")) {
                fs::copy(&path, work.join(entry.file_name())).expect("copy schematic archive");
            }
        }
    }
    staged
}

fn output_path(kind: Kind, out: &Path) -> PathBuf {
    out.join(match kind {
        Kind::Board => BOARD,
        Kind::Library => LIBRARY,
        Kind::SymbolLibrary => SYMBOL_LIBRARY,
    })
}

fn cli_args(format: &str, kind: Kind, input: &Path, out: &Path) -> Vec<String> {
    let path = |p: &Path| p.to_string_lossy().into_owned();
    let mut args: Vec<String> = match kind {
        Kind::Board => ["pcb", "import", "--format", format, "--report-format", "json", "--report-file"]
            .into_iter()
            .map(str::to_string)
            .chain([path(&out.join(REPORT)), "-o".to_string()])
            .collect(),
        Kind::Library => vec!["fp".into(), "upgrade".into(), "--output".into()],
        Kind::SymbolLibrary => vec!["sym".into(), "upgrade".into(), "--output".into()],
    };
    args.push(path(&output_path(kind, out)));
    args.push(path(input));
    args
}

/// Replaces the run's paths, as either tool prints them, with fixed tokens.
fn mask_paths(text: &str, input: &Path, output: &Path) -> String {
    let mut text = text.to_string();
    for (path, token) in [(output, OUTPUT_TOKEN), (input, INPUT_TOKEN)] {
        let shown = path.to_string_lossy().into_owned();
        text = text.replace(&shown, token).replace(&shown.replace('/', "\\"), token);
    }
    text
}

fn store_outputs(kind: Kind, out: &Path, input: &Path, code: i32, stdout: &str, stderr: &str) {
    let output = output_path(kind, out);
    fs::write(out.join("stdout.txt"), mask_paths(stdout, input, &output)).expect("write stdout");
    fs::write(out.join("stderr.txt"), mask_paths(stderr, input, &output)).expect("write stderr");
    fs::write(out.join("code.txt"), code.to_string()).expect("write exit code");
    let _ = fs::remove_file(out.join(RULES_FILE));
    if let Ok(rules) = fs::read(input.with_extension("kicad_dru")) {
        fs::write(out.join(RULES_FILE), rules).expect("write rules");
    }
}

fn run_kicad(format: &str, kind: Kind, input: &Path, out: &Path, work: &Path) -> bool {
    let staged = stage_input(kind, input, work);
    let _ = fs::remove_dir_all(out);
    fs::create_dir_all(out).expect("create oracle directory");
    let cli = env::var("KICAD_CLI").expect("KICAD_CLI is set in .cargo/config.toml");
    let (stdout, stderr) = (work.join("stdout.log"), work.join("stderr.log"));
    let mut command = Command::new(cli);
    command.args(cli_args(format, kind, &staged, out));
    command.stdin(Stdio::null());
    command.stdout(fs::File::create(&stdout).expect("create stdout log"));
    command.stderr(fs::File::create(&stderr).expect("create stderr log"));
    let Some(code) = run_with_timeout(&mut command, Duration::from_secs(300)) else {
        let _ = fs::remove_dir_all(work);
        return false;
    };
    let read = |p: &Path| String::from_utf8_lossy(&fs::read(p).unwrap_or_default()).into_owned();
    store_outputs(kind, out, &staged, code, &read(&stdout), &read(&stderr));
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

fn run_kelvin(format: &str, kind: Kind, input: &Path, out: &Path, work: &Path) {
    let staged = stage_input(kind, input, work);
    let _ = fs::remove_dir_all(out);
    fs::create_dir_all(out).expect("create output directory");
    let argv: Vec<String> = std::iter::once("kelvin".to_string()).chain(cli_args(format, kind, &staged, out)).collect();
    match std::panic::catch_unwind(|| kelvin_cli::cli::execute(&argv)) {
        Ok(outcome) => store_outputs(kind, out, &staged, outcome.code, &outcome.stdout, &outcome.stderr),
        Err(_) => store_outputs(kind, out, &staged, -1, "", "panicked\n"),
    }
    let _ = fs::remove_dir_all(work);
}

/// Replaces the local time that wxLog writes in front of each line, `HH:MM:SS: `, with a fixed token.
fn mask_clock(text: &str) -> String {
    text.split_inclusive('\n')
        .map(|line| {
            let b = line.as_bytes();
            let clock = b.len() >= 10
                && [0, 1, 3, 4, 6, 7].iter().all(|&i| b[i].is_ascii_digit())
                && b[2] == b':'
                && b[5] == b':'
                && &b[8..10] == b": ";
            if clock { format!("<clock>{}", &line[8..]) } else { line.to_string() }
        })
        .collect()
}

fn read_text(path: &Path) -> String {
    String::from_utf8_lossy(&fs::read(path).unwrap_or_default()).into_owned()
}

fn differences(kind: Kind, oracle: &Path, ours: &Path, diff_dir: &Path, crashed: bool) -> Vec<String> {
    let mut found = Vec::new();
    for name in CONSOLE.iter().copied().chain([RULES_FILE]).filter(|&name| !(crashed && name == "code.txt")) {
        let (theirs, mine) = (mask_clock(&read_text(&oracle.join(name)).replace("\r\n", "\n")), mask_clock(&read_text(&ours.join(name))));
        if theirs != mine {
            found.push(format!("{name}: kicad {theirs:?}, kelvin {mine:?}"));
        }
    }
    match kind {
        Kind::Board => {
            let json = |text: String| serde_json::from_str::<Value>(&text).unwrap_or(Value::String(text));
            if json(read_text(&oracle.join(REPORT))) != json(read_text(&ours.join(REPORT))) {
                found.push("report.json differs".to_string());
            }
            let (theirs, mine) = (read_text(&oracle.join(BOARD)), read_text(&ours.join(BOARD)));
            found.extend(render_cache_differences(&theirs, &mine));
            compare_canonical("board", &canonical_children(&theirs), &canonical_children(&mine), diff_dir, &mut found);
        }
        Kind::Library => {
            let (theirs, mine) = (library_files(&oracle.join(LIBRARY)), library_files(&ours.join(LIBRARY)));
            let missing = if crashed { theirs.keys().any(|name| !mine.contains_key(name)) } else { theirs.keys().ne(mine.keys()) };
            if missing {
                found.push(format!("footprint files: kicad {:?}, kelvin {:?}", theirs.keys().collect::<Vec<_>>(), mine.keys().collect::<Vec<_>>()));
            }
            for (name, text) in &theirs {
                if let Some(ours) = mine.get(name) {
                    compare_canonical(name, &canonical_children(text), &canonical_children(ours), &diff_dir.join(name), &mut found);
                }
            }
        }
        Kind::SymbolLibrary => {
            let (theirs, mine) = (read_text(&oracle.join(SYMBOL_LIBRARY)).replace("\r\n", "\n"), read_text(&ours.join(SYMBOL_LIBRARY)));
            if theirs != mine {
                let _ = fs::create_dir_all(diff_dir);
                let _ = fs::write(diff_dir.join("kicad.kicad_sym"), &theirs);
                let _ = fs::write(diff_dir.join("kelvin.kicad_sym"), &mine);
                found.push(format!("{SYMBOL_LIBRARY} differs; see {}", diff_dir.display()));
            }
        }
    }
    found
}

fn library_files(dir: &Path) -> std::collections::BTreeMap<String, String> {
    let Ok(entries) = fs::read_dir(dir) else { return Default::default() };
    entries.flatten().map(|e| (e.file_name().to_string_lossy().into_owned(), read_text(&e.path()))).collect()
}

fn compare_canonical(what: &str, theirs: &[String], mine: &[String], diff_dir: &Path, found: &mut Vec<String>) {
    if theirs == mine {
        return;
    }
    let _ = fs::create_dir_all(diff_dir);
    let _ = fs::write(diff_dir.join("kicad.txt"), theirs.join("\n"));
    let _ = fs::write(diff_dir.join("kelvin.txt"), mine.join("\n"));
    let (only_theirs, only_mine) = multiset_difference(theirs, mine);
    found.push(format!(
        "{what}: {} lines only in kicad, {} only in kelvin; canonical forms in {}",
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

pub(crate) fn shorten(line: &str) -> String {
    if line.chars().count() <= 300 { line.to_string() } else { format!("{}...", line.chars().take(300).collect::<String>()) }
}

pub(crate) fn multiset_difference(a: &[String], b: &[String]) -> (Vec<String>, Vec<String>) {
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

/// One line per child of the file's root list, sorted; a footprint inside is one line whose children are sorted.
pub(crate) fn canonical_children(text: &str) -> Vec<String> {
    let Ok(root) = sexpr::parse(text) else { return vec![text.to_string()] };
    let top = if root.name().is_empty() { root.children().next().unwrap_or(&root) } else { &root };
    let mut lines: Vec<String> = top.args().iter().map(canonical).collect();
    lines.sort();
    lines
}

fn canonical(node: &Node) -> String {
    match node {
        Node::Atom(atom) if atom.quoted => format!("\"{}\"", mask_uuid4(atom.raw)),
        Node::Atom(atom) => mask_uuid4(atom.raw),
        Node::List(list) if matches!(list.name(), "uuid" | "tstamp") => format!("({} *)", list.name()),
        Node::List(list) if list.name() == "render_cache" => {
            let (head, polygons) = render_cache(list);
            let sizes: Vec<usize> = polygons.iter().map(Vec::len).collect();
            format!("(render_cache {head} {sizes:?})")
        }
        Node::List(list) => {
            let mut items: Vec<String> = list.args().iter().map(canonical).collect();
            if matches!(list.name(), "footprint" | "group" | "members") {
                items.sort();
            }
            format!("({} {})", list.name(), items.join(" "))
        }
    }
}

/// Masks each random (version 4) uuid inside a string, such as the first part of a footprint path or a generator
/// member. A uuid that an importer derives from its source keeps its value.
fn mask_uuid4(text: &str) -> String {
    let is_uuid4 = |w: &[u8]| {
        w.iter().enumerate().all(|(i, &b)| if matches!(i, 8 | 13 | 18 | 23) { b == b'-' } else { b.is_ascii_hexdigit() })
            && w[14] == b'4'
            && matches!(w[19].to_ascii_lowercase(), b'8' | b'9' | b'a' | b'b')
    };
    let bytes = text.as_bytes();
    let mut out = String::with_capacity(text.len());
    let mut index = 0;
    while index < bytes.len() {
        if index + 36 <= bytes.len() && is_uuid4(&bytes[index..index + 36]) {
            out.push_str("<uuid4>");
            index += 36;
        } else {
            let ch = text[index..].chars().next().expect("index is on a char boundary");
            out.push(ch);
            index += ch.len_utf8();
        }
    }
    out
}

type RenderCache = (String, Vec<Vec<(f64, f64)>>);

fn render_cache(list: &List) -> RenderCache {
    let head: Vec<String> = list.args().iter().take(2).map(canonical).collect();
    let mut polygons = Vec::new();
    for polygon in list.children().filter(|c| c.name() == "polygon") {
        let mut points = Vec::new();
        for xy in polygon.children().filter(|c| c.name() == "pts").flat_map(List::children) {
            if let (Some(x), Some(y)) = (xy.atom(0).and_then(|a| a.f64()), xy.atom(1).and_then(|a| a.f64())) {
                points.push((x, y));
            }
        }
        polygons.push(points);
    }
    (head.join(" "), polygons)
}

fn collect_render_caches(list: &List, caches: &mut Vec<RenderCache>) {
    for child in list.children() {
        if child.name() == "render_cache" {
            caches.push(render_cache(child));
        } else {
            collect_render_caches(child, caches);
        }
    }
}

/// The render caches of both boards, paired in the order of their text, angle and first point, must agree within
/// `RENDER_CACHE_TOLERANCE`. The board comparison has already checked their text and polygon sizes.
fn render_cache_differences(theirs: &str, mine: &str) -> Vec<String> {
    let caches = |text: &str| {
        let mut caches = Vec::new();
        if let Ok(root) = sexpr::parse(text) {
            collect_render_caches(&root, &mut caches);
        }
        let first = |c: &RenderCache| c.1.first().and_then(|p| p.first()).map_or((0, 0), |p| ((p.0 * 10.0).round() as i64, (p.1 * 10.0).round() as i64));
        caches.sort_by(|a, b| a.0.cmp(&b.0).then(first(a).cmp(&first(b))));
        caches
    };
    let (theirs, mine) = (caches(theirs), caches(mine));
    let mut largest = 0.0f64;
    for (a, b) in theirs.iter().zip(&mine) {
        for (p, q) in a.1.iter().flatten().zip(b.1.iter().flatten()) {
            largest = largest.max((p.0 - q.0).abs()).max((p.1 - q.1).abs());
        }
    }
    if largest > RENDER_CACHE_TOLERANCE {
        return vec![format!("render caches: a point differs by {largest:.4} mm, more than {RENDER_CACHE_TOLERANCE} mm")];
    }
    Vec::new()
}
