// Port of KiCad 10.0.8 kicad/pcm/dialogs/dialog_manage_repositories.cpp (OnAdd, addRepository, OnAddDefault, remove, move up and down, OnSaveClicked) and pcm/dialogs/dialog_pcm.cpp (OnManageRepositoriesClicked).

use kelvin_engine::project::history::ManagerSettings;
use rune::TextEdit;
use serde_json::json;

use super::{Pcm, panel, work};
use crate::shell::State;

pub const DEFAULT_REPOSITORY_URL: &str = "https://repository.kicad.org/repository.json";

pub struct Manage {
    pub rows: Vec<(String, String)>,
    pub selected: Option<usize>,
    pub url: TextEdit,
    pub error: Option<String>,
    pub busy: bool,
}

fn manage(s: &mut State) -> &mut Manage {
    panel(s).manage.as_mut().expect("the repositories dialog is open")
}

pub fn fetched(pcm: &mut Pcm, url: &str, result: Result<String, String>) {
    let Some(manage) = pcm.manage.as_mut() else { return };
    manage.busy = false;
    match result {
        Ok(repository_name) => {
            let mut name = repository_name.clone();
            let mut increment = 1;
            while manage.rows.iter().any(|(existing, _)| *existing == name) {
                name = format!("{repository_name} ({increment})");
                increment += 1;
            }
            manage.rows.push((name, url.to_owned()));
            manage.selected = Some(manage.rows.len() - 1);
            manage.url.replace_text("");
            manage.error = None;
        }
        Err(message) => manage.error = Some(message),
    }
}

impl State {
    pub fn pcm_manage_open(&mut self) {
        let pcm = panel(self);
        let rows = pcm.repositories.iter().map(|(_, name, url)| (name.clone(), url.clone())).collect::<Vec<_>>();
        pcm.manage = Some(Manage { selected: (!rows.is_empty()).then_some(0), rows, url: TextEdit::new(""), error: None, busy: false });
    }

    pub fn pcm_manage_cancel(&mut self) {
        panel(self).manage = None;
    }

    pub fn pcm_manage_select(&mut self, index: usize) {
        manage(self).selected = Some(index);
    }

    pub fn pcm_manage_add(&mut self, url: Option<String>) {
        let url = url.unwrap_or_else(|| manage(self).url.text.trim().to_owned());
        if url.is_empty() {
            manage(self).error = Some("Enter the fully qualified repository url.".to_owned());
            return;
        }
        if let Some(index) = manage(self).rows.iter().position(|(_, existing)| *existing == url) {
            manage(self).selected = Some(index);
            return;
        }
        let pcm = panel(self);
        if let Some(manage) = pcm.manage.as_mut() {
            manage.busy = true;
            manage.error = None;
        }
        work::queue_fetch(pcm, url);
        self.pcm_drain();
    }

    pub fn pcm_manage_add_default(&mut self) {
        self.pcm_manage_add(Some(DEFAULT_REPOSITORY_URL.to_owned()));
    }

    pub fn pcm_manage_remove(&mut self) {
        let manage = manage(self);
        if let Some(index) = manage.selected.filter(|index| *index < manage.rows.len()) {
            manage.rows.remove(index);
            manage.selected = (!manage.rows.is_empty()).then(|| index.min(manage.rows.len() - 1));
        }
    }

    pub fn pcm_manage_move(&mut self, down: bool) {
        let manage = manage(self);
        let Some(index) = manage.selected else { return };
        let target = if down { index + 1 } else { index.wrapping_sub(1) };
        if target < manage.rows.len() {
            manage.rows.swap(index, target);
            manage.selected = Some(target);
        }
    }

    pub fn pcm_manage_save(&mut self) {
        let pcm = panel(self);
        let Some(manage) = pcm.manage.take() else { return };
        let last = pcm.repositories.get(pcm.selected_repository).map(|(id, ..)| id.clone());
        pcm.setup.repositories = manage.rows.clone();
        pcm.repositories = pcm.setup.manager().0.repositories;
        pcm.selected_repository = last.and_then(|id| pcm.repositories.iter().position(|(existing, ..)| *existing == id)).unwrap_or(0);
        pcm.selected = None;
        pcm.version = None;
        pcm.repository_rows.clear();
        let mut settings = ManagerSettings::load();
        settings.settings.values.pcm_repositories = serde_json::Value::Array(manage.rows.iter().map(|(name, url)| json!({ "name": name, "url": url })).collect());
        settings.settings.values.pcm_last_selected_repo_id = pcm.repositories.get(pcm.selected_repository).map(|(id, ..)| id.clone()).unwrap_or_default();
        settings.save();
        self.pcm_load(false);
    }
}
