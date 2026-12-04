use std::path::PathBuf;

use kelvin_engine::oauth::token_store::{MemorySecretBackend, SecureTokenStore};
use kelvin_engine::project::library_table::{LibraryTable, LibraryTableType};
use kelvin_engine::remote_provider::client::RemoteProviderClient;
use kelvin_engine::remote_provider::settings::RemoteProviderSettings;
use kelvin_engine::remote_provider::signin::ACCOUNT;
use kelvin_engine::remote_provider::symbol_import::SymbolDownloadManager;
use kelvin_engine::sch::items::base64_encode;
use serde_json::{Value, json};

use super::{Command, Content, Phase, RemotePanel};
use crate::remote_symbols::scenes::entry;
use crate::remote_symbols::tests::{PROVIDER, approving_browser, missing_browser, open_provider, signed_in_provider};
use crate::shell::{State, View};

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("kelvin-remote-panel-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("the scratch folder is writable");
    dir
}

fn panel(s: &State) -> &RemotePanel {
    s.remote_panel.as_ref().expect("open")
}

fn offline_downloads() -> SymbolDownloadManager {
    SymbolDownloadManager::with_handler(Box::new(|_| Err("no network in a test".to_owned())))
}

pub(super) fn opened(name: &str, client: fn() -> RemoteProviderClient, global: bool) -> (State, PathBuf, String) {
    let directory = scratch(name);
    let mut s = State::blank();
    let mut settings = RemoteProviderSettings::default();
    settings.providers.push(entry(PROVIDER, "", "", "signed_out"));
    settings.last_used_provider_id = settings.providers[0].provider_id.clone();
    settings.destination_dir = directory.join("libs").to_string_lossy().into_owned();
    settings.library_prefix = "acme".to_owned();
    settings.add_to_global_table = global;
    let id = settings.providers[0].provider_id.clone();
    crate::remote_symbols::store(&mut s.ui.eeschema, &settings);
    s.open_remote_panel_with(SecureTokenStore::new(Box::new(MemorySecretBackend::default())));
    let open = s.remote_panel.as_mut().unwrap();
    open.client = client;
    open.downloader = offline_downloads;
    open.browser = missing_browser;
    open.project_dir = Some(directory.join("project"));
    open.settings_dir = Some(directory.join("settings"));
    std::fs::create_dir_all(directory.join("project")).unwrap();
    std::fs::create_dir_all(directory.join("settings")).unwrap();
    (s, directory, id)
}

fn shown(name: &str, client: fn() -> RemoteProviderClient, global: bool) -> (State, PathBuf, String) {
    let (mut s, directory, id) = opened(name, client, global);
    s.remote_panel_show();
    s.remote_panel_loaded();
    s.remote_panel.as_mut().unwrap().commands.clear();
    (s, directory, id)
}

fn ask(s: &mut State, command: &str, parameters: Value, data: &str) -> Vec<Value> {
    let open = s.remote_panel.as_ref().unwrap();
    let raw = json!({ "version": 1, "session_id": open.session.id, "message_id": 5, "command": command, "parameters": parameters, "data": data }).to_string();
    s.remote_panel_page_message(&raw);
    std::mem::take(&mut s.remote_panel.as_mut().unwrap().commands)
        .into_iter()
        .map(|command| match command {
            Command::Post(envelope) => envelope,
            other => json!({ "command": format!("{other:?}") }),
        })
        .collect()
}

fn symbol_payload(name: &str) -> String {
    format!(
        "(kicad_symbol_lib (version 20220914) (generator kicad_symbol_editor)\n  (symbol \"{name}\" (in_bom yes) (on_board yes)\n    (property \"Reference\" \"R\" (at 0 0 0) (effects (font (size 1.27 1.27))))\n    (property \"Value\" \"{name}\" (at 0 0 0) (effects (font (size 1.27 1.27))))\n    (property \"Footprint\" \"\" (at 0 0 0) (effects (font (size 1.27 1.27)) hide))\n    (property \"Datasheet\" \"\" (at 0 0 0) (effects (font (size 1.27 1.27)) hide))\n  )\n)\n"
    )
}

fn download_symbol(s: &mut State, mode: &str) -> Vec<Value> {
    let parameters = json!({ "content_type": "KICAD_SYMBOL_V1", "name": "R", "library": "Device", "mode": mode });
    ask(s, "DL_SYMBOL", parameters, &base64_encode(symbol_payload("R").as_bytes()))
}

#[test]
fn the_panel_opens_without_a_web_view_and_sends_nothing_before_the_user_asks() {
    let (mut s, _directory, _) = opened("idle", || panic!("no request before the user asks"), false);
    let open = panel(&s);
    assert_eq!((open.phase, open.web, open.commands.len(), open.selected), (Phase::Idle, false, 0, Some(0)));
    assert!(!s.remote_panel_poll());
    s.toggle_remote_panel();
    assert!(s.remote_panel.is_none());
}

#[test]
fn showing_the_page_discovers_the_provider_and_asks_the_host_for_a_view_only_where_one_can_exist() {
    let (mut s, directory, _) = opened("show", signed_in_provider, false);
    s.remote_panel_show();
    assert_eq!(panel(&s).phase, Phase::Showing);
    assert_eq!(panel(&s).provider.as_ref().map(|provider| provider.provider_name.as_str()), Some("Acme Parts"));
    assert!(panel(&s).commands.is_empty(), "tests and scenes create no web view");

    let web = s.remote_panel.as_mut().unwrap();
    web.web = true;
    web.settings_dir = Some(directory.join("settings"));
    s.remote_panel_show();
    let commands = std::mem::take(&mut s.remote_panel.as_mut().unwrap().commands);
    let [Command::Show { profile, content }] = &commands[..] else { panic!("one Show command: {commands:?}") };
    assert!(profile.starts_with(directory.join("settings").join("remote-provider-webview")), "{profile:?}");
    assert_eq!(content, &Content::Url(format!("{PROVIDER}/app")), "a provider that has no token gets its panel address");
}

#[test]
fn an_address_that_cannot_be_reached_leaves_the_panel_idle_with_the_reason() {
    let (mut s, _directory, _) = opened("unreachable", || RemoteProviderClient::with_handler(Box::new(|_| Err("Couldn't connect to the provider".to_owned()))), false);
    s.remote_panel_show();
    assert_eq!((panel(&s).phase, panel(&s).notice.clone()), (Phase::Idle, Some(("Couldn't connect to the provider".to_owned(), true))));
}

#[test]
fn the_handshake_and_the_information_commands_follow_the_session_of_the_loaded_page() {
    let (mut s, _directory, id) = opened("session", signed_in_provider, false);
    s.remote_panel_show();
    s.remote_panel_loaded();
    let first = std::mem::take(&mut s.remote_panel.as_mut().unwrap().commands);
    let [Command::Post(handshake)] = &first[..] else { panic!("{first:?}") };
    assert_eq!(handshake["command"], "NEW_SESSION");
    assert_eq!(handshake["session_id"], panel(&s).session.id);

    let replies = ask(&mut s, "GET_SOURCE_INFO", json!({}), "");
    let info = &replies[0]["parameters"];
    assert_eq!((info["provider_id"].as_str(), info["provider_name"].as_str(), info["authenticated"].as_bool(), info["auth_type"].as_str()), (Some(id.as_str()), Some("Acme Parts"), Some(false), Some("oauth2")));

    let raw = json!({ "version": 1, "session_id": "not-this-session", "message_id": 6, "command": "CAPABILITIES" }).to_string();
    s.remote_panel_page_message(&raw);
    let answer = std::mem::take(&mut s.remote_panel.as_mut().unwrap().commands);
    assert!(matches!(&answer[..], [Command::Post(reply)] if reply["error_code"] == "SESSION_MISMATCH"));
}

#[test]
fn a_symbol_from_the_page_lands_in_the_project_libraries_or_in_the_global_ones_as_the_settings_say() {
    let (mut s, directory, _) = shown("project-table", signed_in_provider, false);
    let replies = download_symbol(&mut s, "SAVE");
    assert_eq!((replies[0]["status"].as_str(), replies[0]["response_to"].as_i64()), (Some("OK"), Some(5)), "{replies:?}");
    let library = directory.join("libs/symbols/acme_device.kicad_sym");
    assert!(library.is_file());
    let table = LibraryTable::read(&directory.join("project/sym-lib-table"), LibraryTableType::Symbol).unwrap();
    assert_eq!((table.rows.len(), table.rows[0].nickname.as_str(), table.rows[0].uri.as_str()), (1, "acme_device", library.to_string_lossy().replace('\\', "/").as_str()));
    assert!(!directory.join("settings/sym-lib-table").exists());

    let (mut global, directory, _) = shown("global-table", signed_in_provider, true);
    assert_eq!(download_symbol(&mut global, "SAVE")[0]["status"], "OK");
    assert!(directory.join("settings/sym-lib-table").is_file() && !directory.join("project/sym-lib-table").exists());
}

#[test]
fn a_placement_without_a_schematic_editor_is_refused_after_the_symbol_is_saved() {
    let (mut s, directory, _) = shown("place", signed_in_provider, false);
    s.set_view(View::Board);
    let replies = download_symbol(&mut s, "PLACE");
    assert_eq!((replies[0]["status"].as_str(), replies[0]["error_code"].as_str(), replies[0]["error_message"].as_str()), (Some("ERROR"), Some("IMPORT_FAILED"), Some("No schematic editor is available for placement.")));
    assert!(directory.join("libs/symbols/acme_device.kicad_sym").is_file());
}

#[test]
fn a_placement_with_a_schematic_open_starts_the_place_tool_for_the_symbol_that_was_just_saved() {
    let pic = std::path::Path::new("D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro");
    if !pic.is_file() {
        return crate::test_skip::skipped();
    }
    let (mut s, directory, _) = shown("place-open", signed_in_provider, false);
    s.install(crate::shell::open::open(pic, s.look(), None).unwrap());
    s.set_view(View::Schematic);
    let replies = download_symbol(&mut s, "PLACE");
    assert_eq!((replies[0]["status"].as_str(), replies[0]["response_to"].as_i64()), (Some("OK"), Some(5)), "{replies:?}");
    assert!(directory.join("libs/symbols/acme_device.kicad_sym").is_file());
    assert!(s.tools.active.is_some(), "the place tool follows the cursor with the downloaded symbol");
}

#[test]
fn a_provider_that_the_page_cannot_reach_in_the_library_table_reports_the_import_error() {
    let (mut s, _directory, _) = shown("no-table", signed_in_provider, true);
    s.remote_panel.as_mut().unwrap().settings_dir = None;
    let replies = download_symbol(&mut s, "SAVE");
    assert_eq!((replies[0]["error_code"].as_str(), replies[0]["error_message"].as_str()), (Some("IMPORT_FAILED"), Some("Unable to access the library table.")));
}

#[test]
fn a_login_request_signs_in_through_the_browser_and_a_sign_out_request_clears_the_session() {
    let (mut s, _directory, id) = shown("login", signed_in_provider, false);
    s.remote_panel.as_mut().unwrap().browser = approving_browser;
    let replies = ask(&mut s, "REMOTE_LOGIN", json!({}), "");
    assert_eq!(replies[0]["parameters"], json!({ "authenticated": false, "started": true }), "{replies:?}");
    assert!(panel(&s).tokens.load_tokens(&id, ACCOUNT).is_some(), "the tokens are stored after the callback");
    assert_eq!(panel(&s).settings.providers[0].last_auth_status, "signed_in");
    assert_eq!(panel(&s).phase, Phase::Showing, "the page reloads with the session");

    let replies = ask(&mut s, "REMOTE_LOGIN", json!({ "interactive": false }), "");
    assert_eq!(replies[0]["parameters"], json!({ "authenticated": true, "provider_id": id }));

    let replies = ask(&mut s, "REMOTE_LOGIN", json!({ "sign_out": true }), "");
    assert!(replies.iter().any(|reply| reply["command"].as_str().is_some_and(|text| text.contains("ClearData"))), "the cookies of the page are cleared: {replies:?}");
    let signed_out = replies.iter().find(|reply| reply["command"] == "REMOTE_LOGIN").expect("the request is answered");
    assert_eq!(signed_out["parameters"], json!({ "authenticated": false, "signed_out": true }));
    assert!(panel(&s).tokens.load_tokens(&id, ACCOUNT).is_none());
    assert_eq!(panel(&s).settings.providers[0].last_auth_status, "signed_out");
}

#[test]
fn a_login_that_cannot_open_the_browser_answers_with_the_error() {
    let (mut s, _directory, _) = shown("login-fails", signed_in_provider, false);
    let replies = ask(&mut s, "REMOTE_LOGIN", json!({}), "");
    assert_eq!((replies[0]["error_code"].as_str(), replies[0]["error_message"].as_str()), (Some("LOGIN_FAILED"), Some("Unable to open the system browser for sign-in.")));
    let (mut open, _directory, _) = shown("login-open", open_provider, false);
    let replies = ask(&mut open, "REMOTE_LOGIN", json!({}), "");
    assert_eq!(replies[0]["parameters"], json!({ "authenticated": false, "auth_type": "none" }));
}

#[test]
fn choosing_another_provider_while_the_page_shows_loads_that_provider_and_the_list_follows_the_settings() {
    let (mut s, _directory, first) = shown("choose", open_provider, false);
    let mut settings = panel(&s).settings.clone();
    settings.providers.push(entry("https://second.example.test", "Second", "", "signed_out"));
    crate::remote_symbols::store(&mut s.ui.eeschema, &settings);
    s.remote_panel_providers_changed();
    assert_eq!((panel(&s).settings.providers.len(), panel(&s).selected, panel(&s).phase), (2, Some(0), Phase::Showing));
    s.remote_panel_choose(1);
    assert_eq!(panel(&s).selected, Some(1));
    assert_eq!(panel(&s).settings.last_used_provider_id, RemoteProviderSettings::create_provider_id("https://second.example.test"));
    assert_ne!(panel(&s).settings.last_used_provider_id, first);

    settings.providers.clear();
    crate::remote_symbols::store(&mut s.ui.eeschema, &settings);
    s.remote_panel_providers_changed();
    assert_eq!((panel(&s).selected, panel(&s).phase), (None, Phase::Idle));
}

#[test]
fn the_message_inbox_of_the_host_reaches_the_panel_on_the_next_poll() {
    let (mut s, _directory, _) = opened("inbox", signed_in_provider, false);
    s.remote_panel_show();
    super::push_inbound(super::Inbound::Loaded);
    assert!(s.remote_panel_poll());
    let handshake = std::mem::take(&mut s.remote_panel.as_mut().unwrap().commands);
    assert!(matches!(&handshake[..], [Command::Post(envelope)] if envelope["command"] == "NEW_SESSION"));
}

#[test]
fn the_web_view_theme_follows_the_luminance_of_the_raised_colour_of_the_app() {
    let mut colors = crate::theme::Theme::cold().c;
    assert!(super::is_dark(&colors), "the cold theme of the app is dark");
    colors.raised = rune::oklch(0.96, 0.01, 258.0);
    assert!(!super::is_dark(&colors), "a light raised colour gives the light theme");
}

#[test]
fn eeschema_remotesymbols_showpanel_shows_the_panel_in_the_schematic_editor_and_hides_it_again() {
    use crate::shell::keymap::{Action, Scope};
    let mut s = State::blank();
    let binding = s.keymap.binding(Action::ToggleRemoteSymbols);
    assert_eq!((binding.id, binding.scope), ("eeschema.RemoteSymbols.showPanel", Scope::Schematic));
    s.set_view(View::Schematic);
    s.run(Action::ToggleRemoteSymbols);
    assert!(s.remote_panel.is_some());
    s.run(Action::ToggleRemoteSymbols);
    assert!(s.remote_panel.is_none());
}

#[test]
fn eeschema_remotesymbols_showpanel_keeps_aui_remote_symbol_show_and_opens_the_panel_with_the_schematic_editor() {
    use crate::shell::keymap::Action;
    let mut s = State::blank();
    assert!(!s.ui.eeschema.aui_remote_symbol_show);
    s.set_view(View::Schematic);
    assert!(s.remote_panel.is_none(), "the panel starts hidden, as the default of the setting says");
    s.run(Action::ToggleRemoteSymbols);
    assert!(s.ui.eeschema.aui_remote_symbol_show, "showing the panel sets the setting");
    let mut next = State::blank();
    next.ui.eeschema.aui_remote_symbol_show = true;
    next.set_view(View::Schematic);
    assert!(next.remote_panel.is_some(), "the next run opens the panel with the schematic editor");
    next.run(Action::ToggleRemoteSymbols);
    assert!(!next.ui.eeschema.aui_remote_symbol_show && next.remote_panel.is_none(), "hiding the panel clears the setting");
}

#[test]
fn eeschema_remotesymbols_showpanel_uses_the_saved_docked_width_of_the_panel() {
    use super::view::{WIDTH, width_of};
    assert_eq!(width_of(-1), WIDTH, "the default of the setting gives the standard width");
    assert_eq!(width_of(400), 400.0);
    assert_eq!(width_of(10), 240.0, "a width below the least is raised");
    assert_eq!(width_of(5000), 640.0, "a width above the greatest is lowered");
}
