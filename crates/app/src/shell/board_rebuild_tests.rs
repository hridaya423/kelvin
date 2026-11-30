use std::path::Path;
use std::sync::Arc;

use kelvin_engine::core::Call;
use serde_json::json;

use super::{BOARD, State, View, open};

const PIC: &str = "D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro";

fn board(in_background: bool) -> Option<State> {
    if !Path::new(PIC).is_file() {
        return None;
    }
    let mut s = State::blank();
    s.install(open::open(Path::new(PIC), s.look(), None).unwrap());
    s.set_view(View::Board);
    connect(&mut s);
    if in_background {
        s.waker = Some(Arc::new(|| {}));
        s.first_frame = true;
    }
    Some(s)
}

fn connect(s: &mut State) {
    while s.connecting.is_some() {
        s.take_connected();
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
}

fn settled(s: &mut State) -> Vec<u64> {
    s.finish_board_rebuild();
    connect(s);
    s.canvases[BOARD].scene.digest_drawn()
}

#[test]
fn a_board_rebuilt_on_a_thread_after_an_edit_draws_the_scene_of_a_rebuild_on_the_frame() {
    let (Some(mut shown), Some(mut background)) = (board(false), board(true)) else { return };
    let footprint = shown.engine.as_ref().unwrap().design().pcb().footprints.iter().max_by_key(|f| f.pads.len()).unwrap().uuid.to_string();
    let track = shown.engine.as_ref().unwrap().design().pcb().tracks[0].uuid().to_string();
    let edits = [
        Call { command: "item.move".into(), args: json!({ "ids": [footprint], "dx": 1_270_000, "dy": -635_000 }) },
        Call { command: "board_item.rotate".into(), args: json!({ "ids": [footprint] }) },
        Call { command: "item.delete".into(), args: json!({ "ids": [track] }) },
    ];
    for call in edits {
        shown.engine_apply(call.clone()).unwrap();
        background.engine_apply(call.clone()).unwrap();
        assert!(background.rebuilding.is_some(), "{} rebuilds the board on a thread", call.command);
        assert_eq!(background.pcb.is_some(), call.command != "item.delete", "{} updates the changed items of the shown scene", call.command);
        assert_eq!(settled(&mut background), settled(&mut shown), "{} draws the same scene", call.command);
        assert!(background.pcb.as_ref().unwrap().holds_board(background.engine.as_ref().unwrap().design().pcb()));
    }
    for _ in 0..3 {
        shown.history_apply(false).unwrap();
        background.history_apply(false).unwrap();
        assert_eq!(settled(&mut background), settled(&mut shown), "an undo draws the same scene");
    }
}

#[test]
fn a_footprint_value_edited_on_the_board_updates_its_row_of_the_kept_component_list() {
    use super::model::{Document, kept_components};
    let Some(mut s) = board(false) else { return };
    let paths = s.sheet_paths();
    let engine = s.engine.as_mut().unwrap();
    let old = engine.design().board_snapshot().unwrap();
    let kept = Document::from_engine(engine, &paths).components;
    let id = old.footprints[3].uuid.to_string();
    let mut rows = engine.query("board.footprint_field_table", &json!({ "footprint": id })).unwrap()["fields"].as_array().unwrap().clone();
    rows[1]["text"] = json!("4k7 edited");
    engine.apply_batch(&[Call { command: "board.edit_footprint_fields".into(), args: json!({ "footprint": id, "rows": rows }) }]).unwrap();
    let new = engine.design().board_snapshot().unwrap();
    let whole = Document::from_engine(engine, &paths).components;
    assert_ne!(kept, whole, "the edit changes the component list");
    assert_eq!(kept_components(&old, &new, kept), Some(whole));
}
