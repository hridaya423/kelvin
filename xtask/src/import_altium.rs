//! `cargo xtask import-compare altium [filter]`: imports every Altium board of the corpus copy under
//! `$KELVIN_ORACLE/import-altium/src` with Kelvin and compares the result with the cached `kicad-cli pcb import`
//! output in `out/` (run `scripts/oracle.sh` there to fill it). The comparison covers the saved board, the JSON
//! report, the console output and the exit code.
//!
//! KiCad gives every imported item a random version-4 uuid and orders the board's items by uuid. The comparison
//! masks version-4 uuids only, so a uuid that the importer derives from the source must be equal, and it compares the
//! children of the board and of each footprint as multisets. `wxLog` lines start with a time stamp, which is masked.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::{env, fs};

use kelvin_engine::sexpr::{self, Node};
use serde_json::Value;

const EXTENSIONS: [&str; 4] = ["pcbdoc", "cspcbdoc", "cmpcbdoc", "swpcbdoc"];
const UUID4_TOKEN: &str = "<uuid4>";

pub fn compare(args: &[&str]) -> ExitCode {
    let filter = args.first();
    let root = PathBuf::from(env::var("KELVIN_ORACLE").expect("KELVIN_ORACLE is set in .cargo/config.toml")).join("import-altium");
    let exit_codes = oracle_exit_codes(&root.join("oracle-run.log"));
    let cases: Vec<String> = source_files(&root.join("src"))
        .into_iter()
        .filter(|relative| filter.is_none_or(|f| relative.contains(f)))
        .collect();
    let kelvin_dir = root.join("kelvin");
    let _ = fs::create_dir_all(&kelvin_dir);
    env::set_current_dir(&root).expect("enter the oracle directory");
    let (mut equal, mut failed) = (0, Vec::new());
    for relative in &cases {
        let name = relative.trim_start_matches("./").replace('/', "__");
        let Some(code) = exit_codes.get(&name) else {
            failed.push(format!("{name}: no kicad-cli run in oracle-run.log"));
            continue;
        };
        let differences = compare_case(&root, relative, &name, *code);
        if differences.is_empty() {
            equal += 1;
        } else {
            failed.push(format!("{name}:\n    {}", differences.join("\n    ")));
        }
    }
    println!("import-compare altium: equal {equal} of {} boards", cases.len());
    for failure in &failed {
        println!("FAIL {failure}");
    }
    if failed.is_empty() { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}

/// The board files as `scripts/oracle.sh` lists them: `./<path>` under `src`, sorted.
fn source_files(src: &Path) -> Vec<String> {
    let mut files = Vec::new();
    let mut pending = vec![src.to_path_buf()];
    while let Some(dir) = pending.pop() {
        for entry in fs::read_dir(&dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display())).flatten() {
            let path = entry.path();
            if path.is_dir() {
                pending.push(path);
            } else if path.extension().is_some_and(|ext| EXTENSIONS.contains(&ext.to_string_lossy().to_lowercase().as_str())) {
                let relative = path.strip_prefix(src).expect("under src").to_string_lossy().replace('\\', "/");
                files.push(format!("./{relative}"));
            }
        }
    }
    files.sort();
    files
}

fn oracle_exit_codes(log: &Path) -> BTreeMap<String, i32> {
    let text = fs::read_to_string(log).unwrap_or_default();
    text.lines()
        .filter_map(|line| {
            let mut words = line.split_whitespace();
            let (name, run, exit) = (words.next()?, words.next()?, words.next()?);
            (run == "a").then(|| Some((name.to_string(), exit.strip_prefix("exit=")?.parse().ok()?)))?
        })
        .collect()
}

fn read_text(path: &Path) -> String {
    String::from_utf8_lossy(&fs::read(path).unwrap_or_default()).replace("\r\n", "\n")
}

fn compare_case(root: &Path, relative: &str, name: &str, kicad_code: i32) -> Vec<String> {
    let out = |ext: &str| root.join("out").join(format!("{name}.a.{ext}"));
    let ours = |ext: &str| root.join("kelvin").join(format!("{name}.a.{ext}"));
    for ext in ["kicad_pcb", "json"] {
        let _ = fs::remove_file(ours(ext));
    }
    let argv: Vec<String> = [
        "kelvin",
        "pcb",
        "import",
        "--format",
        "altium",
        "--report-format",
        "json",
        "--report-file",
        &format!("kelvin/{name}.a.json"),
        "-o",
        &format!("kelvin/{name}.a.kicad_pcb"),
        &format!("src/{relative}"),
    ]
    .iter()
    .map(|arg| arg.to_string())
    .collect();
    let outcome = match std::panic::catch_unwind(|| kelvin_cli::cli::execute(&argv)) {
        Ok(outcome) => outcome,
        Err(_) => return vec!["kelvin panicked".to_string()],
    };
    let stdout = outcome.stdout.replace("'kelvin/", "'out/");
    let _ = fs::write(ours("stdout"), &stdout);
    let _ = fs::write(ours("stderr"), &outcome.stderr);
    let mut found = Vec::new();
    if kicad_code != outcome.code {
        found.push(format!("exit code: kicad {kicad_code}, kelvin {}", outcome.code));
    }
    let theirs = read_text(&out("stdout"));
    if theirs != stdout {
        found.push(format!("stdout: kicad {theirs:?}, kelvin {stdout:?}"));
    }
    let (theirs, mine) = (mask_log_times(&read_text(&out("stderr"))), mask_log_times(&outcome.stderr));
    if theirs != mine {
        found.push(format!("stderr: kicad {:?}, kelvin {:?}", shorten(&theirs), shorten(&mine)));
    }
    let json = |text: String| serde_json::from_str::<Value>(&text).unwrap_or(Value::String(text));
    let (theirs, mine) = (json(read_text(&out("json"))), json(read_text(&ours("json"))));
    if theirs != mine {
        found.push(format!("report.json: kicad {}, kelvin {}", shorten(&theirs.to_string()), shorten(&mine.to_string())));
    }
    let (theirs, mine) = (read_text(&out("kicad_pcb")), read_text(&ours("kicad_pcb")));
    compare_canonical(&canonical_children(&theirs), &canonical_children(&mine), &root.join("diff").join(name), &mut found);
    found
}

/// `HH:MM:SS: ` at the start of a `wxLog` line.
fn mask_log_times(text: &str) -> String {
    text.lines()
        .map(|line| {
            let bytes = line.as_bytes();
            let stamped = bytes.len() >= 10
                && [0, 1, 3, 4, 6, 7].iter().all(|&i| bytes[i].is_ascii_digit())
                && bytes[2] == b':'
                && bytes[5] == b':'
                && &bytes[8..10] == b": ";
            if stamped { format!("HH:MM:SS{}\n", &line[8..]) } else { format!("{line}\n") }
        })
        .collect()
}

fn shorten(line: &str) -> String {
    if line.chars().count() <= 400 { line.to_string() } else { format!("{}...", line.chars().take(400).collect::<String>()) }
}

fn compare_canonical(theirs: &[String], mine: &[String], diff_dir: &Path, found: &mut Vec<String>) {
    if theirs == mine {
        let _ = fs::remove_dir_all(diff_dir);
        return;
    }
    let _ = fs::create_dir_all(diff_dir);
    let _ = fs::write(diff_dir.join("kicad.txt"), theirs.join("\n"));
    let _ = fs::write(diff_dir.join("kelvin.txt"), mine.join("\n"));
    let (only_theirs, only_mine) = multiset_difference(theirs, mine);
    let _ = fs::write(diff_dir.join("only-kicad.txt"), only_theirs.join("\n"));
    let _ = fs::write(diff_dir.join("only-kelvin.txt"), only_mine.join("\n"));
    found.push(format!(
        "board: {} items only in kicad, {} only in kelvin (of {} and {}); see {}",
        only_theirs.len(),
        only_mine.len(),
        theirs.len(),
        mine.len(),
        diff_dir.display()
    ));
    for line in only_theirs.iter().take(2) {
        found.push(format!("  kicad:  {}", shorten(line)));
    }
    for line in only_mine.iter().take(2) {
        found.push(format!("  kelvin: {}", shorten(line)));
    }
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
fn canonical_children(text: &str) -> Vec<String> {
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
        Node::List(list) => {
            let mut items: Vec<String> = list.args().iter().map(canonical).collect();
            if matches!(list.name(), "footprint" | "members") {
                items.sort();
            }
            format!("({} {})", list.name(), items.join(" "))
        }
    }
}

/// Replaces each version-4 uuid in `text`.
fn mask_uuid4(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = String::with_capacity(text.len());
    let mut index = 0;
    while index < bytes.len() {
        if index + 36 <= bytes.len() && is_uuid4(&bytes[index..index + 36]) {
            out.push_str(UUID4_TOKEN);
            index += 36;
        } else {
            let ch = text[index..].chars().next().expect("index is on a char boundary");
            out.push(ch);
            index += ch.len_utf8();
        }
    }
    out
}

fn is_uuid4(window: &[u8]) -> bool {
    window.iter().enumerate().all(|(i, &b)| if matches!(i, 8 | 13 | 18 | 23) { b == b'-' } else { b.is_ascii_hexdigit() })
        && window[14] == b'4'
        && matches!(window[19].to_ascii_lowercase(), b'8' | b'9' | b'a' | b'b')
}
