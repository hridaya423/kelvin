use std::fs;
use std::path::{Path, PathBuf};

use kelvin_engine::core::Engine;
use prost::Message;

use crate::kiapi::board::commands as bc;
use crate::kiapi::common::commands as cmd;
use crate::kiapi::common::types as ct;
use crate::kiapi::common::{ApiRequest, ApiRequestHeader, ApiResponse, ApiStatusCode};
use crate::server::ApiServer;
use crate::utils::{pack_any, unpack_any};

fn send<M: prost::Name>(server: &mut ApiServer, message: &M) -> ApiResponse {
    let header = Some(ApiRequestHeader { kicad_token: server.token().to_string(), client_name: "test".to_string() });
    let bytes = ApiRequest { header, message: Some(pack_any(message)) }.encode_to_vec();
    ApiResponse::decode(server.handle(&bytes).as_slice()).expect("the response decodes")
}

fn status_of(response: &ApiResponse) -> i32 {
    response.status.as_ref().expect("the response has a status").status
}

fn copy_dir(source: &Path, target: &Path) {
    fs::create_dir_all(target).expect("the target folder is created");
    for entry in fs::read_dir(source).expect("the source folder is read").flatten() {
        let path = entry.path();
        if path.is_dir() {
            copy_dir(&path, &target.join(entry.file_name()));
        } else {
            fs::copy(&path, target.join(entry.file_name())).expect("the file is copied");
        }
    }
}

fn pic_programmer_copy(name: &str) -> PathBuf {
    let source = PathBuf::from(std::env::var("KELVIN_REF").expect("KELVIN_REF is set in .cargo/config.toml")).join("kicad/demos/pic_programmer");
    let directory = std::env::temp_dir().join(format!("kelvin-api-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&directory);
    copy_dir(&source, &directory);
    directory
}

fn board_document(name: &str) -> ct::DocumentSpecifier {
    ct::DocumentSpecifier {
        r#type: ct::DocumentType::DoctypePcb as i32,
        project: None,
        identifier: Some(ct::document_specifier::Identifier::BoardFilename(name.to_string())),
    }
}

fn binary_path(server: &mut ApiServer, name: &str) -> String {
    let response = send(server, &cmd::GetKiCadBinaryPath { binary_name: name.to_string() });
    assert_eq!(status_of(&response), ApiStatusCode::AsOk as i32);
    unpack_any::<cmd::PathResponse>(&response.message.expect("the response has a message")).expect("a path response").path
}

#[test]
fn the_binary_path_of_a_file_beside_the_program_is_that_file() {
    let program = std::env::current_exe().expect("the test program has a path");
    let mut server = ApiServer::new(Engine::empty());
    let found = binary_path(&mut server, &program.file_name().expect("a file name").to_string_lossy());
    assert_eq!(Path::new(&found), program.as_path());
}

#[test]
fn a_binary_that_does_not_exist_answers_its_short_name_with_the_extension_of_the_system() {
    let mut server = ApiServer::new(Engine::empty());
    let found = binary_path(&mut server, "no-such-kicad-program.bat");
    let expected = if cfg!(windows) { "no-such-kicad-program.exe" } else { "no-such-kicad-program.bat" };
    assert_eq!(found, expected);
}

#[test]
fn save_document_writes_the_changed_board_to_its_file() {
    let directory = pic_programmer_copy("save-document");
    let board_file = directory.join("pic_programmer.kicad_pcb");
    let mut server = ApiServer::new(Engine::open(&board_file).expect("the board opens"));
    let document = board_document("pic_programmer.kicad_pcb");
    let origin = ct::Vector2 { x_nm: 1_234_567, y_nm: -7_654_321 };
    let set = bc::SetBoardOrigin { board: Some(document.clone()), r#type: bc::BoardOriginType::BotGrid as i32, origin: Some(origin) };
    assert_eq!(status_of(&send(&mut server, &set)), ApiStatusCode::AsOk as i32);
    let before = fs::read_to_string(&board_file).expect("the board file is read");
    assert!(!before.contains("(grid_origin 1.234567 -7.654321)"));
    let save = cmd::SaveDocument { document: Some(document) };
    assert_eq!(status_of(&send(&mut server, &save)), ApiStatusCode::AsOk as i32);
    let after = fs::read_to_string(&board_file).expect("the board file is read");
    assert!(after.contains("(grid_origin 1.234567 -7.654321)"));
    let _ = fs::remove_dir_all(&directory);
}

#[test]
fn save_document_of_a_board_that_is_not_open_is_a_bad_request_and_writes_nothing() {
    let directory = pic_programmer_copy("save-other");
    let board_file = directory.join("pic_programmer.kicad_pcb");
    let mut server = ApiServer::new(Engine::open(&board_file).expect("the board opens"));
    let before = fs::read_to_string(&board_file).expect("the board file is read");
    let save = cmd::SaveDocument { document: Some(board_document("other.kicad_pcb")) };
    let response = send(&mut server, &save);
    assert_eq!(status_of(&response), ApiStatusCode::AsBadRequest as i32);
    assert_eq!(response.status.expect("a status").error_message, "the requested document other.kicad_pcb is not open");
    assert_eq!(fs::read_to_string(&board_file).expect("the board file is read"), before);
    let _ = fs::remove_dir_all(&directory);
}
