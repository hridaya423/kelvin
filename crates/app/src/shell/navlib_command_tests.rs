use std::path::Path;

use kelvin_render::model3d::camera::ProjectionType;

use super::keymap::Action;
use super::{State, View, open};
use super::viewer3d::navlib::{NavError, set_active_command};

fn pic_path() -> &'static str {
    crate::test_ref::demo("pic_programmer/pic_programmer.kicad_pro")
}

fn opened() -> State {
    let mut s = State::blank();
    s.install(open::open(Path::new(pic_path()), s.look(), None).unwrap());
    s.run(Action::View3d);
    assert_eq!(s.ui.view, View::Board3d);
    s
}

#[test]
fn a_command_id_of_the_device_runs_the_action_of_that_name_and_an_empty_or_unknown_id_does_nothing() {
    let mut s = opened();
    let before = s.viewer3d.camera.projection_type;
    assert_eq!(set_active_command(&mut s, ""), Ok(()));
    assert_eq!(set_active_command(&mut s, "3DViewer.Control.noSuchAction"), Ok(()));
    assert_eq!(s.viewer3d.camera.projection_type, before);
    assert_eq!(set_active_command(&mut s, "3DViewer.Control.toggleOrtho"), Ok(()));
    let after = s.viewer3d.camera.projection_type;
    assert_ne!(after, before);
    assert!(matches!(after, ProjectionType::Ortho | ProjectionType::Perspective));
}

#[test]
fn a_command_of_the_device_is_refused_while_a_dialog_is_open() {
    let mut s = opened();
    s.open_preferences();
    assert!(super::modal_open(&s));
    let before = s.viewer3d.camera.projection_type;
    assert_eq!(set_active_command(&mut s, "3DViewer.Control.toggleOrtho"), Err(NavError::InvalidOperation));
    assert_eq!(s.viewer3d.camera.projection_type, before);
}
