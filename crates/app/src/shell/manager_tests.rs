use std::path::Path;

use super::keymap::{Action, Area};
use super::{State, View, open};
use crate::project_manager::Files;

const PIC: &str = "D:/kelvin/ref/kicad/demos/pic_programmer/pic_programmer.kicad_pro";

#[test]
fn the_editor_actions_need_a_project_and_close_project_returns_to_the_start_screen() {
    let mut s = State::blank();
    s.manager.shown = true;
    assert_eq!(s.area(), Area::Manager);
    s.run(Action::EditPcb);
    assert!(s.manager.shown);
    assert_eq!(s.ui.toasts.last().map(|t| t.detail.as_str()), Some("Create (or open) a project to edit a pcb."));
    let path = Path::new(PIC);
    if !path.is_file() {
        return;
    }
    s.install(open::open(path, s.look(), None).unwrap());
    s.manager.files = Some(Files::load(path));
    s.manager.shown = true;
    s.run(Action::EditSchematic);
    assert!(!s.manager.shown && s.ui.view == View::Schematic);
    assert_eq!(s.area(), Area::Schematic);
    s.manager.shown = true;
    s.run(Action::EditPcb);
    assert!(!s.manager.shown && s.ui.view == View::Board);
    s.run(Action::CloseProject);
    assert!(s.engine.is_none() && s.manager.files.is_none() && s.manager.shown);
    assert_eq!(s.area(), Area::Manager);
}
