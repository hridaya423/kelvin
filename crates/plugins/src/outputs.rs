use std::path::{Component, Path, PathBuf};

use kelvin_engine::core::{DocId, Engine};
use serde::Serialize;

use crate::error::Failure;
use crate::testing::{Scratch, copy_design};

const DESIGN_EXTENSIONS: [&str; 18] = [
    "kicad_pcb", "kicad_sch", "kicad_sym", "kicad_mod", "kicad_wks", "kicad_dbl", "kicad_httplib", "kicad_pro", "kicad_prl", "kicad_dru", "kicad_jobset", "kicad_block",
    "pro", "sch", "lib", "dcm", "brd", "mod",
];
const LIBRARY_TABLES: [&str; 3] = ["sym-lib-table", "fp-lib-table", "design-block-lib-table"];

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Written {
    pub path: PathBuf,
    pub bytes: u64,
}

#[derive(Debug, Clone, Default)]
pub struct Outputs {
    pub files: Vec<Written>,
    pub picture: Option<Vec<u8>>,
    replaced: Vec<(PathBuf, Option<Vec<u8>>)>,
}

#[derive(Debug, Clone)]
pub(crate) struct Reach {
    pub external: bool,
    pub dry: bool,
    pub reads: Vec<PathBuf>,
}

impl Outputs {
    pub(crate) fn provisional(&mut self, op: &str, path: &Path) -> Result<(), Failure> {
        if self.replaced.iter().any(|(known, _)| known == path) {
            return Ok(());
        }
        let before = match std::fs::read(path) {
            Ok(bytes) => Some(bytes),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
            Err(error) => return Err(Failure::new("cannot replace the file", op, format!("{}: {error}", path.display()), "")),
        };
        self.replaced.push((path.to_path_buf(), before));
        Ok(())
    }

    pub(crate) fn withdraw(&mut self) -> Option<String> {
        let mut said = Vec::new();
        for (path, before) in std::mem::take(&mut self.replaced) {
            let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
            let existed = before.is_some();
            let undone = match before {
                Some(bytes) => kelvin_engine::atomic_file::write(&path, &bytes),
                None => std::fs::remove_file(&path),
            };
            match undone {
                Ok(()) => said.push(format!("{name} {}", if existed { "put back as it was" } else { "removed" })),
                Err(error) if !existed && error.kind() == std::io::ErrorKind::NotFound => continue,
                Err(error) => said.push(format!("{name} could not be taken back ({error})")),
            }
            self.files.retain(|file| file.path != path);
        }
        (!said.is_empty()).then(|| format!("The run failed, so its files were not kept: {}", said.join(", ")))
    }

    pub fn record(&mut self, path: &Path) {
        let bytes = std::fs::metadata(path).map_or(0, |data| data.len());
        self.files.retain(|file| file.path != path);
        self.files.push(Written { path: path.to_path_buf(), bytes });
    }
}

pub(crate) fn project_dir(engine: &Engine, op: &str) -> Result<PathBuf, Failure> {
    let dir = &engine.design().dir;
    match dir.as_os_str().is_empty() {
        true => Err(Failure::new("the design is not saved", op, "files are written into the project folder, and this design has none", "save the design first")),
        false => Ok(dir.clone()),
    }
}

fn refused_path(op: &str, cause: String) -> Failure {
    Failure::new("bad output path", op, cause, "name a path inside the project folder, such as \"fab/jlcpcb\"")
}

pub(crate) fn confined(engine: &Engine, op: &str, full: &Path) -> Result<(), Failure> {
    let root = project_dir(engine, op)?;
    let existing = full.ancestors().find(|ancestor| ancestor.symlink_metadata().is_ok()).unwrap_or(&root);
    let real = |path: &Path| std::fs::canonicalize(path).map_err(|error| refused_path(op, format!("{} is a link that cannot be followed: {error}", path.display())));
    if !real(existing)?.starts_with(real(&root)?) {
        return Err(refused_path(op, format!("{} leaves the project folder through a link", full.display())));
    }
    Ok(())
}

fn device_name(part: &str) -> bool {
    let stem = part.split('.').next().unwrap_or_default().trim_end().to_ascii_uppercase();
    let numbered = |prefix: &str| stem.strip_prefix(prefix).is_some_and(|rest| matches!(rest, "0" | "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "\u{b9}" | "\u{b2}" | "\u{b3}"));
    matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$") || numbered("COM") || numbered("LPT")
}

pub(crate) fn inside(engine: &Engine, op: &str, relative: &str) -> Result<PathBuf, Failure> {
    let path = Path::new(relative);
    let plain = path.components().all(|part| matches!(part, Component::Normal(_) | Component::CurDir));
    let reserved = cfg!(windows) && (relative.contains(':') || path.components().any(|part| device_name(&part.as_os_str().to_string_lossy())));
    if relative.is_empty() || !plain || reserved {
        return Err(refused_path(op, format!("{relative:?} does not stay inside the project folder")));
    }
    let full = project_dir(engine, op)?.join(path);
    confined(engine, op, &full)?;
    Ok(full)
}

pub(crate) fn replaceable(engine: &Engine, op: &str, target: &Path) -> Result<(), Failure> {
    let real = match std::fs::canonicalize(target) {
        Ok(real) => real,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(Failure::new("cannot replace the file", op, format!("{}: {error}", target.display()), "")),
    };
    let lower = |part: Option<&std::ffi::OsStr>| part.map(|part| part.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
    let design = engine.design();
    let open = design.documents().into_iter().filter(|doc| !matches!(doc, DocId::Footprint(_))).any(|doc| std::fs::canonicalize(design.file(doc)).is_ok_and(|file| file == real));
    if open || LIBRARY_TABLES.contains(&lower(real.file_name()).as_str()) || DESIGN_EXTENSIONS.contains(&lower(real.extension()).as_str()) {
        return Err(Failure::new("the file belongs to a design", op, format!("{} is a design or library file, and an export never replaces one", target.display()), "choose another name"));
    }
    Ok(())
}

pub(crate) fn target(engine: &Engine, op: &str, relative: &str) -> Result<PathBuf, Failure> {
    let full = inside(engine, op, relative)?;
    replaceable(engine, op, &full)?;
    Ok(full)
}

pub(crate) fn board_path(engine: &Engine, op: &str) -> Result<PathBuf, Failure> {
    let path = engine.design().board.as_ref().map(|(path, _)| path.clone());
    path.filter(|path| !path.as_os_str().is_empty()).ok_or_else(|| Failure::new("no board", op, "the open design has no board file", "open a .kicad_pcb"))
}

pub(crate) fn board_on_disk(engine: &Engine, op: &str) -> Result<(Option<Scratch>, PathBuf), Failure> {
    let path = board_path(engine, op)?;
    if path.is_file() && !engine.modified().contains(&DocId::Board) {
        return Ok((None, path));
    }
    let (scratch, copy) = copy_design(&path)?;
    std::fs::write(&copy, engine.design().render(DocId::Board)).map_err(|error| Failure::new("cannot stage the board", op, error.to_string(), ""))?;
    Ok((Some(scratch), copy))
}

pub(crate) fn stem(path: &Path) -> String {
    path.file_stem().map(|stem| stem.to_string_lossy().into_owned()).unwrap_or_default()
}

pub(crate) fn write_text(op: &str, path: &Path, text: &str) -> Result<(), Failure> {
    kelvin_engine::atomic_file::write_text(path, text).map_err(|error| Failure::new("cannot write the file", op, format!("{}: {error}", path.display()), ""))
}

pub(crate) fn write(op: &str, path: &Path, bytes: &[u8]) -> Result<(), Failure> {
    let failed = |error: std::io::Error| Failure::new("cannot write the file", op, format!("{}: {error}", path.display()), "");
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(failed)?;
    }
    kelvin_engine::atomic_file::write(path, bytes).map_err(failed)
}
