use std::fs;
use std::path::{Path, PathBuf};

use kelvin_engine::core::Engine;
use kelvin_engine::geom::V2;
use kelvin_engine::pcb::drc::code::DrcCode;
use kelvin_engine::pcb::item::Drawing;
use kelvin_engine::pcb::shape::ShapeType;
use kelvin_engine::settings::layer_ids::{LAYER_DRC_ERROR, LAYER_DRC_WARNING};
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
    assert_eq!(server.engine.take_app_requests(), vec![AppRequest::MoveItems { ids: vec![footprint], client: "test".to_string() }]);
    let _ = fs::remove_dir_all(&directory);
}

#[test]
fn a_move_that_the_editor_stages_for_a_client_is_one_undo_entry_at_the_end_of_the_commit_and_none_before() {
    use kelvin_engine::core::Call;
    let directory = pic_programmer_copy("staged-move");
    let mut server = ApiServer::new(Engine::open(&directory.join("pic_programmer.kicad_pcb")).expect("the board opens"));
    let footprint = server.engine.design().board.as_ref().expect("a board").1.footprints[0].uuid;
    let position = |server: &ApiServer| server.engine.design().board.as_ref().expect("a board").1.footprints[0].pos;
    let start = position(&server);
    let header = || Some(ct::ItemHeader { document: Some(board_document("pic_programmer.kicad_pcb")), container: None, field_mask: None });
    let step = |server: &mut ApiServer| server.stage_call("test", Call { command: "item.move".to_string(), args: serde_json::json!({ "ids": [footprint.to_string()], "dx": 1_000_000, "dy": 0 }) });
    let begin = send(&mut server, &cmd::BeginCommit { header: header() });
    assert_eq!(status_of(&begin), ApiStatusCode::AsOk as i32, "{:?}", begin.status);
    let id = unpack_any::<cmd::BeginCommitResponse>(begin.message.as_ref().expect("a message")).expect("the response unpacks").id.expect("a commit id");
    let depth = server.engine.undo_depth();
    assert!(step(&mut server));
    assert_eq!((server.staged_calls(), server.engine.undo_depth(), position(&server)), (1, depth, start), "the move waits in the commit of the client");
    let end = |server: &mut ApiServer, action: cmd::CommitAction| send(server, &cmd::EndCommit { header: header(), id: Some(id.clone()), action: action as i32, message: "Moved by script".to_string() });
    assert_eq!(status_of(&end(&mut server, cmd::CommitAction::CmaCommit)), ApiStatusCode::AsOk as i32);
    assert_eq!((server.staged_calls(), server.engine.undo_depth(), position(&server)), (0, depth + 1, V2::new(start.x + 1_000_000, start.y)));
    assert_eq!(server.engine.undo().expect("the entry of the commit").description, "Undo Moved by script");
    let begin = send(&mut server, &cmd::BeginCommit { header: header() });
    assert_eq!(status_of(&begin), ApiStatusCode::AsOk as i32, "{:?}", begin.status);
    let id = unpack_any::<cmd::BeginCommitResponse>(begin.message.as_ref().expect("a message")).expect("the response unpacks").id.expect("a commit id");
    assert!(step(&mut server));
    let dropped = send(&mut server, &cmd::EndCommit { header: header(), id: Some(id), action: cmd::CommitAction::CmaDrop as i32, message: String::new() });
    assert_eq!((status_of(&dropped), server.staged_calls(), server.engine.undo_depth(), position(&server)), (ApiStatusCode::AsOk as i32, 0, depth, start), "a dropped commit takes the move with it");
    assert!(step(&mut server));
    assert_eq!((server.staged_calls(), server.engine.undo_depth()), (1, depth), "a client without a commit keeps the move staged, as KiCad does");
    let _ = fs::remove_dir_all(&directory);
}

#[test]
fn inject_drc_error_puts_a_generic_marker_on_the_board_and_answers_its_id() {
    let directory = pic_programmer_copy("inject-drc");
    let board_file = directory.join("pic_programmer.kicad_pcb");
    let mut server = ApiServer::new(Engine::open(&board_file).expect("the board opens"));
    let item = ct::Kiid { value: "00000000-0000-0000-0000-0000000000aa".to_string() };
    let inject = |severity: bc::DrcSeverity, message: &str, items: Vec<ct::Kiid>| bc::InjectDrcError {
        board: Some(board_document("pic_programmer.kicad_pcb")),
        severity: severity as i32,
        message: message.to_string(),
        position: Some(ct::Vector2 { x_nm: 1_500_000, y_nm: -2_500_000 }),
        items,
    };
    let response = send(&mut server, &inject(bc::DrcSeverity::DrsWarning, "a warning", vec![item.clone()]));
    assert_eq!(status_of(&response), ApiStatusCode::AsOk as i32);
    let warning_id = unpack_any::<bc::InjectDrcErrorResponse>(response.message.as_ref().expect("a message")).expect("the response unpacks").marker.expect("a marker id").value;
    let response = send(&mut server, &inject(bc::DrcSeverity::DrsUnknown, "an error", Vec::new()));
    let error_id = unpack_any::<bc::InjectDrcErrorResponse>(response.message.as_ref().expect("a message")).expect("the response unpacks").marker.expect("a marker id").value;
    let markers = server.engine.design().board.as_ref().expect("a board").1.markers.clone();
    assert_eq!(markers.len(), 2);
    assert_eq!((markers[0].uuid.to_string(), markers[0].code, markers[0].message.as_str()), (warning_id, DrcCode::GenericWarning, "a warning"));
    assert_eq!((markers[0].layer, markers[0].position, markers[0].items.len()), (LAYER_DRC_WARNING, V2::new(1_500_000, -2_500_000), 1));
    assert_eq!((markers[1].uuid.to_string(), markers[1].code, markers[1].layer), (error_id, DrcCode::GenericError, LAYER_DRC_ERROR));
    assert!(markers[1].items.is_empty());
    server.engine.undo().expect("the marker is undone");
    assert_eq!(server.engine.design().board.as_ref().expect("a board").1.markers.len(), 1);
    let refused = send(&mut server, &bc::InjectDrcError { board: Some(board_document("other.kicad_pcb")), ..inject(bc::DrcSeverity::DrsError, "x", Vec::new()) });
    assert_eq!(status_of(&refused), ApiStatusCode::AsBadRequest as i32);
    let _ = fs::remove_dir_all(&directory);
}

fn flip(server: &mut ApiServer, file: &str, ids: &[kelvin_engine::kiid::Kiid], direction: bc::BoardFlipDirection) -> ApiResponse {
    let header = Some(ct::ItemHeader { document: Some(board_document(file)), container: None, field_mask: None });
    let items = ids.iter().map(|id| ct::Kiid { value: id.to_string() }).collect();
    send(server, &bc::FlipItems { header, items, direction: direction as i32 })
}

#[test]
fn flip_items_flips_a_pad_about_its_own_position_and_a_second_flip_restores_it() {
    use kelvin_engine::pcb::pad::PadAttrib;
    let directory = pic_programmer_copy("flip-pad");
    let mut server = ApiServer::new(Engine::open(&directory.join("pic_programmer.kicad_pcb")).expect("the board opens"));
    let (footprint, pad) = server
        .engine
        .design()
        .board
        .as_ref()
        .expect("a board")
        .1
        .footprints
        .iter()
        .find_map(|footprint| footprint.pads.iter().find(|pad| pad.attribute == PadAttrib::Smd).map(|pad| (footprint.uuid, pad.uuid)))
        .expect("pic_programmer has an SMD pad");
    let pad_of = |server: &ApiServer| {
        let (_, board) = server.engine.design().board.as_ref().expect("a board");
        board.footprints.iter().find(|candidate| candidate.uuid == footprint).expect("the footprint stays").pads.iter().find(|candidate| candidate.uuid == pad).expect("the pad stays").clone()
    };
    let before = pad_of(&server);
    let response = flip(&mut server, "pic_programmer.kicad_pcb", &[pad], bc::BoardFlipDirection::BfdTopBottom);
    assert_eq!(status_of(&response), ApiStatusCode::AsOk as i32);
    let answer = unpack_any::<bc::FlipItemsResponse>(&response.message.expect("a message")).expect("a flip response");
    assert_eq!(answer.flipped_items.len(), 1);
    assert_eq!(answer.flipped_items[0].status.as_ref().expect("a status").code, cmd::ItemStatusCode::IscOk as i32);
    assert!(answer.flipped_items[0].item.is_some(), "the flipped pad comes back");
    let once = pad_of(&server);
    assert_eq!(once.pos, before.pos, "the pad flips about its own position");
    assert_ne!(format!("{once:?}"), format!("{before:?}"), "the pad is on the other side now");
    let response = flip(&mut server, "pic_programmer.kicad_pcb", &[pad], bc::BoardFlipDirection::BfdTopBottom);
    assert_eq!(status_of(&response), ApiStatusCode::AsOk as i32);
    assert_eq!(format!("{:?}", pad_of(&server)), format!("{before:?}"), "two flips restore the pad");
    let _ = fs::remove_dir_all(&directory);
}

#[test]
fn flip_items_flips_the_members_of_a_group_about_the_centre_of_the_group() {
    let source = PathBuf::from(std::env::var("KELVIN_REF").expect("KELVIN_REF is set in .cargo/config.toml")).join("kicad/qa/data/pcbnew");
    let directory = std::env::temp_dir().join(format!("kelvin-api-flip-group-{}", std::process::id()));
    let _ = fs::remove_dir_all(&directory);
    fs::create_dir_all(&directory).expect("the folder is made");
    for name in ["groups_load_save.kicad_pcb", "groups_load_save.kicad_pro"] {
        fs::copy(source.join(name), directory.join(name)).expect("the file is copied");
    }
    let mut server = ApiServer::new(Engine::open(&directory.join("groups_load_save.kicad_pcb")).expect("the board opens"));
    let group = server.engine.design().board.as_ref().expect("a board").1.groups[0].uuid;
    let members = |server: &ApiServer| {
        let (_, board) = server.engine.design().board.as_ref().expect("a board");
        format!("{:?}{:?}{:?}{:?}", board.footprints, board.tracks, board.drawings, board.zones)
    };
    let before = members(&server);
    let response = flip(&mut server, "groups_load_save.kicad_pcb", &[group], bc::BoardFlipDirection::BfdTopBottom);
    assert_eq!(status_of(&response), ApiStatusCode::AsOk as i32);
    let answer = unpack_any::<bc::FlipItemsResponse>(&response.message.expect("a message")).expect("a flip response");
    assert_eq!(answer.flipped_items[0].status.as_ref().expect("a status").code, cmd::ItemStatusCode::IscOk as i32);
    assert_ne!(members(&server), before, "the members of the group changed");
    let response = flip(&mut server, "groups_load_save.kicad_pcb", &[group], bc::BoardFlipDirection::BfdTopBottom);
    assert_eq!(status_of(&response), ApiStatusCode::AsOk as i32);
    assert_eq!(members(&server), before, "two flips about the same centre restore the members");
    let _ = fs::remove_dir_all(&directory);
}

#[test]
fn hit_test_answers_a_table_cell_and_a_reference_image_by_their_boxes_and_the_tolerance() {
    use kelvin_engine::pcb::footprint_bbox::reference_image_bbox;
    use kelvin_engine::pcb::item::Drawing;
    let source = PathBuf::from(std::env::var("KELVIN_REF").expect("KELVIN_REF is set in .cargo/config.toml")).join("kicad/qa/data/pcbnew");
    let directory = std::env::temp_dir().join(format!("kelvin-api-hit-test-{}", std::process::id()));
    let _ = fs::remove_dir_all(&directory);
    fs::create_dir_all(&directory).expect("the folder is made");
    for name in ["api_kitchen_sink.kicad_pcb", "api_kitchen_sink.kicad_pro"] {
        fs::copy(source.join(name), directory.join(name)).expect("the file is copied");
    }
    let mut server = ApiServer::new(Engine::open(&directory.join("api_kitchen_sink.kicad_pcb")).expect("the board opens"));
    let (cell, cell_box, image, image_centre) = {
        let (_, board) = server.engine.design().board.as_ref().expect("a board");
        let (max_error, cell) = (board.design.max_error, board.drawings.iter().find_map(|drawing| if let Drawing::Table(table) = drawing { table.cells.first() } else { None }).expect("the board has a table"));
        let image = board.drawings.iter().find_map(|drawing| if let Drawing::ReferenceImage(image) = drawing { Some(image) } else { None }).expect("the board has a reference image");
        (cell.textbox.uuid, cell.textbox.shape.bounding_box(max_error), image.uuid, reference_image_bbox(image).centre())
    };
    let hit = |server: &mut ApiServer, id: kelvin_engine::kiid::Kiid, at: V2, tolerance: i32| {
        let header = Some(ct::ItemHeader { document: Some(board_document("api_kitchen_sink.kicad_pcb")), container: None, field_mask: None });
        let request = cmd::HitTest { header, id: Some(ct::Kiid { value: id.to_string() }), position: Some(ct::Vector2 { x_nm: i64::from(at.x), y_nm: i64::from(at.y) }), tolerance };
        let response = send(server, &request);
        (status_of(&response), response.message.and_then(|message| unpack_any::<cmd::HitTestResponse>(&message)).map(|answer| answer.result))
    };
    let (hit_result, no_hit) = (Some(cmd::HitTestResult::HtrHit as i32), Some(cmd::HitTestResult::HtrNoHit as i32));
    let ok = ApiStatusCode::AsOk as i32;
    assert_eq!(hit(&mut server, cell, cell_box.centre(), 0), (ok, hit_result), "the middle of the cell");
    let outside = V2::new(cell_box.right() + 1_000_000, cell_box.centre().y);
    assert_eq!(hit(&mut server, cell, outside, 0), (ok, no_hit), "a millimetre right of the cell");
    assert_eq!(hit(&mut server, cell, outside, 1_500_000), (ok, hit_result), "the tolerance reaches it");
    assert_eq!(hit(&mut server, image, image_centre, 0), (ok, hit_result), "the middle of the image");
    assert_eq!(hit(&mut server, image, V2::new(image_centre.x + 1_000_000_000, image_centre.y), 0), (ok, no_hit), "far from the image");
    let _ = fs::remove_dir_all(&directory);
}

#[test]
fn hit_test_answers_a_tuning_pattern_by_its_outline_and_then_by_the_copper_of_its_members() {
    use kelvin_engine::pcb::track::BoardTrack;
    let source = PathBuf::from(std::env::var("KELVIN_REF").expect("KELVIN_REF is set in .cargo/config.toml")).join("kicad/qa/data/pcbnew");
    let directory = std::env::temp_dir().join(format!("kelvin-api-hit-test-generator-{}", std::process::id()));
    let _ = fs::remove_dir_all(&directory);
    fs::create_dir_all(&directory).expect("the folder is made");
    for name in ["tuning_generators_load_save.kicad_pcb", "tuning_generators_load_save.kicad_pro"] {
        if source.join(name).is_file() {
            fs::copy(source.join(name), directory.join(name)).expect("the file is copied");
        }
    }
    let mut server = ApiServer::new(Engine::open(&directory.join("tuning_generators_load_save.kicad_pcb")).expect("the board opens"));
    let (pattern, on_member, on_baseline) = {
        let (_, board) = server.engine.design().board.as_ref().expect("a board");
        let generator = board.generators.iter().find(|generator| !generator.members.is_empty()).expect("the board has a tuning pattern with members");
        let member = board.tracks.iter().find(|track| track.uuid() == generator.members[0]).expect("a member is a track");
        let BoardTrack::Track(track) = member else { panic!("a member is a segment or an arc") };
        let baseline = generator.pattern.base_line.as_ref().expect("the pattern keeps its base line");
        let (first, second) = (baseline.points[0], baseline.points[1]);
        (generator.uuid, V2::new((track.start.x + track.end.x) / 2, (track.start.y + track.end.y) / 2), V2::new((first.x + second.x) / 2, (first.y + second.y) / 2))
    };
    let hit = |server: &mut ApiServer, at: V2, tolerance: i32| {
        let header = Some(ct::ItemHeader { document: Some(board_document("tuning_generators_load_save.kicad_pcb")), container: None, field_mask: None });
        let request = cmd::HitTest { header, id: Some(ct::Kiid { value: pattern.to_string() }), position: Some(ct::Vector2 { x_nm: i64::from(at.x), y_nm: i64::from(at.y) }), tolerance };
        let response = send(server, &request);
        (status_of(&response), response.message.and_then(|message| unpack_any::<cmd::HitTestResponse>(&message)).map(|answer| answer.result))
    };
    let ok = ApiStatusCode::AsOk as i32;
    assert_eq!(hit(&mut server, on_member, 0), (ok, Some(cmd::HitTestResult::HtrHit as i32)), "the middle of a member track");
    assert_eq!(hit(&mut server, on_baseline, 0), (ok, Some(cmd::HitTestResult::HtrHit as i32)), "the middle of the first segment of the base line is inside the outline");
    assert_eq!(hit(&mut server, V2::new(on_member.x + 1_000_000_000, on_member.y), 0), (ok, Some(cmd::HitTestResult::HtrNoHit as i32)), "a metre away from the pattern");
    let _ = fs::remove_dir_all(&directory);
}

#[test]
fn save_selection_to_string_of_a_table_cell_id_writes_the_whole_table_as_kicad_selects_the_table() {
    use kelvin_engine::pcb::item::Drawing;
    let source = PathBuf::from(std::env::var("KELVIN_REF").expect("KELVIN_REF is set in .cargo/config.toml")).join("kicad/qa/data/pcbnew");
    let directory = std::env::temp_dir().join(format!("kelvin-api-selection-table-{}", std::process::id()));
    let _ = fs::remove_dir_all(&directory);
    fs::create_dir_all(&directory).expect("the folder is made");
    for name in ["api_kitchen_sink.kicad_pcb", "api_kitchen_sink.kicad_pro"] {
        fs::copy(source.join(name), directory.join(name)).expect("the file is copied");
    }
    let mut server = ApiServer::new(Engine::open(&directory.join("api_kitchen_sink.kicad_pcb")).expect("the board opens"));
    let (table, cell, cells) = {
        let (_, board) = server.engine.design().board.as_ref().expect("a board");
        let table = board.drawings.iter().find_map(|drawing| if let Drawing::Table(table) = drawing { Some(table) } else { None }).expect("the board has a table");
        assert!(table.cells.len() > 1, "the table has more than one cell");
        (table.uuid, table.cells[0].textbox.uuid, table.cells.len())
    };
    let header = Some(ct::ItemHeader { document: Some(board_document("api_kitchen_sink.kicad_pcb")), container: None, field_mask: None });
    let added = send(&mut server, &cmd::AddToSelection { header: header.clone(), items: vec![ct::Kiid { value: cell.to_string() }] });
    assert_eq!(status_of(&added), ApiStatusCode::AsOk as i32);
    let selection = unpack_any::<cmd::SelectionResponse>(&added.message.expect("a message")).expect("a selection response");
    assert_eq!(selection.items.len(), 1, "the table is selected once");
    let saved = send(&mut server, &cmd::SaveSelectionToString {});
    let text = unpack_any::<cmd::SavedSelectionResponse>(&saved.message.expect("a message")).expect("a saved selection").contents;
    assert_eq!(text.matches("(table_cell ").count(), cells, "every cell is written");
    assert!(text.contains(&table.to_string()), "the table is written");
    let removed = send(&mut server, &cmd::RemoveFromSelection { header, items: vec![ct::Kiid { value: cell.to_string() }] });
    let selection = unpack_any::<cmd::SelectionResponse>(&removed.message.expect("a message")).expect("a selection response");
    assert!(selection.items.is_empty(), "the cell id removes the table");
    let _ = fs::remove_dir_all(&directory);
}
