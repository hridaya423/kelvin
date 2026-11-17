// Port of KiCad 10.0.8 qa/tests/api/test_api_proto.cpp (BoardTypes, Padstacks, EmbeddedFiles), run over every corpus
// board as KiCad 10 saved it, with a fixed request script sent to the API server through its socket.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::{Arc, Mutex};
use std::{env, fs};

use kelvin_api::board::*;
use kelvin_api::enums::{kicad_t_to_proto, KicadT};
use kelvin_api::kiapi::board::types as bt;
use kelvin_api::kiapi::common::commands as cmd;
use kelvin_api::kiapi::common::types as ct;
use kelvin_api::kiapi::common::{ApiRequest, ApiRequestHeader, ApiResponse, ApiResponseHeader, ApiResponseStatus, ApiStatusCode};
use kelvin_api::nng::{RequestClient, RequestServer};
use kelvin_api::pcb::{drawing_type, ItemRef};
use kelvin_api::server::ApiServer;
use kelvin_api::utils::{pack_any, unpack_any};
use kelvin_engine::core::Engine;
use kelvin_engine::kiid::Kiid;
use kelvin_engine::pcb::board::Board;
use kelvin_engine::pcb::item::Drawing;
use kelvin_engine::pcb::track::{BoardTrack, Via};
use kelvin_engine::pcb::zone::Zone;
use prost::Message;
use prost_types::Any;

const BOARD_SIZE_LIMIT: u64 = 4_000_000;
const FAILURES_SHOWN: usize = 40;

#[derive(Default)]
struct Kind {
    items: usize,
    bytes_equal: usize,
    objects_equal: usize,
}

#[derive(Default)]
struct Tally {
    kinds: BTreeMap<&'static str, Kind>,
    responses: usize,
    responses_equal: usize,
    failures: Vec<String>,
}

impl Tally {
    /// `testProtoFromKiCadObject`: the message of the item, unpacked into a new item and packed again, must give
    /// the same bytes, and the new item must equal the old one.
    fn round_trip(&mut self, board: &str, kind: &'static str, first: Any, second: Option<(Any, bool)>) {
        let entry = self.kinds.entry(kind).or_default();
        entry.items += 1;
        let Some((second, object_equal)) = second else {
            self.failures.push(format!("{board}: {kind}: deserialize failed"));
            return;
        };
        if first == second {
            entry.bytes_equal += 1;
        } else {
            self.failures.push(format!("{board}: {kind}: round-tripped message differs{}", first_difference(&first, &second)));
        }
        if object_equal {
            entry.objects_equal += 1;
        } else {
            self.failures.push(format!("{board}: {kind}: round-tripped object differs"));
        }
    }

    fn response(&mut self, board: &str, name: &str, got: &[u8], expected: &ApiResponse) {
        self.responses += 1;
        if got == expected.encode_to_vec().as_slice() {
            self.responses_equal += 1;
            return;
        }
        let got = ApiResponse::decode(got).map_or_else(|e| format!("undecodable: {e}"), |r| describe(&r));
        self.failures.push(format!("{board}: {name}: got {got}, expected {}", describe(expected)));
    }
}

fn describe(response: &ApiResponse) -> String {
    let status = response.status.clone().unwrap_or_default();
    let size = response.message.as_ref().map_or(0, |m| m.value.len());
    format!("status {} {:?}, message {} bytes", status.status, status.error_message, size)
}

fn first_difference(a: &Any, b: &Any) -> String {
    let at = a.value.iter().zip(&b.value).position(|(x, y)| x != y).unwrap_or(a.value.len().min(b.value.len()));
    format!(" ({} vs {} bytes, first difference at byte {at})", a.value.len(), b.value.len())
}

pub fn compare(filter: Option<&str>) -> ExitCode {
    let ref_root = PathBuf::from(env::var("KELVIN_REF").expect("KELVIN_REF is set in .cargo/config.toml")).join("kicad");
    let oracle_root = PathBuf::from(env::var("KELVIN_ORACLE").expect("KELVIN_ORACLE is set in .cargo/config.toml")).join("ipc-api");
    let socket = PathBuf::from(env::var("TMP").unwrap_or_else(|_| env::temp_dir().to_string_lossy().into_owned())).join("ipc-api-gate.sock");
    let shared: Arc<Mutex<Option<ApiServer>>> = Arc::new(Mutex::new(None));
    let server = RequestServer::bind(&socket).unwrap_or_else(|e| panic!("{}: {e}", socket.display()));
    let served = Arc::clone(&shared);
    std::thread::spawn(move || {
        server.run(Box::new(move |request| {
            let mut guard = served.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
            guard.as_mut().map_or_else(Vec::new, |api| api.handle(request))
        }))
    });
    let mut client = RequestClient::dial(&socket).unwrap_or_else(|e| panic!("{}: {e}", socket.display()));
    client.recv_max_size = 0;
    let (mut tally, mut boards, mut too_large, mut oracle_failed, mut unread) = (Tally::default(), 0, 0, Vec::new(), Vec::new());
    for path in super::corpus(&["kicad_pcb"]) {
        let relative = path.strip_prefix(&ref_root).expect("corpus files are under the reference root").to_path_buf();
        let name = relative.to_string_lossy().replace('\\', "/");
        if filter.is_some_and(|f| !name.contains(f)) {
            continue;
        }
        if fs::metadata(&path).map_or(0, |meta| meta.len()) > BOARD_SIZE_LIMIT {
            too_large += 1;
            continue;
        }
        let copy = match saved_copy(&path, &relative, &oracle_root) {
            Ok(copy) => copy,
            Err(error) => {
                oracle_failed.push(format!("{name}: {error}"));
                continue;
            }
        };
        let engine = match Engine::open(&copy) {
            Ok(engine) => engine,
            Err(error) => {
                unread.push(format!("{name}: {error}"));
                continue;
            }
        };
        boards += 1;
        let Some((_, board)) = &engine.design().board else {
            unread.push(format!("{name}: no board"));
            continue;
        };
        round_trip_board(&mut tally, &name, board);
        let api = ApiServer::new(Engine::open(&copy).expect("the copy opened once"));
        let (token, board_uuid) = (api.token().to_string(), api.board_uuid().expect("a board has a handler"));
        *shared.lock().unwrap_or_else(|p| p.into_inner()) = Some(api);
        run_script(&mut tally, &mut client, &name, &engine, board_uuid, &token);
    }
    println!("boards: {boards}, over {BOARD_SIZE_LIMIT} bytes: {too_large}, kicad-cli failed: {}, unreadable: {}", oracle_failed.len(), unread.len());
    for (kind, counts) in &tally.kinds {
        println!("{kind}: {} items, {} messages equal, {} objects equal", counts.items, counts.bytes_equal, counts.objects_equal);
    }
    println!("responses: {}, equal: {}", tally.responses, tally.responses_equal);
    println!("failures: {}", tally.failures.len());
    for failure in tally.failures.iter().take(FAILURES_SHOWN) {
        println!("FAIL {failure}");
    }
    for line in oracle_failed.iter().chain(&unread) {
        println!("SKIP {line}");
    }
    if tally.failures.is_empty() && unread.is_empty() { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}

/// The board as KiCad 10 saves it, in a private directory: a file that KiCad 10 wrote is copied, any other is the
/// output of `kicad-cli pcb upgrade` on a copy.
fn saved_copy(path: &Path, relative: &Path, oracle_root: &Path) -> Result<PathBuf, String> {
    let copy = oracle_root.join(relative);
    let source = String::from_utf8_lossy(&fs::read(path).map_err(|e| e.to_string())?).into_owned();
    if source.contains(super::pcb::CURRENT_VERSION) && source.contains("(generator_version \"10.0\")") {
        let dir = copy.parent().expect("a board has a directory");
        fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        for file in std::iter::once(path.to_path_buf()).chain(["kicad_pro", "kicad_prl", "kicad_dru"].map(|e| path.with_extension(e))) {
            if file.exists() {
                fs::copy(&file, dir.join(file.file_name().expect("a file name"))).map_err(|e| e.to_string())?;
            }
        }
        return Ok(copy);
    }
    super::pcb::upgraded(path, relative, oracle_root, true)?;
    Ok(copy)
}

fn round_trip_board(tally: &mut Tally, name: &str, board: &Board) {
    let ctx = BoardCtx::new(board, Kiid::random());
    let mut nets = board.nets.clone();
    for track in &board.tracks {
        match track {
            BoardTrack::Track(track) if track.mid.is_some() => {
                let first = pack_any(&pack_arc(&ctx, track));
                let second = unpack_any::<bt::Arc>(&first).map(|msg| {
                    let arc = unpack_arc(&msg, &mut Nets(&mut nets));
                    (pack_any(&pack_arc(&ctx, &arc)), &arc == track)
                });
                tally.round_trip(name, "arc", first, second);
            }
            BoardTrack::Track(track) => {
                let first = pack_any(&pack_track(&ctx, track));
                let second = unpack_any::<bt::Track>(&first).map(|msg| {
                    let new = unpack_track(&msg, &mut Nets(&mut nets));
                    (pack_any(&pack_track(&ctx, &new)), &new == track)
                });
                tally.round_trip(name, "track", first, second);
            }
            BoardTrack::Via(via) => {
                let first = pack_any(&pack_via(&ctx, via));
                let second = unpack_any::<bt::Via>(&first).and_then(|msg| unpack_via(&msg, Via::new(), &mut Nets(&mut nets))).map(|new| (pack_any(&pack_via(&ctx, &new)), &new == via));
                tally.round_trip(name, "via", first, second);
            }
        }
    }
    for footprint in &board.footprints {
        let first = pack_any(&pack_footprint(&ctx, footprint));
        let second = unpack_any::<bt::FootprintInstance>(&first)
            .and_then(|msg| unpack_footprint(&msg, board.copper_layer_count, &mut Nets(&mut nets)))
            .map(|new| (pack_any(&pack_footprint(&ctx, &new)), &new == footprint));
        tally.round_trip(name, "footprint", first, second);
    }
    for zone in &board.zones {
        let first = pack_any(&pack_zone(&ctx, zone, None));
        let second = unpack_any::<bt::Zone>(&first)
            .and_then(|msg| unpack_zone(&msg, Zone::new(), &mut Nets(&mut nets)))
            .map(|new| (pack_any(&pack_zone(&ctx, &new, None)), &new == zone));
        tally.round_trip(name, "zone", first, second);
    }
    for drawing in &board.drawings {
        if matches!(drawing, Drawing::Target(_)) {
            continue;
        }
        let kind = match drawing_type(drawing) {
            KicadT::PcbShape => "shape",
            KicadT::PcbText => "text",
            KicadT::PcbTextbox => "textbox",
            KicadT::PcbTable => "table",
            KicadT::PcbBarcode => "barcode",
            KicadT::PcbReferenceImage => "reference image",
            _ => "dimension",
        };
        let first = pack_drawing(&ctx, drawing, None);
        let second = unpack_drawing(&first, None, &mut Nets(&mut nets)).map(|new| (pack_drawing(&ctx, &new, None), &new == drawing));
        tally.round_trip(name, kind, first, second);
    }
}

fn request<M: prost::Name>(token: &str, message: &M) -> Vec<u8> {
    let header = Some(ApiRequestHeader { kicad_token: token.to_string(), client_name: "api-compare".to_string() });
    ApiRequest { header, message: Some(pack_any(message)) }.encode_to_vec()
}

fn ok<M: prost::Name>(token: &str, message: &M) -> ApiResponse {
    ApiResponse {
        header: Some(ApiResponseHeader { kicad_token: token.to_string() }),
        status: Some(ApiResponseStatus { status: ApiStatusCode::AsOk as i32, error_message: String::new() }),
        message: Some(pack_any(message)),
    }
}

fn error(token: &str, code: ApiStatusCode, message: &str) -> ApiResponse {
    ApiResponse {
        header: Some(ApiResponseHeader { kicad_token: token.to_string() }),
        status: Some(ApiResponseStatus { status: code as i32, error_message: message.to_string() }),
        message: None,
    }
}

fn items_response(items: Vec<Any>) -> cmd::GetItemsResponse {
    cmd::GetItemsResponse { header: None, status: ct::ItemRequestStatus::IrsOk as i32, items }
}

/// The board's top-level items of one kind in file order, as KiCad keeps its lists.
fn items_of<'a>(board: &'a Board, kind: KicadT) -> Vec<ItemRef<'a>> {
    const DIMENSIONS: [KicadT; 5] = [KicadT::PcbDimAligned, KicadT::PcbDimOrthogonal, KicadT::PcbDimRadial, KicadT::PcbDimLeader, KicadT::PcbDimCenter];
    match kind {
        KicadT::PcbFootprint => board.footprints.iter().map(ItemRef::Footprint).collect(),
        KicadT::PcbPad => board.footprints.iter().flat_map(|fp| fp.pads.iter().map(move |pad| ItemRef::Pad(pad, fp))).collect(),
        KicadT::PcbTrace | KicadT::PcbArc | KicadT::PcbVia => {
            board.tracks.iter().map(ItemRef::Track).filter(|item| item.kicad_type() == Some(kind)).collect()
        }
        KicadT::PcbDimension => board.drawings.iter().filter(|d| DIMENSIONS.contains(&drawing_type(d))).map(|d| ItemRef::Drawing(d, None)).collect(),
        KicadT::PcbZone => board.zones.iter().map(|zone| ItemRef::Zone(zone, None)).collect(),
        KicadT::PcbGroup => board.groups.iter().map(|group| ItemRef::Group(group, None)).collect(),
        KicadT::PcbPoint => board.points.iter().map(|point| ItemRef::Point(point, None)).collect(),
        _ => board.drawings.iter().filter(|d| drawing_type(d) == kind).map(|d| ItemRef::Drawing(d, None)).collect(),
    }
}

const SCRIPT_TYPES: [KicadT; 15] = [
    KicadT::PcbFootprint,
    KicadT::PcbTrace,
    KicadT::PcbVia,
    KicadT::PcbArc,
    KicadT::PcbPad,
    KicadT::PcbShape,
    KicadT::PcbText,
    KicadT::PcbTextbox,
    KicadT::PcbTable,
    KicadT::PcbBarcode,
    KicadT::PcbReferenceImage,
    KicadT::PcbDimension,
    KicadT::PcbZone,
    KicadT::PcbGroup,
    KicadT::PcbPoint,
];

fn run_script(tally: &mut Tally, client: &mut RequestClient, name: &str, engine: &Engine, board_uuid: Kiid, token: &str) {
    let (path, board) = engine.design().board.as_ref().expect("the script runs on a board");
    let ctx = BoardCtx::new(board, board_uuid);
    let file_name = path.file_name().expect("a board file").to_string_lossy().into_owned();
    let document = ct::DocumentSpecifier {
        r#type: ct::DocumentType::DoctypePcb as i32,
        project: None,
        identifier: Some(ct::document_specifier::Identifier::BoardFilename(file_name.clone())),
    };
    let header = Some(ct::ItemHeader { document: Some(document.clone()), container: None, field_mask: None });
    let mut send = |label: &str, bytes: Vec<u8>, expected: ApiResponse| {
        let got = client.request(&bytes).unwrap_or_else(|e| panic!("{name}: {label}: {e}"));
        tally.response(name, label, &got, &expected);
    };

    let version = cmd::GetVersionResponse { version: Some(ct::KiCadVersion { major: 10, minor: 0, patch: 8, full_version: "10.0.8".into() }) };
    send("GetVersion", request("", &cmd::GetVersion {}), ok(token, &version));
    send("Ping", request(token, &cmd::Ping {}), ok(token, &()));

    let project_name = match &engine.project {
        Some(project) => project.name.clone(),
        None => path.file_stem().expect("a board file").to_string_lossy().into_owned(),
    };
    let directory = format!("{}{}", engine.design().dir.display(), std::path::MAIN_SEPARATOR);
    let open = ct::DocumentSpecifier { project: Some(ct::ProjectSpecifier { name: project_name, path: directory }), ..document.clone() };
    let documents = cmd::GetOpenDocuments { r#type: ct::DocumentType::DoctypePcb as i32 };
    send("GetOpenDocuments", request("", &documents), ok(token, &cmd::GetOpenDocumentsResponse { documents: vec![open] }));

    for kind in SCRIPT_TYPES {
        let items = items_of(board, kind).into_iter().map(|item| item.pack(&ctx)).collect();
        let get = cmd::GetItems { header: header.clone(), types: vec![kicad_t_to_proto(kind) as i32] };
        send(&format!("GetItems {kind:?}"), request("", &get), ok(token, &items_response(items)));
    }
    let mut all: Vec<Any> = items_of(board, KicadT::PcbFootprint).into_iter().map(|item| item.pack(&ctx)).collect();
    all.extend(board.tracks.iter().map(|track| ItemRef::Track(track).pack(&ctx)));
    for kind in &SCRIPT_TYPES[4..] {
        all.extend(items_of(board, *kind).into_iter().map(|item| item.pack(&ctx)));
    }
    let get = cmd::GetItems { header: header.clone(), types: SCRIPT_TYPES.iter().map(|kind| kicad_t_to_proto(*kind) as i32).collect() };
    send("GetItems all", request("", &get), ok(token, &items_response(all)));

    let mut by_id: Vec<ItemRef> = board.footprints.iter().map(ItemRef::Footprint).collect();
    by_id.extend(items_of(board, KicadT::PcbPad));
    by_id.extend(board.tracks.iter().map(ItemRef::Track));
    by_id.extend(board.footprints.iter().flat_map(|fp| fp.fields.iter().map(move |field| ItemRef::Field(field, fp))));
    let ids: Vec<ct::Kiid> = by_id
        .iter()
        .map(|item| match item {
            ItemRef::Footprint(fp) => fp.uuid,
            ItemRef::Pad(pad, _) => pad.uuid,
            ItemRef::Track(track) => track.uuid(),
            ItemRef::Field(field, _) => field.text.uuid,
            _ => unreachable!("only these kinds are listed"),
        })
        .map(|id| ct::Kiid { value: id.to_string() })
        .collect();
    let by_id_request = cmd::GetItemsById { header: header.clone(), items: ids.clone() };
    let expected = if ids.is_empty() {
        error(token, ApiStatusCode::AsBadRequest, "none of the requested IDs were found or valid")
    } else {
        ok(token, &items_response(by_id.into_iter().map(|item| item.pack(&ctx)).collect()))
    };
    send("GetItemsById", request("", &by_id_request), expected);

    send("unparseable request", vec![0xff, 0xff, 0xff], error(token, ApiStatusCode::AsBadRequest, "request could not be parsed"));
    send(
        "token mismatch",
        request("not-the-token", &cmd::Ping {}),
        error(token, ApiStatusCode::AsTokenMismatch, "the provided kicad_token did not match this KiCad instance's token"),
    );
    let empty = ApiRequest { header: Some(ApiRequestHeader::default()), message: None }.encode_to_vec();
    send("no inner message", empty, error(token, ApiStatusCode::AsBadRequest, "request has no inner message"));
    let unknown = ApiRequest { header: None, message: Some(Any { type_url: "type.googleapis.com/kiapi.common.commands.Nothing".into(), value: Vec::new() }) };
    send(
        "unknown type",
        unknown.encode_to_vec(),
        error(token, ApiStatusCode::AsUnhandled, "no handler available for request of type kiapi.common.commands.Nothing"),
    );
    let other = ct::DocumentSpecifier { identifier: Some(ct::document_specifier::Identifier::BoardFilename(format!("other-{file_name}"))), ..document };
    let wrong = cmd::GetItems { header: Some(ct::ItemHeader { document: Some(other), container: None, field_mask: None }), types: vec![kicad_t_to_proto(KicadT::PcbFootprint) as i32] };
    send(
        "GetItems of another document",
        request("", &wrong),
        error(token, ApiStatusCode::AsUnhandled, "no handler available for request of type kiapi.common.commands.GetItems"),
    );
    let no_types = cmd::GetItems { header, types: Vec::new() };
    send("GetItems without types", request("", &no_types), error(token, ApiStatusCode::AsBadRequest, "none of the requested types are valid for a Board object"));
}
