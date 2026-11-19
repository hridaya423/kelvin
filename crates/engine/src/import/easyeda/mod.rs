// Port of KiCad 10.0.8 the EasyEDA (JLCEDA) Standard importers: pcbnew/pcb_io/easyeda/, eeschema/sch_io/easyeda/ and
// common/io/easyeda/.

pub mod base;
pub mod common;
pub mod pcb;
pub mod pcb_parser;
pub mod sch;
pub mod sch_parser;
pub mod structs;
pub mod zip;

/// `IO_ERROR`: the message KiCad reports.
#[derive(Debug, Clone, PartialEq)]
pub struct IoError(pub String);

impl std::fmt::Display for IoError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for IoError {}
