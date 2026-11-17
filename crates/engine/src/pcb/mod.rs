// Port of KiCad 10.0.8 pcbnew/pcb_io/kicad_sexpr/pcb_io_kicad_sexpr_parser.cpp (Parse) and pcb_io_kicad_sexpr.cpp (Format).

pub mod board;
pub mod footprint;
pub mod item;
pub mod layer;
pub mod lexer;
pub mod out;
pub mod overbar;
pub mod pad;
pub mod parser;
pub mod polyline;
pub mod roundrect;
pub mod shape;
pub mod sort;
pub mod text;
pub mod trigo;
pub mod units;

use crate::sexpr::FormatMode;

use footprint::Footprint;
use lexer::{PcbError, Tok};
use out::{Out, CTL_FOR_LIBRARY};
use parser::Parser;

pub const LEGACY_ARC_FORMATTING: i32 = 20210925;
pub const LEGACY_NET_TIES: i32 = 20220815;

/// `PCB_IO_KICAD_SEXPR_PARSER::Parse` for a footprint file. The caller sets `fpid` from the file name, as `FP_CACHE::Load` does.
pub fn parse_footprint(source: &str) -> Result<Footprint, PcbError> {
    let mut parser = Parser::new(source);
    let comments = parser.lx.read_comment_lines()?.unwrap_or_default();
    match parser.lx.cur_tok() {
        Tok::Eof => return Err(parser.lx.unexpected()),
        Tok::Left => {}
        _ => return Err(parser.lx.expecting("(")),
    }
    parser.next()?;
    if !parser.is("footprint") && !parser.is("module") {
        return Err(parser.lx.error(format!("Unknown token '{}'", parser.lx.text())));
    }
    let mut footprint = parser.parse_footprint_body(comments)?;
    footprint.locked = false;
    Ok(footprint)
}

pub fn parse_board(_source: &str) -> Result<board::Board, PcbError> {
    Err(PcbError { line: 0, offset: 0, message: "the board reader is not ported yet".into() })
}

pub fn write_board(_board: &board::Board) -> String {
    String::new()
}

/// `FP_CACHE::Save` of one footprint: `Format` with `CTL_FOR_LIBRARY`.
pub fn write_footprint(footprint: &Footprint) -> String {
    let mut out = Out::new(CTL_FOR_LIBRARY, None, &[]);
    out.format_footprint(footprint, None);
    out.w.finish(FormatMode::Normal)
}
