// Port of KiCad 10.0.8 common/startwizard/startwizard.cpp (one page for each part that needs the user, Back, Next, Finish and Cancel with its question) and of the decisions of the panels of common/dialogs/panel_startwizard_settings_base.cpp and panel_startwizard_libraries_base.cpp.

mod agents;
mod marks;
mod open_with;
mod pictures;
mod view;
mod view_agents;
mod view_kicad;
mod view_start;

pub mod scenes;
#[cfg(test)]
mod tests;

use std::path::{Path, PathBuf};

use kelvin_engine::project::env_vars::Environment;
use kelvin_engine::project::library_table::LibraryTableType;
use kelvin_engine::project::start_wizard::{
    LibrariesMode, SourceContents, apply_library_defaults, apply_settings_defaults, finish_libraries, finish_settings, installed_kicad, invalid_global_tables, is_kicad_source,
    previous_version_paths, settings_need_user_input, source_contents, source_name, stock_tables_missing,
};
use kelvin_engine::project::user_settings_dir;
use kelvin_engine::settings::settings_manager::is_settings_path_valid;
use rune::{FileDialogOptions, TextEdit, Tx};
use rune_kit::Kit;

use crate::dialogs::session_only;
use crate::shell::State;
use crate::shell::keymap::Action;
use crate::theme::kit;

pub use agents::Agents;
pub use open_with::Choices;
pub use pictures::{Pictures, poll};
pub use view::view;

pub const TITLE: &str = "Setup";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Welcome,
    Kicad,
    Agents,
    Start,
}

pub struct StartWizard {
    pub pages: Vec<Page>,
    pub at: usize,
    pub dir: PathBuf,
    pub environment: Environment,
    pub found: Vec<PathBuf>,
    pub contents: Vec<SourceContents>,
    pub installed: Option<PathBuf>,
    pub needs_settings: bool,
    pub import_settings: bool,
    pub path: TextEdit,
    chosen_libraries: Option<LibrariesMode>,
    pub migrate_built_in: bool,
    pub missing: Vec<LibraryTableType>,
    pub asking_cancel: bool,
    pub agents: Agents,
    pub choices: Choices,
    pub pictures: Pictures,
    pub kit: Kit,
}

impl StartWizard {
    pub fn new(dir: PathBuf, environment: Environment, found: Vec<PathBuf>, kit: Kit) -> Option<StartWizard> {
        let missing = invalid_global_tables(&dir);
        let needs_settings = settings_need_user_input(&dir);
        if !needs_settings && missing.is_empty() {
            return None;
        }
        let import_settings = needs_settings && found.first().is_some_and(|path| is_kicad_source(path) && is_settings_path_valid(path));
        let contents: Vec<SourceContents> = found.iter().map(|path| source_contents(path)).collect();
        let choices = Choices::of(&contents);
        Some(StartWizard {
            pages: vec![Page::Welcome, Page::Kicad, Page::Agents, Page::Start],
            at: 0,
            path: TextEdit::new(found.first().map(|path| path.to_string_lossy().into_owned()).unwrap_or_default()),
            installed: installed_kicad(),
            contents,
            dir,
            environment,
            found,
            needs_settings,
            import_settings,
            chosen_libraries: None,
            migrate_built_in: true,
            missing,
            asking_cancel: false,
            agents: Agents::default(),
            choices,
            pictures: Pictures::default(),
            kit,
        })
    }

    pub fn shown(&self, path: &Path) -> String {
        self.agents.machine.as_ref().map_or_else(|| crate::project_manager::welcome::home_relative(path), |machine| machine.shown(path))
    }

    pub fn page(&self) -> Page {
        self.pages[self.at]
    }

    pub fn last(&self) -> bool {
        self.at + 1 == self.pages.len()
    }

    pub fn source(&self) -> Option<&Path> {
        let typed = Path::new(self.path.text.trim());
        self.found.iter().map(PathBuf::as_path).find(|path| *path == typed)
    }

    pub fn previous_version_label(&self) -> String {
        match self.source() {
            Some(path) => format!("Bring in my settings from {}", source_name(path)),
            None if self.found.is_empty() && self.path.text.trim().is_empty() => "Import settings from a previous version (none found)".to_owned(),
            None => "Import settings from this folder".to_owned(),
        }
    }

    pub fn path_is_valid(&self) -> bool {
        is_settings_path_valid(Path::new(self.path.text.trim()))
    }

    pub fn can_go_on(&self) -> bool {
        self.page() != Page::Kicad || !self.import_settings || self.path_is_valid()
    }

    pub fn can_import_libraries(&self) -> bool {
        self.needs_settings && self.import_settings
    }

    pub fn libraries_mode(&self) -> LibrariesMode {
        match self.chosen_libraries {
            Some(LibrariesMode::Import) | None if self.can_import_libraries() => LibrariesMode::Import,
            Some(LibrariesMode::Import) | None => LibrariesMode::UseDefaults,
            Some(mode) => mode,
        }
    }

    pub fn stock_tables_missing(&self) -> bool {
        stock_tables_missing(&self.environment, &self.missing)
    }

    fn finish_all(&self) -> Vec<String> {
        if self.needs_settings {
            let import_from = self.import_settings.then(|| PathBuf::from(self.path.text.trim()));
            finish_settings(&self.dir, import_from.as_deref());
        }
        if !self.missing.is_empty() {
            let mode = self.libraries_mode();
            return finish_libraries(&self.dir, &self.environment, mode, self.migrate_built_in && mode == LibrariesMode::Import);
        }
        Vec::new()
    }

    fn apply_defaults(&self) -> Vec<String> {
        if self.needs_settings {
            apply_settings_defaults(&self.dir);
        }
        if !self.missing.is_empty() {
            return apply_library_defaults(&self.dir, &self.environment);
        }
        Vec::new()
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
        let Some(mut open) = StartWizard::new(dir, Environment::from_process(), previous_version_paths(), kit(&self.theme.c)) else { return };
        open.agents = Agents::of_this_computer();
        let first_run = open.needs_settings;
        self.open_start_wizard(open);
        if first_run {
            self.start_intro();
        }
    }

    pub fn open_start_wizard(&mut self, wizard: StartWizard) {
        self.start_wizard = Some(Box::new(wizard));
    }

    pub fn start_wizard_next(&mut self) {
        let open = wizard(self);
        if !open.can_go_on() || open.last() || open.agents.busy() {
            return;
        }
        if open.page() == Page::Agents && open.agents.ticked() > 0 {
            self.start_wizard_connect();
            return;
        }
        wizard(self).at += 1;
    }

    pub fn start_wizard_back(&mut self) {
        let open = wizard(self);
        open.agents.leave();
        open.at = open.at.saturating_sub(1);
    }

    pub fn start_wizard_skip(&mut self) {
        let open = wizard(self);
        if open.agents.busy() || open.last() {
            return;
        }
        if open.page() == Page::Kicad {
            open.import_settings = false;
            open.chosen_libraries = Some(LibrariesMode::UseDefaults);
        }
        open.at += 1;
    }

    pub fn start_wizard_finish(&mut self) {
        let open = wizard(self);
        if !open.can_go_on() || !open.last() {
            return;
        }
        let failures = open.finish_all();
        self.close_start_wizard();
        self.warn_of_library_tables(&failures);
    }

    pub fn start_wizard_open_project(&mut self, project: &Path) {
        if wizard(self).last() {
            self.start_wizard_finish();
            crate::project_manager::open(self, project, false);
        }
    }

    pub fn start_wizard_run(&mut self, action: Action) {
        if wizard(self).last() {
            self.start_wizard_finish();
            self.run(action);
        }
    }

    pub fn start_wizard_ask_cancel(&mut self) {
        wizard(self).asking_cancel = true;
    }

    pub fn start_wizard_keep_going(&mut self) {
        wizard(self).asking_cancel = false;
    }

    pub fn start_wizard_cancel(&mut self) {
        let failures = wizard(self).apply_defaults();
        self.close_start_wizard();
        self.warn_of_library_tables(&failures);
    }

    fn warn_of_library_tables(&mut self, failures: &[String]) {
        if !failures.is_empty() {
            self.toast("Library tables not written", failures.join("\n"), false);
        }
    }

    fn close_start_wizard(&mut self) {
        self.start_wizard = None;
        if crate::project_manager::welcome_shown(self) {
            crate::project_manager::welcome::open(self);
        }
        if let Some(waker) = self.waker.clone() {
            crate::update_notice::start(&mut self.updates, waker);
        }
    }

    pub fn start_wizard_import(&mut self, import: bool) {
        wizard(self).import_settings = import;
    }

    pub fn start_wizard_use_found(&mut self, at: usize) {
        let open = wizard(self);
        if let Some(path) = open.found.get(at) {
            open.path = TextEdit::new(path.to_string_lossy().into_owned());
            open.import_settings = true;
        }
    }

    pub fn start_wizard_browse(&mut self, tx: &mut Tx) {
        let start = PathBuf::from(wizard(self).path.text.trim());
        let options = FileDialogOptions { title: "Select Settings Path".into(), directory: start.is_dir().then_some(start), ..FileDialogOptions::default() };
        tx.open_folder(options, |s: &mut State, result, _| {
            if let Ok(Some(path)) = result {
                let open = wizard(s);
                open.path = TextEdit::new(path.to_string_lossy().into_owned());
                open.import_settings = true;
            }
        });
    }

    pub fn start_wizard_libraries(&mut self, mode: LibrariesMode) {
        wizard(self).chosen_libraries = Some(mode);
    }

    pub fn start_wizard_toggle_migrate(&mut self) {
        let open = wizard(self);
        open.migrate_built_in = !open.migrate_built_in;
    }
}

pub fn path_edit(s: &mut State) -> &mut TextEdit {
    &mut wizard(s).path
}
