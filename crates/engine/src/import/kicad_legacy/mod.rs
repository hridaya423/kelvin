// Port of KiCad 10.0.8 pcbnew/pcb_io/kicad_legacy and eeschema/sch_io/kicad_legacy: the KiCad formats before the
// S-expression files.

pub mod board;
mod cline;
mod footprint;
pub mod schematic;
mod schematic_symbol;

use std::fmt;

/// `IO_ERROR`: the message that KiCad's legacy readers throw.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IoError(pub String);

impl fmt::Display for IoError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for IoError {}
