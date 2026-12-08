use std::path::Path;

use kelvin_engine::pcb::connectivity::{ConnectivityData, build_connectivity};
use kelvin_engine::pcb::design_settings::BoardDesignSettings;
use kelvin_engine::pcb::drc::engine::DrcEngine;
use kelvin_engine::pcb::export::{BoardFile, DateTime};
use kelvin_engine::pcb::expr::ExprBoard;
use kelvin_engine::pcb::net_settings::NetSettings;
use kelvin_engine::pcb::export::export_d356::Ipc356dWriter;
use kelvin_engine::pcb::plot::gerber_jobfile::GerberJobfileWriter;
use kelvin_engine::pcb::drc::describe::track_length;
use kelvin_engine::pcb::layer::F_FAB;
use kelvin_engine::pcb::plot::jobs::loaded_from;
use kelvin_engine::pcb::plot::layers::PlotConnectivity;
use kelvin_engine::pcb::plot::start::board_uri_resolver;
use kelvin_engine::pcb::track::BoardTrack;
use kelvin_engine::pcb::{parse_board, write_board};
use kelvin_engine::pcb::zone_fill::fill_zones_with_project;
use kelvin_engine::project::project_file::ProjectFile;
use kelvin_engine::sch::{parse_symbol_lib, write_symbol_lib};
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

#[test]
fn a_rules_file_names_a_layer_by_the_boards_own_name() {
    let board = parse_board(include_str!("data/weird/user_layer_names.kicad_pcb")).unwrap();
    let design = BoardDesignSettings::load(None, &board);
    let net_settings = NetSettings::load(None, &board.legacy);
    let connectivity = ConnectivityData::default();
    let expr = ExprBoard::new(&board, &design, &net_settings, &connectivity);
    let rules = "(version 1)\n(rule x (layer \"?.Silkscreen\") (constraint text_height (min 1mm)))\n";
    let error = DrcEngine::with_rules_text(&expr, Some(rules), "x").1;
    assert!(error.is_none(), "{error:?}");
}

#[test]
fn a_link_in_a_board_plot_expands_its_path_variables() {
    let resolve = board_uri_resolver(None, Path::new("/work/board.kicad_pcb"));
    assert_eq!(resolve("${KIPRJMOD}/${PROJECTNAME}.pdf"), "/work/board.pdf");
}

#[test]
fn a_plot_of_an_old_board_keeps_its_hidden_layers_hidden() {
    let board = parse_board(include_str!("data/weird/legacy_hidden_layer.kicad_pcb")).unwrap();
    let loaded = loaded_from(board, Path::new("/nowhere/legacy_hidden_layer.kicad_pcb"), None);
    assert!(!loaded.visibility.visible_layers.contains(F_FAB));
}

#[test]
fn an_extends_that_would_close_a_cycle_is_dropped_as_set_parent_does() {
    let lib = parse_symbol_lib(include_str!("data/weird/extends_cycle.kicad_sym")).unwrap();
    let written = write_symbol_lib(&lib);
    let lines: Vec<&str> = written.lines().filter(|line| line.starts_with("\t(symbol \"") || line.contains("(extends ")).map(str::trim).collect();
    assert_eq!(lines, ["(symbol \"B\"", "(symbol \"C\"", "(symbol \"A\"", "(extends \"B\")"]);
}

#[test]
fn filling_a_hatched_zone_gives_its_layer_a_zone_default_as_the_filler_does() {
    let mut board = parse_board(include_str!("data/weird/hatch_zone.kicad_pcb")).unwrap();
    assert!(!write_board(&board).contains("(zone_defaults)"));
    fill_zones_with_project(&mut board, Path::new("hatch_zone.kicad_pcb"), &ProjectFile::parse("{}").unwrap());
    assert!(write_board(&board).contains("(zone_defaults)"));
}

#[test]
fn boards_that_reach_the_coordinate_limits_load_and_save_without_a_panic() {
    for text in [include_str!("data/weird/limits/spans_everything.kicad_pcb"), include_str!("data/weird/limits/tracks_and_vias.kicad_pcb"), include_str!("data/weird/limits/footprints.kicad_pcb")] {
        let mut board = parse_board(text).unwrap();
        build_connectivity(&mut board);
        assert!(write_board(&board).ends_with(")\n"));
    }
}

#[test]
fn a_board_rectangle_wider_than_the_integer_range_is_normalised_with_kicads_wrap() {
    let board = parse_board(include_str!("data/weird/limits/spans_everything.kicad_pcb")).unwrap();
    let text = write_board(&board);
    assert!(text.contains("(gr_rect\n\t\t(start -2147.483648 -2147.483648)\n\t\t(end -852.516352 -852.516352)\n"), "{text}");
}
