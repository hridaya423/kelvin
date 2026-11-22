use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum ChildEnd {
    Exit(i32),
    StoppedAtLimit,
    NotStarted,
}

impl ChildEnd {
    pub(crate) fn failure(&self) -> Option<String> {
        match self {
            ChildEnd::Exit(0) => None,
            ChildEnd::Exit(code) => Some(format!("ended with exit code {code}")),
            ChildEnd::StoppedAtLimit => Some("stopped at the time limit".into()),
            ChildEnd::NotStarted => Some("did not start".into()),
        }
    }
}

pub(crate) fn run_to_end(command: &mut Command, limit: Duration) -> ChildEnd {
    command.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    let Ok(mut child) = command.spawn() else { return ChildEnd::NotStarted };
    let started = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                crate::count_child_end(Some(status));
                return ChildEnd::Exit(status.code().unwrap_or(-1));
            }
            Ok(None) if started.elapsed() < limit => thread::sleep(Duration::from_millis(50)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                crate::count_child_end(None);
                return ChildEnd::StoppedAtLimit;
            }
        }
    }
}

fn marker(output: &Path) -> PathBuf {
    let mut name = output.file_name().expect("an oracle output has a name").to_os_string();
    name.push(".exit0");
    output.with_file_name(name)
}

fn discard(output: &Path) {
    let _ = fs::remove_file(marker(output));
    if output.is_dir() {
        let _ = fs::remove_dir_all(output);
    } else {
        let _ = fs::remove_file(output);
    }
}

pub(crate) fn stored(output: &Path) -> bool {
    output.exists() && marker(output).is_file()
}

pub(crate) fn produce(command: &mut Command, limit: Duration, output: &Path) -> Result<(), String> {
    discard(output);
    let end = run_to_end(command, limit);
    let failure = match end.failure() {
        Some(failure) => Some(failure),
        None if !output.exists() => Some(format!("ended with exit code 0 and wrote no {}", output.display())),
        None => None,
    };
    match failure {
        None => fs::write(marker(output), "exit code 0\n").map_err(|error| format!("cannot mark {} as complete: {error}", output.display())),
        Some(failure) => {
            discard(output);
            Err(format!("kicad-cli {failure}"))
        }
    }
}

#[cfg(test)]
pub(crate) mod fakes {
    use std::process::Command;

    pub(crate) fn exits_with(code: i32) -> Command {
        let mut command = Command::new("cmd");
        command.args(["/C", "exit", &code.to_string()]);
        command
    }

    pub(crate) fn never_ends() -> Command {
        let mut command = Command::new("ping");
        command.args(["-n", "60", "127.0.0.1"]);
        command
    }

    pub(crate) fn writes_then_exits_with(path: &std::path::Path, code: i32) -> Command {
        use std::os::windows::process::CommandExt;
        let mut command = Command::new("cmd");
        command.raw_arg(format!("/C echo cut>{} & exit {code}", path.display()));
        command
    }

    pub(crate) fn writes_and_ends(path: &std::path::Path) -> Command {
        writes_then_exits_with(path, 0)
    }

    pub(crate) fn scratch(name: &str) -> std::path::PathBuf {
        let directory = std::env::temp_dir().join(format!("kelvin-oracle-end-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&directory);
        std::fs::create_dir_all(&directory).expect("create the scratch directory");
        directory
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    const LIMIT: Duration = Duration::from_secs(20);

    #[test]
    fn an_oracle_run_that_ends_with_a_code_that_is_not_zero_leaves_no_stored_output() {
        let work = fakes::scratch("code");
        let output = work.join("kicad.svg");
        let error = produce(&mut fakes::writes_then_exits_with(&output, 3), LIMIT, &output).expect_err("a run with exit code 3 fails");
        assert_eq!(error, "kicad-cli ended with exit code 3");
        assert!(!output.exists() && !stored(&output), "the cut output is removed and is not marked");
    }

    #[test]
    fn an_oracle_run_that_does_not_end_in_time_is_stopped_and_leaves_no_stored_output() {
        let work = fakes::scratch("limit");
        let output = work.join("kicad.svg");
        let error = produce(&mut fakes::never_ends(), Duration::from_millis(300), &output).expect_err("a run that does not end fails");
        assert_eq!(error, "kicad-cli stopped at the time limit");
        assert!(!stored(&output));
    }

    #[test]
    fn an_oracle_run_that_ends_with_code_zero_and_writes_no_output_fails() {
        let work = fakes::scratch("silent");
        let output = work.join("kicad.svg");
        let error = produce(&mut fakes::exits_with(0), LIMIT, &output).expect_err("a missing output fails");
        assert!(error.contains("wrote no"), "{error}");
        assert!(!stored(&output));
    }

    #[test]
    fn an_oracle_run_that_ends_with_code_zero_marks_its_output_as_stored() {
        let work = fakes::scratch("complete");
        let output = work.join("kicad.svg");
        produce(&mut fakes::writes_and_ends(&output), LIMIT, &output).expect("a complete run succeeds");
        assert!(stored(&output));
        fs::remove_file(marker(&output)).expect("remove the marker");
        assert!(!stored(&output), "an output without the marker of a complete run is not stored");
    }

    #[test]
    fn a_program_that_does_not_exist_is_a_named_failure() {
        let work = fakes::scratch("absent");
        let output = work.join("kicad.svg");
        let error = produce(&mut Command::new("kelvin-no-such-program"), LIMIT, &output).expect_err("a missing program fails");
        assert_eq!(error, "kicad-cli did not start");
    }
}
