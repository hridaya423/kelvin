use kelvin_engine::pcb::track::BoardTrack;

use super::keymap::Action;
use super::net_highlight_tests::opened;
use super::{State, tools};

fn active_alpha(s: &State) -> f64 {
    s.pcb.as_ref().unwrap().layer_color(i32::from(s.doc.active_layer.0)).a
}

#[test]
fn the_opacity_commands_step_the_active_layer_by_a_twentieth_inside_the_limits_of_kicad_and_the_layer_list_shows_the_value() {
    let Some(mut s) = opened() else { return crate::test_skip::skipped() };
    let layer = s.doc.active_layer;
    let start = active_alpha(&s);
    s.run(Action::OpacityDown);
    assert!((active_alpha(&s) - (start - 0.05)).abs() < 1e-9, "Decrease Layer Opacity takes 0.05 off");
    let row = s.doc.layers.iter().find(|row| row.id == layer).unwrap();
    assert_eq!(row.opacity, (active_alpha(&s) * 100.0).round() as u8, "the layer list reads the new value");
    s.run(Action::OpacityUp);
    assert!((active_alpha(&s) - start).abs() < 1e-9, "Increase Layer Opacity puts it back");
    for _ in 0..40 {
        s.run(Action::OpacityDown);
    }
    assert!((0.2 - 1e-9..0.25).contains(&active_alpha(&s)), "the layer stops at 0.2: {}", active_alpha(&s));
    for _ in 0..40 {
        s.run(Action::OpacityUp);
    }
    assert!((0.95..=1.0 + 1e-9).contains(&active_alpha(&s)), "and at 1.0: {}", active_alpha(&s));
}

#[test]
fn highlight_net_takes_the_net_under_the_pointer_toggles_it_off_on_a_second_use_and_clears_it_over_empty_board() {
    let Some(mut s) = opened() else { return crate::test_skip::skipped() };
    let (middle, net) = {
        let (_, board) = s.engine.as_ref().unwrap().design().board.as_ref().unwrap();
        let track = board
            .tracks
            .iter()
            .filter_map(|item| match item {
                BoardTrack::Track(track) if track.net > 0 && track.mid.is_none() => Some(track),
                _ => None,
            })
            .max_by_key(|track| i64::from(track.start.x - track.end.x).abs() + i64::from(track.start.y - track.end.y).abs())
            .expect("the board has a straight track on a net");
        (kelvin_engine::geom::V2::new((track.start.x + track.end.x) / 2, (track.start.y + track.end.y) / 2), track.net)
    };
    s.ui.pointer = Some(tools::screen(&s, middle));
    s.run(Action::HighlightNet);
    assert_eq!(s.net, Some(net), "the net of the track under the pointer is highlighted");
    s.run(Action::HighlightNet);
    assert_eq!(s.net, None, "the same net again turns the highlight off");
    s.run(Action::HighlightNet);
    assert_eq!(s.net, Some(net));
    s.ui.pointer = Some([-500.0, -500.0]);
    s.run(Action::HighlightNet);
    assert_eq!(s.net, None, "a point off the board has no net: the highlight is cleared");
}

#[test]
fn every_command_that_changes_the_active_layer_gives_the_new_layer_to_the_view_as_kicads_layer_changed_event_does() {
    let Some(mut s) = opened() else { return crate::test_skip::skipped() };
    let scene_layer = |s: &State| s.pcb.as_ref().unwrap().high_contrast_layer();
    assert_eq!(scene_layer(&s), i32::from(s.doc.active_layer.0));
    for action in [Action::LayerBottom, Action::LayerTop, Action::LayerNext, Action::LayerPrev, Action::LayerToggle, Action::LayerToggle] {
        s.run(action);
        assert_eq!(scene_layer(&s), i32::from(s.doc.active_layer.0), "the view follows the active layer after the command");
    }
    s.run(Action::LayerBottom);
    assert_eq!(s.doc.active_layer, super::LayerId::B_CU);
    assert_eq!(scene_layer(&s), i32::from(super::LayerId::B_CU.0));
}

#[test]
fn showing_one_item_replaces_the_selection_with_it_and_an_empty_set_clears_the_selection_as_highlight_item_does() {
    let Some(mut s) = opened() else { return crate::test_skip::skipped() };
    let pads: Vec<_> = {
        let (_, board) = s.engine.as_ref().unwrap().design().board.as_ref().unwrap();
        board.footprints.iter().flat_map(|footprint| footprint.pads.iter()).take(2).map(|pad| pad.uuid).collect()
    };
    let [first, second] = pads[..] else { panic!("the board has two pads") };
    s.set_selection(std::iter::once(first).collect());
    assert_eq!(s.selected, std::iter::once(first).collect());
    s.set_selection(std::iter::once(second).collect());
    assert_eq!(s.selected, std::iter::once(second).collect(), "the new item replaces the old one");
    assert_eq!(s.shown_selection(), vec![second], "the view shows the new item");
    s.set_selection(std::collections::HashSet::new());
    assert!(s.selected.is_empty() && s.shown_selection().is_empty(), "no item: the selection is cleared");
}

#[test]
fn a_layer_change_during_a_drawing_tool_shows_the_hidden_layer_and_outside_one_leaves_it_hidden() {
    let Some(mut s) = opened() else { return crate::test_skip::skipped() };
    let visible = |s: &State, layer: super::LayerId| s.doc.layers.iter().find(|row| row.id == layer).unwrap().visible;
    s.doc.layers.iter_mut().find(|row| row.id == super::LayerId::B_CU).unwrap().visible = false;
    s.run(Action::LayerBottom);
    assert!(!visible(&s, super::LayerId::B_CU), "without a drawing tool the layer stays hidden");
    s.run(Action::LayerTop);
    s.ui.pointer = Some([400.0, 300.0]);
    s.run(Action::DrawLine);
    assert!(matches!(s.tools.active, Some(tools::Active::Draw(_))), "the line tool runs");
    s.run(Action::LayerBottom);
    assert!(visible(&s, super::LayerId::B_CU), "the tool shows the layer that became active, as DrawSegment does");
}
