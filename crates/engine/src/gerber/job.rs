// Port of KiCad 10.0.8 gerbview/job_file_reader.cpp (GERBER_JOBFILE_READER::ReadGerberJobFile).

#[derive(Debug, PartialEq, Eq)]
pub enum JobFile {
    Files(Vec<String>),
    Outdated,
    Unreadable,
}

pub const OUTDATED_JOB_FILE: &str = "This job file uses an outdated format. Please recreate it.";

/// The plot files that a Gerber job file names, in the order of its `FilesAttributes` block.
pub fn read_job_file(text: &str) -> JobFile {
    let Some(first) = text.lines().next() else { return JobFile::Unreadable };
    if !first.contains('{') {
        return JobFile::Outdated;
    }
    let Ok(json) = serde_json::from_str::<serde_json::Value>(text) else { return JobFile::Unreadable };
    let Some(entries) = json["FilesAttributes"].as_array() else { return JobFile::Files(Vec::new()) };
    let paths: Option<Vec<String>> = entries.iter().map(|entry| entry["Path"].as_str().map(str::to_owned)).collect();
    paths.map_or(JobFile::Unreadable, JobFile::Files)
}
