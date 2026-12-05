use std::path::{Component, Path, PathBuf};

use kelvin_engine::core::{DocId, Engine};
use serde::Serialize;

use crate::error::Failure;
use crate::testing::{Scratch, copy_design};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Written {
    pub path: PathBuf,
    pub bytes: u64,
}

#[derive(Debug, Clone, Default)]
pub struct Outputs {
    pub files: Vec<Written>,
    pub picture: Option<Vec<u8>>,
}

#[derive(Debug, Clone)]
pub(crate) struct Reach {
    pub external: bool,
    pub dry: bool,
    pub reads: Vec<PathBuf>,
}

impl Outputs {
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

pub(crate) fn inside(engine: &Engine, op: &str, relative: &str) -> Result<PathBuf, Failure> {
    let refused = |cause: String| Failure::new("bad output path", op, cause, "name a path inside the project folder, such as \"fab/jlcpcb\"");
    let path = Path::new(relative);
    if relative.is_empty() || !path.components().all(|part| matches!(part, Component::Normal(_) | Component::CurDir)) {
        return Err(refused(format!("{relative:?} does not stay inside the project folder")));
    }
    let root = project_dir(engine, op)?;
    let full = root.join(path);
    let existing = full.ancestors().find(|ancestor| ancestor.exists()).unwrap_or(&root);
    let real = |path: &Path| std::fs::canonicalize(path).map_err(|error| refused(format!("{}: {error}", path.display())));
    if !real(existing)?.starts_with(real(&root)?) {
        return Err(refused(format!("{relative:?} leaves the project folder through a link")));
    }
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
