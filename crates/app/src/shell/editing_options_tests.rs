use std::path::Path;

use kelvin_engine::core::find_command;
use kelvin_engine::geom::V2;
use rune::Mods;

use super::palette::form::Form;
use super::tools::{Modifiers, editor};
use super::{State, open};

const PIC: &str = "D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro";

fn board() -> Option<State> {
    let path = Path::new(PIC);
    if !path.is_file() {
        return None;
    }
    let mut s = State::blank();
    s.install(open::open(path, s.look(), None).unwrap());
    Some(s)
}

fn anchor_count(s: &State) -> usize {
    let big = V2::new(1_000_000_000, 1_000_000_000);
    editor(s).anchors(s, V2::new(-big.x, -big.y), big, &|_| true).len()
}

#[test]
fn the_rotate_and_flip_forms_start_from_the_editing_options() {
    let Some(mut s) = board() else { return };
    let args = |s: &State, name: &str| Form::new(s, find_command(name).unwrap()).call().args;
    assert_eq!(args(&s, "board_item.rotate")["angle"].as_f64(), Some(90.0), "the stock angle is 90 degrees");
    assert_eq!(args(&s, "board_item.flip")["direction"], "top_bottom");
    s.ui.pcbnew.editing_rotation_angle = 450;
    s.ui.pcbnew.editing_flip_left_right = true;
    assert_eq!(args(&s, "board_item.rotate")["angle"].as_f64(), Some(45.0), "the editing option sets the angle");
    assert_eq!(args(&s, "board_item.flip")["direction"], "left_right", "the editing option sets the flip axis");
}

#[test]
fn ctrl_click_highlights_the_net_only_when_the_option_is_on() {
    let ctrl = Mods { cmd: true, ..Mods::default() };
    let off = Modifiers::of(ctrl, false);
    assert!(off.exclusive_or && !off.highlight_net, "without the option ctrl toggles the selection");
    let on = Modifiers::of(ctrl, true);
    assert!(on.highlight_net && !on.exclusive_or, "with the option ctrl highlights the net");
    let shift = Modifiers::of(Mods { shift: true, ..Mods::default() }, true);
    assert!(shift.additive && !shift.highlight_net);
}

#[test]
fn pads_and_tracks_are_snap_points_only_when_their_magnetic_setting_is_always() {
    let Some(mut s) = board() else { return };
    let stock = anchor_count(&s);
    s.ui.pcbnew.editing_magnetic_pads = 2;
    let pads = anchor_count(&s);
    assert!(pads > stock, "pad centers join the snap points: {stock} then {pads}");
    s.ui.pcbnew.editing_magnetic_tracks = 2;
    assert!(anchor_count(&s) > pads, "track ends and via centers join them");
    s.ui.pcbnew.editing_magnetic_pads = 1;
    s.ui.pcbnew.editing_magnetic_tracks = 1;
    assert_eq!(anchor_count(&s), stock, "the stock settings give the stock anchors back");
}

#[test]
fn escape_clears_the_net_highlight_only_when_the_editor_option_is_on() {
    for view in [super::View::Board, super::View::Schematic] {
        for on in [true, false] {
            let mut s = State::blank();
            s.ui.view = view;
            match view {
                super::View::Schematic => s.ui.eeschema.input_esc_clears_net_highlight = on,
                _ => s.ui.pcbnew.editing_esc_clears_net_highlight = on,
            }
            s.net = Some(7);
            super::tools::cancel(&mut s);
            assert_eq!(s.net, if on { None } else { Some(7) }, "{view:?} with the option {on}: the first Escape that finds nothing else to cancel");
        }
    }
}
