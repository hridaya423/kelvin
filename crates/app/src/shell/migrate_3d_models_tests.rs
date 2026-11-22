use std::path::Path;

use super::keymap::Action;
use super::{State, View, open};

const PIC: &str = "D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro";

#[test]
fn the_migrate_entry_runs_the_command_and_says_what_it_did() {
    let path = Path::new(PIC);
    if !path.is_file() {
        return;
    }
    let mut s = State::blank();
    s.install(open::open(path, s.look(), None).unwrap());
    s.set_view(View::Board);
    let before = s.ui.toasts.len();
    s.run(Action::Migrate3DModels);
    let toast = s.ui.toasts.iter().skip(before).find(|toast| toast.title.starts_with("Migrate 3D")).expect("the action answers with a toast");
    assert!(toast.detail.contains("STEP"), "{}", toast.detail);
    assert!(s.last_output["names"].as_u64().is_some(), "the command ran: {:?}", s.last_output);
}
