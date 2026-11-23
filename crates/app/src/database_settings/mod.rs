// Port of KiCad 10.0.8 eeschema/dialogs/dialog_database_lib_settings.cpp (TransferDataToWindow, OnBtnTest, OnBtnReloadConfig, hasPotentiallyValidConfig): the connection, the libraries and the cache of a database library, with the test of the connection.

pub mod scenes;
mod view;

use std::path::{Path, PathBuf};

use kelvin_engine::database::lib_settings::{DatabaseCacheSettings, DatabaseLibSettings, DatabaseSource};
use kelvin_engine::database::sch_io_database::SchIoDatabase;
use rune_kit::Kit;

pub use view::view;

use crate::shell::State;
use crate::theme::kit;

pub const TITLE: &str = "Database Library Settings";

pub struct DatabaseSettingsDialog {
    pub path: PathBuf,
    pub source: DatabaseSource,
    pub cache: DatabaseCacheSettings,
    pub plugin: SchIoDatabase,
    pub load_error: Option<String>,
    pub connection_status: String,
    pub libraries_status: String,
    pub kit: Kit,
}

impl DatabaseSettingsDialog {
    pub fn uses_connection_string(&self) -> bool {
        !self.source.connection_string.is_empty()
    }

    fn has_potentially_valid_config(&self) -> bool {
        self.uses_connection_string() || !self.source.dsn.is_empty()
    }
}

fn dialog(s: &mut State) -> &mut DatabaseSettingsDialog {
    s.database_settings.as_mut().expect("the database library settings are open")
}

impl State {
    pub fn open_database_settings(&mut self, path: &Path) {
        let kit = kit(&self.theme.c);
        let mut settings = DatabaseLibSettings::new(path);
        let load_error = settings.load_from_file().err().map(|_| format!("Could not load database library: settings file {} missing or invalid", path.display()));
        let mut opened = DatabaseSettingsDialog {
            path: path.to_owned(),
            source: settings.source.clone(),
            cache: settings.cache.clone(),
            plugin: SchIoDatabase::new(),
            load_error,
            connection_status: String::new(),
            libraries_status: String::new(),
            kit,
        };
        opened.plugin.settings = Some(settings);
        let test_now = opened.load_error.is_none() && opened.has_potentially_valid_config();
        self.database_settings = Some(Box::new(opened));
        if test_now {
            self.database_settings_test();
        }
    }

    pub fn database_settings_test(&mut self) {
        let opened = dialog(self);
        match opened.plugin.test_connection() {
            Ok(()) => {
                opened.connection_status = "Connected to database successfully".to_owned();
                self.database_settings_reload();
            }
            Err(message) => opened.connection_status = format!("Database connection failed: {message}"),
        }
    }

    pub fn database_settings_reload(&mut self) {
        let opened = dialog(self);
        if opened.plugin.test_connection().is_err() {
            opened.libraries_status = "No connection to database".to_owned();
            return;
        }
        let count = opened.plugin.get_sub_library_names().map_or(0, |names| names.len());
        opened.libraries_status = format!("Loaded {count} libraries");
    }

    pub fn close_database_settings(&mut self) {
        self.database_settings = None;
    }
}
