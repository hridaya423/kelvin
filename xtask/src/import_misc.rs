use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::time::Duration;
use std::{env, fs};

use kelvin_engine::import::kicad_legacy;
use kelvin_engine::jobs::{RPT_SEVERITY_ERROR, RPT_SEVERITY_EXCLUSION, RPT_SEVERITY_WARNING};
use kelvin_engine::pcb::write_board;
use kelvin_engine::sch::erc::describe::Units;

use crate::{corpus, run_with_timeout};

/// One importer under the gate: which corpus files it reads, how Kelvin converts one, and the `kicad-cli` arguments
/// that write the oracle.
struct Format {
    name: &'static str,
    extensions: &'static [&'static str],
    accepts: fn(&[u8]) -> bool,
    convert: fn(&Path, &[u8]) -> Result<String, String>,
    oracle_extension: &'static str,
    oracle_args: &'static [&'static str],
}

const FORMATS: [Format; 1] = [Format {
    name: "kicad_legacy",
    extensions: &["brd"],
    accepts: |bytes| bytes.starts_with(b"PCBNEW-BOARD"),
    convert: |path, bytes| {
        kicad_legacy::board::load_board(&path.to_string_lossy(), bytes).map(|board| write_board(&board)).map_err(|e| e.to_string())
    },
    oracle_extension: "kicad_pcb",
    oracle_args: &["pcb", "import", "--output"],
}];

/// `cargo xtask import-misc <format> [filter]`: Kelvin's import of each corpus file of the format, saved, against what
/// `kicad-cli` writes for a private copy. Identifiers that neither program reads from the file are random in both;
/// they are masked before the comparison.
pub fn compare(args: &[&str]) -> ExitCode {
    if args.first() == Some(&LEGACY_SCHEMATIC) {
        return compare_legacy_schematics(args.get(1).copied());
    }
    let Some(format) = args.first().and_then(|name| FORMATS.iter().find(|f| f.name == *name)) else {
        eprintln!("usage: cargo xtask import-misc <{}|{LEGACY_SCHEMATIC}> [filter]", FORMATS.map(|f| f.name).join("|"));
        return ExitCode::FAILURE;
    };
    let filter = args.get(1).copied();
    let oracle_root = PathBuf::from(env::var("KELVIN_ORACLE").expect("KELVIN_ORACLE is set")).join("import-misc").join(format.name);
    let ref_root = PathBuf::from(env::var("KELVIN_REF").expect("KELVIN_REF is set")).join("kicad");
    let (mut equal, mut equal_items, mut different, mut failed, mut no_oracle) = (0, 0, Vec::new(), Vec::new(), Vec::new());
    for path in corpus(format.extensions) {
        if filter.is_some_and(|f| !path.to_string_lossy().replace('\\', "/").contains(f)) {
            continue;
        }
        let Ok(bytes) = fs::read(&path) else { continue };
        if !(format.accepts)(&bytes) {
            continue;
        }
        let relative = path.strip_prefix(&ref_root).expect("corpus files are under the reference root");
        let expected_path = oracle_root.join(relative).with_extension(format.oracle_extension);
        if !expected_path.exists() && !run_oracle(format, &path, &expected_path, &oracle_root.join("work")) {
            no_oracle.push(path);
            continue;
        }
        let ours = match (format.convert)(&path, &bytes) {
            Ok(text) => text,
            Err(error) => {
                failed.push((path, error));
                continue;
            }
        };
        let expected = fs::read_to_string(&expected_path).expect("read the oracle").replace("\r\n", "\n");
        let ours_path = expected_path.with_extension(format!("ours.{}", format.oracle_extension));
        let (ours_masked, expected_masked) = (mask_random_uuids(&ours), mask_random_uuids(&expected));
        if ours_masked == expected_masked {
            equal += 1;
            let _ = fs::remove_file(&ours_path);
            continue;
        }
        fs::write(&ours_path, &ours).expect("write our conversion");
        if top_level_items(&ours_masked) == top_level_items(&expected_masked) {
            equal_items += 1;
            println!("ORDER {} (ours: {})", path.display(), ours_path.display());
        } else {
            different.push((path, ours_path, first_difference(&ours_masked, &expected_masked)));
        }
    }
    println!(
        "import-misc {}: equal {equal}, equal as a set of items {equal_items}, different {}, failed {}, no oracle {}",
        format.name,
        different.len(),
        failed.len(),
        no_oracle.len()
    );
    for (path, ours, first) in &different {
        println!("DIFF {} (ours: {}) {first}", path.display(), ours.display());
    }
    for (path, reason) in &failed {
        println!("FAIL {}: {reason}", path.display());
    }
    for path in &no_oracle {
        println!("NO ORACLE {}", path.display());
    }
    if different.is_empty() && failed.is_empty() { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}

const LEGACY_SCHEMATIC: &str = "kicad_legacy_sch";

/// Files of a project directory that neither program reads for a schematic; the private copy leaves them out.
const UNREAD_EXTENSIONS: [&str; 12] = ["brd", "kicad_pcb", "step", "wrl", "gbr", "drl", "png", "pdf", "svg", "zip", "ps", "dxf"];

/// The legacy schematic files of the corpus that no other legacy file of their directory names as a sheet.
fn legacy_schematic_roots() -> Vec<PathBuf> {
    let files: Vec<(PathBuf, Vec<u8>)> = corpus(&["sch"])
        .into_iter()
        .filter_map(|path| fs::read(&path).ok().map(|bytes| (path, bytes)))
        .filter(|(_, bytes)| bytes.starts_with(b"EESchema Schematic File"))
        .collect();
    let named_as_sheet = |path: &Path| {
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        files.iter().any(|(other, bytes)| {
            other.parent() == path.parent()
                && other != path
                && String::from_utf8_lossy(bytes).lines().any(|line| line.starts_with("F1 ") && line.contains(&format!("\"{name}\"")))
        })
    };
    files.iter().map(|(path, _)| path.clone()).filter(|path| !named_as_sheet(path)).collect()
}

/// A private copy of the files of the root's directory, without its subdirectories.
fn copy_project(root: &Path, work: &Path) -> PathBuf {
    let _ = fs::remove_dir_all(work);
    fs::create_dir_all(work).expect("create work directory");
    for entry in fs::read_dir(root.parent().expect("a file has a directory")).expect("read the project directory").flatten() {
        let path = entry.path();
        let unread = path.extension().and_then(|e| e.to_str()).is_some_and(|e| UNREAD_EXTENSIONS.contains(&e.to_ascii_lowercase().as_str()));
        if path.is_file() && !unread {
            fs::copy(&path, work.join(entry.file_name())).expect("copy a project file");
        }
    }
    work.join(root.file_name().expect("a file has a name"))
}

fn kicad_cli(args: &[&str], out: &Path, file: &Path) -> bool {
    let mut command = Command::new(env::var("KICAD_CLI").expect("KICAD_CLI is set"));
    command.args(args).arg(out).arg(file).current_dir(file.parent().expect("a file has a directory"));
    command.stdout(Stdio::null()).stderr(Stdio::null());
    run_with_timeout(&mut command, Duration::from_secs(600))
}

/// One ERC violation without uuids, which a legacy file does not store: sheet path, type, severity, description, and
/// the description and position of each item. A violation of a type whose items KiCad picks by heap address keeps
/// only the number of its items.
type Violation = (String, String, String, String, Vec<(String, String, String)>);

fn violations(report: &str) -> Vec<Violation> {
    let report: serde_json::Value = serde_json::from_str(report).unwrap_or_default();
    let text = |value: &serde_json::Value| value.as_str().unwrap_or_default().to_string();
    let mut out: Vec<Violation> = report["sheets"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|sheet| {
            sheet["violations"].as_array().into_iter().flatten().map(move |v| {
                let items = v["items"].as_array().into_iter().flatten();
                let items = if crate::erc::POINTER_ORDER_TYPES.contains(&v["type"].as_str().unwrap_or_default()) {
                    vec![(format!("{} items", items.count()), String::new(), String::new())]
                } else {
                    items.map(|item| (text(&item["description"]), item["pos"]["x"].to_string(), item["pos"]["y"].to_string())).collect()
                };
                (text(&sheet["path"]), text(&v["type"]), text(&v["severity"]), text(&v["description"]), items)
            })
        })
        .collect();
    out.sort();
    out
}

/// `cargo xtask import-misc kicad_legacy_sch [filter]`: each legacy schematic root, loaded by Kelvin, against
/// `kicad-cli` on a private copy of its directory. `sch upgrade` cannot convert a legacy file in KiCad 10 (it loads
/// the file a second time with the S-expression reader), so the gate compares what reads the loaded schematic: the
/// SVG plot of every sheet and the ERC report, as a set.
fn compare_legacy_schematics(filter: Option<&str>) -> ExitCode {
    let oracle_root = PathBuf::from(env::var("KELVIN_ORACLE").expect("KELVIN_ORACLE is set")).join("import-misc").join(LEGACY_SCHEMATIC);
    let ref_root = PathBuf::from(env::var("KELVIN_REF").expect("KELVIN_REF is set")).join("kicad");
    let work = oracle_root.join("work");
    let mut tally: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
    let (mut reports, mut roots) = (Vec::new(), 0);
    for root in legacy_schematic_roots() {
        let name = root.strip_prefix(&ref_root).expect("corpus files are under the reference root").to_string_lossy().replace('\\', "/");
        if filter.is_some_and(|f| !name.contains(f)) {
            continue;
        }
        roots += 1;
        let oracle = oracle_root.join(&name);
        let file = copy_project(&root, &work);
        if !oracle.join(".done").exists() {
            let _ = fs::remove_dir_all(&oracle);
            fs::create_dir_all(oracle.join("svg")).expect("create the oracle directory");
            let svg = kicad_cli(&["sch", "export", "svg", "--output"], &oracle.join("svg"), &file);
            let erc = kicad_cli(&["sch", "erc", "--format", "json", "--severity-all", "--output"], &oracle.join("erc.json"), &file);
            fs::write(oracle.join(".done"), format!("svg {svg} erc {erc}")).expect("mark the oracle done");
        }
        let out = work.join("kelvin-svg");
        let argv: Vec<String> = ["kelvin", "sch", "export", "svg", "-o"].iter().map(|s| s.to_string()).chain([out.display().to_string(), file.display().to_string()]).collect();
        let outcome = kelvin_cli::cli::execute(&argv);
        let svgs = |dir: &Path| -> Vec<String> {
            let mut names: Vec<String> = fs::read_dir(dir)
                .map(|entries| entries.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| n.ends_with(".svg")).collect())
                .unwrap_or_default();
            names.sort();
            names
        };
        let theirs = svgs(&oracle.join("svg"));
        if outcome.code != 0 {
            if theirs.is_empty() && !oracle.join("erc.json").exists() {
                *tally.entry("both reject".into()).or_default() += 1;
            } else {
                *tally.entry("kelvin failed".into()).or_default() += 1;
                reports.push(format!("KELVIN FAILED {name}: {}", outcome.stderr.trim()));
            }
            continue;
        }
        let ours = svgs(&out);
        for svg in &theirs {
            let (class, detail) =
                if ours.contains(svg) { crate::plot::compare_file(&out.join(svg), &oracle.join("svg").join(svg), "svg") } else { (crate::plot::Class::Missing, String::new()) };
            *tally.entry(format!("svg {class:?}")).or_default() += 1;
            if class != crate::plot::Class::Equal {
                let kept = oracle.join(format!("{svg}.ours"));
                let _ = fs::copy(out.join(svg), &kept);
                reports.push(format!("SVG {class:?} {name} {svg}: {detail}"));
            }
        }
        for svg in ours.iter().filter(|svg| !theirs.contains(svg)) {
            *tally.entry("svg Extra".into()).or_default() += 1;
            reports.push(format!("SVG Extra {name} {svg}"));
        }
        let severities = RPT_SEVERITY_ERROR | RPT_SEVERITY_WARNING | RPT_SEVERITY_EXCLUSION;
        let expected = fs::read_to_string(oracle.join("erc.json")).map(|text| violations(&text));
        let written = kelvin_engine::sch::erc::json_report_file(&file, severities, Units::Mm).map(|text| violations(&text));
        match (expected, written) {
            (Ok(expected), Ok(written)) if expected == written => *tally.entry("erc equal".into()).or_default() += 1,
            (Ok(expected), Ok(written)) => {
                *tally.entry("erc different".into()).or_default() += 1;
                let only = |a: &[Violation], b: &[Violation]| a.iter().filter(|v| !b.contains(v)).count();
                let first = expected.iter().find(|v| !written.contains(v)).or(written.iter().find(|v| !expected.contains(v)));
                reports.push(format!(
                    "ERC {name}: {} only in kicad, {} only in kelvin; e.g. {first:?}",
                    only(&expected, &written),
                    only(&written, &expected)
                ));
            }
            (Err(_), _) => *tally.entry("erc no oracle".into()).or_default() += 1,
            (_, Err(error)) => {
                *tally.entry("erc kelvin failed".into()).or_default() += 1;
                reports.push(format!("ERC KELVIN FAILED {name}: {error}"));
            }
        }
    }
    let _ = fs::remove_dir_all(&work);
    for report in &reports {
        println!("{report}");
    }
    println!("import-misc {LEGACY_SCHEMATIC}: {roots} roots");
    for (class, count) in &tally {
        println!("  {class}: {count}");
    }
    let clean = tally.keys().all(|class| matches!(class.as_str(), "svg Equal" | "erc equal" | "both reject"));
    if clean { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}

/// Replaces each uuid that is not a legacy timestamp (`00000000-0000-0000-0000-xxxxxxxxxxxx`) with a placeholder.
fn mask_random_uuids(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find("(uuid \"") {
        let start = at + "(uuid \"".len();
        out.push_str(&rest[..start]);
        let value = &rest[start..];
        let end = value.find('"').unwrap_or(value.len());
        if value[..end].starts_with("00000000-0000-0000-0000-") {
            out.push_str(&value[..end]);
        } else {
            out.push_str("random");
        }
        rest = &value[end..];
    }
    out.push_str(rest);
    out
}

/// The file's items one level below the root, sorted. KiCad orders items with equal sort keys by their address, which
/// changes from run to run; the set of items does not.
fn top_level_items(text: &str) -> Vec<String> {
    let mut items: Vec<String> = Vec::new();
    for line in text.lines() {
        if line.starts_with("\t(") || items.is_empty() {
            items.push(String::new());
        }
        let item = items.last_mut().expect("an item was pushed");
        item.push_str(line);
        item.push('\n');
    }
    items.sort_unstable();
    items
}

fn first_difference(ours: &str, expected: &str) -> String {
    for (index, (a, b)) in ours.lines().zip(expected.lines()).enumerate() {
        if a != b {
            return format!("line {}: ours `{}` kicad `{}`", index + 1, a.trim(), b.trim());
        }
    }
    format!("line counts {} and {}", ours.lines().count(), expected.lines().count())
}

/// `kicad-cli <args> <out> <copy>` on a private copy of the file.
fn run_oracle(format: &Format, source: &Path, out: &Path, work: &Path) -> bool {
    let _ = fs::remove_dir_all(work);
    fs::create_dir_all(work).expect("create work directory");
    let copy = work.join(source.file_name().expect("a file has a name"));
    fs::copy(source, &copy).expect("copy the source file");
    let converted = work.join(format!("converted.{}", format.oracle_extension));
    let cli = env::var("KICAD_CLI").expect("KICAD_CLI is set");
    let mut command = Command::new(cli);
    command.args(format.oracle_args).arg(&converted).arg(&copy);
    command.stdout(Stdio::null()).stderr(Stdio::null());
    let finished = run_with_timeout(&mut command, Duration::from_secs(600)) && converted.is_file();
    if finished {
        fs::create_dir_all(out.parent().expect("a file has a parent")).expect("create oracle directory");
        fs::copy(&converted, out).expect("store the oracle");
    }
    let _ = fs::remove_dir_all(work);
    finished
}
