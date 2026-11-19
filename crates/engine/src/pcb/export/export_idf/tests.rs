use std::path::Path;

use super::*;

const BOARD: &str = r#"(kicad_pcb (version 20260206) (generator "pcbnew") (generator_version "10.0")
	(paper "A4")
	(layers (0 "F.Cu" signal) (2 "B.Cu" signal) (25 "Edge.Cuts" user))
	(setup)
	(net 0 "")
	(footprint "J" (layer "F.Cu") (at 130 70) (attr through_hole)
		(property "Reference" "J1" (at 0 0 0) (layer "F.SilkS") (effects (font (size 1 1))))
		(property "Value" "Conn" (at 0 0 0) (layer "F.Fab") (effects (font (size 1 1))))
		(pad "1" thru_hole circle (at 0 0) (size 2 2) (drill 1) (layers "*.Cu" "*.Mask"))
		(pad "" np_thru_hole circle (at -5 0) (size 3.2 3.2) (drill 3.2) (layers "*.Cu" "*.Mask"))
		(pad "2" thru_hole oval (at 5 0) (size 1.2 2.2) (drill oval 0.6 1.6) (layers "*.Cu" "*.Mask")))
	(gr_rect (start 100 50) (end 140 80) (stroke (width 0.1) (type default)) (fill no) (layer "Edge.Cuts") (uuid "00000000-0000-0000-0000-000000000001"))
	(gr_circle (center 110 60) (end 112 60) (stroke (width 0.1) (type default)) (fill no) (layer "Edge.Cuts") (uuid "00000000-0000-0000-0000-000000000002"))
)"#;

const DATE: DateTime = DateTime { year: 2026, month: 1, day: 5, hour: 4, minute: 8, second: 0 };

fn export(unit: IdfUnit) -> IdfFiles {
    let board = crate::pcb::parse_board(BOARD).expect("the test board parses");
    let (x_ref, y_ref) = board_reference_point(&board);
    assert_eq!((x_ref, y_ref), (120.0, 65.0));
    let options = IdfOptions { unit, x_ref, y_ref, include_unspecified: true, include_dnp: true };
    export_idf3(&board, Path::new("D:/boards/idf.kicad_pcb"), &options, &DATE).expect("the board exports")
}

#[test]
fn the_board_file_keeps_kicads_outline_rules() {
    let files = export(IdfUnit::Mm);
    assert_eq!(files.library, ".HEADER\nLIBRARY_FILE 3.0 \"Created by KiCad 10.0.8-kelvin\" 2026/00/5.4:8:0 1\n.END_HEADER\n\n");
    let expected = "\
.HEADER
BOARD_FILE 3.0 \"Created by KiCad 10.0.8-kelvin\" 2026/00/5.4:8:0 1
\"idf.kicad_pcb\" MM
.END_HEADER

.BOARD_OUTLINE UNOWNED
1.60000
0 -20.00000 115.00000 0
0 20.00000 115.00000 0
0 20.00000 145.00000 0
0 -20.00000 145.00000 0
0 -20.00000 115.00000 0
1 -10.00000 5.00000 0
1 -12.00000 5.00000 360
2 15.30000 -4.50000 0
2 15.30000 -5.50000 0
2 14.70000 -5.50000 -180.000
2 14.70000 -4.50000 0
2 15.30000 -4.50000 -180.000
.END_BOARD_OUTLINE

.DRILLED_HOLES
1.000 10.00000 -5.00000 PTH \"J1\" PIN ECAD
3.200 5.00000 -5.00000 NPTH \"J1\" MTG ECAD
.END_DRILLED_HOLES

";
    assert_eq!(files.board, expected);
}

#[test]
fn thou_scales_every_length() {
    let files = export(IdfUnit::Thou);
    assert!(files.board.contains("\"idf.kicad_pcb\" THOU\n.END_HEADER\n\n.BOARD_OUTLINE UNOWNED\n63.0\n0 -787.4 4527.6 0\n"));
    assert!(files.board.contains("\n39.4 393.7 -196.9 PTH \"J1\" PIN ECAD\n"));
}
