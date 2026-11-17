// Port of KiCad 10.0.8 eeschema/sch_file_versions.h and the file entry points of eeschema/sch_io/kicad_sexpr.

use std::fmt;

use crate::sexpr;

pub mod common;
pub mod embedded;
pub mod field;
pub mod format;
mod lib_read;
pub mod lib_symbol;
mod lib_write;
mod read;
pub mod shape;
pub mod text;
mod write;

pub use lib_read::parse_symbol_lib;
pub use lib_symbol::{LibSymbol, SymbolLib};
pub use lib_write::write_symbol_lib;

pub const SEXPR_SCHEMATIC_FILE_VERSION: i32 = 20260306;
pub const SEXPR_SYMBOL_LIB_FILE_VERSION: i32 = 20251024;
pub const GENERATOR_VERSION: &str = "10.0";

#[derive(Debug, Clone, PartialEq)]
pub enum SchError {
    Syntax(sexpr::ParseError),
    Parse { offset: usize, message: String },
    FutureFormat { version: i32, generator_version: String },
}

impl fmt::Display for SchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SchError::Syntax(error) => write!(f, "syntax error: {error}"),
            SchError::Parse { offset, message } => write!(f, "{message} at byte {offset}"),
            SchError::FutureFormat { version, generator_version } => {
                write!(f, "file version {version} (generator {generator_version:?}) is newer than KiCad 10")
            }
        }
    }
}

impl std::error::Error for SchError {}
