
use super::keymap::Action;
use super::net_highlight_tests::opened;
use super::{State, tools};




#[test]
fn every_command_that_changes_the_active_layer_gives_the_new_layer_to_the_view_as_kicads_layer_changed_event_does() {
    let mut s = opened();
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
fn a_layer_change_during_a_drawing_tool_shows_the_hidden_layer_and_outside_one_leaves_it_hidden() {
    let mut s = opened();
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
