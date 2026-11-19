// Port of KiCad 10.0.8 pcbnew/pcb_io/pcad/pcb_io_pcad.cpp: the P-CAD 200x ASCII board importer.

mod common;
mod footprint;
mod items;
mod nets;
mod pad;
mod pcb;
mod xnode;

use std::fmt;
use std::fs;
use std::path::Path;

use crate::import::common::wx_log::WxLog;
use crate::pcb::board::Board;

/// The `IO_ERROR` that the P-CAD reader throws.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PcadError(pub String);

impl fmt::Display for PcadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for PcadError {}

/// `PCB_IO_PCAD::CanReadBoard`: a `.pcb` file that starts with `ACCEL_ASCII`.
pub fn can_read_board(path: &Path) -> bool {
    path.extension().is_some_and(|e| e.eq_ignore_ascii_case("pcb")) && fs::read(path).is_ok_and(|bytes| bytes.starts_with(b"ACCEL_ASCII"))
}

/// `PCB_IO_PCAD::LoadBoard`.
pub fn load_board_file(path: &Path, _log: &mut WxLog) -> Result<Board, String> {
    let bytes = fs::read(path).map_err(|_| format!("Unable to open file: {}", path.display()))?;
    load_board(&bytes).map_err(|error| error.0)
}

/// `PCB_IO_PCAD::LoadBoard` on the bytes of a file.
pub fn load_board(bytes: &[u8]) -> Result<Board, PcadError> {
    let doc = xnode::XDoc::load(bytes)?;
    let mut board = Board::default();
    let mut pcb = pcb::PcadPcb::new();
    pcb.parse_board(&doc, &board)?;
    pcb.add_to_board(&mut board);
    Ok(board)
}
