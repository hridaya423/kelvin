use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::Path;

use serde_json::json;

use super::scenes::{configured, entry};
use super::{ACCOUNT, settings_of, status_of, title_of};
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
fn the_form_opens_on_the_stored_settings_and_save_writes_them_back() {
    let mut s = State::blank();
    let tokens = configured(&mut s);
    s.open_remote_symbols_with(tokens);
    let open = dialog(&s);
    assert_eq!((open.selected, open.name.text.as_str(), open.prefix.text.as_str()), (Some(0), "Example Parts", "parts"));
    assert_eq!((title_of(&open.settings.providers[0]).as_str(), status_of(&open.settings.providers[0]).as_str()), ("Example Parts", "Signed in as maker@example.test"));
    assert_eq!((title_of(&open.settings.providers[1]).as_str(), status_of(&open.settings.providers[1]).as_str()), ("library.example.test", "Not signed in"));
    assert_eq!(open.prefix_hint(), "Creates parts_symbols, parts_fp, parts_3d and so on.");
    s.remote_symbols.as_mut().unwrap().prefix.replace_text("  vendor  ");
    s.remote_symbols_global(true);
    s.remote_symbols.as_mut().unwrap().name.replace_text("Renamed");
    s.remote_symbols_name_edited();
    s.remote_symbols_ok();
    assert!(s.remote_symbols.is_none());
    let saved = settings_of(&s.ui.eeschema);
    assert_eq!((saved.library_prefix.as_str(), saved.add_to_global_table, saved.providers[0].display_name_override.as_str()), ("vendor", true, "Renamed"));
}

#[test]
fn status_words_are_plain() {
    let status = |value: &str| status_of(&entry("https://a.example.test", "", "", value));
    assert_eq!(
        (status("signed_in").as_str(), status("signed_out").as_str(), status("").as_str(), status("expired").as_str(), status("rate_limited").as_str()),
        ("Signed in", "Not signed in", "Not signed in", "Session expired", "Rate limited")
    );
}

#[test]
fn save_names_the_empty_field_next_to_it_and_keeps_the_form() {
    let mut s = State::blank();
    s.open_remote_symbols();
    s.remote_symbols.as_mut().unwrap().prefix.replace_text(" ");
    s.remote_symbols.as_mut().unwrap().destination.replace_text("");
    s.remote_symbols_ok();
    let open = dialog(&s);
    assert_eq!((open.prefix_error.as_deref(), open.destination_error.as_deref()), (Some("Enter a library prefix."), Some("Choose a folder for the downloaded libraries.")));
    assert!(s.remote_symbols.is_some());
    s.remote_symbols_choose_destination(Path::new("C:/libs"));
    assert!(dialog(&s).destination_error.is_none());
}

#[test]
fn adding_a_provider_selects_it_names_it_from_the_provider_and_a_known_address_only_selects() {
    let mut s = State::blank();
    s.open_remote_symbols();
    s.remote_symbols_add();
    assert_eq!(dialog(&s).address_error.as_deref(), Some("Enter the address of the provider."));
    let base = serve_metadata();
    s.remote_symbols.as_mut().unwrap().address.replace_text(&format!(" {base} "));
    s.remote_symbols_add();
    let open = dialog(&s);
    assert_eq!((open.settings.providers.len(), open.selected, open.address.text.as_str(), open.address_error.as_deref()), (1, Some(0), "", None));
    assert_eq!(open.settings.providers[0].metadata_url, base);
    assert_eq!((open.settings.providers[0].display_name_override.as_str(), open.name.text.as_str()), ("Local Parts", "Local Parts"));
    assert_eq!(open.row_notice, Some(("Details refreshed from the provider.".to_owned(), false)));
    s.remote_symbols.as_mut().unwrap().address.replace_text(&base);
    s.remote_symbols_add();
    assert_eq!(dialog(&s).settings.providers.len(), 1);
    s.remote_symbols_remove();
    assert!(dialog(&s).settings.providers.is_empty() && dialog(&s).selected.is_none() && dialog(&s).settings.last_used_provider_id.is_empty());
}

#[test]
fn a_provider_that_cannot_be_reached_stays_in_the_list_with_the_error_at_its_row() {
    let mut s = State::blank();
    s.open_remote_symbols();
    s.remote_symbols.as_mut().unwrap().address.replace_text("http://127.0.0.1:9/");
    s.remote_symbols_add();
    let open = dialog(&s);
    assert_eq!((open.settings.providers.len(), open.selected, title_of(&open.settings.providers[0]).as_str()), (1, Some(0), "127.0.0.1:9"));
    assert!(open.row_notice.as_ref().is_some_and(|(_, error)| *error));
    assert!(!open.refreshing);
}

#[test]
fn selecting_the_open_row_again_closes_it_and_sign_out_deletes_the_tokens() {
    let mut s = State::blank();
    let tokens = configured(&mut s);
    s.open_remote_symbols_with(tokens);
    let id = dialog(&s).settings.providers[0].provider_id.clone();
    assert!(dialog(&s).tokens.load_tokens(&id, ACCOUNT).is_some());
    s.remote_symbols_sign_out();
    assert!(dialog(&s).tokens.load_tokens(&id, ACCOUNT).is_none());
    assert_eq!(status_of(&dialog(&s).settings.providers[0]), "Not signed in");
    s.remote_symbols_select(0);
    assert_eq!(dialog(&s).selected, None);
    s.remote_symbols_select(1);
    assert_eq!(dialog(&s).selected, Some(1));
}

#[test]
fn reset_restores_the_folder_and_prefix_and_keeps_the_providers() {
    let mut s = State::blank();
    let tokens = configured(&mut s);
    s.open_remote_symbols_with(tokens);
    s.remote_symbols_reset();
    let open = dialog(&s);
    assert_eq!((open.prefix.text.as_str(), open.destination.text.as_str(), open.settings.providers.len()), ("remote", "${KIPRJMOD}/RemoteLibrary", 2));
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
