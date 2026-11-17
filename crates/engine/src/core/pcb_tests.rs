use serde_json::{Value, json};

use crate::pcb::item::PCB_PAD_T;

use super::*;

const FOOTPRINT: &str = "cccccccc-0000-4000-8000-000000000001";
const PAD: &str = "cccccccc-0000-4000-8000-000000000002";

fn call(command: &str, args: Value) -> Call {
    Call { command: command.to_string(), args }
}

fn footprint(pads: &str) -> String {
    format!(
        "(footprint \"R\" (layer \"F.Cu\") (uuid \"{FOOTPRINT}\") (at 10 10) \
         (property \"Reference\" \"R1\" (at 0 -2 0) (layer \"F.Fab\") (uuid \"cccccccc-0000-4000-8000-000000000004\") (effects (font (size 1 1) (thickness 0.15)))) \
         (property \"Value\" \"10k\" (at 0 2 0) (layer \"F.Fab\") (uuid \"cccccccc-0000-4000-8000-000000000005\") (effects (font (size 1 1) (thickness 0.15)))) {pads})"
    )
}

/// An engine on an empty board file in a fresh directory, with `text` added as one undo entry.
fn board(name: &str, text: &str) -> Engine {
    let dir = std::env::temp_dir().join(format!("kelvin-pcb-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("b.kicad_pcb");
    std::fs::write(&file, crate::pcb::write_board(&crate::pcb::board::Board::default())).unwrap();
    let mut engine = Engine::open(&file).unwrap();
    engine.apply_batch(&[call("item.add", json!({ "document": "b.kicad_pcb", "text": text }))]).unwrap();
    engine
}

fn net_pads(engine: &Engine, net: &str) -> usize {
    let design = engine.design();
    let code = design.pcb().find_net_by_name(net).unwrap();
    design.connectivity().unwrap().net_items(design.pcb(), code, &[PCB_PAD_T]).len()
}

#[test]
fn removed_footprint_child_leaves_connectivity() {
    let pad = format!("(pad \"1\" smd rect (at -1 0) (size 1 1) (layers \"F.Cu\") (net \"N1\") (uuid \"{PAD}\"))");
    let mut engine = board("child", &footprint(&pad));
    assert_eq!(net_pads(&engine, "N1"), 1);
    engine.apply_batch(&[call("item.replace", json!({ "id": FOOTPRINT, "text": footprint("") }))]).unwrap();
    assert_eq!(net_pads(&engine, "N1"), 0);
    engine.undo().unwrap();
    assert_eq!(net_pads(&engine, "N1"), 1);
}
