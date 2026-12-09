use serde_json::{Value, json};

use crate::geom::V2;
use crate::pcb::footprint::Footprint;
use crate::pcb::layer::B_CU;

use super::pcb_tests::{call, project_with_library_and};
use super::*;

fn outline(x: f64, y: f64) -> String {
    format!("(gr_rect (start 0 0) (end {x} {y}) (stroke (width 0.1) (type default)) (fill no) (layer \"Edge.Cuts\") (uuid \"dddddddd-0000-4000-8000-000000000090\"))")
}

fn part(layer: &str, copper: &str) -> String {
    format!(
        "(footprint \"U\" (layer \"{layer}\") (uuid \"dddddddd-0000-4000-8000-000000000011\") (at 15 15) \
         (property \"Reference\" \"U1\" (at 0 -4 0) (layer \"F.Fab\") (uuid \"dddddddd-0000-4000-8000-000000000012\") (effects (font (size 1 1) (thickness 0.15)))) \
         (pad \"1\" smd rect (at 0 0) (size 1.5 1.5) (layers \"{copper}\") (net \"VCC\") (uuid \"dddddddd-0000-4000-8000-000000000013\")) \
         (pad \"2\" smd rect (at 0 2.5) (size 1.5 1.5) (layers \"{copper}\") (net \"GND\") (uuid \"dddddddd-0000-4000-8000-000000000014\")))"
    )
}

fn place(engine: &mut Engine, args: Value) -> Result<(), String> {
    engine.apply_batch(&[call("board.place_footprint", args)]).map(|_| ()).map_err(|error| error.error.to_string())
}

fn placed(engine: &Engine) -> &Footprint {
    engine.design().pcb().footprints.iter().find(|footprint| footprint.reference() == "R9").expect("R9 is placed")
}

fn near(value: Value) -> Value {
    json!({ "footprint": "Test:R", "reference": "R9", "nets": { "1": "VCC" }, "near": value })
}

#[test]
fn a_footprint_placed_near_a_pad_is_clear_inside_the_board_and_the_same_as_one_placed_there() {
    let text = format!("{}{}", outline(30.0, 30.0), part("F.Cu", "F.Cu"));
    let mut engine = project_with_library_and(&text);
    place(&mut engine, near(json!("U1.1"))).unwrap();
    let found = placed(&engine).clone();
    let connected = found.pads[0].pos - V2::new(15_000_000, 15_000_000);
    assert!(connected.euclidean_norm() < 3_000_000, "pad 1 is beside U1.1: {connected:?}");
    for pad in &engine.design().pcb().footprints[0].pads {
        let gap = pad.pos - found.pads[0].pos;
        assert!(gap.x.abs() >= 1_250_000 || gap.y.abs() >= 1_250_000, "pad 1 is clear of {:?}: {gap:?}", pad.number);
    }
    let mut again = project_with_library_and(&text);
    place(&mut again, near(json!("U1:1"))).unwrap();
    assert_eq!(placed(&again).pos, found.pos, "the same board gives the same spot");

    let mut there = project_with_library_and(&text);
    let mut args = near(Value::Null);
    args["at"] = json!([found.pos.x, found.pos.y]);
    place(&mut there, args).unwrap();
    let places = |footprint: &Footprint| (footprint.pos, footprint.layer, footprint.pads.iter().map(|pad| pad.pos).collect::<Vec<_>>(), footprint.fields.iter().map(|field| field.text.base.pos).collect::<Vec<_>>());
    assert_eq!(places(placed(&there)), places(&found));
}

#[test]
fn a_footprint_placed_near_a_back_part_goes_to_the_back_and_a_point_is_in_millimetres() {
    let mut engine = project_with_library_and(&format!("{}{}", outline(30.0, 30.0), part("B.Cu", "B.Cu")));
    place(&mut engine, near(json!("U1"))).unwrap();
    assert_eq!(placed(&engine).layer, B_CU);
    let mut point = project_with_library_and(&outline(30.0, 30.0));
    place(&mut point, json!({ "footprint": "Test:R", "reference": "R9", "near": [5, 5] })).unwrap();
    assert!((placed(&point).pos - V2::new(5_000_000, 5_000_000)).euclidean_norm() <= 1_000_000, "{:?}", placed(&point).pos);
}

#[test]
fn a_footprint_near_a_corner_stays_inside_the_outline_and_a_full_board_is_refused() {
    let mut engine = project_with_library_and(&outline(30.0, 30.0));
    place(&mut engine, json!({ "footprint": "Test:R", "reference": "R9", "near": [-3, -3] })).unwrap();
    let at = placed(&engine).pads[0].pos;
    assert!(at.x >= 500_000 && at.y >= 500_000, "{at:?}");
    let mut full = project_with_library_and(&outline(1.0, 1.0));
    let message = place(&mut full, json!({ "footprint": "Test:R", "near": [0.5, 0.5] })).unwrap_err();
    assert!(message.contains("no free spot within 30 mm") && message.contains("side:\"back\""), "{message}");
    let message = place(&mut full, json!({ "footprint": "Test:R", "near": "U7.1" })).unwrap_err();
    assert!(message.contains("no footprint U7"), "{message}");
    let message = place(&mut full, json!({ "footprint": "Test:R" })).unwrap_err();
    assert!(message.contains("one of `at` and `near`"), "{message}");
}

fn two_pads(text: &str) -> Engine {
    let engine = project_with_library_and(text);
    let library = engine.design().file(DocId::Board).with_file_name("test.pretty");
    std::fs::write(
        library.join("C2.kicad_mod"),
        "(footprint \"C2\" (version 20241229) (generator \"pcbnew\") (layer \"F.Cu\") \
         (property \"Reference\" \"REF**\" (at 0 -2 0) (layer \"F.SilkS\") (uuid \"dddddddd-0000-4000-8000-000000000021\") (effects (font (size 1 1) (thickness 0.15)))) \
         (pad \"1\" smd rect (at -1 0) (size 1 1) (layers \"F.Cu\") (uuid \"dddddddd-0000-4000-8000-000000000022\")) \
         (pad \"2\" smd rect (at 1 0) (size 1 1) (layers \"F.Cu\") (uuid \"dddddddd-0000-4000-8000-000000000023\")))",
    )
    .unwrap();
    engine
}

#[test]
fn a_footprint_that_shares_two_nets_is_turned_to_face_them_and_equals_one_placed_there() {
    for layer in ["F.Cu", "B.Cu"] {
        let text = format!("{}{}", outline(30.0, 30.0), part(layer, layer));
        let mut engine = two_pads(&text);
        place(&mut engine, json!({ "footprint": "Test:C2", "reference": "R9", "nets": { "1": "GND", "2": "VCC" }, "near": "U1.1" })).unwrap();
        let found = placed(&engine).clone();
        let target = engine.design().pcb().footprints[0].clone();
        let reach = |a: V2, b: V2| (a - b).euclidean_norm();
        assert!(reach(found.pads[1].pos, target.pads[0].pos) < reach(found.pads[0].pos, target.pads[0].pos), "{layer}: the VCC pad faces U1.1");
        assert!(reach(found.pads[0].pos, target.pads[1].pos) < reach(found.pads[1].pos, target.pads[1].pos), "{layer}: the GND pad faces U1.2");

        let side = if layer == "B.Cu" { "back" } else { "front" };
        let states = |footprint: &Footprint| (footprint.pos, footprint.layer, footprint.orient.degrees(), footprint.pads.iter().map(|pad| pad.pos).collect::<Vec<_>>(), footprint.fields.iter().map(|field| (field.text.base.pos, field.text.base.angle.degrees())).collect::<Vec<_>>());
        let same = [0.0, 90.0, 180.0, -90.0].into_iter().any(|orientation| {
            let mut there = two_pads(&text);
            place(&mut there, json!({ "footprint": "Test:C2", "reference": "R9", "at": [found.pos.x, found.pos.y], "side": side, "orientation": orientation })).unwrap();
            states(placed(&there)) == states(&found)
        });
        assert!(same, "{layer}: the turned footprint is one that Place Footprint gives with some orientation");
    }
}

#[test]
fn the_supply_pad_of_a_decoupling_capacitor_faces_the_supply_pin_it_is_placed_near() {
    let dir = std::env::temp_dir().join(format!("kelvin-near-facing-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    for entry in std::fs::read_dir(crate::test_ref::reference("kicad/demos/pic_programmer")).unwrap().flatten() {
        if entry.path().is_file() {
            std::fs::copy(entry.path(), dir.join(entry.file_name())).unwrap();
        }
    }
    for side in ["front", "back"] {
        let mut engine = Engine::open(&dir.join("pic_programmer.kicad_pro")).unwrap();
        let args = json!({ "footprint": "Capacitor_SMD:C_0805_2012Metric", "reference": "C50", "nets": { "1": "VCC", "2": "GND" }, "near": "U2.14", "side": side });
        place(&mut engine, args).unwrap();
        let named = |reference: &str| engine.design().pcb().footprints.iter().find(|footprint| footprint.reference() == reference).unwrap();
        let pin = named("U2").pads.iter().find(|pad| pad.number == "14").unwrap().pos;
        let reach: Vec<f64> = named("C50").pads.iter().map(|pad| (pad.pos - pin).euclidean_norm() as f64 / 1e6).collect();
        assert!(reach[0] <= reach[1], "{side}: supply pad {} mm, ground pad {} mm from U2.14", reach[0], reach[1]);
    }
    let _ = std::fs::remove_dir_all(&dir);
}
