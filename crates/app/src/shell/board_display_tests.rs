use std::path::Path;

use kelvin_engine::core::Call;
use kelvin_engine::geom::V2;

use super::keymap::Action;
use super::{BOARD, State, View, open};

use crate::test_ref::pic_project as pic_path;

use crate::test_ref::pic_board as board;

fn primitives(s: &State) -> usize {
    s.canvases[BOARD].scene.primitive_count()
}

fn readout_xy(s: &mut State) -> (f64, f64) {
    s.update_readouts();
    let text = s.cursor.get();
    let number = |key: &str| text.split(key).nth(1).and_then(|rest| rest.split_whitespace().next()).and_then(|word| word.parse::<f64>().ok()).expect("the readout names the axis");
    (number("X "), number("Y "))
}

#[test]
fn the_cursor_readout_follows_the_display_origin_and_the_axis_directions_of_the_preferences() {
    let mut s = board();
    s.canvases[BOARD].set_viewport([1200.0, 800.0]);
    s.ui.pointer = Some([900.0, 300.0]);
    s.run(Action::MetricUnits);
    let (page_x, page_y) = readout_xy(&mut s);

    let origin = kelvin_engine::geom::V2::new(40_000_000, 25_000_000);
    s.engine_call(kelvin_engine::core::Call { command: "board.set_origin".into(), args: serde_json::json!({ "type": "grid", "point": [origin.x, origin.y] }) });
    s.ui.pcbnew.pcb_display_origin_mode = 2;
    let (grid_x, grid_y) = readout_xy(&mut s);
    assert!((grid_x - (page_x - 40.0)).abs() < 0.01 && (grid_y - (page_y - 25.0)).abs() < 0.01, "the grid origin is the zero of the readout: {grid_x} {grid_y} from {page_x} {page_y}");

    s.ui.pcbnew.pcb_display_origin_invert_x_axis = true;
    s.ui.pcbnew.pcb_display_origin_invert_y_axis = true;
    let (inverted_x, inverted_y) = readout_xy(&mut s);
    assert!((inverted_x + grid_x).abs() < 0.01 && (inverted_y + grid_y).abs() < 0.01, "an inverted axis flips the sign: {inverted_x} {inverted_y}");

    s.ui.pcbnew.pcb_display_origin_mode = 0;
    s.ui.pcbnew.pcb_display_origin_invert_x_axis = false;
    s.ui.pcbnew.pcb_display_origin_invert_y_axis = false;
    assert_eq!(readout_xy(&mut s), (page_x, page_y), "the page origin and the default axes give the first readout");
}

fn board_with_sheet(directory: &Path, sheet: &str) -> State {
    std::fs::create_dir_all(directory).unwrap();
    let source = Path::new(pic_path()).parent().unwrap();
    std::fs::copy(source.join("pic_programmer.kicad_pcb"), directory.join("pic_programmer.kicad_pcb")).unwrap();
    std::fs::write(directory.join("own.kicad_wks"), sheet).unwrap();
    let mut project: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(pic_path()).unwrap()).unwrap();
    project["pcbnew"]["page_layout_descr_file"] = serde_json::json!("own.kicad_wks");
    std::fs::write(directory.join("pic_programmer.kicad_pro"), project.to_string()).unwrap();
    let mut s = State::blank();
    s.install(open::open(&directory.join("pic_programmer.kicad_pro"), s.look(), None).unwrap());
    s.set_view(View::Board);
    s
}

#[test]
fn the_board_draws_the_drawing_sheet_that_the_project_names_with_the_file_name_variable() {
    let default = board();
    let root = std::env::temp_dir().join("board-own-sheet");
    let sheet = |text: &str| format!("(kicad_wks (version 20240618) (generator \"pl_editor\")\n(tbtext \"{text}\" (name \"\") (pos 20 20 rbcorner)))\n");
    let variable = primitives(&board_with_sheet(&root.join("variable"), &sheet("${FILENAME}")));
    let literal = primitives(&board_with_sheet(&root.join("literal"), &sheet("pic_programmer.kicad_pcb")));
    assert_eq!(variable, literal, "${{FILENAME}} is the file name of the board");
    assert!(variable + 100 < primitives(&default), "the sheet of the project replaces the default sheet: {variable} against {}", primitives(&default));
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn the_ratsnest_thickness_of_the_preferences_is_the_line_width_in_pixels_at_every_zoom() {
    let mut s = board();
    s.ui.pcbnew.pcb_display_ratsnest_thickness = 4.0;
    s.apply_board_display();
    let pcb = s.pcb.as_mut().unwrap();
    let narrow = pcb.ratsnest_width();
    assert!(narrow > 0);
    let scene = &mut s.canvases[BOARD].scene;
    let zoom = pcb.builder_zoom();
    pcb.set_zoom(scene, zoom * 2.0);
    assert!((pcb.ratsnest_width() * 2 - narrow).abs() <= 1, "twice the zoom halves the width in board units: {} against {narrow}", pcb.ratsnest_width());
    s.ui.pcbnew.pcb_display_ratsnest_thickness = 8.0;
    s.apply_board_display();
    assert!((s.pcb.as_ref().unwrap().ratsnest_width() - narrow).abs() <= 1, "twice the thickness at twice the zoom is the first width again");
}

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
fn the_properties_panel_shows_a_position_from_the_display_origin() {
    use super::model::PropValue;
    let mut s = board();
    super::inspector::scene(&mut s, "via", false);
    let shown = |s: &mut State, name: &str| match s.inspected(name).map(|property| property.value.clone()) {
        Some(PropValue::Distance { iu, .. }) => iu,
        other => panic!("{name}: {other:?}"),
    };
    let (page_x, page_y) = (shown(&mut s, "Position X"), shown(&mut s, "Position Y"));

    s.engine_call(Call { command: "board.set_origin".into(), args: serde_json::json!({ "type": "grid", "point": [40_000_000, 25_000_000] }) });
    s.ui.pcbnew.pcb_display_origin_mode = 2;
    s.ui.pcbnew.pcb_display_origin_invert_x_axis = true;
    super::inspector::scene(&mut s, "via", false);
    assert_eq!((shown(&mut s, "Position X"), shown(&mut s, "Position Y")), (-(page_x - 40_000_000), page_y - 25_000_000));

    assert_eq!(s.doc_kind().origin.map(|origin| (origin.origin, origin.invert_x)), Some((V2::new(40_000_000, 25_000_000), true)), "an entered position uses the same origin");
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
