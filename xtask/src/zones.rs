use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::time::{Duration, Instant};
use std::{env, fs};

const ORACLE_TIMEOUT: Duration = Duration::from_secs(3600);

fn ref_root() -> PathBuf {
    PathBuf::from(env::var("KELVIN_REF").expect("KELVIN_REF is set in .cargo/config.toml")).join("kicad")
}

fn oracle_root() -> PathBuf {
    PathBuf::from(env::var("KELVIN_ORACLE").expect("KELVIN_ORACLE is set in .cargo/config.toml")).join("zones")
}

/// The corpus boards that hold a zone, smallest first, with their path relative to the reference root.
fn zone_boards(filter: Option<&str>) -> Vec<(PathBuf, String)> {
    let root = ref_root();
    let mut boards: Vec<(u64, PathBuf, String)> = Vec::new();
    for path in super::corpus(&["kicad_pcb"]) {
        let shown = path.strip_prefix(&root).expect("corpus files are under the reference root").to_string_lossy().replace('\\', "/");
        if filter.is_some_and(|f| !shown.contains(f)) {
            continue;
        }
        let Ok(bytes) = fs::read(&path) else { continue };
        if bytes.windows(5).any(|w| w == b"(zone") {
            boards.push((bytes.len() as u64, path, shown));
        }
    }
    boards.sort();
    boards.into_iter().map(|(_, path, shown)| (path, shown)).collect()
}

/// The private copy of a corpus board under the oracle root.
fn oracle_copy(shown: &str) -> PathBuf {
    oracle_root().join(shown)
}

fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(suffix);
    PathBuf::from(name)
}

/// `kicad-cli pcb drc --refill-zones --save-board` on a private copy of each board. The saved copy is the oracle
/// board, `.json` its DRC report, `.time` the wall time of the run; `.fail` records a failure.
pub fn oracle(rest: &[&str]) -> ExitCode {
    let (mut done, mut cached, mut failed) = (0, 0, 0);
    for (path, shown) in zone_boards(rest.first().copied()) {
        let copy = oracle_copy(&shown);
        if with_suffix(&copy, ".time").exists() || with_suffix(&copy, ".fail").exists() {
            cached += 1;
            continue;
        }
        match refill_with_kicad(&path, &copy) {
            Ok(seconds) => {
                done += 1;
                println!("{shown}: {seconds:.1} s");
            }
            Err(failure) => {
                failed += 1;
                println!("{shown}: FAILED {failure}");
            }
        }
    }
    println!("zones oracle: refilled {done}, cached {cached}, failed {failed}");
    ExitCode::SUCCESS
}

/// The exit code of `command`, or `None` when it does not start or runs past `limit` and is killed.
fn exit_code_with_timeout(command: &mut Command, limit: Duration) -> Option<i32> {
    let mut child = command.spawn().ok()?;
    let started = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return status.code(),
            Ok(None) if started.elapsed() < limit => std::thread::sleep(Duration::from_millis(200)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    }
}

fn refill_with_kicad(board: &Path, copy: &Path) -> Result<f64, String> {
    let dir = copy.parent().expect("a board has a directory");
    fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let companions: Vec<PathBuf> = ["kicad_pro", "kicad_prl", "kicad_dru"].map(|e| board.with_extension(e)).into_iter().filter(|p| p.exists()).collect();
    fs::copy(board, copy).map_err(|e| e.to_string())?;
    for file in &companions {
        fs::copy(file, copy.with_extension(file.extension().expect("an extension"))).map_err(|e| e.to_string())?;
    }
    let tmp = PathBuf::from("D:/kelvin/tmp");
    let mut command = Command::new(env::var("KICAD_CLI").expect("KICAD_CLI is set in .cargo/config.toml"));
    command
        .args(["pcb", "drc", "--refill-zones", "--save-board", "--format", "json", "--severity-all", "--output"])
        .arg(with_suffix(copy, ".json"))
        .arg(copy)
        .env("TMP", &tmp)
        .env("TEMP", &tmp)
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    let started = Instant::now();
    let status = exit_code_with_timeout(&mut command, ORACLE_TIMEOUT);
    let seconds = started.elapsed().as_secs_f64();
    for file in &companions {
        let _ = fs::remove_file(copy.with_extension(file.extension().expect("an extension")));
    }
    match status {
        Some(0) => {
            fs::write(with_suffix(copy, ".time"), format!("{seconds:.1}\n")).map_err(|e| e.to_string())?;
            Ok(seconds)
        }
        other => {
            let failure = match other {
                Some(code) => format!("exit code {code}"),
                None => "timed out or failed to start".to_string(),
            };
            let _ = fs::remove_file(copy);
            let _ = fs::write(with_suffix(copy, ".fail"), &failure);
            Err(failure)
        }
    }
}
