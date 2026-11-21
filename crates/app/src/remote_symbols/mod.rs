// Port of KiCad 10.0.8 eeschema/dialogs/dialog_remote_symbol_config.cpp (the provider list, Add / Update, Remove, Refresh Metadata, Sign Out, destination, prefix, library table choice, Reset to Defaults, OK) and the Sign Out of eeschema/widgets/panel_remote_symbol.cpp.
// Forced by Rune: the dialog reports with a notice line in place of wxMessageBox, and the toggle `eeschema.RemoteSymbols.showPanel` opens this dialog because Rune has no web view for the provider page of the panel.

mod view;

pub mod scenes;
#[cfg(test)]
mod tests;

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, TryRecvError, channel};

use kelvin_engine::oauth::token_store::{MemorySecretBackend, SecureTokenStore};
use kelvin_engine::remote_provider::client::RemoteProviderClient;
use kelvin_engine::remote_provider::settings::RemoteProviderSettings;
use kelvin_engine::settings::eeschema_settings::{EeschemaSettings, new_eeschema_settings};
use rune::{FileDialogOptions, TextEdit, Tx};
use rune_kit::Kit;

use crate::dialogs::{save_app_settings, session_only};
use crate::shell::State;
use crate::theme::kit;

pub use view::view;

pub const TITLE: &str = "Remote Symbol Settings";
const ACCOUNT: &str = "default";

pub struct Refreshed {
    pub provider_id: String,
    pub result: Result<String, String>,
}

pub struct RemoteSymbols {
    pub settings: RemoteProviderSettings,
    pub selected: Option<usize>,
    pub url: TextEdit,
    pub name: TextEdit,
    pub destination: TextEdit,
    pub prefix: TextEdit,
    pub global: bool,
    pub notice: Option<(String, bool)>,
    pub refreshing: bool,
    pub project_dir: Option<PathBuf>,
    pub inbox: Option<Receiver<Refreshed>>,
    pub tokens: SecureTokenStore,
    pub kit: Kit,
}

pub fn settings_of(values: &EeschemaSettings) -> RemoteProviderSettings {
    RemoteProviderSettings {
        providers: values.remote_symbols_providers.iter().filter_map(|json| kelvin_engine::remote_provider::settings::RemoteProviderEntry::from_json(json).ok()).collect(),
        last_used_provider_id: values.remote_symbols_last_used_provider_id.clone(),
        destination_dir: values.remote_symbols_destination_dir.clone(),
        library_prefix: values.remote_symbols_library_prefix.clone(),
        add_to_global_table: values.remote_symbols_add_to_global_table,
    }
}

fn store(values: &mut EeschemaSettings, settings: &RemoteProviderSettings) {
    values.remote_symbols_providers = settings.providers.iter().map(|entry| entry.to_json()).collect();
    values.remote_symbols_last_used_provider_id = settings.last_used_provider_id.clone();
    values.remote_symbols_destination_dir = settings.destination_dir.clone();
    values.remote_symbols_library_prefix = settings.library_prefix.clone();
    values.remote_symbols_add_to_global_table = settings.add_to_global_table;
}

fn panel(s: &mut State) -> &mut RemoteSymbols {
    s.remote_symbols.as_mut().expect("the remote symbol settings are open")
}

impl RemoteSymbols {
    pub fn prefix_hint(&self) -> String {
        let prefix = &self.prefix.text;
        if prefix.is_empty() {
            "Library names will be created with suffixes such as _symbols, _fp, and _3d.".to_owned()
        } else {
            format!("Will create libraries like {prefix}_symbols, {prefix}_fp, {prefix}_3d, etc.")
        }
    }

    pub fn account(&self) -> String {
        match self.selected.and_then(|at| self.settings.providers.get(at)) {
            Some(provider) if !provider.last_account_label.is_empty() => provider.last_account_label.clone(),
            _ => "Not signed in".to_owned(),
        }
    }

    pub fn auth_status(&self) -> String {
        match self.selected.and_then(|at| self.settings.providers.get(at)) {
            None => "Not configured".to_owned(),
            Some(provider) if provider.last_auth_status.is_empty() => "Unknown".to_owned(),
            Some(provider) => provider.last_auth_status.clone(),
        }
    }

    pub fn label_of(&self, at: usize) -> String {
        let provider = &self.settings.providers[at];
        if provider.display_name_override.is_empty() { provider.metadata_url.clone() } else { format!("{}  [{}]", provider.display_name_override, provider.metadata_url) }
    }

    fn apply(&mut self, settings: RemoteProviderSettings) {
        self.destination.replace_text(&settings.destination_dir);
        self.prefix.replace_text(&settings.library_prefix);
        self.global = settings.add_to_global_table;
        self.settings = settings;
        self.reload();
    }

    fn reload(&mut self) {
        self.selected = (!self.settings.last_used_provider_id.is_empty()).then(|| self.settings.providers.iter().position(|entry| entry.provider_id == self.settings.last_used_provider_id)).flatten();
        self.edit_selected();
    }

    fn edit_selected(&mut self) {
        let (url, name) = self.selected.and_then(|at| self.settings.providers.get(at)).map(|provider| (provider.metadata_url.clone(), provider.display_name_override.clone())).unwrap_or_default();
        self.url.replace_text(&url);
        self.name.replace_text(&name);
    }

    fn commit_provider_edits(&mut self) {
        let Some(at) = self.selected.filter(|at| *at < self.settings.providers.len()) else { return };
        let url = self.url.text.trim().to_owned();
        if url.is_empty() {
            return;
        }
        let provider = &mut self.settings.providers[at];
        provider.metadata_url = url.clone();
        provider.display_name_override = self.name.text.trim().to_owned();
        if provider.provider_id.is_empty() {
            provider.provider_id = RemoteProviderSettings::create_provider_id(&url);
        }
    }
}

impl State {
    pub fn toggle_remote_symbols(&mut self) {
        if self.remote_symbols.is_some() {
            self.close_remote_symbols();
        } else {
            self.open_remote_symbols();
        }
    }

    pub fn open_remote_symbols(&mut self) {
        let tokens = if session_only() { SecureTokenStore::new(Box::new(MemorySecretBackend::default())) } else { SecureTokenStore::platform() };
        self.open_remote_symbols_with(tokens);
    }

    pub fn open_remote_symbols_with(&mut self, tokens: SecureTokenStore) {
        let project_dir = self.engine.as_ref().and_then(|engine| engine.project.as_ref()).and_then(|project| project.path.parent()).map(Path::to_path_buf);
        let mut dialog = RemoteSymbols {
            settings: RemoteProviderSettings::default(),
            selected: None,
            url: TextEdit::new(""),
            name: TextEdit::new(""),
            destination: TextEdit::new(""),
            prefix: TextEdit::new(""),
            global: false,
            notice: None,
            refreshing: false,
            project_dir,
            inbox: None,
            tokens,
            kit: kit(&self.theme.c),
        };
        dialog.apply(settings_of(&self.ui.eeschema));
        self.remote_symbols = Some(Box::new(dialog));
        self.ui.palette_open = false;
    }

    pub fn close_remote_symbols(&mut self) {
        self.remote_symbols = None;
    }

    pub fn remote_symbols_select(&mut self, at: usize) {
        let dialog = panel(self);
        if at < dialog.settings.providers.len() {
            dialog.selected = Some(at);
            dialog.edit_selected();
            dialog.notice = None;
        }
    }

    pub fn remote_symbols_add(&mut self) {
        let dialog = panel(self);
        let url = dialog.url.text.trim().to_owned();
        let name = dialog.name.text.trim().to_owned();
        if url.is_empty() {
            dialog.notice = Some(("Enter a provider metadata URL first.".to_owned(), true));
            return;
        }
        let provider = dialog.settings.upsert_provider(&url);
        provider.metadata_url = url;
        provider.display_name_override = name;
        if provider.last_auth_status.is_empty() {
            provider.last_auth_status = "signed_out".to_owned();
        }
        let id = provider.provider_id.clone();
        dialog.settings.last_used_provider_id = id.clone();
        dialog.selected = dialog.settings.providers.iter().position(|entry| entry.provider_id == id);
        dialog.edit_selected();
        dialog.notice = None;
    }

    pub fn remote_symbols_remove(&mut self) {
        let dialog = panel(self);
        let Some(at) = dialog.selected.filter(|at| *at < dialog.settings.providers.len()) else { return };
        let removed = dialog.settings.providers.remove(at).provider_id;
        if dialog.settings.last_used_provider_id == removed {
            dialog.settings.last_used_provider_id.clear();
        }
        dialog.reload();
        dialog.notice = None;
    }

    pub fn remote_symbols_refresh(&mut self) {
        let dialog = panel(self);
        let Some(provider) = dialog.selected.and_then(|at| dialog.settings.providers.get(at)).cloned() else { return };
        if dialog.refreshing {
            return;
        }
        dialog.refreshing = true;
        dialog.notice = None;
        let (tx, rx) = channel();
        dialog.inbox = Some(rx);
        let run = move || {
            let result = RemoteProviderClient::default().discover_provider(&provider.metadata_url).map(|metadata| metadata.provider_name).map_err(|error| error.message);
            let _ = tx.send(Refreshed { provider_id: provider.provider_id, result });
        };
        if session_only() {
            run();
        } else {
            std::thread::Builder::new().name("kelvin-remote-provider".into()).spawn(run).expect("a thread starts");
        }
        self.remote_symbols_drain();
    }

    pub fn remote_symbols_sign_out(&mut self) {
        let dialog = panel(self);
        let Some(at) = dialog.selected.filter(|at| *at < dialog.settings.providers.len()) else { return };
        let id = dialog.settings.providers[at].provider_id.clone();
        dialog.tokens.delete_tokens(&id, ACCOUNT);
        let provider = &mut dialog.settings.providers[at];
        provider.last_account_label.clear();
        provider.last_auth_status = "signed_out".to_owned();
        dialog.notice = None;
    }

    pub fn remote_symbols_reset(&mut self) {
        let dialog = panel(self);
        dialog.apply(RemoteProviderSettings::default());
        dialog.notice = None;
    }

    pub fn remote_symbols_browse(&mut self, tx: &mut Tx) {
        let dialog = panel(self);
        let typed = dialog.destination.text.clone();
        let project = dialog.project_dir.clone();
        let expanded = project.as_ref().map_or_else(|| typed.clone(), |dir| typed.replace("${KIPRJMOD}", &dir.to_string_lossy()));
        let start = Some(PathBuf::from(expanded)).filter(|path| !typed.is_empty() && path.is_dir()).or(project.clone());
        let options = FileDialogOptions { title: "Select Destination Directory".into(), directory: start, ..FileDialogOptions::default() };
        tx.open_folder(options, move |s: &mut State, result, _| match result {
            Ok(Some(path)) => s.remote_symbols_choose_destination(&path),
            Ok(None) => {}
            Err(error) => s.toast("No file dialog", error.to_string(), false),
        });
    }

    pub fn remote_symbols_choose_destination(&mut self, path: &Path) {
        let dialog = panel(self);
        let chosen = match dialog.project_dir.as_ref().and_then(|root| path.strip_prefix(root).ok()) {
            Some(relative) if relative.as_os_str().is_empty() => "${KIPRJMOD}".to_owned(),
            Some(relative) => format!("${{KIPRJMOD}}/{}", relative.to_string_lossy()),
            None => path.to_string_lossy().into_owned(),
        };
        dialog.destination.replace_text(&chosen.replace('\\', "/"));
    }

    pub fn remote_symbols_global(&mut self, global: bool) {
        panel(self).global = global;
    }

    pub fn remote_symbols_ok(&mut self) {
        let dialog = panel(self);
        let destination = dialog.destination.text.trim().to_owned();
        let prefix = dialog.prefix.text.trim().to_owned();
        if destination.is_empty() {
            dialog.notice = Some(("Please choose a destination directory.".to_owned(), true));
            return;
        }
        if prefix.is_empty() {
            dialog.notice = Some(("Please enter a library prefix.".to_owned(), true));
            return;
        }
        dialog.commit_provider_edits();
        dialog.settings.destination_dir = destination;
        dialog.settings.library_prefix = prefix;
        dialog.settings.add_to_global_table = dialog.global;
        let settings = dialog.settings.clone();
        store(&mut self.ui.eeschema, &settings);
        save_app_settings(new_eeschema_settings, &self.ui.eeschema);
        self.remote_symbols = None;
    }

    pub fn remote_symbols_drain(&mut self) -> bool {
        let Some(dialog) = self.remote_symbols.as_mut() else { return false };
        let Some(inbox) = dialog.inbox.as_ref() else { return false };
        match inbox.try_recv() {
            Err(TryRecvError::Empty) => false,
            Err(TryRecvError::Disconnected) => {
                dialog.inbox = None;
                dialog.refreshing = false;
                true
            }
            Ok(Refreshed { provider_id, result }) => {
                dialog.inbox = None;
                dialog.refreshing = false;
                dialog.notice = Some(match result {
                    Ok(name) => {
                        let current = dialog.selected.and_then(|at| dialog.settings.providers.get(at)).is_some_and(|entry| entry.provider_id == provider_id && entry.display_name_override.is_empty());
                        if current {
                            dialog.name.replace_text(&name);
                        }
                        ("Provider metadata refreshed.".to_owned(), false)
                    }
                    Err(message) => (message, true),
                });
                true
            }
        }
    }
}

pub fn poll(s: &mut State) -> bool {
    s.remote_symbols_drain()
}
