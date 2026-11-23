// Port of KiCad 10.0.8 eeschema/dialogs/panel_sch_data_sources.cpp (the list of the installed data sources, its status line and Manage Data Sources...).

use rune::{El, col, row, spacer, text};

use super::Preferences;
use crate::pcm_dialog::{Category, Setup, installed_data_source_labels};
use crate::shell::State;
use crate::shell::palette::form::chip;
use crate::theme::{Colors, radius, space, text as ty};

pub const NONE_INSTALLED: &str = "No data sources are currently installed.";
pub const LISTED: &str = "Installed data sources are listed above.";

impl Preferences {
    pub fn data_sources(&self) -> Vec<String> {
        self.data_sources.borrow_mut().get_or_insert_with(|| Setup::from_environment().map(|setup| installed_data_source_labels(&setup)).unwrap_or_default()).clone()
    }
}

impl State {
    pub fn preferences_manage_data_sources(&mut self) {
        self.open_pcm();
        if self.pcm.is_some() {
            self.pcm_category(Category::DataSources);
        }
    }
}

pub fn status(labels: &[String]) -> &'static str {
    if labels.is_empty() { NONE_INSTALLED } else { LISTED }
}

pub fn view(p: &Preferences, c: &Colors) -> El {
    let labels = p.data_sources();
    let note = text(status(&labels)).font(ty::LABEL).color(c.ink_muted).wrap();
    let list = col().key("preferences-data-sources").gap(2.0).px(8.0).py(8.0).radius(radius::ROW).fill(c.well).min_h(160.0).role("list").label("Installed data sources").children(labels.into_iter().map(|label| text(label).font(ty::LABEL).color(c.ink).truncate()));
    let manage = chip("preferences-manage-data-sources".to_owned(), "Manage Data Sources...".to_owned(), false, c).on_press(|s: &mut State| s.preferences_manage_data_sources());
    col().gap(8.0).px(space::ROW_PAD).py(4.0).child(list).child(note).child(row().child(spacer()).child(manage))
}
