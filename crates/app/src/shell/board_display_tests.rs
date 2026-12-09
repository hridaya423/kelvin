
use kelvin_engine::core::Call;

use super::keymap::Action;
use super::{State, View};

use crate::test_ref::pic_board as board;







#[test]
fn the_3d_view_rebuilds_after_a_board_change_only_with_refresh_3d_view_automatically() {
    let mut s = board();
    let id = s.engine.as_ref().unwrap().design().pcb().footprints[0].uuid;
    let edit = |s: &mut State| s.engine_call(kelvin_engine::core::Call { command: "item.move".into(), args: serde_json::json!({ "ids": [id.to_string()], "dx": 1_000_000, "dy": 0 }) });
    s.set_view(View::Board3d);
    s.ui.pcbnew.pcb_display_live_3d_refresh = false;
    edit(&mut s);
    assert!(!s.viewer3d.building(), "with the setting off the 3D view keeps its model until the user reloads it");
    s.ui.pcbnew.pcb_display_live_3d_refresh = true;
    edit(&mut s);
    assert!(s.viewer3d.building(), "with the setting on the 3D view starts to build the changed board");
}


#[test]
fn automatically_refill_zones_fills_the_zones_that_an_edit_made_stale_in_the_step_of_the_edit() {
    use kelvin_engine::core::design::DocId;
    let mut s = board();
    let (file, at) = {
        let design = s.engine.as_ref().unwrap().design();
        (design.file(DocId::Board).file_name().unwrap().to_string_lossy().into_owned(), design.pcb().footprints[0].pos)
    };
    let (x, y) = (at.x / 1_000_000, at.y / 1_000_000);
    let zone = format!(
        "(zone (net \"\") (layer \"F.Cu\") (uuid \"eeeeeeee-0000-4000-8000-0000000000a1\") (hatch edge 0.5)          (connect_pads (clearance 0.5)) (min_thickness 0.25) (fill (thermal_gap 0.5) (thermal_bridge_width 0.5))          (polygon (pts (xy {} {}) (xy {} {}) (xy {} {}) (xy {} {}))))",
        x - 10, y - 10, x + 10, y - 10, x + 10, y + 10, x - 10, y + 10
    );
    s.engine_call(Call { command: "item.add".into(), args: serde_json::json!({ "document": file, "text": zone }) });
    s.engine_call(Call { command: "zone.fill_dirty".into(), args: serde_json::json!({}) });
    let zone_of = |s: &State| s.engine.as_ref().unwrap().design().pcb().zones.last().unwrap().clone();
    let filled = zone_of(&s);
    assert!(filled.is_filled);
    let track = Call { command: "board.add_track".into(), args: serde_json::json!({ "layer": "F.Cu", "start": [at.x - 5_000_000, at.y], "end": [at.x + 5_000_000, at.y], "width": 250_000 }) };
    s.engine_call(track.clone());
    assert!(!s.engine.as_ref().unwrap().dirty_zones().is_empty(), "a track makes the zone stale and nothing refills it while the setting is off");
    assert_eq!(zone_of(&s), filled);
    s.run(Action::Undo);
    s.engine.as_mut().unwrap().apply_batch(&[Call { command: "zone.fill_dirty".into(), args: serde_json::json!({}) }]).unwrap();
    s.ui.pcbnew.editing_auto_fill_zones = true;
    s.engine_call(track.clone());
    assert!(s.engine.as_ref().unwrap().dirty_zones().is_empty(), "the edit refilled the stale zone");
    assert_ne!(zone_of(&s), filled, "the fill goes around the new track");
    s.run(Action::Undo);
    assert_eq!(zone_of(&s), filled, "one undo takes back the track and its refill together");

    s.ui.pcbnew.editing_auto_fill_zones = false;
    s.engine_call(track);
    assert!(!s.engine.as_ref().unwrap().dirty_zones().is_empty(), "the zone is stale again");
    s.ui.pcbnew.editing_auto_fill_zones = true;
    s.show_footprint_editor();
    s.open_library_footprint("footprints:TO-92".into(), true);
    let text = "(fp_line (start 0 0) (end 2 0) (stroke (width 0.1) (type solid)) (layer \"F.SilkS\") (uuid \"dddddddd-0000-4000-8000-0000000000b1\"))";
    s.engine_call(Call { command: "footprint_item.add".into(), args: serde_json::json!({ "document": "footprints:TO-92", "text": text }) });
    assert!(!s.engine.as_ref().unwrap().dirty_zones().is_empty(), "the footprint editor does not refill the zones of the board, as KiCad's commit of the footprint editor is not a board editor commit");
}
