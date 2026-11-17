//! `cargo xtask model3d-compare [vrml|vrml-inline] [filter]`: Kelvin's 3D exports against `kicad-cli` on demo boards whose
//! footprint 3D models are removed.
//!
//! Each board is copied to `$KELVIN_ORACLE/3d-model/<name>/` without its `(model ...)` blocks, because kicad-cli
//! spends minutes loading models. kicad-cli runs once per board and its output is kept; Kelvin runs through the same
//! command line. The two VRML files are parsed and compared per material: the multiset of vertices that the
//! triangles use, and the number of triangles. Two coordinates are equal when they differ by at most one unit in the
//! eighth significant digit of the larger one, the precision of the VRML text: at most 2.54 nm for a coordinate under
//! 100 units (254 mm). The report also counts files that are byte-identical.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::time::{Duration, Instant};
use std::{env, fs};

const BOARDS: &[&str] = &[
    "ecc83/ecc83-pp_v2.kicad_pcb",
    "ecc83/ecc83-pp.kicad_pcb",
    "microwave/microwave.kicad_pcb",
    "pic_programmer/pic_programmer.kicad_pcb",
    "interf_u/interf_u.kicad_pcb",
    "complex_hierarchy/complex_hierarchy.kicad_pcb",
    "stickhub/StickHub.kicad_pcb",
    "sonde xilinx/sonde xilinx.kicad_pcb",
    "royalblue54L_feather/nfc_antenna/RoyalBlue54L-NFC-Antenna/RoyalBlue54L-NFC-Antenna.kicad_pcb",
    "multichannel/multichannel_mixer.kicad_pcb",
];

const TIMEOUT: Duration = Duration::from_secs(600);

/// The board text without its `(model ...)` blocks: each block from the start of its line to the end of the line of
/// its closing parenthesis.
fn strip_models(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = String::with_capacity(text.len());
    let mut copied = 0;
    let mut search = 0;
    while let Some(found) = text[search..].find("(model ") {
        let start = search + found;
        let line_start = text[..start].rfind('\n').map_or(0, |i| i + 1);
        let block_start = if text[line_start..start].trim().is_empty() { line_start } else { start };
        let (mut depth, mut i, mut quoted) = (0i32, start, false);
        while i < bytes.len() {
            match bytes[i] {
                b'\\' if quoted => i += 1,
                b'"' => quoted = !quoted,
                b'(' if !quoted => depth += 1,
                b')' if !quoted => {
                    depth -= 1;
                    if depth == 0 {
                        break;
                    }
                }
                _ => {}
            }
            i += 1;
        }
        let mut end = i + 1;
        if block_start == line_start {
            if let Some(newline) = text[end..].find('\n').filter(|&n| text[end..end + n].trim().is_empty()) {
                end += newline + 1;
            }
        }
        out.push_str(&text[copied..block_start]);
        copied = end;
        search = end;
    }
    out.push_str(&text[copied..]);
    out
}

/// Copies the board without models and its project files into a private directory. Returns the board copy.
fn prepare(board: &Path, work: &Path) -> PathBuf {
    let stem = board.file_stem().expect("a board has a name").to_string_lossy().into_owned();
    fs::create_dir_all(work).expect("create the work directory");
    let copy = work.join(board.file_name().expect("a board has a name"));
    if !copy.exists() {
        let text = fs::read_to_string(board).expect("read the board");
        fs::write(&copy, strip_models(&text)).expect("write the board copy");
        for ext in ["kicad_pro", "kicad_prl"] {
            let source = board.with_file_name(format!("{stem}.{ext}"));
            if source.exists() {
                fs::copy(&source, work.join(format!("{stem}.{ext}"))).expect("copy a project file");
            }
        }
    }
    copy
}

fn run_with_timeout(command: &mut Command) -> Option<i32> {
    let mut child = command.stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().ok()?;
    let started = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return status.code(),
            Ok(None) if started.elapsed() < TIMEOUT => std::thread::sleep(Duration::from_millis(100)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    }
}

#[derive(Debug, Clone)]
enum Token {
    Word(String),
    Open(char),
    Close(char),
}

fn tokenize(text: &str) -> Vec<Token> {
    let mut tokens = Vec::new();
    let mut word = String::new();
    let flush = |word: &mut String, tokens: &mut Vec<Token>| {
        if !word.is_empty() {
            tokens.push(Token::Word(std::mem::take(word)));
        }
    };
    let mut lines = text.lines();
    lines.next();
    for line in lines {
        let mut quoted = false;
        for c in line.chars() {
            match c {
                '"' => quoted = !quoted,
                _ if quoted => word.push(c),
                '{' | '[' => {
                    flush(&mut word, &mut tokens);
                    tokens.push(Token::Open(c));
                }
                '}' | ']' => {
                    flush(&mut word, &mut tokens);
                    tokens.push(Token::Close(c));
                }
                ',' | ' ' | '\t' => flush(&mut word, &mut tokens),
                _ => word.push(c),
            }
        }
        flush(&mut word, &mut tokens);
    }
    tokens
}

#[derive(Debug, Clone, Default)]
struct Node {
    kind: String,
    fields: Vec<(String, Value)>,
}

#[derive(Debug, Clone)]
enum Value {
    Words(Vec<String>),
    Node(usize),
    List(Vec<Value>),
}

struct Parser {
    tokens: Vec<Token>,
    at: usize,
    nodes: Vec<Node>,
    defs: HashMap<String, usize>,
}

impl Parser {
    fn word(&mut self) -> Option<String> {
        match self.tokens.get(self.at) {
            Some(Token::Word(w)) => {
                self.at += 1;
                Some(w.clone())
            }
            _ => None,
        }
    }

    fn node(&mut self) -> usize {
        let first = self.word().expect("a node starts with a word");
        if first == "USE" {
            let name = self.word().expect("USE names a node");
            return self.defs[&name];
        }
        let (name, kind) = if first == "DEF" {
            (Some(self.word().expect("DEF names a node")), self.word().expect("a node type"))
        } else {
            (None, first)
        };
        assert!(matches!(self.tokens[self.at], Token::Open('{')), "a node body");
        self.at += 1;
        let index = self.nodes.len();
        self.nodes.push(Node { kind, fields: Vec::new() });
        if let Some(name) = name {
            self.defs.insert(name, index);
        }
        while !matches!(self.tokens[self.at], Token::Close('}')) {
            let field = self.word().expect("a field name");
            let value = self.value();
            self.nodes[index].fields.push((field, value));
        }
        self.at += 1;
        index
    }

    fn starts_node(&self) -> bool {
        match (self.tokens.get(self.at), self.tokens.get(self.at + 1)) {
            (Some(Token::Word(w)), _) if w == "DEF" || w == "USE" => true,
            (Some(Token::Word(_)), Some(Token::Open('{'))) => true,
            _ => false,
        }
    }

    fn value(&mut self) -> Value {
        if matches!(self.tokens[self.at], Token::Open('[')) {
            self.at += 1;
            let mut items = Vec::new();
            let mut words = Vec::new();
            while !matches!(self.tokens[self.at], Token::Close(']')) {
                if self.starts_node() {
                    items.push(Value::Node(self.node()));
                } else {
                    words.push(self.word().expect("a list item"));
                }
            }
            self.at += 1;
            if items.is_empty() { Value::Words(words) } else { Value::List(items) }
        } else if self.starts_node() {
            Value::Node(self.node())
        } else {
            let mut words = Vec::new();
            while let Some(Token::Word(w)) = self.tokens.get(self.at) {
                if self.tokens.get(self.at + 1).is_some_and(|t| matches!(t, Token::Open('{'))) || is_field_name(w) && !words.is_empty() {
                    break;
                }
                words.push(w.clone());
                self.at += 1;
                if words.len() == 4 || !w.starts_with(|c: char| c.is_ascii_digit() || c == '-' || c == '.') {
                    break;
                }
            }
            Value::Words(words)
        }
    }
}

fn is_field_name(word: &str) -> bool {
    word.starts_with(|c: char| c.is_ascii_alphabetic()) && word != "TRUE" && word != "FALSE"
}

#[derive(Debug, Default)]
struct MaterialGeometry {
    vertices: Vec<[f64; 3]>,
    triangles: usize,
}

fn field<'a>(node: &'a Node, name: &str) -> Option<&'a Value> {
    node.fields.iter().find(|(n, _)| n == name).map(|(_, v)| v)
}

fn numbers(value: &Value) -> Vec<f64> {
    match value {
        Value::Words(words) => words.iter().map(|w| w.parse().expect("a number")).collect(),
        _ => Vec::new(),
    }
}

/// The geometry of a file per material key, with the material values as the key.
fn geometry(text: &str) -> BTreeMap<String, MaterialGeometry> {
    let mut parser = Parser { tokens: tokenize(text), at: 0, nodes: Vec::new(), defs: HashMap::new() };
    let mut roots = Vec::new();
    while parser.at < parser.tokens.len() {
        roots.push(parser.node());
    }
    let mut result: BTreeMap<String, MaterialGeometry> = BTreeMap::new();
    let mut pending = roots;
    while let Some(index) = pending.pop() {
        let node = parser.nodes[index].clone();
        match node.kind.as_str() {
            "Transform" | "Group" => {
                if let Some(Value::List(children)) = field(&node, "children") {
                    pending.extend(children.iter().filter_map(|c| if let Value::Node(i) = c { Some(*i) } else { None }));
                } else if let Some(Value::Node(child)) = field(&node, "children") {
                    pending.push(*child);
                }
            }
            "Shape" => {
                let mut key = String::new();
                if let Some(Value::Node(app)) = field(&node, "appearance") {
                    if let Some(Value::Node(material)) = field(&parser.nodes[*app], "material") {
                        for (name, value) in &parser.nodes[*material].fields {
                            key.push_str(&format!("{name}={:?} ", numbers(value)));
                        }
                    }
                }
                let Some(Value::Node(face)) = field(&node, "geometry") else { continue };
                let face = &parser.nodes[*face];
                let Some(Value::Node(coord)) = field(face, "coord") else { continue };
                let points: Vec<f64> = field(&parser.nodes[*coord], "point").map(numbers).unwrap_or_default();
                let index: Vec<f64> = field(face, "coordIndex").map(numbers).unwrap_or_default();
                let entry = result.entry(key).or_default();
                for polygon in index.split(|&i| i < 0.0) {
                    if polygon.is_empty() {
                        continue;
                    }
                    entry.triangles += 1;
                    for &i in polygon {
                        let i = i as usize * 3;
                        entry.vertices.push([points[i], points[i + 1], points[i + 2]]);
                    }
                }
            }
            _ => {}
        }
    }
    result
}

fn tolerance(a: f64, b: f64) -> f64 {
    let magnitude = a.abs().max(b.abs());
    if magnitude < 1e-8 { 1e-8 } else { 10f64.powi(magnitude.log10().floor() as i32 - 7) }
}

fn close(a: [f64; 3], b: [f64; 3]) -> bool {
    (0..3).all(|k| (a[k] - b[k]).abs() <= tolerance(a[k], b[k]) * 1.000001)
}

/// The number of `expected` vertices that have no partner in `actual`, matching each vertex once.
fn unmatched(expected: &[[f64; 3]], actual: &[[f64; 3]]) -> usize {
    const CELL: f64 = 1e-4;
    let key = |p: [f64; 3]| [(p[0] / CELL).floor() as i64, (p[1] / CELL).floor() as i64, (p[2] / CELL).floor() as i64];
    let mut buckets: HashMap<[i64; 3], Vec<[f64; 3]>> = HashMap::new();
    for &p in actual {
        buckets.entry(key(p)).or_default().push(p);
    }
    let mut missing = 0;
    for &p in expected {
        let k = key(p);
        let mut found = false;
        'search: for dx in -1..=1 {
            for dy in -1..=1 {
                for dz in -1..=1 {
                    if let Some(bucket) = buckets.get_mut(&[k[0] + dx, k[1] + dy, k[2] + dz]) {
                        if let Some(at) = bucket.iter().position(|&q| close(p, q)) {
                            bucket.swap_remove(at);
                            found = true;
                            break 'search;
                        }
                    }
                }
            }
        }
        if !found {
            missing += 1;
        }
    }
    missing
}

/// Compares two VRML files. Returns the differences, empty when the geometry is equal.
fn compare_vrml(expected: &str, actual: &str) -> Vec<String> {
    let (expected, actual) = (geometry(expected), geometry(actual));
    let mut differences = Vec::new();
    for key in expected.keys().chain(actual.keys().filter(|k| !expected.contains_key(*k))) {
        let (Some(e), Some(a)) = (expected.get(key), actual.get(key)) else {
            differences.push(format!("material only in {}: {key}", if expected.contains_key(key) { "kicad-cli" } else { "Kelvin" }));
            continue;
        };
        let missing = unmatched(&e.vertices, &a.vertices);
        if missing > 0 || e.vertices.len() != a.vertices.len() || e.triangles != a.triangles {
            differences.push(format!(
                "material {key}: kicad-cli {} triangles {} vertices, Kelvin {} triangles {} vertices, {missing} kicad-cli vertices unmatched",
                e.triangles,
                e.vertices.len(),
                a.triangles,
                a.vertices.len()
            ));
        }
    }
    differences
}

/// The text without the `WorldInfo` title of the inline output, which names the output file.
fn without_title(text: &str) -> String {
    text.lines().filter(|line| !line.starts_with("  title \"")).collect::<Vec<_>>().join("\n")
}

pub fn compare(rest: &[&str]) -> ExitCode {
    let (format, filter) = match rest {
        [] => ("vrml", None),
        [format] => (*format, None),
        [format, filter, ..] => (*format, Some(*filter)),
    };
    let options: &[&str] = match format {
        "vrml" => &["--units", "mm"],
        "vrml-inline" => &["--units", "mm", "--models-dir", "shapes3D"],
        _ => {
            eprintln!("model3d-compare: the formats are: vrml, vrml-inline");
            return ExitCode::FAILURE;
        }
    };
    let demos = PathBuf::from(env::var("KELVIN_REF").expect("KELVIN_REF is set in .cargo/config.toml")).join("kicad/demos");
    let oracle = PathBuf::from(env::var("KELVIN_ORACLE").expect("KELVIN_ORACLE is set in .cargo/config.toml")).join("3d-model");
    let cli = env::var("KICAD_CLI").expect("KICAD_CLI is set in .cargo/config.toml");
    let (mut boards, mut identical, mut equal, mut failed) = (0, 0, 0, Vec::new());
    for relative in BOARDS.iter().filter(|b| filter.is_none_or(|f| b.contains(f))) {
        boards += 1;
        let board = demos.join(relative);
        let stem = board.file_stem().expect("a board has a name").to_string_lossy().into_owned();
        let work = oracle.join(&stem);
        let copy = prepare(&board, &work);
        let suffix = if format == "vrml" { "" } else { "-inline" };
        let expected_path = work.join(format!("kicad{suffix}.wrl"));
        if !expected_path.exists() {
            let started = Instant::now();
            let mut command = Command::new(&cli);
            command.args(["pcb", "export", "vrml"]).args(options).arg("-o").arg(&expected_path).arg(&copy);
            let code = run_with_timeout(&mut command);
            println!("{stem}: kicad-cli exit {code:?} in {:.1} s", started.elapsed().as_secs_f64());
        }
        let actual_path = work.join(format!("kelvin{suffix}.wrl"));
        let _ = fs::remove_file(&actual_path);
        let started = Instant::now();
        let argv: Vec<String> = ["kelvin", "pcb", "export", "vrml"]
            .iter()
            .chain(options)
            .chain(&["-o"])
            .map(|s| s.to_string())
            .chain([actual_path.to_string_lossy().into_owned(), copy.to_string_lossy().into_owned()])
            .collect();
        let outcome = kelvin_cli::cli::execute(&argv);
        let seconds = started.elapsed().as_secs_f64();
        let (Ok(expected), Ok(actual)) = (fs::read_to_string(&expected_path), fs::read_to_string(&actual_path)) else {
            failed.push(format!("{stem}: an output is missing (Kelvin exit {}: {}{})", outcome.code, outcome.stdout, outcome.stderr));
            continue;
        };
        let same_bytes = without_title(&expected) == without_title(&actual);
        if same_bytes {
            identical += 1;
        }
        let differences = compare_vrml(&expected, &actual);
        if differences.is_empty() {
            equal += 1;
            println!("{stem}: equal{} (Kelvin {seconds:.1} s)", if same_bytes { ", byte-identical" } else { "" });
        } else {
            println!("{stem}: {} differences (Kelvin {seconds:.1} s)", differences.len());
            for difference in differences.iter().take(8) {
                println!("  {difference}");
            }
            failed.push(stem);
        }
    }
    println!("model3d-compare {format}: {boards} boards, {equal} equal in geometry, {identical} byte-identical, {} failed", failed.len());
    for failure in &failed {
        println!("FAIL {failure}");
    }
    if failed.is_empty() { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_model_blocks() {
        let text = "(footprint \"A\"\n\t(pad \"1\")\n\t(model \"x (1).wrl\"\n\t\t(offset\n\t\t\t(xyz 0 0 0)\n\t\t)\n\t)\n)\n";
        assert_eq!(strip_models(text), "(footprint \"A\"\n\t(pad \"1\")\n)\n");
    }
}
