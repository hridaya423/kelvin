use std::path::PathBuf;

use kelvin_engine::oauth::token_store::{MemorySecretBackend, SecureTokenStore};
use kelvin_engine::project::library_table::{LibraryTable, LibraryTableType};
use kelvin_engine::remote_provider::client::RemoteProviderClient;
use kelvin_engine::remote_provider::settings::RemoteProviderSettings;
use kelvin_engine::remote_provider::signin::ACCOUNT;
use kelvin_engine::remote_provider::symbol_import::SymbolDownloadManager;
use kelvin_engine::sch::items::base64_encode;
use serde_json::{Value, json};

use super::{Command, Phase, RemotePanel};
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
    let pic = std::path::Path::new(crate::test_ref::demo("pic_programmer/pic_programmer.kicad_pro"));
    let (mut s, directory, _) = shown("place-open", signed_in_provider, false);
    s.install(crate::shell::open::open(pic, s.look(), None).unwrap());
    s.set_view(View::Schematic);
    let replies = download_symbol(&mut s, "PLACE");
    assert_eq!((replies[0]["status"].as_str(), replies[0]["response_to"].as_i64()), (Some("OK"), Some(5)), "{replies:?}");
    assert!(directory.join("libs/symbols/acme_device.kicad_sym").is_file());
    assert!(s.tools.active.is_some(), "the place tool follows the cursor with the downloaded symbol");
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
