use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::{env, fs};

use kelvin_api::kiapi::common::commands as cmd;
use kelvin_api::kiapi::common::project as cp;
use kelvin_api::kiapi::common::types as ct;
use kelvin_api::kiapi::common::ApiStatusCode;
use kelvin_api::nng::RequestClient;
use kelvin_api::server::ApiServer;
use kelvin_engine::core::Engine;

use super::{error, ok, request, Snapshot, Tally};

const SET_VARIABLES_BOARD_LIMIT: u64 = 300_000;
const VARIABLES_EXPANDED: usize = 5;

pub fn config_home() -> PathBuf {
    let base = env::var("TMP").unwrap_or_else(|_| env::temp_dir().to_string_lossy().into_owned());
    PathBuf::from(base).join("ipc-api-config")
}

fn project_document() -> ct::DocumentSpecifier {
    ct::DocumentSpecifier { r#type: ct::DocumentType::DoctypeProject as i32, project: None, identifier: None }
}

fn pcb_document(snapshot: &Snapshot) -> ct::DocumentSpecifier {
    let name = snapshot.path.file_name().expect("a board file").to_string_lossy().into_owned();
    ct::DocumentSpecifier {
        r#type: ct::DocumentType::DoctypePcb as i32,
        project: None,
        identifier: Some(ct::document_specifier::Identifier::BoardFilename(name)),
    }
}

fn saved_variables(project_file: &Path) -> Option<BTreeMap<String, String>> {
    let text = fs::read_to_string(project_file).ok()?;
    let json: serde_json::Value = serde_json::from_str(&text).ok()?;
    let members = json.get("text_variables").and_then(|value| value.as_object());
    Some(members.map_or_else(BTreeMap::new, |members| {
        members.iter().filter_map(|(name, value)| Some((name.clone(), value.as_str()?.to_string()))).collect()
    }))
}

fn unhandled(token: &str, request_name: &str) -> kelvin_api::kiapi::common::ApiResponse {
    error(token, ApiStatusCode::AsUnhandled, &format!("no handler available for request of type kiapi.common.commands.{request_name}"))
}

pub fn run_read_only(tally: &mut Tally, client: &mut RequestClient, name: &str, snapshot: &Snapshot, token: &str) {
    let project_file = snapshot.path.with_extension("kicad_pro");
    let variables = saved_variables(&project_file);
    let mut send = |label: &str, bytes: Vec<u8>, expected| {
        let got = client.request(&bytes).unwrap_or_else(|e| panic!("{name}: {label}: {e}"));
        tally.response(name, label, &got, &expected);
    };

    let get = cmd::GetTextVariables { document: Some(project_document()) };
    match &variables {
        Some(variables) => {
            let expected = cp::TextVariables { variables: variables.clone().into_iter().collect() };
            send("GetTextVariables", request(token, &get), ok(token, &expected));
        }
        None => send("GetTextVariables (no project)", request(token, &get), error(token, ApiStatusCode::AsNotReady, "no valid project is loaded, cannot get text variables")),
    }
    let get_pcb = cmd::GetTextVariables { document: Some(pcb_document(snapshot)) };
    send("GetTextVariables (board)", request(token, &get_pcb), unhandled(token, "GetTextVariables"));

    let project_name = if variables.is_some() { snapshot.project_name.clone() } else { String::new() };
    let plain_variables: Vec<(&String, &String)> = variables
        .iter()
        .flatten()
        .filter(|(name, value)| !value.contains("${") && !value.contains("@{") && !value.contains('\\') && !name.contains(['$', '{', '}', '@']))
        .take(VARIABLES_EXPANDED)
        .collect();
    let mut text = vec!["${PROJECTNAME}".to_string(), "$(PROJECTNAME)".to_string(), "${NO_SUCH_VARIABLE_FOR_THE_GATE}".to_string(), "no variable".to_string()];
    let mut text_expanded = vec![project_name.clone(), "$(PROJECTNAME)".to_string(), "${NO_SUCH_VARIABLE_FOR_THE_GATE}".to_string(), "no variable".to_string()];
    let mut text_with_environment = text_expanded.clone();
    text_with_environment[1] = project_name.clone();
    for (variable, value) in &plain_variables {
        text.push(format!("a${{{variable}}}b"));
        text_expanded.push(format!("a{value}b"));
        text_with_environment.push(format!("a{value}b"));
    }
    for (expand_env_vars, expected_text, label) in [(false, text_expanded, "ExpandTextVariables"), (true, text_with_environment, "ExpandTextVariables (environment)")] {
        let expand = cmd::ExpandTextVariables { document: Some(project_document()), text: text.clone(), expand_env_vars };
        send(label, request(token, &expand), ok(token, &cmd::ExpandTextVariablesResponse { text: expected_text }));
    }
    let file_name = snapshot.path.file_name().expect("a board file").to_string_lossy().into_owned();
    let board_project_name = snapshot.path.file_stem().expect("a board file").to_string_lossy().into_owned();
    let board_text = vec!["${FILENAME}|${PROJECTNAME}|${VARIANT}".to_string(), "${NO_SUCH_VARIABLE_FOR_THE_GATE}".to_string(), "$(PROJECTNAME)".to_string()];
    for (expand_env_vars, last, label) in [(false, "$(PROJECTNAME)".to_string(), "ExpandTextVariables (board)"), (true, board_project_name.clone(), "ExpandTextVariables (board, environment)")] {
        let expand = cmd::ExpandTextVariables { document: Some(pcb_document(snapshot)), text: board_text.clone(), expand_env_vars };
        let expected = vec![format!("{file_name}|{board_project_name}|"), "${NO_SUCH_VARIABLE_FOR_THE_GATE}".to_string(), last];
        send(label, request(token, &expand), ok(token, &cmd::ExpandTextVariablesResponse { text: expected }));
    }
    let other = ct::DocumentSpecifier {
        r#type: ct::DocumentType::DoctypePcb as i32,
        project: None,
        identifier: Some(ct::document_specifier::Identifier::BoardFilename("other.kicad_pcb".to_string())),
    };
    let expand_other = cmd::ExpandTextVariables { document: Some(other), text: vec!["x".to_string()], expand_env_vars: false };
    send("ExpandTextVariables (other board)", request(token, &expand_other), error(token, ApiStatusCode::AsBadRequest, "the requested document other.kicad_pcb is not open"));

    for (identifier, message) in [
        ("", "plugin identifier is missing"),
        ("plugin", "plugin identifier is invalid"),
        ("com.plugin", "plugin identifier is invalid"),
        ("c.example.plugin", "plugin identifier is invalid"),
        ("com.-example.plugin", "plugin identifier is invalid"),
        ("com.example.plugin-", "plugin identifier is invalid"),
        ("com.exa mple.plugin", "plugin identifier is invalid"),
        ("com.example.plugin.", "plugin identifier is invalid"),
    ] {
        let path = cmd::GetPluginSettingsPath { identifier: identifier.to_string() };
        send(&format!("GetPluginSettingsPath {identifier:?}"), request(token, &path), error(token, ApiStatusCode::AsBadRequest, message));
    }
    for identifier in ["com.example.plugin", "org.kicad.a-b.c1", "io.github.user.tool-2.x"] {
        let expected = config_home().join("10.0").join("plugins").join(identifier);
        let path = cmd::GetPluginSettingsPath { identifier: identifier.to_string() };
        let response = cmd::StringResponse { response: expected.to_string_lossy().into_owned() };
        send(&format!("GetPluginSettingsPath {identifier:?}"), request(token, &path), ok(token, &response));
    }
}

pub fn run_set_variables(tally: &mut Tally, name: &str, copy: &Path, scratch: &Path) {
    if fs::metadata(copy).map_or(u64::MAX, |meta| meta.len()) > SET_VARIABLES_BOARD_LIMIT {
        return;
    }
    let _ = fs::remove_dir_all(scratch);
    fs::create_dir_all(scratch).expect("the scratch directory is created");
    let board = scratch.join(copy.file_name().expect("a board file"));
    for extension in ["kicad_pcb", "kicad_pro"] {
        let source = copy.with_extension(extension);
        if source.exists() {
            fs::copy(&source, board.with_extension(extension)).expect("the board files are copied");
        }
    }
    let Ok(engine) = Engine::open(&board) else { return };
    let mut api = ApiServer::new(engine);
    let token = api.token().to_string();
    let project_file = board.with_extension("kicad_pro");
    let before = saved_variables(&project_file);
    let set = |variables: &[(&str, &str)], merge_mode: ct::MapMergeMode| cmd::SetTextVariables {
        document: Some(project_document()),
        variables: Some(cp::TextVariables { variables: variables.iter().map(|(name, value)| (name.to_string(), value.to_string())).collect() }),
        merge_mode: merge_mode as i32,
    };
    let Some(before) = before else {
        let response = api.handle(&request(&token, &set(&[("A", "1")], ct::MapMergeMode::MmmMerge)));
        tally.response(name, "SetTextVariables (no project)", &response, &error(&token, ApiStatusCode::AsNotReady, "no valid project is loaded, cannot set text variables"));
        let _ = fs::remove_dir_all(scratch);
        return;
    };

    let merged: Vec<(&str, &str)> = vec![("GATE_A", "1"), ("GATE B", "two ${GATE_A}"), ("", "empty name")];
    let response = api.handle(&request(&token, &set(&merged, ct::MapMergeMode::MmmMerge)));
    tally.response(name, "SetTextVariables (merge)", &response, &ok(&token, &()));
    let mut expected = before.clone();
    expected.extend(merged.iter().map(|(name, value)| (name.to_string(), value.to_string())));
    let saved = saved_variables(&project_file);
    tally.check(name, "SetTextVariables (merge, saved file)", saved.as_ref() == Some(&expected), || format!("saved {saved:?}, expected {expected:?}"));
    let get = api.handle(&request(&token, &cmd::GetTextVariables { document: Some(project_document()) }));
    let expected_get = ok(&token, &cp::TextVariables { variables: expected.clone().into_iter().collect() });
    tally.response(name, "GetTextVariables (after merge)", &get, &expected_get);

    let replaced: Vec<(&str, &str)> = vec![("GATE_Z", "9")];
    let response = api.handle(&request(&token, &set(&replaced, ct::MapMergeMode::MmmReplace)));
    tally.response(name, "SetTextVariables (replace)", &response, &ok(&token, &()));
    let expected: BTreeMap<String, String> = [("GATE_Z".to_string(), "9".to_string())].into();
    let saved = saved_variables(&project_file);
    tally.check(name, "SetTextVariables (replace, saved file)", saved.as_ref() == Some(&expected), || format!("saved {saved:?}, expected {expected:?}"));
    let _ = fs::remove_dir_all(scratch);
}
