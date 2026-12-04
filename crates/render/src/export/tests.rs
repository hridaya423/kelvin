use std::path::Path;

use kelvin_engine::pcb::board::Board;
use kelvin_engine::pcb::export::Reporter;
use kelvin_engine::pcb::parse_board;
use serde_json::Value;

use super::{glb, Input, Options, Summary};

const LAYERS: &str = "(layers (0 \"F.Cu\" signal) (2 \"B.Cu\" signal) (13 \"F.Paste\" user) (15 \"B.Paste\" user) (5 \"F.SilkS\" user) (1 \"F.Mask\" user) (3 \"B.Mask\" user) (25 \"Edge.Cuts\" user) (35 \"F.Fab\" user) (33 \"B.Fab\" user))";

fn resistor(reference: &str, side: &str, x: f32, angle: f32) -> String {
    let prefix = if side == "B" { "B" } else { "F" };
    format!(
        "(footprint \"Resistor_SMD:R_0603_1608Metric\" (layer \"{prefix}.Cu\") (at {x} 110 {angle})\n\
         (property \"Reference\" \"{reference}\" (at 0 0 0) (layer \"{prefix}.Fab\") (effects (font (size 1 1) (thickness 0.15))))\n\
         (property \"Value\" \"10k\" (at 0 0 0) (layer \"{prefix}.Fab\") (effects (font (size 1 1) (thickness 0.15))))\n\
         (fp_rect (start -0.8 -0.4) (end 0.8 0.4) (stroke (width 0.1) (type solid)) (fill no) (layer \"{prefix}.Fab\"))\n\
         (pad \"1\" smd rect (at -0.825 0 {angle}) (size 0.8 0.95) (layers \"{prefix}.Cu\" \"{prefix}.Mask\" \"{prefix}.Paste\"))\n\
         (pad \"2\" smd rect (at 0.825 0 {angle}) (size 0.8 0.95) (layers \"{prefix}.Cu\" \"{prefix}.Mask\" \"{prefix}.Paste\")))\n"
    )
}

fn board(extra: &str) -> Board {
    let outline: String = [(100, 100, 130, 100), (130, 100, 130, 120), (130, 120, 100, 120), (100, 120, 100, 100)]
        .iter()
        .map(|(a, b, c, d)| format!("(gr_line (start {a} {b}) (end {c} {d}) (stroke (width 0.05) (type solid)) (layer \"Edge.Cuts\"))\n"))
        .collect();
    let text = format!("(kicad_pcb (version 20241229) (generator \"pcbnew\") (generator_version \"9.0\")\n(general (thickness 1.6))\n{LAYERS}\n{outline}{extra})\n");
    parse_board(&text).expect("the test board parses")
}

fn export(board: &Board) -> (Value, Vec<u8>, Summary) {
    let input = Input { board, project: None, file: Path::new("test.kicad_pcb"), name: "test" };
    let options = Options { pixels_per_mm: 8.0, ..Options::default() };
    let (bytes, summary) = glb(&input, &options, &mut Reporter::default()).expect("the board exports");
    assert_eq!(&bytes[..4], b"glTF");
    assert_eq!(u32::from_le_bytes(bytes[8..12].try_into().expect("four bytes")) as usize, bytes.len());
    let length = u32::from_le_bytes(bytes[12..16].try_into().expect("four bytes")) as usize;
    let json = serde_json::from_slice(&bytes[20..20 + length]).expect("the JSON chunk parses");
    let binary = bytes[28 + length..].to_vec();
    (json, binary, summary)
}

fn node<'a>(json: &'a Value, name: &str) -> &'a Value {
    json["nodes"].as_array().expect("nodes").iter().find(|node| node["name"] == name).unwrap_or_else(|| panic!("no node {name}"))
}

fn bounds(json: &Value, mesh: u64) -> ([f64; 3], [f64; 3]) {
    let mut low = [f64::MAX; 3];
    let mut high = [f64::MIN; 3];
    for primitive in json["meshes"][mesh as usize]["primitives"].as_array().expect("primitives") {
        let accessor = &json["accessors"][primitive["attributes"]["POSITION"].as_u64().expect("positions") as usize];
        for i in 0..3 {
            low[i] = low[i].min(accessor["min"][i].as_f64().expect("a minimum"));
            high[i] = high[i].max(accessor["max"][i].as_f64().expect("a maximum"));
        }
    }
    (low, high)
}

#[test]
fn the_board_is_in_metres_with_y_up_and_each_footprint_is_a_named_node() {
    let (json, _, summary) = export(&board(&format!("{}{}", resistor("R1", "F", 110.0, 90.0), resistor("R2", "B", 120.0, 0.0))));
    assert_eq!(summary.synthesized, 2);
    let (low, high) = bounds(&json, node(&json, "PCB")["mesh"].as_u64().expect("the board has a mesh"));
    assert!((high[0] - low[0] - 0.030).abs() < 1e-4, "width {low:?} {high:?}");
    assert!((high[2] - low[2] - 0.020).abs() < 1e-4, "depth");
    assert!(high[1] - low[1] > 0.0015 && high[1] - low[1] < 0.0018, "thickness {}", high[1] - low[1]);
    let front = node(&json, "R1");
    let back = node(&json, "R2");
    let height = |node: &Value| node["translation"][1].as_f64().expect("height");
    assert!(height(front) > high[1] && height(back) < low[1], "parts stand on their faces");
    assert!((height(front) + height(back)).abs() < 1e-6, "both sides have the same standoff");
    assert!((front["translation"][0].as_f64().expect("x") + 0.005).abs() < 1e-6);
    assert!(front["translation"][2].as_f64().expect("z").abs() < 1e-6);
    assert_eq!(front["extras"]["synthesized"], "chip resistor");
    assert_eq!(back["extras"]["side"], "back");
    let turned = front["rotation"][1].as_f64().expect("y part");
    assert!((turned - std::f64::consts::FRAC_1_SQRT_2).abs() < 1e-6, "{turned}");
    assert_eq!(front["mesh"], back["mesh"], "equal parts share one mesh");
}

#[test]
fn a_drilled_hole_opens_the_board_and_gets_a_plated_wall() {
    let plain = export(&board("")).0;
    let holed = export(&board("(via (at 115 110) (size 2) (drill 1) (layers \"F.Cu\" \"B.Cu\"))\n(setup (tenting none))\n")).0;
    let count = |json: &Value| json["meshes"][0]["primitives"].as_array().expect("primitives").len();
    assert_eq!(count(&plain) + 1, count(&holed));
}

#[test]
fn every_triangle_faces_the_way_its_normals_point() {
    let (json, binary, _) = export(&board(&format!("{}{}", resistor("R1", "F", 110.0, 30.0), resistor("R2", "B", 120.0, 215.0))));
    let read = |index: u64| {
        let accessor = &json["accessors"][index as usize];
        let view = &json["bufferViews"][accessor["bufferView"].as_u64().expect("a view") as usize];
        let start = view["byteOffset"].as_u64().expect("an offset") as usize;
        (&binary[start..start + view["byteLength"].as_u64().expect("a length") as usize], accessor["componentType"].as_u64().expect("a type"))
    };
    for mesh in json["meshes"].as_array().expect("meshes") {
        for primitive in mesh["primitives"].as_array().expect("primitives") {
            let vectors = |name: &str| -> Vec<[f32; 3]> {
                let (bytes, _) = read(primitive["attributes"][name].as_u64().expect("an attribute"));
                bytes.chunks_exact(12).map(|v| std::array::from_fn(|i| f32::from_le_bytes(v[4 * i..4 * i + 4].try_into().expect("four bytes")))).collect()
            };
            let (positions, normals) = (vectors("POSITION"), vectors("NORMAL"));
            let (bytes, kind) = read(primitive["indices"].as_u64().expect("indices"));
            let indices: Vec<usize> = if kind == 5123 { bytes.chunks_exact(2).map(|v| usize::from(u16::from_le_bytes([v[0], v[1]]))).collect() } else { bytes.chunks_exact(4).map(|v| u32::from_le_bytes(v.try_into().expect("four bytes")) as usize).collect() };
            for triangle in indices.chunks_exact(3) {
                let [a, b, c] = [0, 1, 2].map(|i| positions[triangle[i]]);
                let face = super::mesh::cross(super::mesh::sub(b, a), super::mesh::sub(c, a));
                for &index in triangle {
                    assert!(super::mesh::dot(face, normals[index]) > 0.0, "{}: a triangle faces against its normal", mesh["name"]);
                }
            }
        }
    }
}

#[test]
fn a_board_without_an_outline_still_exports_and_says_so() {
    let text = format!("(kicad_pcb (version 20241229) (generator \"pcbnew\") (generator_version \"9.0\")\n(general (thickness 1.6))\n{LAYERS}\n{}\n)\n", resistor("R1", "F", 110.0, 0.0));
    let board = parse_board(&text).expect("the board parses");
    let input = Input { board: &board, project: None, file: Path::new("test.kicad_pcb"), name: "open" };
    let mut reporter = Reporter::default();
    let (_, summary) = glb(&input, &Options::default(), &mut reporter).expect("a fallback slab");
    assert_eq!(summary.parts, 1);
    assert!(reporter.messages.iter().any(|(_, message)| message.contains("outline")));
}
