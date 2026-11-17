// The import gate of the EasyEDA Std and Pro plugins: Kelvin's import, saved, against what `kicad-cli pcb import`
// writes for the same file.
//
// KiCad gives each imported item a random uuid, and it saves footprints, drawings, tracks and zones sorted by uuid
// among equal keys. The comparison therefore reads both files as s-expressions, replaces each uuid by the content of
// the item that owns it, and compares the children of the board and of each footprint as multisets.

use std::collections::{BTreeMap, HashMap};
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::time::Duration;

use kelvin_engine::sexpr::{self, Node};

const CORPUS_DIRS: &[&str] = &["kicad/qa/data/pcbnew/plugins/easyeda", "kicad/qa/data/pcbnew/plugins/easyedapro"];

fn ref_root() -> PathBuf {
    PathBuf::from(env::var("KELVIN_REF").expect("KELVIN_REF is set in .cargo/config.toml"))
}

fn work_root() -> PathBuf {
    PathBuf::from(env::var("KELVIN_ORACLE").expect("KELVIN_ORACLE is set in .cargo/config.toml")).join("import-easyeda")
}

fn kicad_cli() -> String {
    env::var("KICAD_CLI").expect("KICAD_CLI is set in .cargo/config.toml")
}

/// The files of the corpus that a board importer may read.
fn corpus() -> Vec<PathBuf> {
    let mut files = Vec::new();
    for dir in CORPUS_DIRS {
        let Ok(entries) = fs::read_dir(ref_root().join(dir)) else { continue };
        for entry in entries.flatten() {
            let path = entry.path();
            let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
            if path.is_file() && matches!(ext.as_str(), "json" | "zip" | "epro" | "efoo") {
                files.push(path);
            }
        }
    }
    files.sort();
    files
}

fn key(path: &Path) -> String {
    let parent = path.parent().and_then(|p| p.file_name()).and_then(|n| n.to_str()).unwrap_or("");
    let stem = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
    format!("{parent}/{stem}")
}

fn safe_name(key: &str) -> String {
    key.chars().map(|c| if c.is_ascii_alphanumeric() || c == '.' || c == '-' { c } else { '_' }).collect()
}

/// KiCad's `ConnectBoardShapes` walks a `std::set<PCB_SHAPE*>`, so the order of its start shapes, and with it a
/// board outline corner, changes from run to run. The oracle keeps several runs, and a match with any one passes.
const ORACLE_RUNS: usize = 3;

fn oracle_path(key: &str, run: usize) -> PathBuf {
    work_root().join("kicad").join(format!("{}.run{run}.kicad_pcb", safe_name(key)))
}

pub fn run(args: &[&str]) -> ExitCode {
    match args {
        ["oracle", rest @ ..] => oracle(rest.first().copied()),
        ["sch", rest @ ..] => sch_compare(rest.first().copied()),
        rest => compare(rest.first().copied()),
    }
}

/// The item counts that the source shapes give: symbols, labels, wires, junctions, no-connects, texts, rectangles.
type ItemCounts = [usize; 7];

fn source_counts(file: &Path) -> Result<ItemCounts, String> {
    use kelvin_engine::import::easyeda::{sch, structs};
    let bytes = fs::read(file).map_err(|error| error.to_string())?;
    let found = sch::find_sch_file_in_stream(&file.to_string_lossy(), &bytes).map_err(|error| error.0)?;
    let found = found.ok_or("no schematic")?;
    let mut counts = [0; 7];
    for sub in structs::document_schematics(&found.json).map_err(|error| error.0)?.unwrap_or_default() {
        let data = structs::Document::from_json(sub.data_str.as_ref().unwrap_or(&serde_json::Value::Null)).map_err(|error| error.0)?;
        for shape in &data.shape {
            let first = shape.split("#@$").next().unwrap_or("");
            let fields: Vec<&str> = first.split('~').collect();
            match fields[0] {
                "LIB" => counts[0] += 1,
                "F" if fields.get(1) == Some(&"part_netLabel_netPort") => counts[1] += 1,
                "F" => counts[0] += 1,
                "N" => counts[1] += 1,
                "W" => {
                    let numbers: Vec<&str> = fields.get(1).map_or(Vec::new(), |points| points.split(' ').collect());
                    let mut points: Vec<(&str, &str)> = numbers.chunks_exact(2).map(|pair| (pair[0], pair[1])).collect();
                    points.dedup();
                    counts[2] += points.len().saturating_sub(1);
                }
                "J" => counts[3] += 1,
                "O" => counts[4] += 1,
                "T" => counts[5] += 1,
                "R" => counts[6] += 1,
                _ => {}
            }
        }
    }
    Ok(counts)
}

fn screen_counts(screen: &kelvin_engine::sch::Screen) -> ItemCounts {
    use kelvin_engine::sch::screen::SchItem;
    let mut counts = [0; 7];
    for item in &screen.items {
        let slot = match item {
            SchItem::Symbol(_) => 0,
            SchItem::Label(_) => 1,
            SchItem::Line(_) => 2,
            SchItem::Junction(_) => 3,
            SchItem::NoConnect(_) => 4,
            SchItem::Text(_) => 5,
            SchItem::Shape(_) => 6,
            _ => continue,
        };
        counts[slot] += 1;
    }
    counts
}

/// The first line where two texts differ, with its number.
fn first_line_difference(ours: &str, theirs: &str) -> Option<(usize, String, String)> {
    let (a, b): (Vec<&str>, Vec<&str>) = (ours.lines().collect(), theirs.lines().collect());
    (0..a.len().max(b.len()))
        .find(|&i| a.get(i) != b.get(i))
        .map(|i| (i + 1, a.get(i).unwrap_or(&"<end>").to_string(), b.get(i).unwrap_or(&"<end>").to_string()))
}

/// The schematic gate. `kicad-cli` imports no EasyEDA schematic, so each import that KiCad's `CanReadSchematicFile`
/// accepts is checked three ways: its saved text reads back and saves byte-identical in Kelvin; its item counts equal
/// the counts of the source shapes; and `kicad-cli sch upgrade --force` on a private copy re-saves it byte-identical.
/// That re-save never writes the top-level `(embedded_fonts ...)`: the sheet it saves is not the schematic's first
/// top-level sheet (`sch_io_kicad_sexpr.cpp:537`), so the line is removed from Kelvin's text first.
fn sch_compare(filter: Option<&str>) -> ExitCode {
    use kelvin_engine::import::easyeda::sch;
    let out_dir = work_root().join("sch");
    let (mut passed, mut refused, mut failed) = (0, 0, 0);
    for file in corpus() {
        let key = key(&file);
        if filter.is_some_and(|f| !key.contains(f)) {
            continue;
        }
        if !sch::can_read_schematic_file(&file) {
            refused += 1;
            println!("{key}: not a schematic");
            continue;
        }
        let screen = match sch::load_schematic_file(&file) {
            Ok(screen) => screen,
            Err(error) => {
                failed += 1;
                println!("{key}: FAIL: the import fails: {}", error.0);
                continue;
            }
        };
        let text = kelvin_engine::sch::write_schematic(&screen);
        let mut problems = Vec::new();
        match kelvin_engine::sch::parse_schematic(&text) {
            Ok(reread) => {
                if let Some((line, a, b)) = first_line_difference(&text, &kelvin_engine::sch::write_schematic(&reread)) {
                    problems.push(format!("Kelvin's re-save differs at line {line}: {a:?} / {b:?}"));
                }
            }
            Err(error) => problems.push(format!("Kelvin cannot read its output: {error}")),
        }
        let (ours, source) = (screen_counts(&screen), source_counts(&file));
        match &source {
            Ok(source) if *source == ours => {}
            Ok(source) => problems.push(format!("item counts {ours:?}, source {source:?}")),
            Err(error) => problems.push(format!("source counts: {error}")),
        }
        let private = out_dir.join(safe_name(&key));
        fs::create_dir_all(&private).expect("create a private directory");
        let ours_path = private.join("import.kicad_sch");
        let resave_path = private.join("resave.kicad_sch");
        fs::write(&ours_path, &text).expect("write our schematic");
        fs::write(&resave_path, &text).expect("write the copy for KiCad");
        let written = fs::metadata(&resave_path).and_then(|meta| meta.modified()).ok();
        let log = private.join("resave.log");
        let mut command = Command::new(kicad_cli());
        command.args(["sch", "upgrade", "--force"]).arg(&resave_path);
        command.stdout(Stdio::from(fs::File::create(&log).expect("create the log"))).stderr(Stdio::null());
        if !crate::run_with_timeout(&mut command, Duration::from_secs(600)) {
            problems.push("kicad-cli timed out".into());
        } else if fs::metadata(&resave_path).and_then(|meta| meta.modified()).ok() == written {
            let output = fs::read_to_string(&log).unwrap_or_default();
            problems.push(format!("KiCad did not re-save the file: {}", output.trim()));
        } else {
            let resaved = fs::read_to_string(&resave_path).unwrap_or_default();
            let expected: String =
                text.lines().filter(|line| *line != "\t(embedded_fonts no)").map(|line| format!("{line}\n")).collect();
            if let Some((line, a, b)) = first_line_difference(&expected, &resaved) {
                problems.push(format!("KiCad's re-save differs at line {line}: ours {a:?}, KiCad {b:?}"));
            }
        }
        if problems.is_empty() {
            passed += 1;
            println!("{key}: pass; items {ours:?}");
        } else {
            failed += 1;
            println!("{key}: FAIL");
            for problem in problems {
                println!("  {problem}");
            }
        }
    }
    println!("import-easyeda sch: {passed} pass, {refused} not a schematic, {failed} failed");
    if failed == 0 { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}

/// `kicad-cli pcb import` on a private copy of each corpus file. A file that KiCad does not import leaves a log and no
/// board.
fn oracle(filter: Option<&str>) -> ExitCode {
    let input_dir = work_root().join("input");
    let out_dir = work_root().join("kicad");
    fs::create_dir_all(&input_dir).expect("create the input directory");
    fs::create_dir_all(&out_dir).expect("create the oracle directory");
    for file in corpus() {
        let key = key(&file);
        if filter.is_some_and(|f| !key.contains(f)) {
            continue;
        }
        let private = input_dir.join(safe_name(&key));
        fs::create_dir_all(&private).expect("create a private directory");
        let copy = private.join(file.file_name().expect("a corpus file has a name"));
        fs::copy(&file, &copy).expect("copy the corpus file");
        for run in 0..ORACLE_RUNS {
            let out = oracle_path(&key, run);
            let _ = fs::remove_file(&out);
            let log = out.with_extension("log");
            let mut command = Command::new(kicad_cli());
            command.args(["pcb", "import", "-o"]).arg(&out).arg(&copy);
            command.stdout(Stdio::from(fs::File::create(&log).expect("create the log"))).stderr(Stdio::null());
            let finished = crate::run_with_timeout(&mut command, Duration::from_secs(900));
            println!("{key} run {run}: {}", if !finished { "timeout" } else if out.exists() { "imported" } else { "not imported" });
            if !out.exists() {
                break;
            }
        }
    }
    ExitCode::SUCCESS
}

/// An s-expression with owned atoms.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Tree {
    Atom(String),
    List(Vec<Tree>),
}

impl Tree {
    fn from_node(node: &Node) -> Tree {
        match node {
            Node::Atom(atom) => Tree::Atom(if atom.quoted { format!("\"{}\"", atom.raw) } else { atom.raw.to_string() }),
            Node::List(list) => Tree::List(list.items.iter().map(Tree::from_node).collect()),
        }
    }

    fn name(&self) -> Option<&str> {
        match self {
            Tree::List(items) => match items.first() {
                Some(Tree::Atom(name)) => Some(name),
                _ => None,
            },
            Tree::Atom(_) => None,
        }
    }

    fn text(&self) -> String {
        match self {
            Tree::Atom(atom) => atom.clone(),
            Tree::List(items) => format!("({})", items.iter().map(Tree::text).collect::<Vec<_>>().join(" ")),
        }
    }
}

/// The uuid of each item, with the item's text after its own uuid is blanked.
fn collect_owners(tree: &Tree, owners: &mut HashMap<String, String>) {
    let Tree::List(items) = tree else { return };
    for item in items {
        if item.name() == Some("uuid") {
            if let Tree::List(parts) = item {
                if let Some(Tree::Atom(uuid)) = parts.get(1) {
                    owners.insert(uuid.clone(), blank_uuids(tree).text());
                }
            }
        }
        collect_owners(item, owners);
    }
}

fn blank_uuids(tree: &Tree) -> Tree {
    match tree {
        Tree::Atom(_) => tree.clone(),
        Tree::List(items) => {
            if tree.name() == Some("uuid") {
                return Tree::List(vec![Tree::Atom("uuid".into()), Tree::Atom("_".into())]);
            }
            if tree.name() == Some("members") {
                return Tree::List(vec![Tree::Atom("members".into())]);
            }
            Tree::List(items.iter().map(blank_uuids).collect())
        }
    }
}

/// The canonical form: uuids blanked, group members replaced by their owners' texts, and the children of the board
/// and of each footprint sorted.
fn canonical(tree: &Tree, owners: &HashMap<String, String>) -> Tree {
    match tree {
        Tree::Atom(_) => tree.clone(),
        Tree::List(items) => {
            if tree.name() == Some("uuid") {
                return Tree::List(vec![Tree::Atom("uuid".into()), Tree::Atom("_".into())]);
            }
            if tree.name() == Some("render_cache") {
                return Tree::List(items.iter().take(3).cloned().collect());
            }
            if tree.name() == Some("members") {
                let mut members: Vec<Tree> = items[1..]
                    .iter()
                    .map(|member| match member {
                        Tree::Atom(uuid) => Tree::Atom(owners.get(uuid).cloned().unwrap_or_else(|| format!("unknown member {uuid}"))),
                        other => other.clone(),
                    })
                    .collect();
                members.sort();
                members.insert(0, Tree::Atom("members".into()));
                return Tree::List(members);
            }
            let mut children: Vec<Tree> = items.iter().map(|item| canonical(item, owners)).collect();
            if matches!(tree.name(), Some("kicad_pcb" | "footprint")) {
                let head = children.remove(0);
                children.sort();
                children.insert(0, head);
            }
            Tree::List(children)
        }
    }
}

fn canonical_board(text: &str) -> Result<(Tree, Vec<RenderCache>), String> {
    let list = sexpr::parse(text).map_err(|error| error.to_string())?;
    let tree = Tree::from_node(&Node::List(list));
    let mut owners = HashMap::new();
    collect_owners(&tree, &mut owners);
    let mut caches = Vec::new();
    collect_render_caches(&tree, &mut caches);
    caches.sort_by(|a, b| {
        let first = |c: &RenderCache| c.points.first().map(|p| (p.0.round() as i64, p.1.round() as i64));
        a.header.cmp(&b.header).then(first(a).cmp(&first(b))).then(a.points.len().cmp(&b.points.len()))
    });
    Ok((canonical(&tree, &owners), caches))
}

/// The glyph points of an outline-font text, which the font engine computes.
struct RenderCache {
    header: String,
    points: Vec<(f64, f64)>,
}

fn collect_render_caches(tree: &Tree, out: &mut Vec<RenderCache>) {
    let Tree::List(items) = tree else { return };
    if tree.name() == Some("render_cache") {
        let header = items.iter().take(3).map(Tree::text).collect::<Vec<_>>().join(" ");
        let mut points = Vec::new();
        collect_xy(tree, &mut points);
        out.push(RenderCache { header, points });
        return;
    }
    for item in items {
        collect_render_caches(item, out);
    }
}

fn collect_xy(tree: &Tree, out: &mut Vec<(f64, f64)>) {
    let Tree::List(items) = tree else { return };
    if tree.name() == Some("xy") {
        if let (Some(Tree::Atom(x)), Some(Tree::Atom(y))) = (items.get(1), items.get(2)) {
            out.push((x.parse().unwrap_or(f64::NAN), y.parse().unwrap_or(f64::NAN)));
        }
        return;
    }
    for item in items {
        collect_xy(item, out);
    }
}

/// The render caches of equal headers compared point by point: (identical, same vertex count, other, largest
/// distance in mm among those of the same count).
fn compare_render_caches(ours: &[RenderCache], theirs: &[RenderCache]) -> (usize, usize, usize, f64) {
    let (mut identical, mut same_count, mut other, mut largest) = (0, 0, 0, 0.0f64);
    for (a, b) in ours.iter().zip(theirs) {
        if a.header != b.header || a.points.len() != b.points.len() {
            other += 1;
        } else if a.points == b.points {
            identical += 1;
        } else {
            same_count += 1;
            for (p, q) in a.points.iter().zip(&b.points) {
                largest = largest.max(((p.0 - q.0).powi(2) + (p.1 - q.1).powi(2)).sqrt());
            }
        }
    }
    other += ours.len().abs_diff(theirs.len());
    (identical, same_count, other, largest)
}

/// The children of the two boards that differ, as counts by kind and the first few texts.
fn describe_difference(ours: &Tree, theirs: &Tree) -> Vec<String> {
    let (Tree::List(ours), Tree::List(theirs)) = (ours, theirs) else { return vec!["not a list".into()] };
    let mut counts: BTreeMap<String, i64> = BTreeMap::new();
    for item in &ours[1..] {
        *counts.entry(item.text()).or_default() += 1;
    }
    for item in &theirs[1..] {
        *counts.entry(item.text()).or_default() -= 1;
    }
    let mut by_kind: BTreeMap<String, (Vec<&String>, Vec<&String>)> = BTreeMap::new();
    for (text, count) in &counts {
        let kind = text.trim_start_matches('(').split([' ', ')']).next().unwrap_or("").to_string();
        let entry = by_kind.entry(kind).or_default();
        for _ in 0..count.abs() {
            if *count > 0 { entry.0.push(text) } else { entry.1.push(text) }
        }
    }
    let mut lines = Vec::new();
    for (kind, (ours, theirs)) in &by_kind {
        if ours.is_empty() && theirs.is_empty() {
            continue;
        }
        lines.push(format!("  {kind}: {} only in ours, {} only in KiCad", ours.len(), theirs.len()));
        for (a, b) in ours.iter().zip(theirs.iter()).take(4) {
            let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
            let common = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
            let from = common.saturating_sub(160);
            let show = |s: &[char]| s[from..(common + 160).min(s.len())].iter().collect::<String>();
            lines.push(format!("    ours:  ...{}", show(&a)));
            lines.push(format!("    KiCad: ...{}", show(&b)));
        }
        for text in ours.iter().skip(theirs.len()).chain(theirs.iter().skip(ours.len())).take(2) {
            lines.push(format!("    unpaired: {}", text.chars().take(300).collect::<String>()));
        }
    }
    lines
}

/// `PCB_IO_MGR::FindPluginTypeFromBoardPath` over the EasyEDA plugins, then `LoadBoard`.
fn load_board(path: &Path) -> Result<kelvin_engine::pcb::board::Board, String> {
    use kelvin_engine::import::easyeda;
    if easyeda::pcb::can_read_board(path) {
        return easyeda::pcb::load_board(path).map_err(|error| error.0);
    }
    Err("no plugin reads the file".into())
}

fn compare(filter: Option<&str>) -> ExitCode {
    let out_dir = work_root().join("kelvin");
    fs::create_dir_all(&out_dir).expect("create the output directory");
    let (mut equal, mut both_refused, mut failed) = (0, 0, 0);
    for file in corpus() {
        let key = key(&file);
        if filter.is_some_and(|f| !key.contains(f)) {
            continue;
        }
        let runs: Vec<String> = (0..ORACLE_RUNS).filter_map(|run| fs::read_to_string(oracle_path(&key, run)).ok()).collect();
        let oracle = if runs.is_empty() { None } else { Some(runs) };
        let ours = load_board(&file);
        match (ours, oracle) {
            (Err(error), None) => {
                both_refused += 1;
                println!("{key}: both refuse ({error})");
            }
            (Err(error), Some(_)) => {
                failed += 1;
                println!("{key}: FAIL: KiCad imports, Kelvin refuses: {error}");
            }
            (Ok(_), None) => {
                failed += 1;
                println!("{key}: FAIL: KiCad refuses, Kelvin imports");
            }
            (Ok(board), Some(runs)) => {
                let text = kelvin_engine::pcb::write_board(&board);
                fs::write(out_dir.join(format!("{}.kicad_pcb", safe_name(&key))), &text).expect("write our board");
                let ours = match canonical_board(&text) {
                    Ok(ours) => ours,
                    Err(error) => {
                        failed += 1;
                        println!("{key}: FAIL: our output does not parse: {error}");
                        continue;
                    }
                };
                let theirs: Vec<_> = runs.iter().filter_map(|run| canonical_board(run).ok()).collect();
                match theirs.iter().position(|(tree, _)| *tree == ours.0) {
                    Some(run) => {
                        equal += 1;
                        let (identical, same_count, other, largest) = compare_render_caches(&ours.1, &theirs[run].1);
                        println!(
                            "{key}: equal to KiCad run {run} of {}; render caches: {identical} identical, {same_count} with \
                             the same vertex count (largest distance {largest:.6} mm), {other} with another vertex count",
                            theirs.len()
                        );
                    }
                    None => {
                        failed += 1;
                        println!("{key}: FAIL: the boards differ from each of {} KiCad runs", theirs.len());
                        if let Some((first, _)) = theirs.first() {
                            for line in describe_difference(&ours.0, first) {
                                println!("{line}");
                            }
                        }
                    }
                }
            }
        }
    }
    println!("import-easyeda: {equal} equal, {both_refused} refused by both, {failed} failed");
    if failed == 0 { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}
