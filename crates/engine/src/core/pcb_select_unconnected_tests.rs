use serde_json::json;

use super::pcb_tests::board;

fn part(number: u8, position: (i32, i32), pads: &[(&str, i32, &str)]) -> String {
    let pads: String = pads
        .iter()
        .enumerate()
        .map(|(n, (name, dy, net))| format!("(pad \"{name}\" smd rect (at 0 {dy}) (size 1 1) (layers \"F.Cu\") (net \"{net}\") (uuid \"dddddddd-0000-4000-8000-0000000{number:02}1{n:02}\"))"))
        .collect();
    format!(
        "(footprint \"R\" (layer \"F.Cu\") (uuid \"dddddddd-0000-4000-8000-0000000{number:02}000\") (at {} {}) \
         (property \"Reference\" \"R{number}\" (at 0 -2 0) (layer \"F.Fab\") (uuid \"dddddddd-0000-4000-8000-0000000{number:02}900\") (effects (font (size 1 1) (thickness 0.15)))) \
         (property \"Value\" \"1k\" (at 0 2 0) (layer \"F.Fab\") (uuid \"dddddddd-0000-4000-8000-0000000{number:02}901\") (effects (font (size 1 1) (thickness 0.15)))) {pads})",
        position.0, position.1
    )
}

fn id(number: u8) -> String {
    format!("dddddddd-0000-4000-8000-0000000{number:02}000")
}

fn parts() -> super::Engine {
    let text = [
        part(1, (10, 10), &[("1", 0, "N1"), ("2", 10, "N2")]),
        part(2, (20, 10), &[("1", 0, "N1"), ("2", 10, "N2")]),
        part(3, (60, 10), &[("1", 0, "N1")]),
    ]
    .join("\n");
    board("unconnected", &text)
}

fn found(engine: &super::Engine, query: &str, selected: &[String]) -> Vec<String> {
    let reply = engine.query(query, &json!({ "ids": selected })).unwrap();
    reply["items"].as_array().unwrap().iter().map(|item| item.as_str().unwrap().to_string()).collect()
}

#[test]
fn select_unconnected_returns_the_footprints_at_the_ends_of_the_ratsnest_lines_of_the_selected_pads() {
    let engine = parts();
    assert_eq!(found(&engine, "board.select_unconnected", &[id(1)]), [id(2)], "the lines of the first part end on the second");
    assert_eq!(found(&engine, "board.select_unconnected", &[id(3)]), [id(2)]);
    let mut both = found(&engine, "board.select_unconnected", &[id(2)]);
    both.sort();
    assert_eq!(both, [id(1), id(3)]);
    assert!(found(&engine, "board.select_unconnected", &["dddddddd-0000-4000-8000-000000000001".to_string()]).is_empty(), "an item that is no footprint or pad selects nothing");
}

#[test]
fn grab_unconnected_returns_the_nearest_footprint_of_each_pad_once() {
    let engine = parts();
    assert_eq!(found(&engine, "board.grab_unconnected", &[id(2)]), [id(1)], "the nearest part of each pad of the second part is the first");
    assert_eq!(found(&engine, "board.grab_unconnected", &[id(3)]), [id(2)]);
    assert_eq!(found(&engine, "board.grab_unconnected", &[id(1)]), [id(2)]);
}
