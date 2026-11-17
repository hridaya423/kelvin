use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::time::{Duration, Instant};
use std::{env, fs};

use kelvin_engine::sch::{self, SchError};
use kelvin_engine::sexpr;

enum Outcome {
    Identical,
    Different(String),
    Error(String),
    Rejected,
}

/// Writes every corpus and stock schematic and symbol library again and compares the result with the file, or with
/// what `kicad-cli ... upgrade` writes for a file in an older format.
pub fn roundtrip(filter: Option<&str>) -> ExitCode {
    let mut files = super::corpus(&["kicad_sch", "kicad_sym"]);
    files.extend(stock_libraries());
    let (mut identical, mut rejected) = (0, 0);
    let (mut different, mut errors) = (Vec::new(), Vec::new());
    for path in files {
        let display = path.to_string_lossy().replace('\\', "/");
        if filter.is_some_and(|f| !display.contains(f)) {
            continue;
        }
        let Ok(source) = fs::read_to_string(&path) else {
            errors.push((display, "not UTF-8".to_string()));
            continue;
        };
        let source = source.replace("\r\n", "\n");
        let outcome = match path.extension().and_then(|e| e.to_str()) {
            Some("kicad_sym") => check_library(&path, &source),
            _ => check_schematic(&path, &source),
        };
        match outcome {
            Outcome::Identical => identical += 1,
            Outcome::Rejected => rejected += 1,
            Outcome::Different(reason) => different.push((display, reason)),
            Outcome::Error(reason) => errors.push((display, reason)),
        }
    }
    println!(
        "identical: {identical}, different: {}, error: {}, rejected as newer than KiCad 10: {rejected}",
        different.len(),
        errors.len()
    );
    let stock: Vec<PathBuf> = stock_libraries()
        .into_iter()
        .filter(|path| filter.is_none_or(|f| path.to_string_lossy().replace('\\', "/").contains(f)))
        .collect();
    if !stock.is_empty() {
        println!("stock libraries: {} files read and written in {:.2} s", stock.len(), time_libraries(&stock).as_secs_f64());
    }
    for (path, reason) in &different {
        println!("DIFF {path}: {reason}");
    }
    for (path, reason) in &errors {
        println!("ERROR {path}: {reason}");
    }
    if different.is_empty() && errors.is_empty() { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}

/// The time to read and write the files once, with the file contents already in memory.
fn time_libraries(files: &[PathBuf]) -> Duration {
    let sources: Vec<String> = files.iter().filter_map(|path| fs::read_to_string(path).ok()).collect();
    let start = Instant::now();
    for source in &sources {
        if let Ok(lib) = sch::parse_symbol_lib(source) {
            sch::write_symbol_lib(&lib);
        }
    }
    start.elapsed()
}

fn stock_libraries() -> Vec<PathBuf> {
    let cli = PathBuf::from(env::var("KICAD_CLI").expect("KICAD_CLI is set in .cargo/config.toml"));
    let dir = cli.parent().and_then(Path::parent).expect("kicad-cli is in <kicad>/bin").join("share/kicad/symbols");
    let mut files: Vec<PathBuf> = fs::read_dir(&dir)
        .map(|entries| entries.flatten().map(|entry| entry.path()).filter(|p| p.extension().is_some_and(|e| e == "kicad_sym")).collect())
        .unwrap_or_default();
    files.sort();
    files
}

fn check_library(path: &Path, source: &str) -> Outcome {
    let lib = match sch::parse_symbol_lib(source) {
        Ok(lib) => lib,
        Err(SchError::FutureFormat { .. }) => return Outcome::Rejected,
        Err(error) => return Outcome::Error(error.to_string()),
    };
    let written = sch::write_symbol_lib(&lib);
    let stock = !path.starts_with(ref_root());
    let expected = if lib.version == sch::SEXPR_SYMBOL_LIB_FILE_VERSION && !stock {
        source.to_string()
    } else {
        match upgraded(path, &["sym", "upgrade"]) {
            Ok(expected) => expected,
            Err(error) => return Outcome::Error(error),
        }
    };
    compare(&written, &expected)
}

fn check_schematic(path: &Path, source: &str) -> Outcome {
    let version = match file_version(source) {
        Ok(version) => version,
        Err(error) => return Outcome::Error(error),
    };
    if version > sch::SEXPR_SCHEMATIC_FILE_VERSION {
        return Outcome::Rejected;
    }
    let expected = if version == sch::SEXPR_SCHEMATIC_FILE_VERSION {
        source.to_string()
    } else {
        match upgraded_schematic(path) {
            Ok(expected) => expected,
            Err(error) => return Outcome::Error(error),
        }
    };
    let _ = expected;
    Outcome::Error("schematic files are not handled yet".to_string())
}

fn file_version(source: &str) -> Result<i32, String> {
    let root = sexpr::parse(source).map_err(|e| e.to_string())?;
    let version = root.child("version").and_then(|v| v.atom(0)).and_then(|a| a.i64()).unwrap_or(20200310);
    Ok(version as i32)
}

fn compare(written: &str, expected: &str) -> Outcome {
    if written == expected {
        return Outcome::Identical;
    }
    let mut written_lines = written.lines();
    let mut expected_lines = expected.lines();
    let mut line = 1;
    loop {
        match (written_lines.next(), expected_lines.next()) {
            (Some(a), Some(b)) if a == b => line += 1,
            (a, b) => {
                return Outcome::Different(format!(
                    "line {line}: wrote {:?}, expected {:?}",
                    a.unwrap_or("<end>").trim(),
                    b.unwrap_or("<end>").trim()
                ));
            }
        }
    }
}

/// The cached output of `kicad-cli <kind> upgrade` for a corpus file, made in a copy under `KELVIN_ORACLE/upgrade`.
fn ref_root() -> PathBuf {
    PathBuf::from(env::var("KELVIN_REF").expect("KELVIN_REF is set")).join("kicad")
}

/// A stock library is stored under `stock/`. Its forced re-save is the reference, because the installed files were not
/// written by KiCad's library save: they list derived symbols among the roots.
fn upgraded(path: &Path, subcommand: &[&str]) -> Result<String, String> {
    let oracle = PathBuf::from(env::var("KELVIN_ORACLE").expect("KELVIN_ORACLE is set")).join("upgrade");
    let relative = match path.strip_prefix(ref_root()) {
        Ok(relative) => relative.to_path_buf(),
        Err(_) => Path::new("stock").join(path.file_name().expect("a file has a name")),
    };
    let expected = oracle.join(&relative).with_extension(format!(
        "{}.expected",
        path.extension().and_then(|e| e.to_str()).unwrap_or_default()
    ));
    if !expected.exists() {
        let work = oracle.join("work").join(&relative);
        fs::create_dir_all(work.parent().expect("a file has a parent")).map_err(|e| e.to_string())?;
        fs::copy(path, &work).map_err(|e| e.to_string())?;
        let mut permissions = fs::metadata(&work).map_err(|e| e.to_string())?.permissions();
        #[allow(clippy::permissions_set_readonly_false)]
        permissions.set_readonly(false);
        fs::set_permissions(&work, permissions).map_err(|e| e.to_string())?;
        let cli = env::var("KICAD_CLI").expect("KICAD_CLI is set in .cargo/config.toml");
        let output = Command::new(cli).args(subcommand).arg("--force").arg(&work).output().map_err(|e| e.to_string())?;
        if !output.status.success() {
            return Err(format!("kicad-cli failed: {}", String::from_utf8_lossy(&output.stderr).trim()));
        }
        fs::create_dir_all(expected.parent().expect("a file has a parent")).map_err(|e| e.to_string())?;
        fs::rename(&work, &expected).map_err(|e| e.to_string())?;
    }
    let text = fs::read_to_string(&expected).map_err(|e| e.to_string())?;
    Ok(text.replace("\r\n", "\n"))
}

/// `kicad-cli sch upgrade` rewrites the file in place and reads the sub-sheets and the project file next to it. It runs
/// on a mirror of the corpus schematics and project files under `KELVIN_ORACLE/upgrade/work`, and each upgraded file is
/// restored from the corpus after its result is stored.
fn upgraded_schematic(path: &Path) -> Result<String, String> {
    let oracle = PathBuf::from(env::var("KELVIN_ORACLE").expect("KELVIN_ORACLE is set")).join("upgrade");
    let relative = path.strip_prefix(ref_root()).map_err(|_| "not a corpus file".to_string())?;
    let expected = oracle.join(relative).with_extension("kicad_sch.expected");
    if !expected.exists() {
        let work_root = oracle.join("work");
        for file in super::corpus(&["kicad_sch", "kicad_pro"]) {
            let copy = work_root.join(file.strip_prefix(ref_root()).expect("corpus files are under the reference root"));
            if !copy.exists() {
                fs::create_dir_all(copy.parent().expect("a file has a parent")).map_err(|e| e.to_string())?;
                fs::copy(&file, &copy).map_err(|e| e.to_string())?;
                make_writable(&copy)?;
            }
        }
        let work = work_root.join(relative);
        let cli = env::var("KICAD_CLI").expect("KICAD_CLI is set in .cargo/config.toml");
        let output = Command::new(cli).args(["sch", "upgrade", "--force"]).arg(&work).output().map_err(|e| e.to_string())?;
        let result = if output.status.success() {
            fs::create_dir_all(expected.parent().expect("a file has a parent")).map_err(|e| e.to_string())?;
            fs::copy(&work, &expected).map(|_| ()).map_err(|e| e.to_string())
        } else {
            Err(format!("kicad-cli failed: {}", String::from_utf8_lossy(&output.stderr).trim()))
        };
        fs::copy(path, &work).map_err(|e| e.to_string())?;
        make_writable(&work)?;
        result?;
    }
    let text = fs::read_to_string(&expected).map_err(|e| e.to_string())?;
    Ok(text.replace("\r\n", "\n"))
}

fn make_writable(path: &Path) -> Result<(), String> {
    let mut permissions = fs::metadata(path).map_err(|e| e.to_string())?.permissions();
    #[allow(clippy::permissions_set_readonly_false)]
    permissions.set_readonly(false);
    fs::set_permissions(path, permissions).map_err(|e| e.to_string())
}
