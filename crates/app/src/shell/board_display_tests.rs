use std::path::Path;

use kelvin_render::pcb::ZoneDisplayMode;

use super::keymap::Action;
use super::{State, View, open};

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
