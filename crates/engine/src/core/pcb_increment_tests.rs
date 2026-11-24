use serde_json::json;

use crate::pcb::item::Drawing;

use super::pcb_tests::{board, call, footprint, line_id};

fn text(id: u32, body: &str) -> String {
    format!("(gr_text \"{body}\" (at 1 1) (layer \"F.SilkS\") (uuid \"{}\") (effects (font (size 1 1) (thickness 0.15))))", line_id(id))
}

fn texts(engine: &super::Engine) -> Vec<String> {
    engine.design().pcb().drawings.iter().filter_map(|drawing| if let Drawing::Text(text) = drawing { Some(text.base.text.clone()) } else { None }).collect()
}

#[test]
fn increment_steps_the_primary_and_the_secondary_part_of_board_texts_and_leaves_other_items_alone() {
    let mut engine = board("increment", &format!("{}{}{}{}", footprint(""), text(1, "A9"), text(2, "R12-3"), text(3, "--")));
    let reference = "cccccccc-0000-4000-8000-000000000004";
    engine.apply_batch(&[call("board_text.increment", json!({ "ids": [line_id(1), line_id(2), line_id(3), reference] }))]).unwrap();
    assert_eq!(texts(&engine), ["A10", "R12-4", "--"], "the primary part steps, a text without a part stays");
    assert_eq!(engine.design().pcb().footprints[0].fields[0].text.base.text, "R1", "a field is not a text of the tool");
    engine.apply_batch(&[call("board_text.increment", json!({ "ids": [line_id(2)], "delta": -1, "part": "secondary" }))]).unwrap();
    assert_eq!(texts(&engine)[1], "R11-4", "the secondary part steps down");
    engine.undo().unwrap();
    assert_eq!(texts(&engine)[1], "R12-4", "the undo entry restores the text");
    engine.apply_batch(&[call("board_text.increment", json!({ "ids": [line_id(1)], "delta": -20 }))]).unwrap();
    assert_eq!(texts(&engine)[0], "A10", "a part that would go below 0 keeps its text");
}
