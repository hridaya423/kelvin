use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::time::Duration;
use std::{env, fs};

use kelvin_engine::sch::legacy_lib::LegacyLibCache;
use kelvin_engine::sch::write_symbol_lib;

use crate::{corpus, run_with_timeout};

/// The gate of the legacy `.lib` reader: every corpus library with a legacy header loads, and its conversion equals
/// what `kicad-cli sym upgrade` writes for a private copy. `kicad-cli` on Windows ends its lines with CRLF; the gate
/// compares the lines.
pub fn compare(filter: Option<&str>) -> ExitCode {
    let oracle_root = PathBuf::from(env::var("KELVIN_ORACLE").expect("KELVIN_ORACLE is set in .cargo/config.toml"));
    let ref_root = PathBuf::from(env::var("KELVIN_REF").expect("KELVIN_REF is set")).join("kicad");
    let (mut equal, mut different, mut failed) = (0, Vec::new(), Vec::new());
    for path in corpus(&["lib"]) {
        if filter.is_some_and(|f| !path.to_string_lossy().replace('\\', "/").contains(f)) {
            continue;
        }
        if !fs::read(&path).is_ok_and(|bytes| bytes.starts_with(b"EESchema-LIB")) {
            continue;
        }
        let relative = path.strip_prefix(&ref_root).expect("corpus files are under the reference root");
        let expected_path = oracle_root.join("legacy-lib").join(relative).with_extension("kicad_sym");
        if !expected_path.exists() && !run_upgrade(&path, &expected_path, &oracle_root.join("work-legacy-lib")) {
            failed.push((path, "kicad-cli did not convert the library".to_string()));
            continue;
        }
        let ours = match LegacyLibCache::load(&path) {
            Ok(cache) => write_symbol_lib(&cache.convert()),
            Err(error) => {
                failed.push((path, error.to_string()));
                continue;
            }
        };
        let expected = fs::read_to_string(&expected_path).expect("read the kicad-cli library").replace("\r\n", "\n");
        if ours == expected {
            equal += 1;
        } else {
            let ours_path = expected_path.with_extension("ours.kicad_sym");
            fs::write(&ours_path, &ours).expect("write our library");
            different.push((path, ours_path));
        }
    }
    println!("legacy-lib: equal {equal}, different {}, failed {}", different.len(), failed.len());
    for (path, ours) in &different {
        println!("DIFF {} (ours: {})", path.display(), ours.display());
    }
    for (path, reason) in &failed {
        println!("FAIL {}: {reason}", path.display());
    }
    if different.is_empty() && failed.is_empty() { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}

/// `kicad-cli sym upgrade` of a copy of the library and its `.dcm` file.
fn run_upgrade(library: &Path, out: &Path, work: &Path) -> bool {
    let _ = fs::remove_dir_all(work);
    fs::create_dir_all(work).expect("create work directory");
    let name = library.file_name().expect("a library has a name");
    fs::copy(library, work.join(name)).expect("copy the library");
    let docs = library.with_extension("dcm");
    if docs.is_file() {
        fs::copy(&docs, work.join(name).with_extension("dcm")).expect("copy the document file");
    }
    let converted = work.join("converted.kicad_sym");
    let cli = env::var("KICAD_CLI").expect("KICAD_CLI is set in .cargo/config.toml");
    let mut command = Command::new(cli);
    command.args(["sym", "upgrade", "--output"]).arg(&converted).arg(work.join(name));
    command.stdout(Stdio::null()).stderr(Stdio::null());
    let finished = run_with_timeout(&mut command, Duration::from_secs(900)) && converted.is_file();
    if finished {
        fs::create_dir_all(out.parent().expect("a file has a parent")).expect("create oracle directory");
        fs::copy(&converted, out).expect("store the kicad-cli library");
    }
    let _ = fs::remove_dir_all(work);
    finished
}
