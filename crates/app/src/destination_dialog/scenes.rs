use kelvin_engine::jobs::jobset::DestinationType;

use crate::shell::State;

pub fn folder(s: &mut State) {
    crate::project_manager::scene(s, "jobset");
    s.destination_edit(0);
}

pub fn archive(s: &mut State) {
    crate::project_manager::scene(s, "jobset");
    s.destination_new(DestinationType::Archive);
    s.destination_dialog.as_mut().expect("open").path.replace_text("");
    s.destination_ok();
}
