use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::time::Duration;
use std::{env, fs};

use kelvin_engine::import::kicad_legacy;
use kelvin_engine::pcb::write_board;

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
    let Some(format) = args.first().and_then(|name| FORMATS.iter().find(|f| f.name == *name)) else {
        eprintln!("usage: cargo xtask import-misc <{}> [filter]", FORMATS.map(|f| f.name).join("|"));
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
