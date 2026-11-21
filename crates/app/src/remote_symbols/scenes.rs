use kelvin_engine::oauth::token_store::{MemorySecretBackend, OauthTokenSet, SecureTokenStore};
use kelvin_engine::remote_provider::settings::{RemoteProviderEntry, RemoteProviderSettings};

use super::store;
use crate::shell::{State, View};

pub(super) fn entry(url: &str, name: &str, account: &str, status: &str) -> RemoteProviderEntry {
    RemoteProviderEntry { provider_id: RemoteProviderSettings::create_provider_id(url), metadata_url: url.to_owned(), display_name_override: name.to_owned(), last_account_label: account.to_owned(), last_auth_status: status.to_owned() }
}

pub(super) fn configured(s: &mut State) -> SecureTokenStore {
    let settings = RemoteProviderSettings {
        providers: vec![
            entry("https://parts.example.test/.well-known/kicad-remote-provider", "Example Parts", "maker@example.test", "signed_in"),
            entry("https://library.example.test/.well-known/kicad-remote-provider", "", "", "signed_out"),
        ],
        last_used_provider_id: RemoteProviderSettings::create_provider_id("https://parts.example.test/.well-known/kicad-remote-provider"),
        destination_dir: "${KIPRJMOD}/RemoteLibrary".to_owned(),
        library_prefix: "parts".to_owned(),
        add_to_global_table: false,
    };
    store(&mut s.ui.eeschema, &settings);
    let mut tokens = SecureTokenStore::new(Box::new(MemorySecretBackend::default()));
    let held = OauthTokenSet { access_token: "a".into(), refresh_token: "r".into(), id_token: String::new(), token_type: "Bearer".into(), scope: "parts.read".into(), expires_at: 0 };
    tokens.store_tokens(&settings.providers[0].provider_id, super::ACCOUNT, &held);
    tokens
}

pub fn open(s: &mut State) {
    s.set_view(View::Board);
    let tokens = configured(s);
    s.open_remote_symbols_with(tokens);
}

pub fn empty(s: &mut State) {
    s.set_view(View::Board);
    s.open_remote_symbols();
}

pub fn invalid(s: &mut State) {
    open(s);
    let form = s.remote_symbols.as_mut().expect("open");
    form.prefix.replace_text("");
    form.destination.replace_text("");
    s.remote_symbols_ok();
}

pub fn failed(s: &mut State) {
    open(s);
    s.remote_symbols_select(1);
    s.remote_symbols.as_mut().expect("open").row_notice = Some(("Could not connect to library.example.test.".to_owned(), true));
}

pub fn signing_in(s: &mut State) {
    open(s);
    s.remote_symbols_select(1);
    let form = s.remote_symbols.as_mut().expect("open");
    form.signing_in = true;
    form.row_notice = Some(("Finish signing in in your browser. The sign-in stops after 2 minutes.".to_owned(), false));
}
