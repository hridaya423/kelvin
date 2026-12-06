use std::path::Path;

use super::*;
use crate::pcb::export::Reporter;

fn board(pads: &str, vias: &str) -> String {
    let text = format!(
        "(kicad_pcb (version 20241229) (generator \"pcbnew\") (generator_version \"9.0\") (general (thickness 1.6)) \
         (layers (0 \"F.Cu\" signal) (2 \"B.Cu\" signal) (1 \"F.Mask\" user) (3 \"B.Mask\" user) (25 \"Edge.Cuts\" user)) \
         (gr_rect (start 0 0) (end 20 10) (stroke (width 0.05) (type default)) (fill no) (layer \"Edge.Cuts\")) \
         (footprint \"J\" (layer \"F.Cu\") (at 10 5) (attr through_hole) {pads}) {vias})"
    );
    let board = crate::pcb::parse_board(&text).expect("a board");
    let job = ExportPcb3d { vrml_model_dir: String::new(), ..ExportPcb3d::default() };
    board_vrml_text(&board, Path::new("drills.kicad_pcb"), None, &job, Path::new("drills.wrl"), false, &mut Reporter::default()).expect("an export").expect("a scene")
}

fn pad(at: f64, drill: &str) -> String {
    format!("(pad \"1\" thru_hole circle (at {at} 0) (size 1 1) (drill {drill}) (layers \"*.Cu\" \"*.Mask\"))")
}

fn via(at: f64, drill: &str) -> String {
    format!("(via (at {at} 2) (size 0.6) (drill {drill}) (layers \"F.Cu\" \"B.Cu\"))")
}

#[test]
fn degenerate_drills_export_without_a_panic_or_a_value_that_is_not_a_number() {
    for (name, pads, vias) in [
        ("plain", String::new(), String::new()),
        ("vias", String::new(), [via(2.0, "0.000001"), via(4.0, "0"), via(6.0, "-0.000001")].concat()),
        ("pad 1x1", pad(0.0, "0.000001"), String::new()),
        ("pad 1x0", pad(0.0, "oval 0.000001 0"), String::new()),
        ("pad oval", pad(0.0, "oval 0.000001 1"), String::new()),
    ] {
        let text = board(&pads, &vias);
        let bad = text.split(|c: char| c.is_whitespace() || c == ',').find(|word| word.parse::<f64>().is_ok_and(|value| !value.is_finite()));
        assert_eq!(bad, None, "{name}");
        assert!(text.contains("Shape"), "{name}");
    }
}
