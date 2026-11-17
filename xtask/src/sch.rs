use std::collections::HashMap;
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
    let (mut identical, mut rejected, mut masked) = (0, 0, 0);
    let mut projects = Projects::default();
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
            _ => check_schematic(&path, &source, &mut projects, &mut masked),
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
    if masked > 0 {
        println!("compared with generated identifiers masked and items unordered: {masked}");
    }
    if filter.is_none_or(|f| f.starts_with("demos") || "demos".contains(f)) {
        errors.extend(demo_sheet_counts());
    }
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

/// Prints one schematic as the gate writes it, to compare it with the file or the upgrade oracle by hand.
pub fn write_one(path: &Path) -> ExitCode {
    let Ok(source) = fs::read_to_string(path) else {
        eprintln!("{}: cannot read", path.display());
        return ExitCode::FAILURE;
    };
    let path = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    let version = file_version(&source).unwrap_or(0);
    let written = if version == sch::SEXPR_SCHEMATIC_FILE_VERSION {
        let mut projects = Projects::default();
        editor_schematic(&path, &mut projects).map(|(s, index)| sch::write_screen(&s.screens[index].screen, &s.save_context(index)))
    } else {
        sch::load_schematic(&path, &own_project_name(&path)).map_err(|e| e.to_string()).map(|s| {
            let mut context = s.save_context(0);
            context.ordinal_path = None;
            context.embedded = None;
            sch::write_screen(&s.screens[0].screen, &context)
        })
    };
    match written {
        Ok(text) => {
            print!("{text}");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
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

/// Loaded schematics by root file, so that each project loads once.
#[derive(Default)]
struct Projects(HashMap<PathBuf, Option<sch::Schematic>>);

/// A file in the current format is saved as the editor saves it from its project. A file in an older format is saved
/// as `kicad-cli sch upgrade` saves it: from a fresh load that is not part of the loaded hierarchy, so no screen has an
/// ordinal path and none writes the embedded data.
fn check_schematic(path: &Path, source: &str, projects: &mut Projects, masked: &mut usize) -> Outcome {
    let version = match file_version(source) {
        Ok(version) => version,
        Err(error) => return Outcome::Error(error),
    };
    if version > sch::SEXPR_SCHEMATIC_FILE_VERSION {
        return Outcome::Rejected;
    }
    if version == sch::SEXPR_SCHEMATIC_FILE_VERSION {
        return match editor_schematic(path, projects) {
            Ok((schematic, index)) => {
                compare(&sch::write_screen(&schematic.screens[index].screen, &schematic.save_context(index)), source)
            }
            Err(error) => Outcome::Error(error),
        };
    }
    let expected = match upgraded_schematic(path) {
        Ok(expected) => expected,
        Err(error) => return Outcome::Error(error),
    };
    let schematic = match sch::load_schematic(path, &own_project_name(path)) {
        Ok(schematic) => schematic,
        Err(error) => return Outcome::Error(error.to_string()),
    };
    let mut context = schematic.save_context(0);
    context.ordinal_path = None;
    context.embedded = None;
    let written = sch::write_screen(&schematic.screens[0].screen, &context);
    compare_upgraded(&written, &expected, source, masked)
}

/// The project name of a file opened as its own root: the stem when a project file sits next to it.
fn own_project_name(path: &Path) -> String {
    if path.with_extension("kicad_pro").exists() {
        path.file_stem().map(|stem| stem.to_string_lossy().into_owned()).unwrap_or_default()
    } else {
        String::new()
    }
}

/// The schematic that holds the file: the project in the file's directory or its parent whose hierarchy reaches the
/// file, or else the file opened as its own root.
fn editor_schematic<'a>(path: &Path, projects: &'a mut Projects) -> Result<(&'a sch::Schematic, usize), String> {
    let mut roots = Vec::new();
    if path.with_extension("kicad_pro").exists() {
        roots.push(path.to_path_buf());
    }
    for dir in path.ancestors().skip(1).take(2) {
        let mut found: Vec<PathBuf> = fs::read_dir(dir)
            .map(|entries| {
                entries
                    .flatten()
                    .map(|entry| entry.path())
                    .filter(|p| p.extension().is_some_and(|e| e == "kicad_pro"))
                    .map(|p| p.with_extension("kicad_sch"))
                    .filter(|p| p.exists() && p != path)
                    .collect()
            })
            .unwrap_or_default();
        found.sort();
        roots.extend(found);
    }
    let mut chosen = None;
    for root in roots {
        let name = root.file_stem().map(|stem| stem.to_string_lossy().into_owned()).unwrap_or_default();
        let schematic = projects.0.entry(root.clone()).or_insert_with(|| sch::load_schematic(&root, &name).ok());
        if let Some(index) = schematic.as_ref().and_then(|s| s.screens.iter().position(|loaded| loaded.file == path)) {
            chosen = Some((root, index));
            break;
        }
    }
    let (root, index) = match chosen {
        Some(found) => found,
        None => {
            let schematic = sch::load_schematic(path, &own_project_name(path)).map_err(|error| error.to_string())?;
            projects.0.insert(path.to_path_buf(), Some(schematic));
            (path.to_path_buf(), 0)
        }
    };
    Ok((projects.0[&root].as_ref().expect("the project loaded"), index))
}

/// Identifiers that a load generates, for items an old file stored without one, differ from KiCad's on every run, and
/// the save orders items by identifier. Such a file is compared with those identifiers masked and with its top-level
/// items as an unordered set.
fn compare_upgraded(written: &str, expected: &str, source: &str, masked: &mut usize) -> Outcome {
    if written == expected {
        return Outcome::Identical;
    }
    let (written_masked, written_count) = mask_generated_uuids(written, source);
    let (expected_masked, expected_count) = mask_generated_uuids(expected, source);
    if written_count == 0 && expected_count == 0 {
        return compare(written, expected);
    }
    *masked += 1;
    let mut written_items = top_level_items(&written_masked);
    let mut expected_items = top_level_items(&expected_masked);
    written_items.sort_unstable();
    expected_items.sort_unstable();
    let written_only: Vec<&String> = written_items.iter().filter(|item| !expected_items.contains(item)).collect();
    let expected_only: Vec<&String> = expected_items.iter().filter(|item| !written_items.contains(item)).collect();
    match (written_only.first(), expected_only.first()) {
        (None, None) if written_items.len() == expected_items.len() => Outcome::Identical,
        (Some(a), Some(b)) => match compare(a, b) {
            Outcome::Different(reason) => Outcome::Different(format!("unordered items: {reason}")),
            other => other,
        },
        (a, b) => Outcome::Different(format!(
            "unordered items: wrote {} items, expected {}; first unmatched {:?}",
            written_items.len(),
            expected_items.len(),
            a.or(b).map(|item| item.lines().next().unwrap_or_default().trim())
        )),
    }
}

fn mask_generated_uuids(text: &str, source: &str) -> (String, usize) {
    let bytes = text.as_bytes();
    let mut out = String::with_capacity(text.len());
    let (mut count, mut at, mut copied) = (0, 0, 0);
    while at + 38 <= bytes.len() {
        let candidate = &bytes[at..at + 38];
        let is_uuid = candidate[0] == b'"'
            && candidate[37] == b'"'
            && candidate[1..37]
                .iter()
                .enumerate()
                .all(|(i, &b)| if [8, 13, 18, 23].contains(&i) { b == b'-' } else { b.is_ascii_hexdigit() });
        if is_uuid && !source.contains(&text[at + 1..at + 37]) {
            out.push_str(&text[copied..at]);
            out.push_str("\"generated\"");
            count += 1;
            at += 38;
            copied = at;
        } else {
            at += 1;
        }
    }
    out.push_str(&text[copied..]);
    (out, count)
}

/// The top-level items of a written file. KiCad orders the pins that a load creates for a symbol by heap address, so
/// within an item the runs of pins with generated identifiers are sorted.
fn top_level_items(text: &str) -> Vec<String> {
    let mut items: Vec<Vec<String>> = Vec::new();
    for line in text.lines() {
        if line.starts_with("\t(") || items.is_empty() {
            items.push(Vec::new());
        }
        let item = items.last_mut().expect("an item is open");
        if line.starts_with("\t\t(") || line == "\t)" || item.is_empty() {
            item.push(String::new());
        }
        let block = item.last_mut().expect("a block is open");
        block.push_str(line);
        block.push('\n');
    }
    let is_generated_pin = |block: &String| block.starts_with("\t\t(pin ") && block.contains("\"generated\"");
    items
        .into_iter()
        .map(|mut blocks| {
            let mut start = 0;
            while start < blocks.len() {
                let length = blocks[start..].iter().take_while(|block| is_generated_pin(block)).count();
                blocks[start..start + length].sort_unstable();
                start += length.max(1);
            }
            blocks.concat()
        })
        .collect()
}

/// Loads each demo project and compares its sheet count with the `sheets` list of its project file.
fn demo_sheet_counts() -> Vec<(String, String)> {
    let mut failures = Vec::new();
    let (mut checked, mut matched) = (0, 0);
    for pro in super::corpus(&["kicad_pro"]).into_iter().filter(|p| p.starts_with(ref_root().join("demos"))) {
        let root = pro.with_extension("kicad_sch");
        let Some(expected) = fs::read_to_string(&pro).ok().and_then(|text| project_sheet_count(&text)) else {
            continue;
        };
        if !root.exists() {
            continue;
        }
        checked += 1;
        let display = root.to_string_lossy().replace('\\', "/");
        let name = root.file_stem().map(|stem| stem.to_string_lossy().into_owned()).unwrap_or_default();
        match sch::load_schematic(&root, &name) {
            Ok(schematic) if schematic.sheet_count() == expected && schematic.errors.is_empty() => matched += 1,
            Ok(schematic) => failures.push((
                display,
                format!("{} sheets, the project lists {expected}; load errors: {:?}", schematic.sheet_count(), schematic.errors),
            )),
            Err(error) => failures.push((display, error.to_string())),
        }
    }
    println!("demo projects: {checked} loaded, {matched} with the sheet count of their project file");
    failures
}

/// The number of entries in the `"sheets"` list of a project file.
fn project_sheet_count(text: &str) -> Option<usize> {
    let start = text.find("\"sheets\": [")? + "\"sheets\": [".len();
    let (mut depth, mut count) = (1, 0);
    let (mut in_string, mut escaped) = (false, false);
    for c in text[start..].chars() {
        if in_string {
            match c {
                _ if escaped => escaped = false,
                '\\' => escaped = true,
                '"' => in_string = false,
                _ => {}
            }
            continue;
        }
        match c {
            '"' => in_string = true,
            '[' => {
                depth += 1;
                if depth == 2 {
                    count += 1;
                }
            }
            ']' => {
                depth -= 1;
                if depth == 0 {
                    return Some(count);
                }
            }
            _ => {}
        }
    }
    None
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
