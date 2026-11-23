use serde_json::{Value, json};

use super::pcb_tests::{board, call, footprint};

fn engine() -> super::Engine {
    let pads = "(pad \"1\" smd rect (at -5 0) (size 1 1) (layers \"F.Cu\") (net \"DATA\") (uuid \"cccccccc-0000-4000-8000-0000000000a1\"))";
    let mut engine = board("search", &footprint(pads));
    let texts = [
        "(gr_text \"Hello there\" (at 30 30) (layer \"F.SilkS\") (uuid \"cccccccc-0000-4000-8000-000000000301\") (effects (font (size 1 1) (thickness 0.15))))",
        "(gr_text \"Rev B\" (at 40 30) (layer \"B.SilkS\") (uuid \"cccccccc-0000-4000-8000-000000000302\") (effects (font (size 1 1) (thickness 0.15))))",
    ];
    for text in texts {
        engine.apply_batch(&[call("item.add", json!({ "document": "b.kicad_pcb", "text": text }))]).unwrap();
    }
    engine
}

fn found(engine: &super::Engine, tab: &str, query: &str) -> Vec<Vec<String>> {
    let reply = engine.query("board.search", &json!({ "tab": tab, "query": query })).unwrap();
    reply["rows"].as_array().unwrap().iter().map(|row| row["cells"].as_array().unwrap().iter().map(|cell: &Value| cell.as_str().unwrap().to_string()).collect()).collect()
}

#[test]
fn the_footprint_tab_lists_the_reference_value_layer_and_position_and_filters_by_any_field() {
    let engine = engine();
    let all = found(&engine, "footprints", "");
    assert_eq!(all.len(), 1);
    assert_eq!(&all[0][..5], ["R1", "10k", "F.Cu", "10.0000 mm", "10.0000 mm"]);
    assert_eq!(found(&engine, "footprints", "r1").len(), 1);
    assert_eq!(found(&engine, "footprints", "10K").len(), 1);
    assert_eq!(found(&engine, "footprints", "R*").len(), 1);
    assert!(found(&engine, "footprints", "zzz").is_empty());
}

#[test]
fn the_text_tab_lists_the_board_texts_and_the_nets_tab_names_the_class_and_the_unconnected_net() {
    let engine = engine();
    let texts = found(&engine, "text", "hello");
    assert_eq!(texts, [["Text", "Hello there", "F.Silkscreen", "30.0000 mm", "30.0000 mm"]]);
    assert_eq!(found(&engine, "text", "").len(), 2);
    let nets = found(&engine, "nets", "");
    assert_eq!(nets[0], ["No Net", ""]);
    assert!(nets.iter().any(|net| net[0] == "DATA" && net[1] == "Default"), "{nets:?}");
    assert_eq!(found(&engine, "nets", "dat").len(), 1);
}

#[test]
fn the_groups_tab_lists_each_group_by_name_with_the_centre_of_its_members() {
    let line = "(gr_line (start 10 20) (end 30 40) (stroke (width 0.1) (type solid)) (layer \"F.SilkS\") (uuid \"cccccccc-0000-4000-8000-000000000401\"))";
    let group = "(group \"Header\" (uuid \"cccccccc-0000-4000-8000-000000000402\") (members \"cccccccc-0000-4000-8000-000000000401\"))";
    let other = "(group \"Spare\" (uuid \"cccccccc-0000-4000-8000-000000000403\") (members))";
    let engine = board("groups", &format!("{line}\n{group}\n{other}"));
    let all = found(&engine, "groups", "");
    assert_eq!(all.len(), 2);
    assert_eq!(all[0], ["Group", "Header", "20.0000 mm", "30.0000 mm"], "the centre of the member plus the clearance of the group");
    assert_eq!(found(&engine, "groups", "head").len(), 1);
    assert!(found(&engine, "groups", "zzz").is_empty());
}

#[test]
fn the_ratsnest_tab_lists_only_the_nets_that_have_unrouted_connections() {
    let pads = "(pad \"1\" smd rect (at -5 0) (size 1 1) (layers \"F.Cu\") (net \"DATA\") (uuid \"cccccccc-0000-4000-8000-0000000000a1\"))\n(pad \"2\" smd rect (at 5 0) (size 1 1) (layers \"F.Cu\") (net \"DATA\") (uuid \"cccccccc-0000-4000-8000-0000000000a2\"))\n(pad \"3\" smd rect (at 0 5) (size 1 1) (layers \"F.Cu\") (net \"LONE\") (uuid \"cccccccc-0000-4000-8000-0000000000a3\"))";
    let engine = board("ratsnest", &footprint(pads));
    let listed = found(&engine, "ratsnest", "");
    assert_eq!(listed.iter().map(|net| net[0].as_str()).collect::<Vec<_>>(), ["DATA"], "LONE has one pad and no connection to route: {listed:?}");
    assert!(found(&engine, "nets", "").iter().any(|net| net[0] == "LONE"), "the Nets tab still lists it");
    assert!(found(&engine, "ratsnest", "lone").is_empty());
}

#[test]
fn the_drills_tab_counts_each_kind_of_hole_of_the_pads_and_the_vias_and_lists_the_members() {
    let pads = "(pad \"1\" thru_hole circle (at -5 0) (size 1.6 1.6) (drill 0.8) (layers \"*.Cu\") (uuid \"cccccccc-0000-4000-8000-0000000000b1\"))\n(pad \"2\" thru_hole circle (at 5 0) (size 1.6 1.6) (drill 0.8) (layers \"*.Cu\") (uuid \"cccccccc-0000-4000-8000-0000000000b2\"))\n(pad \"3\" thru_hole oval (at 0 5) (size 1.6 2.4) (drill oval 0.8 1.6) (layers \"*.Cu\") (uuid \"cccccccc-0000-4000-8000-0000000000b3\"))";
    let engine = board("drills", &footprint(pads));
    let all = found(&engine, "drills", "");
    assert_eq!(all[0], ["2", "Round", "0.8000 mm", "0.8000 mm", "PTH", "Pad", "F.Cu", "B.Cu"], "the most frequent kind comes first: {all:?}");
    assert_eq!(all[1][..2], ["1", "Slot"]);
    assert_eq!(found(&engine, "drills", "slot").len(), 1);
    assert_eq!(found(&engine, "drills", "pth").len(), 2);
    let reply = engine.query("board.search", &json!({ "tab": "drills", "query": "" })).unwrap();
    assert_eq!(reply["rows"][0]["members"].as_array().unwrap().len(), 2);
}

#[test]
fn the_x_and_y_columns_follow_the_display_origin_and_the_axis_directions() {
    let engine = engine();
    let reply = engine.query("board.search", &json!({ "tab": "footprints", "origin": [5_000_000, 5_000_000], "invert_y": true })).unwrap();
    let cells: Vec<&str> = reply["rows"][0]["cells"].as_array().unwrap().iter().map(|cell| cell.as_str().unwrap()).collect();
    assert_eq!(cells[3..5], ["5.0000 mm", "-5.0000 mm"]);
}

#[test]
fn the_area_of_a_rule_area_is_the_outline_area_without_the_holes_of_its_outline() {
    let zone = "(zone (net 0) (net_name \"\") (layer \"F.Cu\") (uuid \"cccccccc-0000-4000-8000-000000000501\") (name \"Keep\") (hatch edge 0.5) (connect_pads (clearance 0)) (min_thickness 0.25) (keepout (tracks not_allowed) (vias allowed) (pads allowed) (copperpour allowed) (footprints allowed)) (fill (thermal_gap 0.5) (thermal_bridge_width 0.5)) (polygon (pts (xy 0 0) (xy 10 0) (xy 10 10) (xy 0 10))) (polygon (pts (xy 2 2) (xy 4 2) (xy 4 4) (xy 2 4))))";
    let engine = board("rule-area", zone);
    let rows = found(&engine, "zones", "");
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0][6], "96.00 mm\u{b2}", "10 x 10 minus the hole of 2 x 2: {rows:?}");
}
