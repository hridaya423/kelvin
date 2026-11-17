// Port of KiCad 10.0.8 common/project/project_archiver.cpp.

use std::collections::BTreeSet;
use std::fmt;
use std::path::{Component, Path, PathBuf};
use std::sync::OnceLock;

use regex::Regex;

use super::platform::{LocalTime, dir_entries, local_time};
use super::zip::{self, ZipError, ZipWriter};

const EXTENSIONS: &[&str] = &["kicad_pro", "kicad_prl", "kicad_sch", "kicad_sym", "kicad_pcb", "kicad_mod", "kicad_dru", "kicad_wks", "kicad_jobset", "json", "wbk"];

const FILES: &[&str] = &["fp-lib-table", "sym-lib-table", "design-block-lib-table"];

const EXTRA_EXTENSIONS: &[&str] = &[
    "pro", "sch", "lib", "dcm", "cmp", "brd", "mod", "stp", "step", "wrl", "gbrjob", "pos", "drl", "nc", "xnc", "d356", "rpt", "net", "py", "pdf", "txt",
    "cir", "sub", "model", "ibs", "pkg", "cad",
];

/// `FILEEXT::GerberFileExtensionsRegex`, searched (not anchored) in a lower-case extension.
pub fn gerber_extensions() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(gbr|gko|pho|(g[tb][alops])|(gm?\d\d*)|(gp[tb]))").expect("the Gerber pattern compiles"))
}

/// One line of the archiver's report, with the severity KiCad gives it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Report {
    Info(String),
    Error(String),
}

#[derive(Debug)]
pub enum ArchiveError {
    Create { path: PathBuf, error: std::io::Error },
    OpenDir(PathBuf),
    Read { path: PathBuf, error: ZipError },
    Escapes(String),
}

impl fmt::Display for ArchiveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ArchiveError::Create { path, error } => write!(f, "Failed to create file '{}': {error}", path.display()),
            ArchiveError::OpenDir(path) => write!(f, "Error opening directory: '{}'.", path.display()),
            ArchiveError::Read { path, error } => write!(f, "{}: {error}", path.display()),
            ArchiveError::Escapes(name) => {
                write!(f, "Refusing to extract file '{name}': the archive entry points outside of the destination directory.")
            }
        }
    }
}

impl std::error::Error for ArchiveError {}

/// The files under `dir` in `wxDir::Traverse` order with `wxDIR_FILES | wxDIR_DIRS`: each folder's subfolders first,
/// depth first, then its files; hidden entries are left out.
fn traverse(dir: &Path, files: &mut Vec<PathBuf>) {
    let entries = dir_entries(dir);
    for sub in entries.iter().filter(|p| p.is_dir()) {
        traverse(sub, files);
    }
    files.extend(entries.into_iter().filter(|p| !p.is_dir()));
}

fn extension_lower(path: &Path) -> String {
    path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default()
}

fn wants(path: &Path, include_extra: bool) -> bool {
    let ext = extension_lower(path);
    if !ext.is_empty() {
        return EXTENSIONS.contains(&ext.as_str())
            || (include_extra && EXTRA_EXTENSIONS.contains(&ext.as_str()))
            || (include_extra && gerber_extensions().is_match(&ext));
    }
    let name = path.file_stem().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
    !name.is_empty() && FILES.contains(&name.as_str())
}

fn entry_name(path: &Path, base: &Path) -> String {
    let relative = path.strip_prefix(base).unwrap_or(path);
    relative.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect::<Vec<_>>().join("/")
}

/// The files that `PROJECT_ARCHIVER::Archive` puts into the archive, in its order, as names relative to `src_dir`.
pub fn files_to_archive(src_dir: &Path, include_extra: bool) -> Vec<(String, PathBuf)> {
    let mut files = Vec::new();
    traverse(src_dir, &mut files);
    files.into_iter().filter(|p| wants(p, include_extra)).map(|p| (entry_name(&p, src_dir), p)).collect()
}

fn report_size(size: u64) -> String {
    const KB: f32 = 1024.0;
    const MB: f32 = KB * 1024.0;
    let s = size as f32;
    if s >= MB {
        format!("{:.2} MB", s / MB)
    } else if s >= KB {
        format!("{:.2} KB", s / KB)
    } else {
        format!("{size} bytes")
    }
}

/// `PROJECT_ARCHIVER::Archive`. A file that cannot be read is reported and left out, as KiCad does.
pub fn archive(src_dir: &Path, dest_file: &Path, verbose: bool, include_extra: bool) -> Result<Vec<Report>, ArchiveError> {
    if !src_dir.is_dir() {
        return Err(ArchiveError::OpenDir(src_dir.to_path_buf()));
    }
    let mut reports = Vec::new();
    let mut zip = ZipWriter::new();
    let mut uncompressed = 0u64;
    for (name, path) in files_to_archive(src_dir, include_extra) {
        let read = std::fs::read(&path).and_then(|data| Ok((data, std::fs::metadata(&path)?.modified()?)));
        match read {
            Ok((data, modified)) => {
                zip.add(&name, local_time(modified), &data);
                uncompressed += data.len() as u64;
                if verbose {
                    reports.push(Report::Info(format!("Archived file '{name}'.")));
                }
            }
            Err(error) => reports.push(Report::Error(format!("Failed to archive file '{name}': {error}"))),
        }
    }
    let bytes = zip.finish();
    std::fs::write(dest_file, &bytes).map_err(|error| ArchiveError::Create { path: dest_file.to_path_buf(), error })?;
    if verbose {
        reports.push(Report::Info(format!(
            "Zip archive '{}' created ({} uncompressed, {} compressed).",
            dest_file.display(),
            report_size(uncompressed),
            report_size(bytes.len() as u64)
        )));
    }
    Ok(reports)
}

/// `PROJECT_ARCHIVER::AreZipArchivesIdentical`: the two archives hold the same set of entry checksums.
pub fn are_zip_archives_identical(a: &Path, b: &Path) -> bool {
    let crcs = |path: &Path| -> Option<BTreeSet<u32>> {
        let bytes = std::fs::read(path).ok()?;
        Some(zip::entries(&bytes).ok()?.into_iter().map(|e| e.crc).collect())
    };
    matches!((crcs(a), crcs(b)), (Some(x), Some(y)) if x == y)
}

/// `WX_FILENAME::ResolveArchiveEntryPath`: the entry's path under `dest_dir`, or `None` if it leaves it.
fn resolve_entry(dest_dir: &Path, name: &str) -> Option<PathBuf> {
    let mut target = dest_dir.to_path_buf();
    let mut depth = 0usize;
    for component in Path::new(&name.replace('\\', "/")).components() {
        match component {
            Component::Normal(part) => {
                target.push(part);
                depth += 1;
            }
            Component::CurDir => {}
            Component::ParentDir if depth > 0 => {
                target.pop();
                depth -= 1;
            }
            _ => return None,
        }
    }
    Some(target)
}

/// `PROJECT_ARCHIVER::Unarchive`: extracts every entry and gives it the entry's time.
pub fn unarchive(src_file: &Path, dest_dir: &Path) -> Result<Vec<Report>, ArchiveError> {
    let read_error = |error| ArchiveError::Read { path: src_file.to_path_buf(), error };
    let bytes = std::fs::read(src_file).map_err(|_| read_error(ZipError::NotAZip))?;
    let list = zip::entries(&bytes).map_err(read_error)?;
    let mut reports = Vec::new();
    for entry in &list {
        reports.push(Report::Info(format!("Extracting file '{}'.", entry.name)));
        let target = resolve_entry(dest_dir, &entry.name).ok_or_else(|| ArchiveError::Escapes(entry.name.clone()))?;
        let folder = if entry.is_dir() { target.clone() } else { target.parent().unwrap_or(dest_dir).to_path_buf() };
        let _ = std::fs::create_dir_all(&folder);
        if entry.is_dir() {
            continue;
        }
        match zip::read(&bytes, entry) {
            Ok(data) if std::fs::write(&target, &data).is_ok() => set_times(&target, entry.time),
            _ => reports.push(Report::Error("Error extracting file!".into())),
        }
    }
    reports.push(Report::Info("Extracted project.".into()));
    Ok(reports)
}

fn set_times(path: &Path, time: LocalTime) {
    let seconds = time.ticks() - super::platform::local_offset();
    let Ok(file) = std::fs::File::options().write(true).open(path) else { return };
    let when = if seconds >= 0 {
        std::time::UNIX_EPOCH + std::time::Duration::from_secs(seconds as u64)
    } else {
        std::time::UNIX_EPOCH - std::time::Duration::from_secs(seconds.unsigned_abs())
    };
    let _ = file.set_times(std::fs::FileTimes::new().set_accessed(when).set_modified(when));
}
