use super::State;
use super::confirm::{self, Dialog, Icon, Reply};

pub(super) fn save(s: &mut State) {
    let lost = s.engine.as_ref().map(|engine| engine.bus_aliases_lost_without_project()).unwrap_or_default();
    if lost.is_empty() {
        s.save();
        return;
    }
    let count = if lost.len() == 1 { "1 bus alias".to_string() } else { format!("{} bus aliases", lost.len()) };
    let message = format!("This schematic has no project file, and only a project file keeps bus aliases. Saving without one drops {count}: {}.", lost.join(", "));
    let dialog = Dialog::new("Save without a project file?", &message, |s, answer| match answer.reply {
        Reply::Ok => create_project_and_save(s),
        Reply::No => {
            s.save();
        }
        Reply::Yes | Reply::Cancel => {}
    })
    .icon(Icon::Warning)
    .buttons(&[(Reply::Ok, "Create project file"), (Reply::No, "Save without them"), (Reply::Cancel, "Cancel")], Some(Reply::Ok));
    confirm::show(s, dialog);
}

fn create_project_and_save(s: &mut State) {
    let Some(engine) = s.engine.as_mut() else { return };
    match engine.create_schematic_project() {
        Ok(_) => {
            s.save();
        }
        Err(error) => confirm::display_save_error(s, &format!("The project file could not be created: {error}")),
    }
}
