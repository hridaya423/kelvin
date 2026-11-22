use std::path::Path;

use kelvin_engine::core::Call;
use kelvin_engine::geom::V2;
use kelvin_engine::settings::layer_ids::LAYER_DRAWINGSHEET;
use kelvin_render::pcb::ZoneDisplayMode;

use super::keymap::Action;
use super::{BOARD, State, View, open};

const PIC: &str = "D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro";

fn board() -> Option<State> {
    if !Path::new(PIC).is_file() {
        return None;
    }
    let mut s = State::blank();
    s.install(open::open(Path::new(PIC), s.look(), None).unwrap());
    s.set_view(View::Board);
    Some(s)
}

#[test]
fn the_sketch_actions_flip_the_fill_of_their_items_and_the_menu_shows_them_checked() {
    let Some(mut s) = board() else { return };
    let cases: [(Action, fn(&State) -> bool); 5] = [
        (Action::SketchPads, |s: &State| s.board_display_options().pad_fill),
        (Action::SketchVias, |s: &State| s.board_display_options().via_fill),
        (Action::SketchTracks, |s: &State| s.board_display_options().track_fill),
        (Action::SketchGraphics, |s: &State| s.board_display_options().graphics_fill),
        (Action::SketchText, |s: &State| s.board_display_options().text_fill),
    ];
    for (action, filled) in cases {
        assert!(filled(&s) && s.board_display_checked(action) == Some(false), "{action:?} starts filled");
        s.run(action);
        assert!(!filled(&s) && s.board_display_checked(action) == Some(true), "{action:?} sketches after one press");
        s.run(action);
        assert!(filled(&s) && s.board_display_checked(action) == Some(false), "{action:?} fills again after the second");
    }
    assert!(s.board_display_options().pad_numbers);
    s.run(Action::ShowPadNumbers);
    assert!(!s.board_display_options().pad_numbers);
}

#[test]
fn the_zone_display_actions_pick_the_mode_and_toggle_cycles_filled_and_outline() {
    let Some(mut s) = board() else { return };
    assert_eq!(s.board_display_options().zone_display, ZoneDisplayMode::ShowFilled);
    s.run(Action::ZoneOutline);
    assert_eq!(s.board_display_options().zone_display, ZoneDisplayMode::ShowZoneOutline);
    assert_eq!(s.board_display_checked(Action::ZoneOutline), Some(true));
    assert_eq!(s.board_display_checked(Action::ZoneFilled), Some(false));
    s.run(Action::ZoneToggle);
    assert_eq!(s.board_display_options().zone_display, ZoneDisplayMode::ShowFilled);
    s.run(Action::ZoneToggle);
    assert_eq!(s.board_display_options().zone_display, ZoneDisplayMode::ShowZoneOutline);
    s.run(Action::ZoneTriangulated);
    assert_eq!(s.board_display_options().zone_display, ZoneDisplayMode::ShowTriangulation);
    s.run(Action::ZoneFractured);
    assert_eq!(s.board_display_options().zone_display, ZoneDisplayMode::ShowFractureBorders);
}

#[test]
fn the_footprint_editor_keeps_its_own_pad_text_and_graphic_modes_and_has_no_track_or_via_mode() {
    let Some(mut s) = board() else { return };
    s.set_view(View::Footprint);
    s.run(Action::SketchPads);
    assert!(!s.footprint_display_options().pad_fill);
    assert!(s.board_display_options().pad_fill, "the board keeps its own setting");
    assert_eq!(s.board_display_checked(Action::SketchPads), Some(true));
    s.run(Action::SketchTracks);
    assert!(s.board_display_options().track_fill, "tracks have no mode in the footprint editor");
    s.run(Action::ZoneOutline);
    assert_eq!(s.board_display_options().zone_display, ZoneDisplayMode::ShowFilled, "zones have no mode in the footprint editor");
    s.set_view(View::Board);
    assert_eq!(s.board_display_checked(Action::SketchPads), Some(false));
}

fn page_frame_handles(s: &State) -> usize {
    s.canvases[BOARD].scene.query(V2::new(-1, -1), V2::new(1, 1)).len()
}

#[test]
fn the_board_draws_the_drawing_sheet_and_the_page_limits_only_when_the_settings_ask_for_them() {
    let Some(mut s) = board() else { return };
    assert!(s.ui.pcbnew.pcb_display_show_page_borders);
    assert!(s.appearance.visible(LAYER_DRAWINGSHEET));
    let sheet_and_limits = s.canvases[BOARD].scene.primitive_count();
    assert!(page_frame_handles(&s) >= 2, "the page limits meet at the page corner");

    s.ui.pcbnew.pcb_display_show_page_borders = false;
    s.apply_board_display();
    assert_eq!(page_frame_handles(&s), 0, "the sheet frame lies inside the page limits");
    let sheet_only = s.canvases[BOARD].scene.primitive_count();
    assert_eq!(sheet_and_limits - sheet_only, 4, "the limits are four lines");

    s.engine_call(Call { command: "board.set_title_block".into(), args: serde_json::json!({ "title": "Edited title", "comment1": "A new comment line" }) });
    assert!(s.canvases[BOARD].scene.primitive_count() > sheet_only, "the title block of the board reaches the sheet");

    s.appearance.set_visible(LAYER_DRAWINGSHEET, false);
    s.show_appearance();
    assert!(s.canvases[BOARD].scene.primitive_count() + 20 < sheet_only, "the hidden drawing sheet draws nothing");
}

fn primitives(s: &State) -> usize {
    s.canvases[BOARD].scene.primitive_count()
}

#[test]
fn the_display_options_of_the_preferences_change_what_the_board_scene_draws() {
    let Some(mut s) = board() else { return };
    let base = primitives(&s);
    let mut changes = Vec::new();

    s.ui.pcbnew.pcb_display_pad_numbers = false;
    s.apply_board_display();
    changes.push(("pad numbers", base, primitives(&s)));
    s.ui.pcbnew.pcb_display_pad_numbers = true;

    s.ui.pcbnew.pcb_display_net_names_mode = 0;
    s.apply_board_display();
    changes.push(("net names", base, primitives(&s)));
    s.ui.pcbnew.pcb_display_net_names_mode = 3;

    s.ui.pcbnew.pcb_display_pad_clearance = false;
    s.apply_board_display();
    changes.push(("pad clearance", base, primitives(&s)));
    s.ui.pcbnew.pcb_display_pad_clearance = true;

    s.ui.pcbnew.pcb_display_track_clearance_mode = 4;
    s.apply_board_display();
    changes.push(("track clearance", base, primitives(&s)));
    s.ui.pcbnew.pcb_display_track_clearance_mode = 0;

    s.apply_board_display();
    assert_eq!(primitives(&s), base, "the settings back at their values give the first scene");
    for (name, before, after) in changes {
        assert_ne!(before, after, "{name} changes the scene");
    }
}

#[test]
fn ok_in_the_preferences_applies_the_pcb_display_options_to_the_open_board() {
    let Some(mut s) = board() else { return };
    let base = primitives(&s);
    s.open_preferences();
    s.preferences_page(8);
    s.preferences_toggle(8, 2);
    s.preferences_ok();
    assert!(s.preferences.is_none());
    assert!(!s.ui.pcbnew.pcb_display_pad_numbers);
    assert!(primitives(&s) < base, "the pad numbers leave the board when the page switches them off");
}
