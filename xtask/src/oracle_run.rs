use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};
use std::{fs, thread};

static ENDED_WITH_ZERO: AtomicUsize = AtomicUsize::new(0);
static ENDED_WITH_OTHER: AtomicUsize = AtomicUsize::new(0);
static STOPPED_AT_LIMIT: AtomicUsize = AtomicUsize::new(0);

pub(crate) const KICAD_REFUSES_EXIT_CODE: i32 = 3;

const KICAD_REFUSES: [&str; 2] = ["issue24543.kicad_sch", "issue24544.kicad_sch"];

pub(crate) fn kicad_refuses(design: &Path) -> bool {
    design.file_name().is_some_and(|name| KICAD_REFUSES.iter().any(|refused| name == *refused))
}

pub(crate) fn child_process_line() -> String {
    format!(
        "child processes: {} ended with exit code 0, {} with another exit code, {} stopped at the time limit",
        ENDED_WITH_ZERO.load(Ordering::Relaxed),
        ENDED_WITH_OTHER.load(Ordering::Relaxed),
        STOPPED_AT_LIMIT.load(Ordering::Relaxed)
    )
}

pub(crate) fn run_child(command: &mut Command, limit: Duration) -> Result<i32, String> {
    let mut child = command.spawn().map_err(|e| {
        ENDED_WITH_OTHER.fetch_add(1, Ordering::Relaxed);
        format!("could not start: {e}")
    })?;
    let started = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                let code = status.code().unwrap_or(-1);
                let counter = if code == 0 { &ENDED_WITH_ZERO } else { &ENDED_WITH_OTHER };
                counter.fetch_add(1, Ordering::Relaxed);
                return Ok(code);
            }
            Ok(None) if started.elapsed() < limit => thread::sleep(Duration::from_millis(200)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                STOPPED_AT_LIMIT.fetch_add(1, Ordering::Relaxed);
                return Err(format!("stopped at the time limit of {} s", limit.as_secs()));
            }
        }
    }
}

pub(crate) fn run_oracle(command: &mut Command, limit: Duration, expected_codes: &[i32]) -> Result<(), String> {
    let code = run_child(command, limit)?;
    if expected_codes.contains(&code) { Ok(()) } else { Err(format!("ended with exit code {code}, the gate expects {expected_codes:?}")) }
}

pub(crate) fn json_output(path: &Path) -> Result<(), String> {
    let text = fs::read_to_string(path).map_err(|e| format!("output {} missing: {e}", path.display()))?;
    serde_json::from_str::<serde_json::Value>(&text).map(|_| ()).map_err(|e| format!("output {} is cut or not JSON: {e}", path.display()))
}

pub(crate) fn non_empty_output(path: &Path) -> Result<(), String> {
    match fs::metadata(path) {
        Ok(meta) if meta.len() > 0 => Ok(()),
        Ok(_) => Err(format!("output {} is empty", path.display())),
        Err(e) => Err(format!("output {} missing: {e}", path.display())),
    }
}

#[cfg(test)]
pub(crate) mod dying {
    use std::process::Command;

    pub(crate) fn exits_with(code: i32) -> Command {
        let text = format!("exit {code}");
        let mut command = if cfg!(windows) { Command::new("cmd") } else { Command::new("sh") };
        command.arg(if cfg!(windows) { "/C" } else { "-c" }).arg(text);
        command
    }

    pub(crate) fn hangs() -> Command {
        if cfg!(windows) {
            let mut command = Command::new("ping");
            command.args(["-n", "30", "127.0.0.1"]);
            command
        } else {
            let mut command = Command::new("sleep");
            command.arg("30");
            command
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::dying::{exits_with, hangs};
    use super::*;

    #[test]
    fn a_process_that_exits_with_another_code_a_stopped_process_and_a_cut_output_are_failures() {
        assert_eq!(run_oracle(&mut exits_with(0), Duration::from_secs(20), &[0]), Ok(()));
        assert!(run_oracle(&mut exits_with(3), Duration::from_secs(20), &[0]).unwrap_err().contains("exit code 3"));
        assert_eq!(run_oracle(&mut exits_with(5), Duration::from_secs(20), &[0, 5]), Ok(()));
        assert!(run_oracle(&mut hangs(), Duration::from_millis(600), &[0]).unwrap_err().contains("time limit"));
        let folder = std::env::temp_dir().join(format!("oracle-run-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let (missing, cut, whole, empty) = (folder.join("missing.json"), folder.join("cut.json"), folder.join("whole.json"), folder.join("empty.json"));
        fs::write(&cut, "{\"violations\": [").unwrap();
        fs::write(&whole, "{\"violations\": []}").unwrap();
        fs::write(&empty, "").unwrap();
        assert!(json_output(&missing).unwrap_err().contains("missing"));
        assert!(json_output(&cut).unwrap_err().contains("cut"));
        assert_eq!(json_output(&whole), Ok(()));
        assert!(non_empty_output(&empty).unwrap_err().contains("empty"));
        assert!(kicad_refuses(Path::new("qa/data/pcbnew/issue24543/issue24543.kicad_sch")) && !kicad_refuses(Path::new("pic_programmer.kicad_sch")));
        assert!(child_process_line().starts_with("child processes: "));
        let _ = fs::remove_dir_all(&folder);
    }
}

const KNOWN_FAILURES: &str = include_str!("known_oracle_failures.txt");

pub(crate) fn run_logged(command: &mut Command, log: &Path, limit: Duration) -> Result<String, String> {
    let file = fs::File::create(log).map_err(|e| format!("could not make the log {}: {e}", log.display()))?;
    let copy = file.try_clone().map_err(|e| format!("could not share the log {}: {e}", log.display()))?;
    command.stdin(Stdio::null()).stdout(file).stderr(copy);
    let ended = run_child(command, limit);
    let text = fs::read(log).map(|bytes| String::from_utf8_lossy(&bytes).into_owned()).unwrap_or_default();
    let _ = fs::remove_file(log);
    match ended? {
        0 => Ok(text),
        code => Err(format!("ended with exit code {code}: {}", text.trim())),
    }
}

pub(crate) fn is_known_failure(gate: &str, file: &str) -> bool {
    KNOWN_FAILURES.lines().any(|line| line.strip_prefix(gate).and_then(|rest| rest.strip_prefix(' ')) == Some(file))
}
