// Port of KiCad 10.0.8 common/jobs/job_dispatcher.cpp (the result of a job: its exit code and its reporter): the outcome of an output job as the files that it wrote and the notes that it made.

use std::path::Path;
use std::time::{Duration, SystemTime};

use kelvin_engine::pcb::export::Severity;
use kelvin_engine::pcb::export::jobs::JobOutcome;

pub type Written = (Vec<String>, Vec<String>);

pub fn started() -> SystemTime {
    SystemTime::now() - Duration::from_secs(2)
}

fn written_since(directory: &Path, started: SystemTime) -> Vec<String> {
    let mut files: Vec<String> = std::fs::read_dir(directory)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| entry.metadata().is_ok_and(|meta| meta.is_file() && meta.modified().is_ok_and(|modified| modified >= started)))
        .map(|entry| entry.path().to_string_lossy().into_owned())
        .collect();
    files.sort();
    files
}

pub fn finish(outcome: JobOutcome, directory: &Path, started: SystemTime, file: Option<&Path>) -> Result<Written, String> {
    let texts = |severity: Severity| -> Vec<String> { outcome.reporter.messages.iter().filter(|(kind, _)| *kind == severity).map(|(_, text)| text.trim().to_owned()).collect() };
    let errors = texts(Severity::Error);
    if outcome.code != 0 || !errors.is_empty() {
        return Err(if errors.is_empty() { format!("The job stopped with code {}.", outcome.code) } else { errors.join(" ") });
    }
    let files = match file {
        Some(file) => vec![file.to_string_lossy().into_owned()],
        None => written_since(directory, started),
    };
    Ok((files, texts(Severity::Warning)))
}
