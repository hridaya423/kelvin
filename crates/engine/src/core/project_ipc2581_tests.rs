use serde_json::json;

use super::pcb_tests::{board_with_project, call, footprint};

#[test]
fn the_ipc2581_bom_columns_are_kept_in_the_project_file_and_left_out_ones_are_stored_empty() {
    let mut engine = board_with_project("ipc2581-bom-columns", &footprint(""));
    engine.apply_batch(&[call("project.set_ipc2581_bom", json!({ "mpn": "MPN", "mfg": "Manufacturer", "distpn": "LCSC", "dist": "LCSC", "bom_rev": "A" }))]).unwrap();
    let file = &engine.project.as_ref().unwrap().file;
    let text = |path: &str| file.get(path).and_then(|value| value.as_str()).map(str::to_owned);
    assert_eq!(text("board.ipc2581.mpn").as_deref(), Some("MPN"));
    assert_eq!(text("board.ipc2581.dist").as_deref(), Some("LCSC"));
    assert_eq!(text("board.ipc2581.bom_rev").as_deref(), Some("A"));
    assert_eq!(text("board.ipc2581.internal_id").as_deref(), Some(""));
}
