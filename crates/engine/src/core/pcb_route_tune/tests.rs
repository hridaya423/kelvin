use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use crate::geom::V2;
use crate::kiid::Kiid;
use crate::libeval::drc_rule::Severity;
use crate::libeval::units::EdaUnits;
use crate::pcb::board::Board;
use crate::pcb::drc::code::DrcCode;
use crate::pcb::drc::job::DrcBoard;
use crate::pcb::drc::provider::RunOptions;
use crate::pcb::drc::run::run_tests;
use crate::pcb::layer::F_CU;
use crate::pcb::track::{BoardTrack, Track};
use crate::project::project_file::ProjectFile;
use crate::router::pns_kicad_iface::BoardChange;

use super::super::job::Job;
use super::super::pcb_route_spec::Window;
use super::super::Engine;
use super::*;

fn scratch(name: &str) -> PathBuf {
    static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let index = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("kelvin-tune-{name}-{}-{index}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn drc(file: &Path, project: Option<&ProjectFile>, board: &Board, codes: &[DrcCode]) -> Vec<(DrcCode, String)> {
    check(DrcBoard::new(file, board.clone(), project.cloned()), codes)
}

fn drc_refilled(file: &Path, project: Option<&ProjectFile>, board: &Board, codes: &[DrcCode]) -> Vec<(DrcCode, String)> {
    let mut drc = DrcBoard::new(file, board.clone(), project.cloned());
    drc.refill_zones();
    check(DrcBoard::new(file, drc.board, project.cloned()), codes)
}

fn check(mut drc: DrcBoard, codes: &[DrcCode]) -> Vec<(DrcCode, String)> {
    for code in DrcCode::ALL {
        if !codes.contains(&code) {
            drc.design.set_severity(code, Severity::Ignore);
        }
    }
    let expr = drc.expr_board();
    let mut checker = drc.engine(&expr);
    checker.report_every_error();
    checker.skip_ignored_providers();
    let options = RunOptions { units: EdaUnits::Mm, report_all_track_errors: true, test_footprints: false };
    run_tests(&checker, &expr, &drc.state, options, None).into_iter().filter(|violation| codes.contains(&violation.code)).map(|violation| (violation.code, violation.message)).collect()
}

fn two_pads(span: f64) -> String {
    let far = 100.0 + span;
    format!(
        r#"(kicad_pcb (version 20260206) (generator "pcbnew") (generator_version "10.0")
	(paper "A4")
	(layers (0 "F.Cu" signal) (2 "B.Cu" signal) (25 "Edge.Cuts" user))
	(setup)
	(net 0 "")
	(net 1 "N1")
	(footprint "R" (layer "F.Cu") (at 100 100) (property "Reference" "R1" (at 0 -3 0) (layer "F.SilkS") (effects (font (size 1 1))))
		(pad "1" smd rect (at 0 0) (size 0.6 0.6) (layers "F.Cu") (net "N1")))
	(footprint "R" (layer "F.Cu") (at {far} 100) (property "Reference" "R2" (at 0 -3 0) (layer "F.SilkS") (effects (font (size 1 1))))
		(pad "1" smd rect (at 0 0) (size 0.6 0.6) (layers "F.Cu") (net "N1")))
	(gr_rect (start 90 80) (end 160 120) (stroke (width 0.1) (type solid)) (fill no) (layer "Edge.Cuts"))
)"#
    )
}

struct Fixture {
    engine: Engine,
    file: PathBuf,
}

impl Fixture {
    fn new(name: &str, board: &str, rules: &str) -> Fixture {
        let file = scratch(name).join("b.kicad_pcb");
        std::fs::write(&file, board).unwrap();
        std::fs::write(file.with_extension("kicad_pro"), "{}").unwrap();
        std::fs::write(file.with_extension("kicad_dru"), rules).unwrap();
        let engine = Engine::open(&file).unwrap();
        Fixture { engine, file }
    }

    fn board(&self) -> &Board {
        self.engine.design().pcb()
    }

    fn inputs(&self) -> RouterInputs {
        RouterInputs::of(self.engine.design(), self.engine.project.as_ref(), None, None)
    }

    fn project(&self) -> Option<&ProjectFile> {
        self.engine.project.as_ref().map(|project| &project.file)
    }
}

fn straight(net: i32, from: V2, to: V2, width: i32) -> BoardChange {
    BoardChange::Add { item: BoardTrack::Track(Track { start: from, mid: None, end: to, width, layer: F_CU, has_solder_mask: false, local_solder_mask_margin: None, net, locked: false, uuid: Kiid::random() }), group: None }
}

fn mm_point(x: f64, y: f64) -> V2 {
    V2::new((x * 1e6).round() as i32, (y * 1e6).round() as i32)
}

fn rules(min: f64, max: f64) -> String {
    format!("(version 1)\n(rule \"match\" (constraint length (min {min}mm) (max {max}mm)) (condition \"A.NetName == 'N1'\"))\n")
}

fn window(min: i64, max: i64) -> Window {
    Window { min: Some(min), max: Some(max), rule: "match".to_string() }
}

const CHECKS: [DrcCode; 9] = [
    DrcCode::Clearance,
    DrcCode::ShortingItems,
    DrcCode::TracksCrossing,
    DrcCode::EdgeClearance,
    DrcCode::HoleClearance,
    DrcCode::SoldermaskBridge,
    DrcCode::DanglingTrack,
    DrcCode::UnconnectedItems,
    DrcCode::LengthOutOfRange,
];

fn with(board: &Board, changes: &[BoardChange]) -> Board {
    applied(board, changes)
}

#[test]
fn a_short_net_is_meandered_into_its_window() {
    let fixture = Fixture::new("window", &two_pads(12.0), &rules(29.5, 30.5));
    let laid = [straight(1, mm_point(100.0, 100.0), mm_point(112.0, 100.0), 200_000)];
    let before = measure(&with(fixture.board(), &laid), &fixture.file, fixture.project(), 1, &window(29_500_000, 30_500_000)).unwrap();
    assert!((11_000_000..=12_000_000).contains(&before), "{before}");
    let Tuned::Reached { changes, length } = tune(fixture.board(), &fixture.inputs(), &laid, 1, &[window(29_500_000, 30_500_000)], &Job::default()).unwrap() else { panic!("not reached") };
    assert!((29_500_000..=30_500_000).contains(&length), "{length}");
    assert!(changes.iter().all(|change| matches!(change, BoardChange::Add { .. })));
    assert!(changes.len() > 10, "a meander has many segments, got {}", changes.len());
    let tuned = with(fixture.board(), &changes);
    assert_eq!(measure(&tuned, &fixture.file, fixture.project(), 1, &window(29_500_000, 30_500_000)), Some(length));
    assert_eq!(drc(&fixture.file, fixture.project(), &tuned, &CHECKS), []);
    println!("12 mm direct way: {before} -> {length} nm with {} segments", changes.len());
}

#[test]
fn a_net_over_its_window_is_long_and_an_unreachable_window_is_short() {
    let fixture = Fixture::new("limits", &two_pads(12.0), &rules(5.0, 8.0));
    let laid = [straight(1, mm_point(100.0, 100.0), mm_point(112.0, 100.0), 200_000)];
    let Tuned::Long { length, reason } = tune(fixture.board(), &fixture.inputs(), &laid, 1, &[window(5_000_000, 8_000_000)], &Job::default()).unwrap() else { panic!("not long") };
    assert!(length > 8_000_000 && reason.contains("'match'"), "{length} {reason}");

    let fixture = Fixture::new("unreachable", &two_pads(3.0), &rules(900.0, 901.0));
    let laid = [straight(1, mm_point(100.0, 100.0), mm_point(103.0, 100.0), 200_000)];
    let Tuned::Short { length, reason } = tune(fixture.board(), &fixture.inputs(), &laid, 1, &[window(900_000_000, 901_000_000)], &Job::default()).unwrap() else { panic!("not short") };
    assert!(length < 900_000_000 && reason.contains("short of rule 'match'"), "{length} {reason}");
}

#[test]
fn a_window_that_holds_keeps_the_laid_copper() {
    let fixture = Fixture::new("holds", &two_pads(12.0), &rules(10.0, 13.0));
    let laid = [straight(1, mm_point(100.0, 100.0), mm_point(112.0, 100.0), 200_000)];
    let Tuned::Reached { changes, .. } = tune(fixture.board(), &fixture.inputs(), &laid, 1, &[window(10_000_000, 13_000_000)], &Job::default()).unwrap() else { panic!("not reached") };
    assert_eq!(changes, laid);
    let removal = [BoardChange::Remove(Kiid::random())];
    assert!(tune(fixture.board(), &fixture.inputs(), &removal, 1, &[window(1, 2)], &Job::default()).is_err());
}

#[test]
fn a_meander_avoids_copper_beside_the_way() {
    let wall = two_pads(12.0).replace(
        "(gr_rect",
        "(segment (start 101 101.2) (end 111 101.2) (width 0.25) (layer \"F.Cu\") (net \"\") (uuid \"00000000-0000-0000-0000-0000000000b1\"))\n\t(gr_rect",
    );
    let fixture = Fixture::new("wall", &wall, &rules(19.5, 20.5));
    let laid = [straight(1, mm_point(100.0, 100.0), mm_point(112.0, 100.0), 200_000)];
    let kept: Vec<BoardTrack> = fixture.board().tracks.iter().cloned().collect();
    let Tuned::Reached { changes, length } = tune(fixture.board(), &fixture.inputs(), &laid, 1, &[window(19_500_000, 20_500_000)], &Job::default()).unwrap() else { panic!("not reached") };
    assert!((19_500_000..=20_500_000).contains(&length), "{length}");
    let tuned = with(fixture.board(), &changes);
    assert_eq!(tuned.tracks.iter().take(kept.len()).cloned().collect::<Vec<_>>(), kept);
    assert_eq!(drc(&fixture.file, fixture.project(), &tuned, &[DrcCode::Clearance, DrcCode::ShortingItems, DrcCode::TracksCrossing, DrcCode::LengthOutOfRange]), []);
}

#[test]
fn a_net_of_pic_programmer_is_tuned_without_a_new_violation() {
    let source = crate::test_ref::reference("kicad").join("demos/pic_programmer/pic_programmer.kicad_pcb");
    let board = crate::pcb::parse_board(&std::fs::read_to_string(&source).unwrap()).unwrap();
    let longest = board
        .tracks
        .iter()
        .filter_map(|track| match track {
            BoardTrack::Track(track) if track.mid.is_none() && track.net > 0 && !board.zones.iter().any(|zone| zone.net == track.net) => Some(track),
            _ => None,
        })
        .max_by_key(|track| (run_of(track), track.start.x, track.start.y))
        .unwrap();
    let net = longest.net;
    let name = board.nets[net as usize].clone();
    let dir = scratch("pic");
    let file = dir.join("pic_programmer.kicad_pcb");
    for extension in ["kicad_pcb", "kicad_pro"] {
        std::fs::copy(source.with_extension(extension), file.with_extension(extension)).unwrap();
    }
    let rule = |min: i64, max: i64| format!("(version 1)\n(rule \"match\" (constraint length (min {}mm) (max {}mm)) (condition \"A.NetName == '{name}'\"))\n", min as f64 / 1e6, max as f64 / 1e6);
    std::fs::write(file.with_extension("kicad_dru"), rule(0, 1)).unwrap();
    let now = measure(&board, &file, None, net, &window(0, 1)).unwrap();
    let (min, max) = (now + 8_000_000, now + 9_000_000);
    std::fs::write(file.with_extension("kicad_dru"), rule(min, max)).unwrap();
    let engine = Engine::open(&file).unwrap();
    let whole = engine.design().pcb().clone();
    let laid: Vec<BoardChange> = whole.tracks.iter().filter(|track| track.net() == net).map(|track| BoardChange::Add { item: track.clone(), group: None }).collect();
    let mut stripped = whole.clone();
    stripped.tracks.retain(|track| track.net() != net);
    let project = engine.project.as_ref().map(|project| &project.file);
    let before = drc_refilled(&file, project, &whole, &CHECKS[..8]);
    let inputs = RouterInputs::of(engine.design(), engine.project.as_ref(), None, None);
    let started = std::time::Instant::now();
    let outcome = tune(&stripped, &inputs, &laid, net, &[window(min, max)], &Job::default()).unwrap();
    println!("{name}: tuned in {:?}", started.elapsed());
    let Tuned::Reached { changes, length } = outcome else {
        match outcome {
            Tuned::Short { length, reason } | Tuned::Long { length, reason } => panic!("{name}: {length}: {reason}"),
            Tuned::Reached { .. } => unreachable!(),
        }
    };
    assert!((min..=max).contains(&length), "{length} not in {min}..{max}");
    let tuned = with(&stripped, &changes);
    assert_eq!(drc_refilled(&file, project, &tuned, &CHECKS[..8]), before);
    assert_eq!(drc(&file, project, &tuned, &[DrcCode::LengthOutOfRange]), []);
    println!("{name}: {now} -> {length} nm");
}

fn quoted(name: &str) -> String {
    name.replace('\\', "\\\\").replace('\'', "\\'")
}

fn measured_equals_drc(relative: &str, tails: &[&str], pick: impl Fn(&Board, i32) -> bool) -> usize {
    let source = crate::test_ref::reference("kicad").join(relative);
    let board = crate::pcb::parse_board(&std::fs::read_to_string(&source).unwrap()).unwrap();
    let project = std::fs::read_to_string(source.with_extension("kicad_pro")).ok().map(|text| ProjectFile::parse(&text).unwrap());
    let routed: BTreeSet<i32> = board.tracks.iter().map(BoardTrack::net).filter(|&net| net > 0 && pick(&board, net)).collect();
    let asked: Vec<(i32, &str)> = routed.iter().take(12 / tails.len()).flat_map(|&net| tails.iter().map(move |&tail| (net, tail))).collect();
    let dir = scratch("measure");
    let file = dir.join(source.file_name().unwrap());
    let write = |bounds: &[i64]| {
        let mut text = String::from("(version 1)\n");
        for (index, (&(net, tail), &bound)) in asked.iter().zip(bounds).enumerate() {
            let (name, bound) = (quoted(&board.nets[net as usize]), bound as f64 / 1e6);
            text.push_str(&format!("(rule \"r{index}\" (constraint length (min {bound}mm) (max {bound}mm)) (condition \"A.NetName == '{name}'{tail}\"))\n"));
        }
        std::fs::write(file.with_extension("kicad_dru"), text).unwrap();
    };
    write(&vec![0; asked.len()]);
    let lengths: Vec<i64> = asked
        .iter()
        .enumerate()
        .map(|(index, &(net, _))| measure(&board, &file, project.as_ref(), net, &Window { min: None, max: None, rule: format!("r{index}") }).unwrap())
        .collect();
    let violations = |offset: i64| {
        write(&lengths.iter().map(|length| length + offset).collect::<Vec<_>>());
        drc(&file, project.as_ref(), &board, &[DrcCode::LengthOutOfRange]).len()
    };
    assert_eq!(violations(0), 0, "{relative}: the DRC measures another length than `measure` for {lengths:?}");
    assert_eq!(violations(10_000), lengths.len(), "{relative}: the DRC did not test every window");
    assert_eq!(violations(-10_000), lengths.len(), "{relative}");
    println!("{relative}: {} windows measure as the DRC does", lengths.len());
    lengths.len()
}

#[test]
fn measure_is_the_length_that_the_drc_tests() {
    let named = |board: &Board, net: i32, prefix: &str, from: u32| board.nets[net as usize].strip_prefix(prefix).and_then(|bit| bit.parse::<u32>().ok()).is_some_and(|bit| bit >= from);
    assert!(measured_equals_drc("qa/data/pcbnew/length_calculations.kicad_pcb", &[""], |_, _| true) >= 6);
    assert!(measured_equals_drc("qa/data/pcbnew/via_off_center.kicad_pcb", &[""], |_, _| true) >= 4);
    assert!(measured_equals_drc("qa/data/pcbnew/issue22536.kicad_pcb", &[""], |_, _| true) >= 1);
    assert_eq!(measured_equals_drc("demos/vme-wren/vme-wren.kicad_pcb", &[" && A.fromTo('IC14-*','IC5-*')"], |board, net| named(board, net, "/DDR4-PS.DQ", 16)), 12);
    assert_eq!(measured_equals_drc("demos/vme-wren/vme-wren.kicad_pcb", &[" && A.fromTo('IC14-*','IC13-*')", " && A.fromTo('IC13-*','IC5-*')"], |board, net| named(board, net, "/DDR4-PS.A", 0)), 12);
    assert!(measured_equals_drc("demos/stickhub/StickHub.kicad_pcb", &[""], |_, _| true) >= 8);
}

fn fly_by() -> String {
    two_pads(12.0).replace(
        "(gr_rect",
        "(footprint \"R\" (layer \"F.Cu\") (at 124 100) (property \"Reference\" \"R3\" (at 0 -3 0) (layer \"F.SilkS\") (effects (font (size 1 1))))\n\t\t(pad \"1\" smd rect (at 0 0) (size 0.6 0.6) (layers \"F.Cu\") (net \"N1\")))\n\t(gr_rect",
    )
}

#[test]
fn each_from_to_window_of_a_net_is_met_on_its_own_segment() {
    let rules = "(version 1)\n(rule \"first\" (constraint length (min 17.5mm) (max 18.5mm)) (condition \"A.fromTo('R1-1','R2-1')\"))\n(rule \"second\" (constraint length (min 21.5mm) (max 22.5mm)) (condition \"A.fromTo('R2-1','R3-1')\"))\n";
    let fixture = Fixture::new("flyby", &fly_by(), rules);
    let laid = [straight(1, mm_point(100.0, 100.0), mm_point(112.0, 100.0), 200_000), straight(1, mm_point(112.0, 100.0), mm_point(124.0, 100.0), 200_000)];
    let named = |rule: &str, min: i64, max: i64| Window { min: Some(min), max: Some(max), rule: rule.to_string() };
    let windows = [named("first", 17_500_000, 18_500_000), named("second", 21_500_000, 22_500_000)];
    let outcome = tune(fixture.board(), &fixture.inputs(), &laid, 1, &windows, &Job::default()).unwrap();
    let Tuned::Reached { changes, length } = outcome else {
        match outcome {
            Tuned::Short { length, reason } | Tuned::Long { length, reason } => panic!("{length}: {reason}"),
            Tuned::Reached { .. } => unreachable!(),
        }
    };
    let tuned = with(fixture.board(), &changes);
    let lengths: Vec<i64> = windows.iter().map(|window| measure(&tuned, &fixture.file, fixture.project(), 1, window).unwrap()).collect();
    assert_eq!(length, lengths[0]);
    assert!((17_500_000..=18_500_000).contains(&lengths[0]) && (21_500_000..=22_500_000).contains(&lengths[1]), "{lengths:?}");
    assert_eq!(drc(&fixture.file, fixture.project(), &tuned, &CHECKS), []);

    let tight = [windows[0].clone(), named("second", 5_000_000, 8_000_000)];
    let Tuned::Long { reason, .. } = tune(fixture.board(), &fixture.inputs(), &laid, 1, &tight, &Job::default()).unwrap() else { panic!("not long") };
    assert!(reason.contains("'second'"), "{reason}");
}
