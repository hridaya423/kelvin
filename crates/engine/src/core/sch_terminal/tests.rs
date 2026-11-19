use std::path::PathBuf;

use serde_json::json;

use super::super::Engine;

fn engine() -> Engine {
    let dir = std::env::temp_dir().join(format!("kelvin-sch-terminal-a_wire_ends-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let file: PathBuf = dir.join("t.kicad_sch");
    std::fs::write(
        &file,
        "(kicad_sch (version 20260306) (generator \"eeschema\") (generator_version \"10.0\") \
         (uuid \"cccccccc-0000-4000-8000-0000000000ff\") (paper \"A4\") (lib_symbols) \
         (wire (pts (xy 0 0) (xy 12.7 0)) (stroke (width 0) (type default)) (uuid \"cccccccc-0000-4000-8000-000000000001\")) \
         (bus (pts (xy 0 25.4) (xy 12.7 25.4)) (stroke (width 0) (type default)) (uuid \"cccccccc-0000-4000-8000-000000000002\")) \
         (embedded_fonts no))\n",
    )
    .unwrap();
    Engine::open(&file).unwrap()
}

fn terminal(engine: &Engine, at: [i64; 2], layer: &str) -> bool {
    engine.query("terminal.point", &json!({ "document": "t.kicad_sch", "at": at, "layer": layer })).unwrap()["terminal"].as_bool().unwrap()
}

#[test]
fn a_wire_ends_on_a_wire_and_a_bus_on_a_bus_but_not_across_layers() {
    let engine = engine();
    assert!(terminal(&engine, [6_350_000, 0], "wire"));
    assert!(!terminal(&engine, [6_350_000, 1_270_000], "wire"));
    assert!(terminal(&engine, [6_350_000, 25_400_000], "bus"));
    assert!(!terminal(&engine, [6_350_000, 25_400_000], "wire"));
    assert!(!terminal(&engine, [6_350_000, 0], "bus"));
}
