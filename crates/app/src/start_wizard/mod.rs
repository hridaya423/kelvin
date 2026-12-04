// Port of KiCad 10.0.8 common/startwizard/startwizard.cpp (the welcome page, one page for each part that needs the user, Back, Next, Finish and Cancel with its question) and of the panels of common/dialogs/panel_startwizard_settings_base.cpp, panel_startwizard_libraries_base.cpp and panel_startwizard_privacy_base.cpp.

mod view;

pub mod scenes;
#[cfg(test)]
mod tests;

use std::path::{Path, PathBuf};

use kelvin_engine::project::env_vars::Environment;
use kelvin_engine::project::library_table::LibraryTableType;
use kelvin_engine::project::start_wizard::{
    LibrariesMode, apply_library_defaults, apply_settings_defaults, finish_libraries, finish_privacy, finish_settings, invalid_global_tables, is_kicad_source, previous_version_paths,
    settings_need_user_input, source_name, stock_tables_missing,
};
use kelvin_engine::project::user_settings_dir;
use kelvin_engine::settings::kicad_settings::new_kicad_settings;
use kelvin_engine::settings::settings_manager::is_settings_path_valid;
use rune::{FileDialogOptions, TextEdit, Tx};
use rune_kit::Kit;

use crate::dialogs::session_only;
use crate::shell::State;
use crate::theme::kit;

pub use view::view;

pub const TITLE: &str = "Setup";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Welcome,
    Settings,
    Libraries,
    Privacy,
}

pub struct StartWizard {
    pub pages: Vec<Page>,
    pub at: usize,
    pub dir: PathBuf,
    pub environment: Environment,
    pub found: Vec<PathBuf>,
    pub import_settings: bool,
    pub path: TextEdit,
    pub libraries_mode: LibrariesMode,
    pub libraries_started: bool,
    pub migrate_built_in: bool,
    pub missing: Vec<LibraryTableType>,
    pub kelvin_updates: bool,
    pub package_updates: bool,
    pub asking_cancel: bool,
    pub kit: Kit,
}

impl StartWizard {
    pub fn new(dir: PathBuf, environment: Environment, found: Vec<PathBuf>, kit: Kit) -> Option<StartWizard> {
        let mut kicad = new_kicad_settings();
        let _ = kicad.load_from_file(Some(&dir));
        let missing = invalid_global_tables(&dir);
        let mut pages = vec![Page::Welcome];
        if settings_need_user_input(&dir) {
            pages.push(Page::Settings);
        }
        if !missing.is_empty() {
            pages.push(Page::Libraries);
        }
        if crate::update_notice::answer(&dir).is_none() {
            pages.push(Page::Privacy);
        }
        let import_settings = found.first().is_some_and(|path| is_kicad_source(path) && is_settings_path_valid(path));
        (pages.len() > 1).then(|| StartWizard {
            pages,
            at: 0,
            dir,
            environment,
            path: TextEdit::new(found.first().map(|path| path.to_string_lossy().into_owned()).unwrap_or_default()),
            found,
            import_settings,
            libraries_mode: LibrariesMode::UseDefaults,
            libraries_started: false,
            migrate_built_in: true,
            missing,
            kelvin_updates: kicad.values.system_check_for_kicad_updates,
            package_updates: true,
            asking_cancel: false,
            kit,
        })
    }

    pub fn page(&self) -> Page {
        self.pages[self.at]
    }

    pub fn has(&self, page: Page) -> bool {
        self.pages.contains(&page)
    }

    pub fn last(&self) -> bool {
        self.at + 1 == self.pages.len()
    }

    pub fn offers_kicad(&self) -> bool {
        self.found.iter().any(|path| is_kicad_source(path))
    }

    pub fn source(&self) -> Option<&Path> {
        let typed = Path::new(self.path.text.trim());
        self.found.iter().map(PathBuf::as_path).find(|path| *path == typed)
    }

    pub fn previous_version_label(&self) -> String {
        match self.source() {
            Some(path) => format!("Bring in my settings from {}", source_name(path)),
            None if self.found.is_empty() && self.path.text.trim().is_empty() => "Import settings from a previous version (none found)".to_owned(),
            None => "Import settings from this folder:".to_owned(),
        }
    }

    pub fn path_is_valid(&self) -> bool {
        is_settings_path_valid(Path::new(self.path.text.trim()))
    }

    pub fn step(&self) -> Option<(usize, usize)> {
        (self.at > 0).then(|| (self.at, self.pages.len() - 1))
    }

    pub fn can_go_on(&self) -> bool {
        self.page() != Page::Settings || !self.import_settings || self.path_is_valid()
    }

    pub fn can_import_libraries(&self) -> bool {
        self.has(Page::Settings) && self.import_settings
    }

    pub fn stock_tables_missing(&self) -> bool {
        stock_tables_missing(&self.environment, &self.missing)
    }

    pub fn table_names(&self) -> Vec<&'static str> {
        self.missing
            .iter()
            .map(|table| match table {
                LibraryTableType::Symbol => "Symbol library table",
                LibraryTableType::Footprint => "Footprint library table",
                LibraryTableType::DesignBlock => "Design Block library table",
            })
            .collect()
    }

    fn enter_libraries(&mut self) {
        if !self.libraries_started {
            self.libraries_started = true;
            self.libraries_mode = if self.has(Page::Settings) { LibrariesMode::Import } else { LibrariesMode::UseDefaults };
        }
        if self.libraries_mode == LibrariesMode::Import && !self.can_import_libraries() {
            self.libraries_mode = LibrariesMode::UseDefaults;
        }
    }

    fn finish_all(&self) {
        let import_from = self.import_settings.then(|| PathBuf::from(self.path.text.trim()));
        if self.has(Page::Settings) {
            finish_settings(&self.dir, import_from.as_deref());
        }
        if self.has(Page::Libraries) {
            finish_libraries(&self.dir, &self.environment, self.libraries_mode, self.migrate_built_in && self.libraries_mode == LibrariesMode::Import);
        }
        if self.has(Page::Privacy) {
            finish_privacy(&self.dir, self.package_updates);
            crate::update_notice::set_answer(&self.dir, self.kelvin_updates);
        }
    }

    fn apply_defaults(&self) {
        if self.has(Page::Settings) {
            apply_settings_defaults(&self.dir);
        }
        if self.has(Page::Libraries) {
            apply_library_defaults(&self.dir, &self.environment);
        }
        if self.has(Page::Privacy) {
            finish_privacy(&self.dir, true);
            crate::update_notice::set_answer(&self.dir, false);
        }
    }
}

fn wizard(s: &mut State) -> &mut StartWizard {
    s.start_wizard.as_mut().expect("the setup is open")
}

impl State {
    pub fn check_start_wizard(&mut self) {
        if session_only() {
            return;
        }
        let Some(dir) = user_settings_dir() else { return };
        self.start_wizard = StartWizard::new(dir, Environment::from_process(), previous_version_paths(), kit(&self.theme.c)).map(Box::new);
        if self.start_wizard.as_ref().is_some_and(|wizard| wizard.has(Page::Settings)) {
            self.start_intro();
        }
    }

    pub fn open_start_wizard(&mut self, wizard: StartWizard) {
        self.start_wizard = Some(Box::new(wizard));
    }

    pub fn start_wizard_next(&mut self) {
        let wizard = wizard(self);
        if !wizard.can_go_on() || wizard.last() {
            return;
        }
        wizard.at += 1;
        if wizard.page() == Page::Libraries {
            wizard.enter_libraries();
        }
    }

    pub fn start_wizard_back(&mut self) {
        let wizard = wizard(self);
        wizard.at = wizard.at.saturating_sub(1);
    }

    pub fn start_wizard_finish(&mut self) {
        let wizard = wizard(self);
        if !wizard.can_go_on() || !wizard.last() {
            return;
        }
        wizard.finish_all();
        self.close_start_wizard();
    }

    pub fn start_wizard_ask_cancel(&mut self) {
        wizard(self).asking_cancel = true;
    }

    pub fn start_wizard_keep_going(&mut self) {
        wizard(self).asking_cancel = false;
    }

    pub fn start_wizard_cancel(&mut self) {
        wizard(self).apply_defaults();
        self.close_start_wizard();
    }

    fn close_start_wizard(&mut self) {
        self.start_wizard = None;
        if let Some(waker) = self.waker.clone() {
            crate::update_notice::start(&mut self.updates, waker);
        }
    }

    pub fn start_wizard_import(&mut self, import: bool) {
        wizard(self).import_settings = import;
    }

    pub fn start_wizard_use_found(&mut self, at: usize) {
        let wizard = wizard(self);
        if let Some(path) = wizard.found.get(at) {
            wizard.path = TextEdit::new(path.to_string_lossy().into_owned());
            wizard.import_settings = true;
        }
    }

    pub fn start_wizard_browse(&mut self, tx: &mut Tx) {
        let start = PathBuf::from(wizard(self).path.text.trim());
        let options = FileDialogOptions { title: "Select Settings Path".into(), directory: start.is_dir().then_some(start), ..FileDialogOptions::default() };
        tx.open_folder(options, |s: &mut State, result, _| {
            if let Ok(Some(path)) = result {
                let wizard = wizard(s);
                wizard.path = TextEdit::new(path.to_string_lossy().into_owned());
                wizard.import_settings = true;
            }
        });
    }

    pub fn start_wizard_libraries(&mut self, mode: LibrariesMode) {
        wizard(self).libraries_mode = mode;
    }

    pub fn start_wizard_toggle_migrate(&mut self) {
        let wizard = wizard(self);
        wizard.migrate_built_in = !wizard.migrate_built_in;
    }

    pub fn start_wizard_toggle_kelvin_updates(&mut self) {
        let wizard = wizard(self);
        wizard.kelvin_updates = !wizard.kelvin_updates;
    }

    pub fn start_wizard_toggle_package_updates(&mut self) {
        let wizard = wizard(self);
        wizard.package_updates = !wizard.package_updates;
    }
}

pub fn path_edit(s: &mut State) -> &mut TextEdit {
    &mut wizard(s).path
}
