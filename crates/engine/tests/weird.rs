use std::path::Path;

use kelvin_engine::pcb::export::BoardFile;
use kelvin_engine::pcb::export::export_d356::Ipc356dWriter;
use kelvin_engine::pcb::{parse_board, write_board};
use kelvin_engine::sexpr::{ParseErrorKind, parse};

#[test]
fn a_via_with_drill_zero_keeps_it_in_the_file_and_drills_the_net_class_size() {
    let board = parse_board(include_str!("data/weird/zero_drill_via.kicad_pcb")).unwrap();
    assert!(write_board(&board).contains("(drill 0)"));
    let scratch = Path::new(env!("CARGO_TARGET_TMPDIR")).join("zero_drill_via.d356");
    assert!(Ipc356dWriter::new(&board, BoardFile::new(Path::new("zero_drill_via.kicad_pcb"))).write(&scratch));
    let written = std::fs::read_to_string(&scratch).unwrap();
    let via = written.lines().find(|line| line.contains("VIA")).unwrap();
    assert!(via.contains("D0118PA00"), "{via}");
}

#[test]
fn a_quoted_string_ends_on_its_own_line() {
    for source in ["(a \"b\nc\")", "(a \"b\\\nc\")"] {
        assert_eq!(parse(source).unwrap_err().kind, ParseErrorKind::UnterminatedString, "{source:?}");
    }
    assert!(parse("(a \"b\\nc\"\n(d \"e\"))").is_ok());
}
