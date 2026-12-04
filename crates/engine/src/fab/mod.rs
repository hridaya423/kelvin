pub mod assembly;
pub mod bundle;
mod canvas;
pub mod checks;
pub mod house;
mod house_rules;
pub mod ibom;
mod preflight;
pub mod rotations;
pub mod stackup;
pub mod stitch;

use std::borrow::Cow;
use std::fmt;
use std::io::Write;
use std::path::PathBuf;

#[derive(Debug)]
pub enum FabError {
    Load(String),
    Io(PathBuf, std::io::Error),
    Export(String),
    Invalid(String),
}

impl fmt::Display for FabError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            FabError::Load(message) | FabError::Export(message) | FabError::Invalid(message) => f.write_str(message),
            FabError::Io(path, error) => write!(f, "{}: {error}", path.display()),
        }
    }
}

impl std::error::Error for FabError {}

pub(crate) fn write(path: &std::path::Path, bytes: &[u8]) -> Result<(), FabError> {
    std::fs::write(path, bytes).map_err(|error| FabError::Io(path.to_path_buf(), error))
}

pub(crate) struct Staging(PathBuf);

impl Staging {
    pub(crate) fn create(directory: PathBuf) -> Result<Staging, FabError> {
        let _ = std::fs::remove_dir_all(&directory);
        std::fs::create_dir_all(&directory).map_err(|error| FabError::Io(directory.clone(), error))?;
        Ok(Staging(directory))
    }

    pub(crate) fn path(&self) -> &std::path::Path {
        &self.0
    }
}

impl Drop for Staging {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

pub(crate) fn csv_text(cell: &str) -> Cow<'_, str> {
    let formula = cell.starts_with(['=', '+', '-', '@', '\t', '\r']) && cell.parse::<f64>().is_err();
    if formula { Cow::Owned(format!("'{cell}")) } else { Cow::Borrowed(cell) }
}

pub fn replace_file(path: &std::path::Path, bytes: &[u8]) -> std::io::Result<()> {
    let target = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let mut name = std::ffi::OsString::from(".");
    name.push(target.file_name().unwrap_or_default());
    name.push(format!(".{}.tmp", std::process::id()));
    let temporary = target.with_file_name(name);
    let written = std::fs::File::create_new(&temporary).and_then(|mut file| {
        file.write_all(bytes)?;
        if let Ok(existing) = std::fs::metadata(&target) {
            file.set_permissions(existing.permissions())?;
        }
        file.sync_all()?;
        drop(file);
        std::fs::rename(&temporary, &target)
    });
    if written.is_err() {
        let _ = std::fs::remove_file(&temporary);
    }
    written
}

pub(crate) fn mm(iu: i64) -> f64 {
    iu as f64 / 1e6
}

pub(crate) fn csv_row(cells: &[&str]) -> String {
    let mut row = String::new();
    for (index, cell) in cells.iter().enumerate() {
        if index > 0 {
            row.push(',');
        }
        if cell.contains([',', '"', '\n', '\r']) || cell.starts_with(' ') || cell.ends_with(' ') {
            row.push('"');
            row.push_str(&cell.replace('"', "\"\""));
            row.push('"');
        } else {
            row.push_str(cell);
        }
    }
    row.push_str("\r\n");
    row
}

#[cfg(test)]
mod tests {
    use super::{csv_row, csv_text};

    #[test]
    fn a_cell_a_spreadsheet_would_run_is_quoted_as_text() {
        for (cell, written) in [("=HYPERLINK(1)", "'=HYPERLINK(1)"), ("@SUM(A1)", "'@SUM(A1)"), ("+5V", "'+5V"), ("-12V", "'-12V"), ("-12.5", "-12.5"), ("+3", "+3"), ("10k", "10k"), ("", "")] {
            assert_eq!(csv_text(cell), written);
        }
    }

    #[test]
    fn cells_with_separators_are_quoted() {
        assert_eq!(csv_row(&["10k", "R1,R2", "5\" screen", ""]), "10k,\"R1,R2\",\"5\"\" screen\",\r\n");
    }
}
