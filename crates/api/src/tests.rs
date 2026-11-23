use std::fs;
use std::path::{Path, PathBuf};

use kelvin_engine::core::Engine;
use kelvin_engine::geom::V2;
use kelvin_engine::pcb::item::Drawing;
use kelvin_engine::pcb::shape::ShapeType;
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

fn first_footprint_arc(server: &ApiServer) -> (kelvin_engine::kiid::Kiid, kelvin_engine::kiid::Kiid, V2) {
    let (_, board) = server.engine.design().board.as_ref().expect("the server holds a board");
    board
        .footprints
        .iter()
        .find_map(|footprint| {
            footprint.drawings.iter().find_map(|drawing| match drawing {
                Drawing::Shape(shape) if shape.base.shape == ShapeType::Arc => Some((footprint.uuid, shape.uuid, shape.base.arc_center)),
                _ => None,
            })
        })
        .expect("pic_programmer has a footprint with an arc")
}

fn footprint_arc_center(server: &ApiServer, footprint_id: kelvin_engine::kiid::Kiid, shape_id: kelvin_engine::kiid::Kiid) -> V2 {
    let (_, board) = server.engine.design().board.as_ref().expect("the server holds a board");
    let footprint = board.footprints.iter().find(|footprint| footprint.uuid == footprint_id).expect("the footprint stays");
    footprint
        .drawings
        .iter()
        .find_map(|drawing| match drawing {
            Drawing::Shape(shape) if shape.uuid == shape_id => Some(shape.base.arc_center),
            _ => None,
        })
        .expect("the arc stays")
}

#[test]
fn kelvin_move_items_moves_the_stored_arc_centre_by_the_exact_vector() {
    let directory = pic_programmer_copy("kelvin-move-items");
    let mut server = ApiServer::new(Engine::open(&directory.join("pic_programmer.kicad_pcb")).expect("the board opens"));
    let (footprint_id, shape_id, before) = first_footprint_arc(&server);
    let header = Some(ct::ItemHeader { document: Some(board_document("pic_programmer.kicad_pcb")), container: None, field_mask: None });
    let delta = V2::new(1_234_567, -765_431);
    let request = bc::KelvinMoveItems {
        header: header.clone(),
        items: vec![ct::Kiid { value: footprint_id.to_string() }],
        delta: Some(ct::Vector2 { x_nm: i64::from(delta.x), y_nm: i64::from(delta.y) }),
    };
    let response = send(&mut server, &request);
    assert_eq!(status_of(&response), ApiStatusCode::AsOk as i32);
    assert_eq!(footprint_arc_center(&server, footprint_id, shape_id), before + delta);
    let rotate = bc::KelvinRotateItems {
        header,
        items: vec![ct::Kiid { value: footprint_id.to_string() }],
        center: None,
        angle: Some(ct::Angle { value_degrees: 90.0 }),
        set_orientation: false,
    };
    assert_eq!(status_of(&send(&mut server, &rotate)), ApiStatusCode::AsOk as i32);
    let _ = fs::remove_dir_all(&directory);
}

#[test]
fn kelvin_get_arc_centers_answers_the_stored_centre_of_each_arc_shape() {
    let directory = pic_programmer_copy("kelvin-arc-centers");
    let mut server = ApiServer::new(Engine::open(&directory.join("pic_programmer.kicad_pcb")).expect("the board opens"));
    let (_, shape_id, center) = first_footprint_arc(&server);
    let header = Some(ct::ItemHeader { document: Some(board_document("pic_programmer.kicad_pcb")), container: None, field_mask: None });
    let response = send(&mut server, &bc::KelvinGetArcCenters { header });
    assert_eq!(status_of(&response), ApiStatusCode::AsOk as i32);
    let answer = unpack_any::<bc::KelvinArcCentersResponse>(&response.message.expect("the response has a message")).expect("an arc centre response");
    let found = answer.arcs.iter().find(|arc| arc.id.as_ref().is_some_and(|id| id.value == shape_id.to_string())).expect("the arc is listed");
    let stored = found.center.as_ref().expect("the arc has a centre");
    assert_eq!((stored.x_nm, stored.y_nm), (i64::from(center.x), i64::from(center.y)));
    let _ = fs::remove_dir_all(&directory);
}

fn inject(server: &mut ApiServer, document: &str, severity: bc::DrcSeverity, message: &str, items: Vec<ct::Kiid>) -> ApiResponse {
    let request = bc::InjectDrcError { board: Some(board_document(document)), severity: severity as i32, message: message.to_string(), position: Some(ct::Vector2 { x_nm: 12_500_000, y_nm: -4_000_000 }), items };
    send(server, &request)
}

#[test]
fn inject_drc_error_stores_a_generic_error_or_warning_marker_and_answers_its_uuid() {
    use kelvin_engine::pcb::drc::code::DrcCode;
    use kelvin_engine::pcb::drc::report::MarkerLayer;
    use kelvin_engine::settings::layer_ids::{LAYER_DRC_ERROR, LAYER_DRC_WARNING};
    let directory = pic_programmer_copy("inject-drc");
    let board_file = directory.join("pic_programmer.kicad_pcb");
    let mut server = ApiServer::new(Engine::open(&board_file).expect("the board opens"));
    let footprint = server.engine.design().board.as_ref().expect("a board").1.footprints[0].uuid;
    let before = fs::read_to_string(&board_file).expect("the board file is read");
    let items = vec![ct::Kiid { value: footprint.to_string() }];
    let error = inject(&mut server, "pic_programmer.kicad_pcb", bc::DrcSeverity::DrsError, "Component is on the wrong side", items.clone());
    assert_eq!(status_of(&error), ApiStatusCode::AsOk as i32);
    let first = unpack_any::<bc::InjectDrcErrorResponse>(&error.message.expect("a message")).expect("an inject response").marker.expect("a marker uuid").value;
    let warning = inject(&mut server, "pic_programmer.kicad_pcb", bc::DrcSeverity::DrsWarning, "Check the footprint", Vec::new());
    let second = unpack_any::<bc::InjectDrcErrorResponse>(&warning.message.expect("a message")).expect("an inject response").marker.expect("a marker uuid").value;
    assert_ne!(first, second);
    let markers = server.engine.injected_drc_markers();
    assert_eq!(markers.len(), 2);
    assert_eq!(markers[0].0.to_string(), first);
    let (a, b) = (&markers[0].1, &markers[1].1);
    assert_eq!((a.code, a.message.as_str(), a.items.clone(), a.position), (DrcCode::GenericError, "Component is on the wrong side", vec![footprint], V2::new(12_500_000, -4_000_000)));
    assert_eq!((b.code, b.message.as_str(), b.items.len()), (DrcCode::GenericWarning, "Check the footprint", 0));
    assert_eq!(a.layer, MarkerLayer::Board(kelvin_engine::pcb::layer::PcbLayerId(LAYER_DRC_ERROR)));
    assert_eq!(b.layer, MarkerLayer::Board(kelvin_engine::pcb::layer::PcbLayerId(LAYER_DRC_WARNING)));
    assert_eq!(fs::read_to_string(&board_file).expect("the board file is read"), before, "a marker is not part of the board file");
    let _ = fs::remove_dir_all(&directory);
}

#[test]
fn inject_drc_error_for_a_board_that_is_not_open_is_a_bad_request_and_stores_nothing() {
    let directory = pic_programmer_copy("inject-drc-other");
    let mut server = ApiServer::new(Engine::open(&directory.join("pic_programmer.kicad_pcb")).expect("the board opens"));
    let response = inject(&mut server, "other.kicad_pcb", bc::DrcSeverity::DrsError, "x", Vec::new());
    assert_eq!(status_of(&response), ApiStatusCode::AsBadRequest as i32);
    assert!(server.engine.injected_drc_markers().is_empty());
    let _ = fs::remove_dir_all(&directory);
}

#[test]
fn run_action_answers_ok_for_a_name_that_the_editor_knows_invalid_for_another_and_posts_only_the_known() {
    use kelvin_engine::core::AppRequest;
    let directory = pic_programmer_copy("run-action");
    let mut server = ApiServer::new(Engine::open(&directory.join("pic_programmer.kicad_pcb")).expect("the board opens"));
    let run = |server: &mut ApiServer, name: &str| {
        let response = send(server, &cmd::RunAction { action: name.to_string() });
        (status_of(&response), response.message.and_then(|message| unpack_any::<cmd::RunActionResponse>(&message)).map(|answer| answer.status))
    };
    assert_eq!(run(&mut server, "common.Control.zoomFitScreen").0, ApiStatusCode::AsUnimplemented as i32, "a headless server has no editor");
    server.engine.host_app(|name| name == "common.Control.zoomFitScreen");
    assert_eq!(run(&mut server, "common.Control.zoomFitScreen"), (ApiStatusCode::AsOk as i32, Some(cmd::RunActionStatus::RasOk as i32)));
    assert_eq!(run(&mut server, "pcbnew.NoSuchAction"), (ApiStatusCode::AsOk as i32, Some(cmd::RunActionStatus::RasInvalid as i32)));
    assert_eq!(server.engine.take_app_requests(), vec![AppRequest::RunAction("common.Control.zoomFitScreen".to_string())]);
    let _ = fs::remove_dir_all(&directory);
}

#[test]
fn interactive_move_items_posts_the_items_that_exist_and_refuses_when_none_exists() {
    use kelvin_engine::core::AppRequest;
    let directory = pic_programmer_copy("interactive-move");
    let mut server = ApiServer::new(Engine::open(&directory.join("pic_programmer.kicad_pcb")).expect("the board opens"));
    let footprint = server.engine.design().board.as_ref().expect("a board").1.footprints[0].uuid;
    let ask = |server: &mut ApiServer, ids: Vec<String>| {
        let items = ids.into_iter().map(|value| ct::Kiid { value }).collect();
        send(server, &bc::InteractiveMoveItems { board: Some(board_document("pic_programmer.kicad_pcb")), items })
    };
    assert_eq!(status_of(&ask(&mut server, vec![footprint.to_string()])), ApiStatusCode::AsUnimplemented as i32, "a headless server has no editor");
    server.engine.host_app(|_| false);
    let response = ask(&mut server, vec!["00000000-0000-4000-8000-000000000001".to_string()]);
    assert_eq!(status_of(&response), ApiStatusCode::AsBadRequest as i32);
    assert_eq!(response.status.expect("a status").error_message, "None of the given items exist on the board");
    assert_eq!(status_of(&ask(&mut server, vec![footprint.to_string(), "00000000-0000-4000-8000-000000000001".to_string()])), ApiStatusCode::AsOk as i32);
    assert_eq!(server.engine.take_app_requests(), vec![AppRequest::MoveItems(vec![footprint])]);
    let _ = fs::remove_dir_all(&directory);
}
