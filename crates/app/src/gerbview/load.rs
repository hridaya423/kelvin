// Port of KiCad 10.0.8 gerbview/gerbview_frame.cpp (OpenProjectFiles), gerbview/files.cpp (LoadListOfGerberAndDrillFiles, unarchiveFiles), gerbview/job_file_reader.cpp (LoadGerberJobFile), gerbview/readgerb.cpp and gerbview/excellon_read_drill_file.cpp (the messages after a read).

use std::path::{Path, PathBuf};

use kelvin_engine::gerber::{self, ExcellonDefaults, GerberImage, JobFile, OUTDATED_JOB_FILE};

use super::list::{Order, layer_from_filename};

pub struct Loaded {
    pub name: String,
    pub path: PathBuf,
    pub image: GerberImage,
    pub excellon: bool,
    pub visible: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Gerber,
    Excellon,
    Detect,
}

pub struct Report {
    pub title: String,
    pub lines: Vec<String>,
}

pub enum Step {
    Files { files: Vec<Loaded>, sort_if_first: bool },
    Zip(Vec<Loaded>),
    Job(Vec<Loaded>),
    Report(Report),
}

fn file_name(path: &Path) -> String {
    path.file_name().map_or_else(|| path.display().to_string(), |n| n.to_string_lossy().into_owned())
}

fn extension(path: &Path) -> String {
    path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default()
}

fn image_report(name: &str, image: &GerberImage, excellon: bool) -> Option<Report> {
    let mut lines = image.messages.clone();
    if !excellon && !image.items.is_empty() && image.has_missing_dcode {
        lines.push(if image.has_dcode {
            "Warning: this file has some missing D-Code definitions. Therefore the size of some items is undefined".to_owned()
        } else {
            "Warning: this file has no D-Code definition. Therefore the size of some items is undefined".to_owned()
        });
    }
    let title = if excellon { format!("Error reading EXCELLON drill file {name}") } else { format!("Errors in {name}") };
    (!lines.is_empty()).then_some(Report { title, lines })
}

fn read(name: String, path: PathBuf, bytes: &[u8], excellon: bool, reports: &mut Vec<Report>) -> Loaded {
    let image = if excellon { gerber::read_excellon(bytes, ExcellonDefaults::default()) } else { gerber::read_gerber(bytes) };
    reports.extend(image_report(&name, &image, excellon));
    Loaded { name, path, image, excellon, visible: true }
}

/// `LoadListOfGerberAndDrillFiles` for the file reading: each file with its kind, the not-found and job-file errors.
fn read_list(entries: &[(PathBuf, Kind)], room: &mut usize, reports: &mut Vec<Report>) -> Vec<Loaded> {
    let mut problems = Vec::new();
    let mut files = Vec::new();
    for (index, (path, kind)) in entries.iter().enumerate() {
        if !path.is_file() {
            problems.push(format!("File not found: {}", path.display()));
            continue;
        }
        if extension(path) == "gbrjob" {
            problems.push(format!("A gerber job file cannot be loaded as a plot file {}", file_name(path)));
            continue;
        }
        if *room == 0 {
            problems.push("No more available layers in GerbView to load files".to_owned());
            problems.extend(entries[index..].iter().map(|(p, _)| format!("Not loaded: {}", file_name(p))));
            break;
        }
        let bytes = match std::fs::read(path) {
            Ok(bytes) => bytes,
            Err(error) => {
                problems.push(format!("File '{}' not found: {error}", path.display()));
                continue;
            }
        };
        let excellon = match kind {
            Kind::Gerber => false,
            Kind::Excellon => true,
            Kind::Detect if gerber::is_excellon(&bytes) => true,
            Kind::Detect if gerber::is_rs274(&bytes) => false,
            Kind::Detect => {
                problems.push(format!("Not loaded: {}", file_name(path)));
                continue;
            }
        };
        *room -= 1;
        files.push(read(path.display().to_string(), path.clone(), &bytes, excellon, reports));
    }
    if !problems.is_empty() {
        reports.push(Report { title: "Errors".into(), lines: problems });
    }
    files
}

/// `unarchiveFiles`: the plot and drill files of a zip archive, by name and content.
fn read_zip(path: &Path, room: &mut usize, reports: &mut Vec<Report>) -> Vec<Loaded> {
    let mut messages = Vec::new();
    let entries = match std::fs::read(path).map_err(gerber::GerberError::from).and_then(|bytes| gerber::zip_entries(&bytes)) {
        Ok(entries) => entries,
        Err(error) => {
            reports.push(Report { title: "Messages".into(), lines: vec![format!("Zip file '{}' cannot be opened: {error}", path.display())] });
            return Vec::new();
        }
    };
    let mut files = Vec::new();
    let mut reported_full = false;
    for entry in entries {
        if extension(Path::new(&entry.name)) == "gbrjob" {
            messages.push(format!("Skipped file '{}' (gerber job file).", entry.name));
            continue;
        }
        if *room == 0 {
            if !reported_full {
                messages.push("No more available layers in GerbView to load files".to_owned());
                reported_full = true;
            }
            messages.push(format!("Not loaded: {}", entry.name));
            continue;
        }
        let mut order = layer_from_filename(&entry.name).0;
        if order == Order::Unknown {
            if gerber::is_excellon(&entry.data) {
                order = Order::Drill;
            } else if gerber::is_rs274(&entry.data) {
                order = Order::TopCopper;
            } else {
                messages.push(format!("Skipped file '{}' (unknown type).", entry.name));
                continue;
            }
        }
        *room -= 1;
        files.push(read(entry.name.clone(), path.to_path_buf(), &entry.data, order == Order::Drill, reports));
    }
    if !messages.is_empty() {
        reports.push(Report { title: "Messages".into(), lines: messages });
    }
    files
}

/// `LoadGerberJobFile`: the plot files that the job names, read as Gerber files from the job's directory.
fn read_job(path: &Path, reports: &mut Vec<Report>) -> Option<Vec<Loaded>> {
    let text = std::fs::read_to_string(path).ok()?;
    match gerber::read_job_file(&text) {
        JobFile::Files(names) => {
            let dir = path.parent().map(Path::to_path_buf).unwrap_or_default();
            let entries: Vec<(PathBuf, Kind)> = names.iter().map(|n| (if Path::new(n).is_absolute() { PathBuf::from(n) } else { dir.join(n) }, Kind::Gerber)).collect();
            let mut room = super::GERBER_DRAWLAYERS_COUNT;
            Some(read_list(&entries, &mut room, reports))
        }
        JobFile::Outdated => {
            reports.push(Report { title: "Messages".into(), lines: vec![OUTDATED_JOB_FILE.to_owned()] });
            None
        }
        JobFile::Unreadable => None,
    }
}

/// `GERBVIEW_FRAME::OpenProjectFiles`: each argument by its extension, at most as many as there are graphic layers.
pub fn open_files(paths: &[PathBuf], room: usize) -> Vec<Step> {
    let mut room = room;
    let mut steps = Vec::new();
    let mut reports = Vec::new();
    for path in paths.iter().take(super::GERBER_DRAWLAYERS_COUNT) {
        match extension(path).as_str() {
            "zip" => steps.push(Step::Zip(read_zip(path, &mut room, &mut reports))),
            "gbrjob" => {
                if let Some(files) = read_job(path, &mut reports) {
                    room = super::GERBER_DRAWLAYERS_COUNT - files.len();
                    steps.push(Step::Job(files));
                }
            }
            _ => {
                let kind = match layer_from_filename(&path.to_string_lossy()).0 {
                    Order::Drill => Kind::Excellon,
                    Order::Unknown => Kind::Detect,
                    _ => Kind::Gerber,
                };
                steps.push(Step::Files { files: read_list(&[(path.clone(), kind)], &mut room, &mut reports), sort_if_first: true });
            }
        }
    }
    steps.extend(reports.into_iter().map(Step::Report));
    steps
}

/// The files of a dialog, read as one list of the given kind, as `LoadFileOrShowDialog` does.
pub fn open_list(paths: &[PathBuf], kind: Kind, room: usize) -> Vec<Step> {
    let mut room = room;
    let mut reports = Vec::new();
    let entries: Vec<(PathBuf, Kind)> = paths.iter().map(|p| (p.clone(), kind)).collect();
    let files = read_list(&entries, &mut room, &mut reports);
    let mut steps = vec![Step::Files { files, sort_if_first: true }];
    steps.extend(reports.into_iter().map(Step::Report));
    steps
}

/// `GERBVIEW_CONTROL::ReloadAllLayers`: the files again from their names, in slot order and without a sort.
pub fn reload(entries: &[(PathBuf, Kind)]) -> Vec<Step> {
    let mut room = super::GERBER_DRAWLAYERS_COUNT;
    let mut reports = Vec::new();
    let files = read_list(entries, &mut room, &mut reports);
    let mut steps = vec![Step::Files { files, sort_if_first: false }];
    steps.extend(reports.into_iter().map(Step::Report));
    steps
}
