pub mod check;
pub mod create;
pub mod easyeda;
pub mod fetch;
mod footprint;
pub mod import;
pub mod jlc;
pub mod library;
mod model;
mod pin_types;
mod symbol;
#[cfg(test)]
mod tests;

use std::fmt;
use std::path::PathBuf;

pub use create::{CreateReport, create_part, parse_spec, spec_help};
pub use fetch::Fetcher;
pub use import::{ImportOptions, ImportReport, Prepared, commit_import, import_part, prepare_import};
pub use jlc::{PartData, SearchResult, search};
pub use library::PartLibrary;

pub const LIBRARY_NICKNAME: &str = "kelvin-parts";

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct PartNumber(String);

impl PartNumber {
    pub fn parse(text: &str) -> Result<PartNumber, PartError> {
        let text = text.trim();
        let candidate = if text.contains("lcsc.com/") {
            let path = text.split(['?', '#']).next().unwrap_or(text);
            let file = path.trim_end_matches('/').rsplit('/').next().unwrap_or(path);
            file.trim_end_matches(".html").rsplit('_').next().unwrap_or(file)
        } else {
            text
        };
        let digits = candidate.strip_prefix(['C', 'c']).unwrap_or("");
        if digits.is_empty() || digits.starts_with('0') || digits.len() > 12 || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
            return Err(PartError::BadNumber(text.to_string()));
        }
        Ok(PartNumber(format!("C{digits}")))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for PartNumber {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum PartError {
    BadNumber(String),
    Offline { what: String },
    Network { what: String, message: String },
    NotFound(String),
    BadResponse { what: String, message: String },
    NoDrawing { number: String, missing: &'static str },
    NoProject(PathBuf),
    Library { path: PathBuf, message: String },
    Spec(String),
}

impl fmt::Display for PartError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PartError::BadNumber(text) => write!(f, "{text:?} is not an LCSC part number; write C followed by digits, such as C25804"),
            PartError::Offline { what } => write!(f, "network access is off and {what} is not in the part cache; connect, then try again"),
            PartError::Network { what, message } => write!(f, "{what} could not be fetched: {message}; check the connection, then try again"),
            PartError::NotFound(number) => write!(f, "LCSC has no drawing for {number}; check the number, or search by name for another listing"),
            PartError::BadResponse { what, message } => write!(f, "{what} has an unexpected form: {message}"),
            PartError::NoDrawing { number, missing } => {
                write!(f, "{number} has no {missing} in the EasyEDA library; draw it with create-part from the datasheet")
            }
            PartError::NoProject(dir) => write!(f, "{} holds no KiCad project (.kicad_pro); open or name a project folder", dir.display()),
            PartError::Library { path, message } => write!(f, "{}: {message}", path.display()),
            PartError::Spec(message) => write!(f, "part spec: {message}"),
        }
    }
}

impl std::error::Error for PartError {}

pub(crate) fn file_safe_name(name: &str) -> String {
    let cleaned: String = name
        .trim()
        .chars()
        .map(|c| if c.is_alphanumeric() || matches!(c, '_' | '-' | '.' | '+' | ',' | '(' | ')') { c } else { '_' })
        .collect();
    let trimmed = cleaned.trim_matches('.');
    if trimmed.is_empty() { "part".to_string() } else { trimmed.to_string() }
}
