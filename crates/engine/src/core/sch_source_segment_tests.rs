use serde_json::json;

use crate::sch::items::LineLayer;
use crate::sch::screen::SchItem;

use super::{Call, Engine};

const ROOT: &str = "dddddddd-0000-4000-8000-0000000000ff";
const FIRST: &str = "dddddddd-0000-4000-8000-000000000001";
const SECOND: &str = "dddddddd-0000-4000-8000-000000000002";

fn engine() -> Engine {
    let dir = std::env::temp_dir().join(format!("kelvin-sch-source-segment-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("t.kicad_sch");
    std::fs::write(
        &file,
        format!(
            "(kicad_sch (version 20260306) (generator \"eeschema\") (generator_version \"10.0\") (uuid \"{ROOT}\") (paper \"A4\") (lib_symbols) \
             (wire (pts (xy 20 20) (xy 30 20)) (stroke (width 0.25) (type default)) (uuid \"{FIRST}\")) \
             (wire (pts (xy 20 20) (xy 20 30)) (stroke (width 0.5) (type dash)) (uuid \"{SECOND}\")) (embedded_fonts no))\n"
        ),
    )
    .unwrap();
    Engine::open(&file).unwrap()
}

fn new_wire_width(engine: &mut Engine, extra: serde_json::Value) -> i32 {
    let document = engine.design().documents()[0];
    let mut args = json!({ "document": "t.kicad_sch", "points": [[20_000_000, 20_000_000], [10_000_000, 20_000_000]] });
    if let serde_json::Value::Object(map) = extra {
        args.as_object_mut().unwrap().extend(map);
    }
    let before = engine.design().screen(document).items.len();
    engine.apply_batch(&[Call { command: "wire.add".to_string(), args }]).unwrap();
    let design = engine.design();
    let screen = design.screen(document);
    assert!(screen.items.len() > before);
    screen
        .items
        .iter()
        .find_map(|item| match item {
            SchItem::Line(line) if line.layer == LineLayer::Wire && line.uuid.to_string() != FIRST && line.uuid.to_string() != SECOND && line.end.x < line.start.x => Some(line.stroke.width),
            _ => None,
        })
        .expect("the new wire")
}

#[test]
fn a_new_wire_takes_the_stroke_of_the_source_segment_and_else_of_the_first_line_at_its_start() {
    let mut engine = engine();
    let first = new_wire_width(&mut engine, json!({}));
    engine.undo().unwrap();
    let from_second = new_wire_width(&mut engine, json!({ "source": SECOND }));
    assert_ne!(first, from_second);
}
