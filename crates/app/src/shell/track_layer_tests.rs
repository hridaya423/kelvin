use std::path::Path;

use kelvin_engine::kiid::Kiid;
use kelvin_engine::pcb::track::BoardTrack;

use super::keymap::Action;
use super::{LayerId, State, View, open};

const PIC: &str = "D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro";

fn track_layer(s: &State, id: Kiid) -> i32 {
    s.engine.as_ref().unwrap().design().pcb().tracks.iter().find_map(|t| match t {
        BoardTrack::Track(t) if t.uuid == id => Some(t.layer.0),
        _ => None,
    }).unwrap()
}

#[test]
fn switch_track_to_next_and_previous_layer_moves_the_selected_tracks_to_the_new_active_layer() {
    let path = Path::new(PIC);
    if !path.is_file() {
        return crate::test_skip::skipped();
    }
    let mut s = State::blank();
    s.install(open::open(path, s.look(), None).unwrap());
    s.ui.view = View::Board;
    let (id, layer) = s.engine.as_ref().unwrap().design().pcb().tracks.iter().find_map(|t| match t {
        BoardTrack::Track(t) if t.layer.0 == 0 => Some((t.uuid, t.layer.0)),
        _ => None,
    }).expect("the board has a track on the front copper layer");
    s.doc.active_layer = LayerId::F_CU;
    s.set_selection([id].into_iter().collect());
    s.run(Action::TrackLayerNext);
    assert_ne!(s.doc.active_layer, LayerId::F_CU, "the active layer steps on");
    assert_ne!(track_layer(&s, id), layer, "the selected track follows it");
    s.run(Action::TrackLayerPrev);
    assert_eq!(s.doc.active_layer, LayerId::F_CU);
    assert_eq!(track_layer(&s, id), layer, "and back");
    s.set_selection(Default::default());
    s.run(Action::TrackLayerNext);
    assert_ne!(s.doc.active_layer, LayerId::F_CU, "with nothing selected only the active layer changes");
    assert_eq!(track_layer(&s, id), layer);
}
