use std::fmt::Write as _;
use std::fs;

use kelvin_engine::pcb::board::Board;
use kelvin_engine::pcb::model3d::cache::ModelCache;
use kelvin_engine::pcb::model3d::s3d_model::S3dModel;
use kelvin_engine::pcb::parse_board;

use super::mesh::{cross, dot, sub};
use super::{is_missing, stand_in, synthesize, Package, Synthesized};

type Pads<'a> = &'a [(&'a str, f32, f32, f32, f32, f32)];

fn footprint(name: &str, reference: &str, value: &str, flipped: bool, angle: f32, pads: Pads, body: (f32, f32), extra: &str) -> String {
    let side = if flipped { "B" } else { "F" };
    let mirror = if flipped { -1.0 } else { 1.0 };
    let mut text = format!("(footprint \"lib:{name}\" (layer \"{side}.Cu\") (at 100 100 {angle})\n");
    for (key, content) in [("Reference", reference), ("Value", value)] {
        let _ = writeln!(text, "(property \"{key}\" \"{content}\" (at 0 0 0) (layer \"{side}.Fab\") (effects (font (size 1 1) (thickness 0.15))))");
    }
    let (w, h) = (body.0 / 2.0, body.1 / 2.0);
    let _ = writeln!(text, "(fp_rect (start {} {}) (end {w} {h}) (stroke (width 0.1) (type solid)) (fill no) (layer \"{side}.Fab\"))", -w, -h);
    for &(number, x, y, width, height, drill) in pads {
        let y = y * mirror;
        if drill > 0.0 {
            let _ = writeln!(text, "(pad \"{number}\" thru_hole circle (at {x} {y} {angle}) (size {width} {height}) (drill {drill}) (layers \"*.Cu\" \"*.Mask\"))");
        } else {
            let _ = writeln!(text, "(pad \"{number}\" smd rect (at {x} {y} {angle}) (size {width} {height}) (layers \"{side}.Cu\" \"{side}.Mask\" \"{side}.Paste\"))");
        }
    }
    text.push_str(extra);
    text.push_str(")\n");
    text
}

fn board(footprints: &[String]) -> Board {
    let layers = "(layers (0 \"F.Cu\" signal) (2 \"B.Cu\" signal) (13 \"F.Paste\" user) (15 \"B.Paste\" user) (1 \"F.Mask\" user) (3 \"B.Mask\" user) (25 \"Edge.Cuts\" user) (35 \"F.Fab\" user) (33 \"B.Fab\" user))";
    let text = format!("(kicad_pcb (version 20241229) (generator \"pcbnew\") (generator_version \"9.0\")\n(general (thickness 1.6))\n{layers}\n{})\n", footprints.concat());
    parse_board(&text).expect("the test board parses")
}

fn only(text: String) -> Synthesized {
    let board = board(&[text]);
    synthesize(&board, &board.footprints[0]).expect("a part is synthesized")
}

fn bounds(model: &S3dModel) -> ([f32; 3], [f32; 3]) {
    model.meshes.iter().flat_map(|mesh| &mesh.positions).fold(([f32::MAX; 3], [f32::MIN; 3]), |(low, high), p| (std::array::from_fn(|i| low[i].min(p[i])), std::array::from_fn(|i| high[i].max(p[i]))))
}

fn assert_normals_follow_winding(model: &S3dModel) {
    for mesh in &model.meshes {
        for triangle in mesh.face_idx.chunks_exact(3) {
            let [a, b, c] = [0, 1, 2].map(|i| mesh.positions[triangle[i] as usize]);
            let face = cross(sub(b, a), sub(c, a));
            for &index in triangle {
                assert!(dot(face, mesh.normals[index as usize]) > 0.0, "a normal faces against its triangle");
            }
        }
    }
}

const CHIP: Pads = &[("1", -0.825, 0.0, 0.8, 0.95, 0.0), ("2", 0.825, 0.0, 0.8, 0.95, 0.0)];
const SOT23: Pads = &[("1", -0.9375, -0.95, 1.475, 0.6, 0.0), ("2", -0.9375, 0.95, 1.475, 0.6, 0.0), ("3", 0.9375, 0.0, 1.475, 0.6, 0.0)];
const AXIAL: Pads = &[("1", 0.0, 0.0, 1.6, 1.6, 0.8), ("2", 10.16, 0.0, 1.6, 1.6, 0.8)];

#[test]
fn a_chip_resistor_has_its_metric_size_and_sits_on_the_board() {
    let part = only(footprint("R_0603_1608Metric", "R1", "10k", false, 0.0, CHIP, (1.6, 0.8), ""));
    assert_eq!(part.package.label(), "chip resistor");
    let (low, high) = bounds(&part.model);
    assert!((high[0] - low[0] - 1.6).abs() < 0.1, "length {}", high[0] - low[0]);
    assert!((high[1] - low[1] - 0.8).abs() < 0.1, "width {}", high[1] - low[1]);
    assert!(low[2] >= -0.001 && high[2] > 0.35 && high[2] < 0.65, "height {low:?} {high:?}");
    assert_normals_follow_winding(&part.model);
}

#[test]
fn the_back_side_and_the_rotation_do_not_change_the_part() {
    let front = only(footprint("SOT-23", "Q1", "BSS138", false, 0.0, SOT23, (1.3, 2.9), ""));
    let (low, high) = bounds(&front.model);
    for (flipped, angle) in [(false, 90.0), (true, 0.0), (true, 135.0)] {
        let other = only(footprint("SOT-23", "Q1", "BSS138", flipped, angle, SOT23, (1.3, 2.9), ""));
        let (other_low, other_high) = bounds(&other.model);
        for i in 0..3 {
            assert!((low[i] - other_low[i]).abs() < 0.02 && (high[i] - other_high[i]).abs() < 0.02, "flipped {flipped} angle {angle}: {low:?} {high:?} against {other_low:?} {other_high:?}");
        }
        assert_normals_follow_winding(&other.model);
    }
}

#[test]
fn through_hole_leads_pass_the_board_at_their_pads() {
    let part = only(footprint("R_Axial_DIN0207_L6.3mm_D2.5mm_P10.16mm_Horizontal", "R2", "4k7", false, 0.0, AXIAL, (6.3, 2.5), ""));
    let (low, high) = bounds(&part.model);
    assert!(low[2] < -2.5, "the leads stop at {}", low[2]);
    assert!(high[2] > 2.0 && high[2] < 3.2);
    assert!(low[0] > -0.5 && high[0] < 10.66);
    assert_normals_follow_winding(&part.model);
}

#[test]
fn every_package_builds_closed_normals() {
    let two = |name: &str, reference: &str, pads: Pads, body: (f32, f32)| {
        let part = only(footprint(name, reference, "100n", false, 0.0, pads, body, ""));
        assert_normals_follow_winding(&part.model);
        part.package
    };
    assert_eq!(two("D_SOD-123", "D1", &[("1", -1.65, 0.0, 0.9, 1.2, 0.0), ("2", 1.65, 0.0, 0.9, 1.2, 0.0)], (2.8, 1.8)), Package::Diode);
    assert_eq!(two("CP_Radial_D8.0mm_P3.50mm", "C1", &[("1", 0.0, 0.0, 1.6, 1.6, 0.8), ("2", 3.5, 0.0, 1.6, 1.6, 0.8)], (8.0, 8.0)), Package::Electrolytic);
    assert_eq!(two("Crystal_SMD_3225-4Pin_3.2x2.5mm", "Y1", &[("1", -1.1, 0.85, 1.4, 1.2, 0.0), ("2", 1.1, 0.85, 1.4, 1.2, 0.0)], (3.2, 2.5)), Package::SurfaceCrystal);
    assert_eq!(two("PinHeader_1x02_P2.54mm_Vertical", "J1", &[("1", 0.0, 0.0, 1.7, 1.7, 1.0), ("2", 0.0, 2.54, 1.7, 1.7, 1.0)], (2.54, 5.08)), Package::PinHeader);
    assert_eq!(two("PinHeader_1x02_P2.54mm_Horizontal", "J2", &[("1", 0.0, 0.0, 1.7, 1.7, 1.0), ("2", 0.0, 2.54, 1.7, 1.7, 1.0)], (2.54, 5.08)), Package::PinHeader);
    assert_eq!(two("TO-92_Inline", "Q2", &[("1", 0.0, 0.0, 1.05, 1.5, 0.75), ("2", 1.27, 0.0, 1.05, 1.5, 0.75)], (4.8, 3.6)), Package::To92);
    assert_eq!(two("Unknown_Widget", "X1", CHIP, (3.0, 2.0)), Package::Block);
}

#[test]
fn a_printed_value_keeps_its_unit_signs() {
    assert_eq!(super::marking::shown("100\u{b5}F/25V"), "100\u{b5}F");
    assert_eq!(super::marking::shown("C_4u7_0402"), "4u7");
}

#[test]
fn holes_test_points_and_hidden_models_stay_empty() {
    let board = board(&[
        footprint("MountingHole_3.2mm_M3_Pad", "H1", "MountingHole", false, 0.0, &[("1", 0.0, 0.0, 6.0, 6.0, 3.2)], (6.0, 6.0), ""),
        footprint("TestPoint_Pad_D1.0mm", "TP1", "TestPoint", false, 0.0, &[("1", 0.0, 0.0, 1.0, 1.0, 0.0)], (1.0, 1.0), ""),
        footprint("R_0603_1608Metric", "R3", "1k", false, 0.0, CHIP, (1.6, 0.8), "(model \"gone.step\" (hide yes))\n"),
        footprint("R_0603_1608Metric", "R4", "1k", false, 0.0, CHIP, (1.6, 0.8), "(model \"gone.step\")\n"),
    ]);
    assert!(synthesize(&board, &board.footprints[0]).is_none());
    assert!(synthesize(&board, &board.footprints[1]).is_none());
    let dir = std::env::temp_dir();
    let mut cache = ModelCache::new(None, &dir);
    assert!(!is_missing(&board.footprints[2], "", &mut cache));
    assert!(is_missing(&board.footprints[3], "", &mut cache));
}

#[test]
fn a_written_stand_in_loads_as_the_same_solid() {
    let board = board(&[footprint("SOT-23", "Q1", "BSS138", false, 0.0, SOT23, (1.3, 2.9), "")]);
    let dir = std::env::temp_dir().join(format!("kelvin-synth-{}", std::process::id()));
    let mut cache = ModelCache::new(None, &dir);
    let (display, made) = stand_in::stand_ins_in(&dir, &board, &mut cache).expect("the stand-in is written");
    assert_eq!(made.len(), 1);
    assert_eq!(board.footprints[0].models.len(), 0);
    let filename = display.footprints[0].models[0].filename.clone();
    let loaded = cache.get_model(&filename, "").expect("the stand-in loads").clone();
    let original = synthesize(&board, &board.footprints[0]).expect("a part").model;
    let (low, high) = bounds(&original);
    let (loaded_low, loaded_high) = bounds(&loaded);
    for i in 0..3 {
        assert!((low[i] - loaded_low[i]).abs() < 0.001 && (high[i] - loaded_high[i]).abs() < 0.001);
    }
    let colours = |model: &S3dModel| model.meshes.iter().map(|mesh| model.materials[mesh.material_idx as usize].diffuse).collect::<Vec<_>>();
    assert_eq!(colours(&loaded), colours(&original));
    assert_normals_follow_winding(&loaded);
    let _ = fs::remove_dir_all(&dir);
}
