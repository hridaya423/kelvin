use std::collections::BTreeSet;
use std::path::Path;

use super::*;
use crate::pcb::board_outline::board_polygon_outlines;
use crate::pcb::{parse_board, write_board};

fn sample(rounded: bool) -> Board {
    let edge = |from: &str, to: &str| format!("(gr_line (start {from}) (end {to}) (stroke (width 0.1) (type solid)) (layer \"Edge.Cuts\"))");
    let arc = |from: &str, mid: &str, to: &str| format!("(gr_arc (start {from}) (mid {mid}) (end {to}) (stroke (width 0.1) (type solid)) (layer \"Edge.Cuts\"))");
    let outline = if rounded {
        [edge("102 100", "128 100"), arc("128 100", "129.414214 100.585786", "130 102"), edge("130 102", "130 118"), arc("130 118", "129.414214 119.414214", "128 120"), edge("128 120", "102 120"), arc("102 120", "100.585786 119.414214", "100 118"), edge("100 118", "100 102"), arc("100 102", "100.585786 100.585786", "102 100")].concat()
    } else {
        [edge("100 100", "130 100"), edge("130 100", "130 120"), edge("130 120", "100 120"), edge("100 120", "100 100")].concat()
    };
    let text = format!(
        "(kicad_pcb (version 20260206) (generator \"pcbnew\") (generator_version \"10.0\") (general (thickness 1.6)) (layers (0 \"F.Cu\" signal) (2 \"B.Cu\" signal) (19 \"Cmts.User\" user) (25 \"Edge.Cuts\" user)) {outline} (footprint \"lib:R\" (layer \"F.Cu\") (at 115 110) (property \"Reference\" \"R1\" (at 0 -2 0) (layer \"F.SilkS\")) (property \"Value\" \"1k\" (at 0 2 0) (layer \"F.Fab\")) (pad \"1\" smd rect (at -1 0) (size 1 1) (layers \"F.Cu\") (net \"GND\")) (pad \"2\" smd rect (at 1 0) (size 1 1) (layers \"F.Cu\") (net \"/SIG\"))) (segment (start 116 110) (end 120 110) (width 0.25) (layer \"F.Cu\") (net \"/SIG\")))"
    );
    parse_board(&text).expect("the sample parses")
}

fn one(board: &Board, copies: u32) -> [Source<'_>; 1] {
    [Source { name: "sample".to_string(), board, project: None, copies }]
}

#[test]
fn tabbed_panel_holds_every_board_and_reads_back() {
    let board = sample(false);
    let sources = one(&board, 4);
    let spec = Spec::default();
    let plan = plan(&sources, &spec).expect("plans");
    assert_eq!(plan.placements.len(), 4);
    assert_eq!(plan.placements[0].turn.delta, V2::ZERO);
    assert_eq!(plan.material.outline_count(), 1);
    assert!(plan.problems.iter().all(|problem| problem.weight != Weight::Fail), "{:?}", plan.problems);
    assert_eq!((plan.fiducials.len(), plan.tooling.len()), (3, 4));
    let panel = build(&sources, &spec, &plan, Path::new("sample.kicad_pcb")).expect("builds");
    let back = parse_board(&write_board(&panel.board)).expect("the panel reads back");
    let references: BTreeSet<&str> = back.footprints.iter().map(|footprint| footprint.reference()).collect();
    assert!(["R1_1", "R1_2", "R1_3", "R1_4", "FID1", "TH4", "KB1"].iter().all(|name| references.contains(name)), "{references:?}");
    assert!(["B1-GND", "B4-/SIG"].iter().all(|net| back.nets.iter().any(|name| name == net)), "{:?}", back.nets);
    let part = back.footprints.iter().find(|footprint| footprint.reference() == "R1_2").expect("the second copy");
    assert!(part.drawings.iter().any(|drawing| matches!(drawing, crate::pcb::item::Drawing::Text(text) if text.base.text == "R1" && text.base.visible)), "silkscreen keeps the printed designator");
    let ids: BTreeSet<_> = back.footprints.iter().map(|footprint| footprint.uuid).collect();
    assert_eq!(ids.len(), back.footprints.len());
    let (closed, outline) = board_polygon_outlines(&back, false);
    assert!(closed);
    assert_eq!(outline.outline_count(), 1);
    assert!(outline.hole_count(0) >= 1, "the routed gaps stay open");
}

#[test]
fn scored_panel_is_one_rectangle_with_a_line_between_boards() {
    let board = sample(false);
    let sources = one(&board, 4);
    let spec = Spec { separation: Separation::VScore, ..Spec::default() };
    let plan = plan(&sources, &spec).expect("plans");
    assert_eq!(plan.scores.len(), 1 + 3, "{:?}", plan.scores);
    assert_eq!((plan.material.outline_count(), plan.material.hole_count(0)), (1, 0));
    assert_eq!((plan.panel.width(), plan.panel.height()), (60_000_000, 50_000_000));
}

#[test]
fn rounded_boards_refuse_v_scores_and_keep_their_arcs_with_tabs() {
    let board = sample(true);
    let sources = one(&board, 2);
    let refused = plan(&sources, &Spec { separation: Separation::VScore, ..Spec::default() });
    assert!(refused.is_err_and(|error| error.to_string().contains("use tabs")));
    let spec = Spec { quarters: 1, ..Spec::default() };
    let plan = plan(&sources, &spec).expect("plans");
    let panel = build(&sources, &spec, &plan, Path::new("sample.kicad_pcb")).expect("builds");
    let text = write_board(&panel.board);
    assert_eq!(text.matches("(gr_arc").count(), 8);
    assert!(board_polygon_outlines(&parse_board(&text).expect("reads back"), false).0);
}

#[test]
fn a_mix_places_each_source_in_its_own_rows() {
    let first = sample(false);
    let second = sample(true);
    let sources = [Source { name: "a".to_string(), board: &first, project: None, copies: 2 }, Source { name: "b".to_string(), board: &second, project: None, copies: 1 }];
    let plan = plan(&sources, &Spec { rails: Rails::Frame, ..Spec::default() }).expect("plans");
    assert_eq!(plan.placements.iter().map(|placement| placement.source).collect::<Vec<_>>(), [0, 0, 1]);
    assert_eq!(plan.material.outline_count(), 1);
    assert!(plan.problems.iter().all(|problem| problem.weight != Weight::Fail), "{:?}", plan.problems);
}
