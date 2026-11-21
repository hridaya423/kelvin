use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::Path;

use kelvin_engine::remote_provider::settings::RemoteProviderSettings;
use serde_json::json;

use super::scenes::{configured, entry};
use super::{ACCOUNT, settings_of};
use crate::shell::State;

fn dialog(s: &State) -> &super::RemoteSymbols {
    s.remote_symbols.as_ref().expect("open")
}

fn serve_metadata() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a free local port");
    let base = format!("http://127.0.0.1:{}", listener.local_addr().unwrap().port());
    let body = json!({
        "provider_name": "Local Parts",
        "provider_version": "1.0.0",
        "api_base_url": format!("{base}/api"),
        "panel_url": format!("{base}/app"),
        "auth": { "type": "none" },
        "capabilities": { "web_ui_v1": true, "parts_v1": true, "direct_downloads_v1": true },
        "max_download_bytes": 1048576,
        "supported_asset_types": ["symbol", "footprint"],
        "parts": { "endpoint_template": "/v1/parts/{part_id}" },
        "allow_insecure_localhost": true,
    })
    .to_string();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { return };
            let mut request = [0u8; 2048];
            let _ = stream.read(&mut request);
            let reply = format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
            let _ = stream.write_all(reply.as_bytes());
        }
    });
    base
}

#[test]
fn the_dialog_opens_on_the_stored_settings_and_ok_writes_them_back() {
    let mut s = State::blank();
    let tokens = configured(&mut s);
    s.open_remote_symbols_with(tokens);
    let open = dialog(&s);
    assert_eq!((open.selected, open.url.text.as_str(), open.name.text.as_str()), (Some(0), "https://parts.example.test/.well-known/kicad-remote-provider", "Example Parts"));
    assert_eq!((open.account().as_str(), open.auth_status().as_str(), open.prefix.text.as_str()), ("maker@example.test", "signed_in", "parts"));
    assert_eq!(open.prefix_hint(), "Will create libraries like parts_symbols, parts_fp, parts_3d, etc.");
    s.remote_symbols.as_mut().unwrap().prefix.replace_text("  vendor  ");
    s.remote_symbols_global(true);
    s.remote_symbols.as_mut().unwrap().name.replace_text("Renamed");
    s.remote_symbols_ok();
    assert!(s.remote_symbols.is_none());
    let saved = settings_of(&s.ui.eeschema);
    assert_eq!((saved.library_prefix.as_str(), saved.add_to_global_table, saved.providers[0].display_name_override.as_str()), ("vendor", true, "Renamed"));
}

#[test]
fn ok_refuses_an_empty_destination_or_prefix_and_keeps_the_dialog() {
    let mut s = State::blank();
    s.open_remote_symbols();
    s.remote_symbols.as_mut().unwrap().prefix.replace_text(" ");
    s.remote_symbols_ok();
    assert_eq!(dialog(&s).notice, Some(("Please enter a library prefix.".to_owned(), true)));
    s.remote_symbols.as_mut().unwrap().destination.replace_text("");
    s.remote_symbols_ok();
    assert_eq!(dialog(&s).notice, Some(("Please choose a destination directory.".to_owned(), true)));
    assert!(s.remote_symbols.is_some());
}

#[test]
fn add_update_remove_and_reset_edit_the_provider_list() {
    let mut s = State::blank();
    s.open_remote_symbols();
    s.remote_symbols_add();
    assert_eq!(dialog(&s).notice, Some(("Enter a provider metadata URL first.".to_owned(), true)));
    s.remote_symbols.as_mut().unwrap().url.replace_text(" HTTPS://Parts.Example.test/ ");
    s.remote_symbols.as_mut().unwrap().name.replace_text("Parts");
    s.remote_symbols_add();
    let open = dialog(&s);
    assert_eq!((open.settings.providers.len(), open.selected, open.auth_status().as_str()), (1, Some(0), "signed_out"));
    assert_eq!(open.label_of(0), "Parts  [HTTPS://Parts.Example.test/]");
    assert_eq!(open.settings.providers[0].provider_id, RemoteProviderSettings::create_provider_id("https://parts.example.test"));
    s.remote_symbols.as_mut().unwrap().name.replace_text("");
    s.remote_symbols_add();
    assert_eq!(dialog(&s).settings.providers.len(), 1);
    assert_eq!(dialog(&s).label_of(0), "HTTPS://Parts.Example.test/");
    s.remote_symbols_remove();
    assert!(dialog(&s).settings.providers.is_empty() && dialog(&s).selected.is_none() && dialog(&s).settings.last_used_provider_id.is_empty());
    s.remote_symbols.as_mut().unwrap().prefix.replace_text("other");
    s.remote_symbols_reset();
    assert_eq!(dialog(&s).prefix.text, "remote");
}

#[test]
fn sign_out_deletes_the_tokens_and_clears_the_account() {
    let mut s = State::blank();
    let tokens = configured(&mut s);
    s.open_remote_symbols_with(tokens);
    let id = dialog(&s).settings.providers[0].provider_id.clone();
    assert!(dialog(&s).tokens.load_tokens(&id, ACCOUNT).is_some());
    s.remote_symbols_sign_out();
    assert!(dialog(&s).tokens.load_tokens(&id, ACCOUNT).is_none());
    assert_eq!((dialog(&s).account().as_str(), dialog(&s).auth_status().as_str()), ("Not signed in", "signed_out"));
}

#[test]
fn refresh_reads_the_provider_name_from_a_local_server_and_reports_a_failure() {
    let mut s = State::blank();
    s.open_remote_symbols();
    let base = serve_metadata();
    let mut settings = RemoteProviderSettings::default();
    settings.providers.push(entry(&base, "", "", "signed_out"));
    settings.providers.push(entry("http://127.0.0.1:9/", "", "", "signed_out"));
    let open = s.remote_symbols.as_mut().unwrap();
    open.settings = settings;
    open.selected = Some(0);
    s.remote_symbols_refresh();
    assert_eq!(dialog(&s).notice, Some(("Provider metadata refreshed.".to_owned(), false)), "{:?}", dialog(&s).notice);
    assert_eq!(dialog(&s).name.text, "Local Parts");
    s.remote_symbols_select(1);
    s.remote_symbols_refresh();
    assert!(dialog(&s).notice.as_ref().is_some_and(|(_, error)| *error));
    assert!(!dialog(&s).refreshing);
}

#[test]
fn a_destination_inside_the_project_is_kept_relative_to_it() {
    let mut s = State::blank();
    s.open_remote_symbols();
    let root = std::env::temp_dir().join("kelvin-remote-project");
    s.remote_symbols.as_mut().unwrap().project_dir = Some(root.clone());
    s.remote_symbols_choose_destination(&root.join("libs").join("remote"));
    assert_eq!(dialog(&s).destination.text, "${KIPRJMOD}/libs/remote");
    s.remote_symbols_choose_destination(&root);
    assert_eq!(dialog(&s).destination.text, "${KIPRJMOD}");
    s.remote_symbols_choose_destination(Path::new("C:/elsewhere/libs"));
    assert_eq!(dialog(&s).destination.text, "C:/elsewhere/libs");
}
