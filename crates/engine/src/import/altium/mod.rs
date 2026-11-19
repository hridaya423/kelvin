pub mod ascii_parser;
pub mod binary_parser;
pub mod circuit_maker;
pub mod circuit_studio;
pub mod compound_file_reader;
pub mod designer;
pub mod parser_pcb;
pub mod parser_pcb_records;
pub mod parser_sch;
pub mod parser_sch_items;
pub mod parser_utils;
pub mod pcb;
pub mod pcb_board;
pub mod pcb_compound_file;
pub mod pcb_dimensions;
pub mod pcb_fold;
pub mod pcb_library;
pub mod pcb_pads;
pub mod pcb_primitives;
pub mod pcb_regions;
pub mod pcb_texts;
pub mod project_variants;
pub mod props_utils;
pub mod rule_transformer;
pub mod sch_helpers;
pub mod sch_lib;
pub mod sch_loader;
pub mod sch_post;
pub mod sch_ports;
pub mod sch_records;
pub mod sch_shapes;
pub mod sch_file;
pub mod sch_sheet;
pub mod solidworks;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_sch;

use std::fmt;

use compound_file_reader::CfbError;

/// `IO_ERROR` as the Altium readers throw it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AltiumError(pub String);

impl fmt::Display for AltiumError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for AltiumError {}

impl From<CfbError> for AltiumError {
    fn from(error: CfbError) -> AltiumError {
        AltiumError(error.to_string())
    }
}

/// The messages that the readers send to `wxLogError`.
pub type Log = Vec<String>;
