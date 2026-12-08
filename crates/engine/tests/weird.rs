use std::path::Path;

use kelvin_engine::pcb::connectivity::ConnectivityData;
use kelvin_engine::pcb::export::{BoardFile, DateTime};
use kelvin_engine::pcb::export::export_d356::Ipc356dWriter;
use kelvin_engine::pcb::plot::gerber_jobfile::GerberJobfileWriter;
use kelvin_engine::pcb::drc::describe::track_length;
use kelvin_engine::pcb::plot::layers::PlotConnectivity;
use kelvin_engine::pcb::track::BoardTrack;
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

#[test]
fn the_gerber_job_file_reads_the_net_classes_of_an_old_board() {
    let board = parse_board(include_str!("data/weird/legacy_net_class.kicad_pcb")).unwrap();
    let file = BoardFile::new(Path::new("legacy_net_class.kicad_pcb"));
    let scratch = Path::new(env!("CARGO_TARGET_TMPDIR")).join("legacy_net_class-job.gbrjob");
    assert!(GerberJobfileWriter::new(&board, &file, None, PlotConnectivity::Built(&ConnectivityData::default())).create_job_file(&scratch, &DateTime::now()));
    let written = std::fs::read_to_string(&scratch).unwrap();
    assert!(written.contains("\"TrackToTrack\": 0.15"), "{written}");
}

#[test]
fn a_nearly_straight_arc_has_kicads_length() {
    let board = parse_board(include_str!("data/weird/nearly_straight_arc.kicad_pcb")).unwrap();
    let Some(BoardTrack::Track(arc)) = board.tracks.first() else { panic!("the board has one arc") };
    assert_eq!(format!("{:.4}", track_length(arc) / 1e6), "4.9311");
}
