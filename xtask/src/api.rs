// Port of KiCad 10.0.8 qa/tests/api/test_api_proto.cpp (BoardTypes, Padstacks, EmbeddedFiles), run over every corpus
// board as KiCad 10 saved it, with a fixed request script sent to the API server through its socket.

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::{Arc, Mutex};
use std::time::Instant;
use std::{env, fs};

use kelvin_api::board::*;
use kelvin_api::enums::{kicad_t_to_proto, layer_to_proto, KicadT};
use kelvin_api::kiapi::board::commands as bc;
use kelvin_api::kiapi::board::types as bt;
use kelvin_api::kiapi::common::commands as cmd;
use kelvin_api::kiapi::common::types as ct;
use kelvin_api::kiapi::common::{ApiRequest, ApiRequestHeader, ApiResponse, ApiResponseHeader, ApiResponseStatus, ApiStatusCode};
use kelvin_api::nng::{RequestClient, RequestServer};
use kelvin_api::pcb::{drawing_type, ItemRef};
use kelvin_api::server::ApiServer;
use kelvin_api::utils::{pack_any, pack_vector2, unpack_any};
use kelvin_engine::core::design::DocId;
use kelvin_engine::core::Engine;
use kelvin_engine::geom::V2;
use kelvin_engine::kiid::Kiid;
use kelvin_engine::pcb::board::Board;
use kelvin_engine::pcb::board_connected_item::ItemRef as ConnectedRef;
use kelvin_engine::pcb::footprint::Footprint;
use kelvin_engine::pcb::item::{Drawing, PCB_ARC_T, PCB_PAD_T, PCB_SHAPE_T, PCB_TRACE_T, PCB_VIA_T, PCB_ZONE_T};
use kelvin_engine::pcb::layer::{Lset, PcbLayerId, F_CU, PCB_LAYER_ID_COUNT, RESCUE, UNDEFINED_LAYER};
use kelvin_engine::pcb::net_settings::NetSettings;
use kelvin_engine::pcb::netclass::NetClass;
use kelvin_engine::pcb::padstack::{CopperLayerProps, PadShape};
use kelvin_engine::pcb::polyline::{LineChain, ShapeArc};
use kelvin_engine::pcb::shape::{poly_set_vertices, EdaShape, ShapeType};
use kelvin_engine::pcb::textbox::TextBox;
use kelvin_engine::pcb::track::{BoardTrack, Via};
use kelvin_engine::pcb::write_board;
use kelvin_engine::pcb::zone::Zone;
use prost::Message;
use prost_types::Any;

const BOARD_SIZE_LIMIT: u64 = 4_000_000;
const FAILURES_SHOWN: usize = 3;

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
    /// the bytes of `first`, the message of the item as KiCad's unpack gives it back (`deserialized`), and the new
    /// item must equal that item.
    fn round_trip(&mut self, board: &str, kind: &'static str, first: Any, second: Option<(Any, Option<String>)>) {
        let entry = self.kinds.entry(kind).or_default();
        entry.items += 1;
        let Some((second, object_difference)) = second else {
            self.failures.push(format!("{board}: {kind}: deserialize failed"));
            return;
        };
        if first == second {
            entry.bytes_equal += 1;
        } else {
            self.failures.push(format!("{board}: {kind}: round-tripped message differs{}", first_difference(&first, &second)));
        }
        match object_difference {
            None => entry.objects_equal += 1,
            Some(difference) => self.failures.push(format!("{board}: {kind}: round-tripped object differs: {difference}")),
        }
    }

    fn check(&mut self, board: &str, name: &str, passed: bool, detail: impl FnOnce() -> String) {
        self.responses += 1;
        if passed {
            self.responses_equal += 1;
        } else {
            self.failures.push(format!("{board}: {name}: {}", detail()));
        }
    }

    fn response(&mut self, board: &str, name: &str, got: &[u8], expected: &ApiResponse) {
        self.responses += 1;
        if got == expected.encode_to_vec().as_slice() {
            self.responses_equal += 1;
            return;
        }
        let decoded = ApiResponse::decode(got);
        let detail = decoded.as_ref().ok().and_then(|got| items_difference(got, expected)).unwrap_or_default();
        let got = decoded.map_or_else(|e| format!("undecodable: {e}"), |r| describe(&r));
        self.failures.push(format!("{board}: {name}: got {got}, expected {}{detail}", describe(expected)));
    }
}

fn describe(response: &ApiResponse) -> String {
    let status = response.status.clone().unwrap_or_default();
    let size = response.message.as_ref().map_or(0, |m| m.value.len());
    format!("status {} {:?}, message {} bytes", status.status, status.error_message, size)
}

/// The first item of two `GetItemsResponse` messages that differs, decoded.
fn items_difference(got: &ApiResponse, expected: &ApiResponse) -> Option<String> {
    let got = unpack_any::<cmd::GetItemsResponse>(got.message.as_ref()?)?;
    let expected = unpack_any::<cmd::GetItemsResponse>(expected.message.as_ref()?)?;
    let at = got.items.iter().zip(&expected.items).position(|(a, b)| a != b)?;
    Some(format!("; item {at}: {}", any_difference(&got.items[at], &expected.items[at])))
}

/// Where two messages differ: in the first item that differs of a footprint, decoded for the board item types, else
/// as bytes.
fn any_difference(a: &Any, b: &Any) -> String {
    if let Some((a, b)) = unpack_any::<bt::FootprintInstance>(a).zip(unpack_any::<bt::FootprintInstance>(b)) {
        let items = |footprint: &bt::FootprintInstance| footprint.definition.clone().map_or(Vec::new(), |definition| definition.items);
        let (a_items, b_items) = (items(&a), items(&b));
        if let Some(at) = a_items.iter().zip(&b_items).position(|(x, y)| x != y) {
            return format!("footprint item {at}: {}", any_difference(&a_items[at], &b_items[at]));
        }
        return difference(&a, &b).unwrap_or_default();
    }
    decoded_difference::<bt::Pad>(a, b)
        .or_else(|| decoded_difference::<bt::BoardGraphicShape>(a, b))
        .or_else(|| decoded_difference::<bt::BoardText>(a, b))
        .or_else(|| decoded_difference::<bt::Field>(a, b))
        .or_else(|| decoded_difference::<bt::Zone>(a, b))
        .unwrap_or_else(|| first_difference(a, b))
}

fn decoded_difference<M: prost::Name + Default + PartialEq + std::fmt::Debug>(a: &Any, b: &Any) -> Option<String> {
    let (a, b) = unpack_any::<M>(a).zip(unpack_any::<M>(b))?;
    Some(format!("{}: {}", M::NAME, difference(&a, &b).unwrap_or_default()))
}

/// The board as KiCad's unpack of each item gives it back:
/// - `UnpackPolyLine` builds each chain again: `Append` drops a point that repeats the one before, an arc is
///   approximated again from its start, mid and end, and `SetClosed` merges a last point that repeats the first.
/// - `SetArcGeometry` takes the arc centre from the start, `GetArcMid` and the end, so the centre that a footprint's
///   rotation rounded is computed again.
/// - A shape's or a zone's orphaned net (-1) packs as the name "", which `FindNet` gives as the unconnected net 0
///   (`PCB_SHAPE::operator==` does not compare nets).
/// - `PCB_TEXTBOX::Serialize` does not pack the stroke, so a text box and a table cell keep the stroke of a new one.
///   It packs a polygon as its first corner and its end, and `Deserialize` makes a rectangle of them.
/// - `ZONE::Deserialize` does not read the lock, and reads the copper settings only for a copper zone, so a rule area
///   keeps those of a new zone. A zone that a footprint holds starts as a rule area (`ZONE::ZONE`). The islands of
///   the fill and the hatch smoothing level are not packed, and a zone that is not filled is unfilled (`UnFill`).
/// - `FOOTPRINT::Serialize` splits each net tie group at commas and white space, and `Deserialize` joins the pad
///   numbers with ", ". `FOOTPRINT::Deserialize` does not read the component classes, the groups or the file format
///   version at load, and `PackEmbeddedFiles` leaves out a file without data.
/// - `PADSTACK::Serialize` packs the shape and the custom shapes of each copper layer, the zone settings of the
///   default layer only, and the trapezoid delta of a trapezoid only. `PCB_SHAPE::Serialize` does not pack the proxy
///   flag of a custom shape.
///
/// One difference is Kelvin's: prost does not encode a double that equals 0.0, so a -0.0 of a 3D model comes back
/// as 0.0, where KiCad's protobuf keeps the sign.
fn deserialized(board: &Board) -> Board {
    let mut board = board.clone();
    board.drawings.iter_mut().for_each(deserialized_drawing);
    board.zones.iter_mut().for_each(|zone| deserialized_zone(zone, false));
    for footprint in &mut board.footprints {
        footprint.drawings.iter_mut().for_each(deserialized_drawing);
        footprint.zones.iter_mut().for_each(|zone| deserialized_zone(zone, true));
        for group in &mut footprint.net_tie_pad_groups {
            *group = group.split([',', ' ', '\t', '\r', '\n']).filter(|pad| !pad.is_empty()).collect::<Vec<_>>().join(", ");
        }
        footprint.component_classes.clear();
        footprint.groups.clear();
        footprint.file_format_version_at_load = 0;
        footprint.embedded_files.retain(|_, file| !file.compressed_encoded_data.is_empty());
        for (layer, props) in footprint.pads.iter_mut().flat_map(|pad| pad.padstack.copper_props.iter_mut()) {
            if *layer != F_CU {
                *props = CopperLayerProps { shape: props.shape.clone(), custom_shapes: std::mem::take(&mut props.custom_shapes), ..CopperLayerProps::default() };
            }
            if props.shape.shape != PadShape::Trapezoid {
                props.shape.trapezoid_delta_size = V2::default();
            }
            for primitive in &mut props.custom_shapes {
                primitive.proxy = false;
                primitive.shape.net = primitive.shape.net.max(0);
                deserialized_shape(&mut primitive.shape.base);
            }
        }
        for value in footprint.models.iter_mut().flat_map(|model| model.offset.iter_mut().chain(&mut model.rotation).chain(&mut model.scale)) {
            if *value == 0.0 {
                *value = 0.0;
            }
        }
    }
    board
}

fn deserialized_drawing(drawing: &mut Drawing) {
    match drawing {
        Drawing::Shape(shape) => {
            shape.net = shape.net.max(0);
            deserialized_shape(&mut shape.base);
        }
        Drawing::TextBox(textbox) => deserialized_text_box(textbox),
        Drawing::Table(table) => table.cells.iter_mut().for_each(|cell| deserialized_text_box(&mut cell.textbox)),
        _ => {}
    }
}

fn deserialized_text_box(textbox: &mut TextBox) {
    let shape = &mut textbox.shape;
    shape.stroke = TextBox::default().shape.stroke;
    if shape.shape == ShapeType::Poly {
        shape.start = poly_set_vertices(&shape.poly).next().unwrap_or_default();
        shape.shape = ShapeType::Rectangle;
        shape.poly.clear();
    }
}

fn deserialized_shape(shape: &mut EdaShape) {
    shape.poly.iter_mut().flatten().for_each(deserialized_chain);
    if shape.shape == ShapeType::Arc {
        shape.set_arc_geometry(shape.start, shape.arc_mid(), shape.end);
    }
}

fn deserialized_zone(zone: &mut Zone, in_footprint: bool) {
    zone.locked = false;
    zone.net = zone.net.max(0);
    zone.is_rule_area |= in_footprint;
    zone.hatch_smoothing_level = Zone::new().hatch_smoothing_level;
    zone.outline.iter_mut().for_each(deserialized_chain);
    if !zone.is_filled {
        zone.fills.clear();
    }
    for fill in zone.fills.values_mut() {
        fill.outlines.iter_mut().for_each(deserialized_chain);
        fill.islands.clear();
    }
    if zone.is_rule_area {
        let new = Zone::new();
        *zone = Zone {
            pad_connection: new.pad_connection,
            thermal_spoke_width: new.thermal_spoke_width,
            thermal_gap: new.thermal_gap,
            clearance: new.clearance,
            min_thickness: new.min_thickness,
            island_removal_mode: new.island_removal_mode,
            min_island_area: new.min_island_area,
            fill_mode: new.fill_mode,
            corner_smoothing: new.corner_smoothing,
            corner_radius: new.corner_radius,
            hatch_thickness: new.hatch_thickness,
            hatch_gap: new.hatch_gap,
            hatch_orientation: new.hatch_orientation,
            hatch_smoothing_value: new.hatch_smoothing_value,
            hatch_hole_min_area: new.hatch_hole_min_area,
            hatch_border_algorithm: new.hatch_border_algorithm,
            teardrop_type: new.teardrop_type,
            layer_properties: new.layer_properties,
            ..zone.clone()
        };
    }
}

fn deserialized_chain(chain: &mut LineChain) {
    let mut new = LineChain::default();
    for vertex in 0..chain.point_count() {
        if chain.is_arc_start(vertex) {
            let arc = &chain.arcs[chain.arc_index(vertex) as usize];
            new.append_arc(ShapeArc::new(arc.start, arc.mid, arc.end));
        } else if !chain.is_arc_segment(vertex) {
            new.append(chain.points[vertex]);
        }
    }
    new.set_closed(chain.closed);
    *chain = new;
}

/// The text render caches, which no message packs, cleared.
fn without_render_caches(drawing: &Drawing) -> Drawing {
    let mut drawing = drawing.clone();
    match &mut drawing {
        Drawing::Text(text) => text.base.render_cache = None,
        Drawing::Dimension(dimension) => dimension.text.base.render_cache = None,
        Drawing::TextBox(textbox) => textbox.text.render_cache = None,
        Drawing::Table(table) => table.cells.iter_mut().for_each(|cell| cell.textbox.text.render_cache = None),
        _ => {}
    }
    drawing
}

fn footprint_without_render_caches(footprint: &Footprint) -> Footprint {
    let mut footprint = footprint.clone();
    footprint.fields.iter_mut().for_each(|field| field.text.base.render_cache = None);
    footprint.drawings = footprint.drawings.iter().map(without_render_caches).collect();
    footprint
}

/// Where the Debug forms of two unequal values first differ, with some text around it.
fn difference<T: PartialEq + std::fmt::Debug>(new: &T, old: &T) -> Option<String> {
    if new == old {
        return None;
    }
    let (new, old) = (format!("{new:?}"), format!("{old:?}"));
    let at = new.bytes().zip(old.bytes()).position(|(x, y)| x != y).unwrap_or(new.len().min(old.len()));
    let from = new.floor_char_boundary(at.saturating_sub(80));
    let around = |text: &str| text[from..text.ceil_char_boundary((at + 60).min(text.len()))].to_string();
    Some(format!("new {:?} | old {:?}", around(&new), around(&old)))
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
        let started = Instant::now();
        eprintln!("{name}: round trip");
        round_trip_board(&mut tally, &name, board);
        drop(engine);
        let api = ApiServer::new(Engine::open(&copy).expect("the copy opened once"));
        let (token, board_uuid) = (api.token().to_string(), api.board_uuid().expect("a board has a handler"));
        let snapshot = Snapshot::of(&api.engine);
        *shared.lock().unwrap_or_else(|p| p.into_inner()) = Some(api);
        eprintln!("{name}: request script at {:.1} s", started.elapsed().as_secs_f64());
        run_script(&mut tally, &mut client, &name, &snapshot, board_uuid, &token);
        eprintln!("{name}: commit script at {:.1} s", started.elapsed().as_secs_f64());
        run_commit_script(&mut tally, &mut client, &socket, &shared, &name, &snapshot, board_uuid, &token);
        eprintln!("{name}: done at {:.1} s", started.elapsed().as_secs_f64());
    }
    println!("boards: {boards}, over {BOARD_SIZE_LIMIT} bytes: {too_large}, kicad-cli failed: {}, unreadable: {}", oracle_failed.len(), unread.len());
    for (kind, counts) in &tally.kinds {
        println!("{kind}: {} items, {} messages equal, {} objects equal", counts.items, counts.bytes_equal, counts.objects_equal);
    }
    println!("responses: {}, equal: {}", tally.responses, tally.responses_equal);
    println!("failures: {}", tally.failures.len());
    let mut groups: BTreeMap<String, Vec<&String>> = BTreeMap::new();
    for failure in &tally.failures {
        let key = failure.splitn(3, ": ").nth(1).unwrap_or("").to_string();
        groups.entry(key).or_default().push(failure);
    }
    for (key, failures) in &groups {
        println!("{key}: {} failures", failures.len());
        for failure in failures.iter().take(FAILURES_SHOWN) {
            println!("  FAIL {failure}");
        }
    }
    for line in oracle_failed.iter().chain(&unread) {
        println!("SKIP {line}");
    }
    for failure in &tally.failures {
        eprintln!("FAIL {failure}");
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
                    (pack_any(&pack_arc(&ctx, &arc)), difference(&arc, track))
                });
                tally.round_trip(name, "arc", first, second);
            }
            BoardTrack::Track(track) => {
                let first = pack_any(&pack_track(&ctx, track));
                let second = unpack_any::<bt::Track>(&first).map(|msg| {
                    let new = unpack_track(&msg, &mut Nets(&mut nets));
                    (pack_any(&pack_track(&ctx, &new)), difference(&new, track))
                });
                tally.round_trip(name, "track", first, second);
            }
            BoardTrack::Via(via) => {
                let first = pack_any(&pack_via(&ctx, via));
                let second = unpack_any::<bt::Via>(&first).and_then(|msg| unpack_via(&msg, Via::new(), &mut Nets(&mut nets))).map(|new| (pack_any(&pack_via(&ctx, &new)), difference(&new, via)));
                tally.round_trip(name, "via", first, second);
            }
        }
    }
    let kept = deserialized(board);
    for (footprint, kept) in board.footprints.iter().zip(&kept.footprints) {
        let kept = footprint_without_render_caches(kept);
        let second = unpack_any::<bt::FootprintInstance>(&pack_any(&pack_footprint(&ctx, footprint)))
            .and_then(|msg| unpack_footprint(&msg, board.copper_layer_count, &mut Nets(&mut nets)))
            .map(|new| (pack_any(&pack_footprint(&ctx, &new)), difference(&new, &kept)));
        tally.round_trip(name, "footprint", pack_any(&pack_footprint(&ctx, &kept)), second);
    }
    for (zone, kept) in board.zones.iter().zip(&kept.zones) {
        let second = unpack_any::<bt::Zone>(&pack_any(&pack_zone(&ctx, zone, None)))
            .and_then(|msg| unpack_zone(&msg, false, &mut Nets(&mut nets)))
            .map(|new| (pack_any(&pack_zone(&ctx, &new, None)), difference(&new, kept)));
        tally.round_trip(name, "zone", pack_any(&pack_zone(&ctx, kept, None)), second);
    }
    for (drawing, kept) in board.drawings.iter().zip(&kept.drawings) {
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
        let kept = without_render_caches(kept);
        let second = unpack_drawing(&pack_drawing(&ctx, drawing, None), None, &mut Nets(&mut nets)).map(|new| (pack_drawing(&ctx, &new, None), difference(&new, &kept)));
        tally.round_trip(name, kind, pack_drawing(&ctx, &kept, None), second);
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

/// The served board as the server loaded it. A pad without a uuid in its file gets a new one at each load, so the
/// expected responses are made from the server's own load, with the items of each net code that `GetNetItems` gives
/// there and the project's net settings.
struct Snapshot {
    path: PathBuf,
    board: Board,
    project_name: String,
    dir: PathBuf,
    net_items: Vec<Vec<ConnectedRef>>,
    net_settings: NetSettings,
}

impl Snapshot {
    fn of(engine: &Engine) -> Snapshot {
        let (path, board) = engine.design().board.clone().expect("the server holds a board");
        let project_name = match &engine.project {
            Some(project) => project.name.clone(),
            None => path.file_stem().expect("a board file").to_string_lossy().into_owned(),
        };
        let connectivity = engine.design().connectivity().expect("a loaded board has connectivity data");
        let types = [PCB_PAD_T, PCB_VIA_T, PCB_TRACE_T, PCB_ARC_T, PCB_SHAPE_T, PCB_ZONE_T];
        let net_items = (0..board.nets.len() as i32).map(|code| connectivity.net_items(code, &types)).collect();
        let net_settings = NetSettings::load(engine.project.as_ref().map(|project| &project.file), &board.legacy);
        Snapshot { path, board, project_name, dir: engine.design().dir.clone(), net_items, net_settings }
    }
}

fn run_script(tally: &mut Tally, client: &mut RequestClient, name: &str, snapshot: &Snapshot, board_uuid: Kiid, token: &str) {
    let (path, board) = (&snapshot.path, &snapshot.board);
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

    let directory = format!("{}{}", snapshot.dir.display(), std::path::MAIN_SEPARATOR);
    let project = ct::ProjectSpecifier { name: snapshot.project_name.clone(), path: directory };
    let open = ct::DocumentSpecifier { project: Some(project), ..document.clone() };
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
    let mut uses: BTreeMap<Kiid, usize> = BTreeMap::new();
    for item in &by_id {
        *uses.entry(item_uuid(item)).or_default() += 1;
    }
    by_id.retain(|item| uses[&item_uuid(item)] == 1);
    let ids: Vec<ct::Kiid> = by_id.iter().map(|item| ct::Kiid { value: item_uuid(item).to_string() }).collect();
    let by_id_request = cmd::GetItemsById { header: header.clone(), items: ids.clone() };
    let expected = if ids.is_empty() {
        error(token, ApiStatusCode::AsBadRequest, "none of the requested IDs were found or valid")
    } else {
        ok(token, &items_response(by_id.into_iter().map(|item| item.pack(&ctx)).collect()))
    };
    send("GetItemsById", request("", &by_id_request), expected);
    run_board_queries(&mut send, snapshot, &ctx, &document, token);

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

/// The nets in the order of `NETINFO_LIST`, a map keyed by name: `wxString` compares UTF-16 code units, and the map
/// keeps one net for each name.
fn nets_by_name(board: &Board) -> Vec<(i32, &str)> {
    let mut nets: Vec<(i32, &str)> = board.nets.iter().enumerate().map(|(code, name)| (code as i32, name.as_str())).collect();
    nets.sort_by(|a, b| a.1.encode_utf16().cmp(b.1.encode_utf16()));
    nets.dedup_by(|a, b| a.1 == b.1);
    nets
}

/// The uuid of an item that the scripts request. A board may give one uuid to several items: KiCad keeps them as
/// loaded, `RepairDuplicateItemUuids` runs only as a user action, and a lookup by id answers one of them.
fn item_uuid(item: &ItemRef) -> Kiid {
    match item {
        ItemRef::Footprint(fp) => fp.uuid,
        ItemRef::Pad(pad, _) => pad.uuid,
        ItemRef::Track(track) => track.uuid(),
        ItemRef::Field(field, _) => field.text.uuid,
        ItemRef::Zone(zone, _) => zone.uuid,
        ItemRef::Drawing(drawing, _) => drawing.uuid(),
        _ => unreachable!("the scripts request no other kind by id"),
    }
}

fn net_message(&(code, name): &(i32, &str)) -> bt::Net {
    bt::Net { code: Some(bt::NetCode { value: code }), name: name.to_string() }
}

fn connected_item(board: &Board, item: ConnectedRef) -> ItemRef<'_> {
    match item {
        ConnectedRef::Pad { footprint, pad } => {
            let footprint = &board.footprints[footprint as usize];
            ItemRef::Pad(&footprint.pads[pad as usize], footprint)
        }
        ConnectedRef::Track(index) => ItemRef::Track(&board.tracks[index as usize]),
        ConnectedRef::Zone(index) => ItemRef::Zone(&board.zones[index as usize], None),
        ConnectedRef::Shape(index) => ItemRef::Drawing(&board.drawings[index as usize], None),
    }
}

/// `BOARD::GetLayerID`: the first layer whose name or user name matches, then the standard names.
fn layer_id(board: &Board, name: &str) -> PcbLayerId {
    match board.layers.iter().position(|layer| layer.name == name || layer.user_name == name) {
        Some(index) => PcbLayerId(index as i32),
        None => (0..PCB_LAYER_ID_COUNT).map(PcbLayerId).find(|layer| layer.standard_name() == name).unwrap_or(UNDEFINED_LAYER),
    }
}

/// The board queries of `API_HANDLER_PCB`: nets, net items, net classes, layers, origins, the title block and the
/// variants, then a request for another document.
fn run_board_queries(send: &mut impl FnMut(&str, Vec<u8>, ApiResponse), snapshot: &Snapshot, ctx: &BoardCtx, document: &ct::DocumentSpecifier, token: &str) {
    let board = &snapshot.board;
    let header = Some(ct::ItemHeader { document: Some(document.clone()), container: None, field_mask: None });
    let by_name = nets_by_name(board);
    let get_nets = |netclass_filter: Vec<String>| request("", &bc::GetNets { board: Some(document.clone()), netclass_filter });
    send("GetNets", get_nets(Vec::new()), ok(token, &bc::NetsResponse { nets: by_name.iter().map(net_message).collect() }));

    let settings = &snapshot.net_settings;
    let effective: Vec<NetClass> = by_name.iter().map(|(_, name)| settings.effective_net_class(name)).collect();
    let mut classes: Vec<String> = std::iter::once(settings.default_net_class.name()).chain(settings.net_classes.keys().cloned()).collect();
    classes.push("no such class".to_string());
    let in_classes = |classes: &[String]| -> Vec<(i32, &str)> {
        by_name.iter().zip(&effective).filter(|(_, nc)| classes.iter().any(|class| nc.contains_netclass_with_name(class))).map(|(net, _)| *net).collect()
    };
    for class in &classes {
        let nets = in_classes(std::slice::from_ref(class)).iter().map(net_message).collect();
        send(&format!("GetNets of net class {class}"), get_nets(vec![class.clone()]), ok(token, &bc::NetsResponse { nets }));
    }
    let nets = in_classes(&classes).iter().map(net_message).collect();
    send("GetNets of every net class", get_nets(classes.clone()), ok(token, &bc::NetsResponse { nets }));

    let items = |nets: &[(i32, &str)], pads_only: bool| {
        let mut inserted = BTreeSet::new();
        let items = nets
            .iter()
            .flat_map(|(code, _)| &snapshot.net_items[*code as usize])
            .filter(|item| !pads_only || matches!(item, ConnectedRef::Pad { .. }))
            .map(|item| connected_item(board, *item))
            .filter(|item| inserted.insert(item_uuid(item)))
            .map(|item| item.pack(ctx))
            .collect();
        items_response(items)
    };
    let mut by_code = by_name.clone();
    by_code.sort();
    let mut requested: Vec<bt::Net> = by_code.iter().map(net_message).collect();
    requested.push(net_message(&(-1, "no such net")));
    let by_net = |types: Vec<i32>| request("", &bc::GetItemsByNet { header: header.clone(), types, nets: requested.clone() });
    let pad = kicad_t_to_proto(KicadT::PcbPad) as i32;
    send("GetItemsByNet", by_net(Vec::new()), ok(token, &items(&by_code, false)));
    send("GetItemsByNet of pads", by_net(vec![pad]), ok(token, &items(&by_code, true)));
    send("GetItemsByNet of footprints", by_net(vec![kicad_t_to_proto(KicadT::PcbFootprint) as i32]), ok(token, &items_response(Vec::new())));
    let no_type = error(token, ApiStatusCode::AsBadRequest, "none of the requested types are valid for a Board object");
    send("GetItemsByNet of an unknown type", by_net(vec![ct::KiCadObjectType::KotUnknown as i32]), no_type);

    let by_class = |types: Vec<i32>, net_classes: Vec<String>| request("", &bc::GetItemsByNetClass { header: header.clone(), types, net_classes });
    send("GetItemsByNetClass", by_class(Vec::new(), Vec::new()), ok(token, &items(&by_name, false)));
    send("GetItemsByNetClass of pads", by_class(vec![pad], Vec::new()), ok(token, &items(&by_name, true)));
    for class in &classes {
        let expected = items(&in_classes(std::slice::from_ref(class)), false);
        send(&format!("GetItemsByNetClass {class}"), by_class(Vec::new(), vec![class.clone()]), ok(token, &expected));
    }

    let mut enabled = board.enabled_layers;
    enabled.reset(RESCUE);
    let enabled = enabled.or(Lset::all_cu_mask(board.copper_layer_count));
    let layers = bc::BoardEnabledLayersResponse { copper_layer_count: board.copper_layer_count as u32, layers: pack_layer_set(enabled) };
    send("GetBoardEnabledLayers", request("", &bc::GetBoardEnabledLayers { board: Some(document.clone()) }), ok(token, &layers));
    for layer in enabled.seq() {
        let name = board.layer_name(layer);
        let layer_name = request("", &bc::GetBoardLayerName { board: Some(document.clone()), layer: layer_to_proto(layer) });
        send("GetBoardLayerName", layer_name, ok(token, &bc::BoardLayerNameResponse { name: name.clone() }));
        for name in [name, board.layers[layer.0 as usize].name.clone()] {
            let expected = bc::BoardLayerResponse { layer: layer_to_proto(layer_id(board, &name)) };
            send("GetBoardLayerByName", request("", &bc::GetBoardLayerByName { board: Some(document.clone()), name }), ok(token, &expected));
        }
    }
    let missing = request("", &bc::GetBoardLayerByName { board: Some(document.clone()), name: "no such layer".to_string() });
    send("GetBoardLayerByName of a missing layer", missing, ok(token, &bc::BoardLayerResponse { layer: layer_to_proto(UNDEFINED_LAYER) }));

    let origin = |kind: bc::BoardOriginType| request("", &bc::GetBoardOrigin { board: Some(document.clone()), r#type: kind as i32 });
    send("GetBoardOrigin grid", origin(bc::BoardOriginType::BotGrid), ok(token, &pack_vector2(board.design.grid_origin).unwrap_or_default()));
    send("GetBoardOrigin drill", origin(bc::BoardOriginType::BotDrill), ok(token, &pack_vector2(board.design.aux_origin).unwrap_or_default()));
    send("GetBoardOrigin unknown", origin(bc::BoardOriginType::BotUnknown), error(token, ApiStatusCode::AsBadRequest, "Unexpected origin type"));

    let block = &board.title_block;
    let [comment1, comment2, comment3, comment4, comment5, comment6, comment7, comment8, comment9] = block.comments.clone();
    let title_block = ct::TitleBlockInfo {
        title: block.title.clone(),
        date: block.date.clone(),
        revision: block.revision.clone(),
        company: block.company.clone(),
        comment1,
        comment2,
        comment3,
        comment4,
        comment5,
        comment6,
        comment7,
        comment8,
        comment9,
    };
    send("GetTitleBlockInfo", request("", &cmd::GetTitleBlockInfo { document: Some(document.clone()) }), ok(token, &title_block));
    let variants = board.variants.iter().map(|variant| ct::DesignVariant { name: variant.name.clone(), description: variant.description.clone() }).collect();
    let expected = cmd::VariantsResponse { document: Some(document.clone()), variants };
    send("GetVariants", request("", &cmd::GetVariants { document: Some(document.clone()) }), ok(token, &expected));
    let current = request("", &cmd::GetCurrentVariant { document: Some(document.clone()) });
    send("GetCurrentVariant", current, ok(token, &cmd::CurrentVariantResponse { name: None }));

    let Some(ct::document_specifier::Identifier::BoardFilename(file_name)) = &document.identifier else { unreachable!("a board document") };
    let other_name = format!("other-{file_name}");
    let other = ct::DocumentSpecifier { identifier: Some(ct::document_specifier::Identifier::BoardFilename(other_name.clone())), ..document.clone() };
    let not_open = error(token, ApiStatusCode::AsBadRequest, &format!("the requested document {other_name} is not open"));
    send("GetNets of another document", request("", &bc::GetNets { board: Some(other.clone()), netclass_filter: Vec::new() }), not_open);
    let in_other = Some(ct::ItemHeader { document: Some(other), container: None, field_mask: None });
    let unhandled = error(token, ApiStatusCode::AsUnhandled, "no handler available for request of type kiapi.board.commands.GetItemsByNetClass");
    send("GetItemsByNetClass of another document", request("", &bc::GetItemsByNetClass { header: in_other, types: Vec::new(), net_classes: Vec::new() }), unhandled);
}

fn item_ok() -> Option<cmd::ItemStatus> {
    Some(cmd::ItemStatus { code: cmd::ItemStatusCode::IscOk as i32, error_message: String::new() })
}

fn item_error(code: cmd::ItemStatusCode, message: &str) -> Option<cmd::ItemStatus> {
    Some(cmd::ItemStatus { code: code as i32, error_message: message.to_string() })
}

fn created(items: Vec<(Option<cmd::ItemStatus>, Any)>) -> cmd::CreateItemsResponse {
    let created_items = items.into_iter().map(|(status, item)| cmd::ItemCreationResult { status, item: Some(item) }).collect();
    cmd::CreateItemsResponse { header: None, status: ct::ItemRequestStatus::IrsOk as i32, created_items }
}

fn updated(items: Vec<(Option<cmd::ItemStatus>, Any)>) -> cmd::UpdateItemsResponse {
    let updated_items = items.into_iter().map(|(status, item)| cmd::ItemUpdateResult { status, item: Some(item) }).collect();
    cmd::UpdateItemsResponse { header: None, status: ct::ItemRequestStatus::IrsOk as i32, updated_items }
}

fn with_server<R>(shared: &Mutex<Option<ApiServer>>, look: impl FnOnce(&ApiServer) -> R) -> R {
    let guard = shared.lock().unwrap_or_else(|p| p.into_inner());
    look(guard.as_ref().expect("a server is set"))
}

/// The uuids that several items of the board share, a footprint's own items included. KiCad's lookup by id answers
/// one of them, and the engine's `item.replace` refuses such an id or replaces another item, so the commit script
/// leaves these items out, as the request script leaves them out of `GetItemsById`.
fn shared_uuids(board: &Board, ctx: &BoardCtx) -> BTreeSet<Kiid> {
    let mut ids: Vec<Kiid> = top_level_items(board, ctx).into_iter().map(|(id, _)| id).collect();
    ids.extend(board.generators.iter().map(|generator| generator.uuid));
    for footprint in &board.footprints {
        ids.extend(footprint.pads.iter().map(|pad| pad.uuid));
        ids.extend(footprint.fields.iter().map(|field| field.text.uuid));
        ids.extend(footprint.drawings.iter().map(|drawing| drawing.uuid()));
        ids.extend(footprint.zones.iter().map(|zone| zone.uuid));
        ids.extend(footprint.groups.iter().map(|group| group.uuid));
        ids.extend(footprint.points.iter().map(|point| point.uuid));
    }
    let mut uses: BTreeMap<Kiid, usize> = BTreeMap::new();
    for id in ids {
        *uses.entry(id).or_default() += 1;
    }
    uses.into_iter().filter(|(_, count)| *count > 1).map(|(id, _)| id).collect()
}

/// An item whose uuid another item shares is not updated, so the expected board keeps it as loaded.
fn keep_shared<T: Clone>(kept: &mut [T], loaded: &[T], uuid: impl Fn(&T) -> Kiid, shared: &BTreeSet<Kiid>) {
    for (kept, loaded) in kept.iter_mut().zip(loaded) {
        if shared.contains(&uuid(loaded)) {
            kept.clone_from(loaded);
        }
    }
}

/// Every item that `GetItems` lists at the top of the board, packed, in the order of the lists.
fn top_level_items(board: &Board, ctx: &BoardCtx) -> Vec<(Kiid, Any)> {
    let mut items: Vec<(Kiid, Any)> = board.footprints.iter().map(|fp| (fp.uuid, ItemRef::Footprint(fp).pack(ctx))).collect();
    items.extend(board.tracks.iter().map(|track| (track.uuid(), ItemRef::Track(track).pack(ctx))));
    items.extend(board.drawings.iter().filter(|d| !matches!(d, Drawing::Target(_))).map(|d| (d.uuid(), ItemRef::Drawing(d, None).pack(ctx))));
    items.extend(board.zones.iter().map(|zone| (zone.uuid, ItemRef::Zone(zone, None).pack(ctx))));
    items.extend(board.groups.iter().map(|group| (group.uuid, ItemRef::Group(group, None).pack(ctx))));
    items.extend(board.points.iter().map(|point| (point.uuid, ItemRef::Point(point, None).pack(ctx))));
    items
}

struct Session<'a> {
    client: &'a mut RequestClient,
    socket: &'a Path,
    name: &'a str,
    token: &'a str,
    header: Option<ct::ItemHeader>,
}

impl Session<'_> {
    fn send(&mut self, tally: &mut Tally, label: &str, bytes: Vec<u8>, expected: Option<ApiResponse>) -> ApiResponse {
        eprintln!("{}:   {label} ({} bytes)", self.name, bytes.len());
        let got = match self.client.request(&bytes) {
            Ok(got) => got,
            Err(error) => {
                tally.check(self.name, label, false, || format!("{error} ({} bytes sent)", bytes.len()));
                *self.client = RequestClient::dial(self.socket).unwrap_or_else(|e| panic!("{}: {e}", self.socket.display()));
                self.client.recv_max_size = 0;
                return ApiResponse::default();
            }
        };
        if let Some(expected) = expected {
            tally.response(self.name, label, &got, &expected);
        }
        ApiResponse::decode(got.as_slice()).unwrap_or_default()
    }

    fn begin(&mut self, tally: &mut Tally) -> Option<Kiid> {
        let begin = request(self.token, &cmd::BeginCommit { header: self.header.clone() });
        let response = self.send(tally, "BeginCommit", begin, None);
        let id = response.message.as_ref().and_then(unpack_any::<cmd::BeginCommitResponse>).and_then(|r| r.id).and_then(|id| Kiid::parse(&id.value));
        tally.check(self.name, "BeginCommit", id.is_some(), || describe(&response));
        id
    }

    fn end(&mut self, id: Option<Kiid>, action: cmd::CommitAction, message: &str) -> Vec<u8> {
        let id = id.map(|id| ct::Kiid { value: id.to_string() });
        request(self.token, &cmd::EndCommit { id, action: action as i32, message: message.to_string(), header: self.header.clone() })
    }
}

/// The commit requests of `API_HANDLER_EDITOR`: an update of every item in one commit must leave the saved board as
/// KiCad's unpack of each item gives it back (`deserialized`), a dropped commit must change nothing, and the items
/// that no group holds must come back unchanged after a delete and a create. Then the per-item and request errors.
#[allow(clippy::too_many_arguments)]
fn run_commit_script(
    tally: &mut Tally,
    client: &mut RequestClient,
    socket: &Path,
    shared: &Mutex<Option<ApiServer>>,
    name: &str,
    snapshot: &Snapshot,
    board_uuid: Kiid,
    token: &str,
) {
    let (path, board) = (&snapshot.path, &snapshot.board);
    let ctx = BoardCtx::new(board, board_uuid);
    let file_name = path.file_name().expect("a board file").to_string_lossy().into_owned();
    let document = ct::DocumentSpecifier {
        r#type: ct::DocumentType::DoctypePcb as i32,
        project: None,
        identifier: Some(ct::document_specifier::Identifier::BoardFilename(file_name)),
    };
    let header = Some(ct::ItemHeader { document: Some(document), container: None, field_mask: None });
    let mut session = Session { client, socket, name, token, header: header.clone() };
    let saved = || with_server(shared, |api| api.engine.design().render(DocId::Board));

    let none = error(token, ApiStatusCode::AsBadRequest, "the client api-compare does not has a commit in progress");
    let end = session.end(None, cmd::CommitAction::CmaCommit, "");
    session.send(tally, "EndCommit without a commit", end, Some(none));
    let Some(id) = session.begin(tally) else { return };
    let twice = error(token, ApiStatusCode::AsBadRequest, "the client api-compare already has a commit in progress");
    session.send(tally, "BeginCommit twice", request(token, &cmd::BeginCommit { header: header.clone() }), Some(twice));
    let wrong = Kiid::random();
    let mismatch = error(token, ApiStatusCode::AsBadRequest, &format!("the id {wrong} does not match the commit in progress"));
    let end = session.end(Some(wrong), cmd::CommitAction::CmaCommit, "");
    session.send(tally, "EndCommit of another id", end, Some(mismatch));

    let shared_ids = shared_uuids(board, &ctx);
    let mut kept_board = deserialized(board);
    keep_shared(&mut kept_board.footprints, &board.footprints, |footprint| footprint.uuid, &shared_ids);
    keep_shared(&mut kept_board.tracks, &board.tracks, |track| track.uuid(), &shared_ids);
    keep_shared(&mut kept_board.drawings, &board.drawings, |drawing| drawing.uuid(), &shared_ids);
    keep_shared(&mut kept_board.zones, &board.zones, |zone| zone.uuid, &shared_ids);
    keep_shared(&mut kept_board.groups, &board.groups, |group| group.uuid, &shared_ids);
    keep_shared(&mut kept_board.points, &board.points, |point| point.uuid, &shared_ids);
    let unshared = |items: Vec<(Kiid, Any)>| -> Vec<(Kiid, Any)> { items.into_iter().filter(|(id, _)| !shared_ids.contains(id)).collect() };
    let all = unshared(top_level_items(board, &ctx));
    let kept_all = unshared(top_level_items(&kept_board, &ctx));
    let server_items = || -> BTreeMap<Kiid, Any> {
        with_server(shared, |api| {
            let (_, board) = api.engine.design().board.as_ref().expect("the server holds a board");
            top_level_items(board, &BoardCtx::new(board, board_uuid)).into_iter().filter(|(id, _)| !shared_ids.contains(id)).collect()
        })
    };
    let check_items = |tally: &mut Tally, label: &str| {
        let after = server_items();
        let changed = kept_all.iter().find(|(id, item)| after.get(id) != Some(item));
        tally.check(name, label, changed.is_none() && after.len() == kept_all.len(), || match changed {
            Some((id, item)) => match after.get(id) {
                Some(new) => format!("{id} {}: {}", item.type_url, any_difference(new, item)),
                None => format!("{id} {} is missing", item.type_url),
            },
            None => format!("{} items before, {} after", kept_all.len(), after.len()),
        });
    };
    for range in request_chunks(&all) {
        let update = cmd::UpdateItems { header: header.clone(), items: all[range.clone()].iter().map(|(_, item)| item.clone()).collect() };
        let expected = ok(token, &updated(kept_all[range].iter().map(|(_, item)| (item_ok(), item.clone())).collect()));
        session.send(tally, "UpdateItems of every item", request(token, &update), Some(expected));
    }
    let end = session.end(Some(id), cmd::CommitAction::CmaCommit, "api-compare: update every item");
    session.send(tally, "EndCommit", end, Some(ok(token, &cmd::EndCommitResponse {})));
    let updated_board = saved();
    let expected_board = write_board(&kept_board);
    tally.check(name, "board after the update of every item", updated_board == expected_board, || first_line_difference(&expected_board, &updated_board));
    check_items(tally, "items after the update of every item");

    let Some(id) = session.begin(tally) else { return };
    let footprints: Vec<ct::Kiid> = board.footprints.iter().map(|fp| ct::Kiid { value: fp.uuid.to_string() }).collect();
    if !footprints.is_empty() {
        session.send(tally, "DeleteItems in a commit", request(token, &cmd::DeleteItems { header: header.clone(), item_ids: footprints }), None);
    }
    let end = session.end(Some(id), cmd::CommitAction::CmaDrop, "");
    session.send(tally, "EndCommit drop", end, Some(ok(token, &cmd::EndCommitResponse {})));
    let after = saved();
    tally.check(name, "board after a dropped commit", after == updated_board, || first_line_difference(&updated_board, &after));

    let mut kept: BTreeSet<Kiid> = board.groups.iter().flat_map(|g| g.members.iter().copied()).collect();
    kept.extend(board.generators.iter().flat_map(|g| g.members.iter().copied()));
    kept.extend(board.footprints.iter().map(|fp| fp.uuid));
    kept.extend(board.groups.iter().map(|g| g.uuid));
    let movable: Vec<(Kiid, Any)> = kept_all.iter().filter(|(id, _)| !kept.contains(id)).cloned().collect();
    if !movable.is_empty() {
        for chunk in movable.chunks(IDS_PER_REQUEST) {
            let ids: BTreeSet<Kiid> = chunk.iter().map(|(id, _)| *id).collect();
            let deleted_items = ids
                .iter()
                .map(|id| cmd::ItemDeletionResult { id: Some(ct::Kiid { value: id.to_string() }), status: cmd::ItemDeletionStatus::IdsOk as i32 })
                .collect();
            let delete = cmd::DeleteItems { header: header.clone(), item_ids: chunk.iter().map(|(id, _)| ct::Kiid { value: id.to_string() }).collect() };
            let expected = ok(token, &cmd::DeleteItemsResponse { header: None, status: ct::ItemRequestStatus::IrsOk as i32, deleted_items });
            session.send(tally, "DeleteItems of the ungrouped items", request(token, &delete), Some(expected));
        }
        for range in request_chunks(&movable) {
            let chunk = &movable[range];
            let create = cmd::CreateItems { header: header.clone(), items: chunk.iter().map(|(_, item)| item.clone()).collect(), container: None };
            let expected = ok(token, &created(chunk.iter().map(|(_, item)| (item_ok(), item.clone())).collect()));
            session.send(tally, "CreateItems of the deleted items", request(token, &create), Some(expected));
        }
        check_items(tally, "items after the delete and the create");
    }

    if let Some((id, existing)) = all.first() {
        let message = format!("an item with UUID {id} already exists");
        let expected = ok(token, &created(vec![(item_error(cmd::ItemStatusCode::IscExisting, &message), existing.clone())]));
        let create = cmd::CreateItems { header: header.clone(), items: vec![existing.clone()], container: None };
        session.send(tally, "CreateItems of an existing item", request(token, &create), Some(expected));
    }
    let ghost_id = Kiid::random();
    let ghost = pack_any(&bt::Track { id: Some(ct::Kiid { value: ghost_id.to_string() }), layer: bt::BoardLayer::BlFCu as i32, ..Default::default() });
    let message = format!("an item with UUID {ghost_id} does not exist");
    let expected = ok(token, &updated(vec![(item_error(cmd::ItemStatusCode::IscNonexistent, &message), ghost.clone())]));
    session.send(tally, "UpdateItems of a missing item", request(token, &cmd::UpdateItems { header: header.clone(), items: vec![ghost] }), Some(expected));
    let unknown = Any { type_url: "type.googleapis.com/kiapi.board.types.Nothing".to_string(), value: Vec::new() };
    let message = format!("Could not decode a valid type from {}", unknown.type_url);
    let expected = ok(token, &created(vec![(item_error(cmd::ItemStatusCode::IscInvalidType, &message), unknown.clone())]));
    session.send(tally, "CreateItems of an unknown type", request(token, &cmd::CreateItems { header: header.clone(), items: vec![unknown], container: None }), Some(expected));
    let pad = pack_any(&bt::Pad::default());
    let message = "Tried to create a pad in UNDEFINED, which is not a footprint";
    let expected = ok(token, &created(vec![(item_error(cmd::ItemStatusCode::IscInvalidType, message), pad.clone())]));
    session.send(tally, "CreateItems of a pad on the board", request(token, &cmd::CreateItems { header: header.clone(), items: vec![pad], container: None }), Some(expected));
    let broken = Any { type_url: "type.googleapis.com/kiapi.board.types.Track".to_string(), value: vec![0xff, 0xff] };
    let expected = error(token, ApiStatusCode::AsBadRequest, "could not unpack PCB_TRACK from request");
    session.send(tally, "CreateItems of a broken track", request(token, &cmd::CreateItems { header: header.clone(), items: vec![broken], container: None }), Some(expected));
    let expected = error(token, ApiStatusCode::AsBadRequest, "no valid items to delete were given");
    session.send(tally, "DeleteItems of nothing", request(token, &cmd::DeleteItems { header: header.clone(), item_ids: Vec::new() }), Some(expected));
    let lost = Kiid::random();
    let mut in_lost = header.clone().expect("set");
    in_lost.container = Some(ct::Kiid { value: lost.to_string() });
    let expected = error(token, ApiStatusCode::AsBadRequest, &format!("The requested container {lost} does not exist in this document"));
    session.send(tally, "CreateItems in a missing container", request(token, &cmd::CreateItems { header: Some(in_lost), items: Vec::new(), container: None }), Some(expected));
}

const IDS_PER_REQUEST: usize = 10_000;
const REQUEST_BYTES: usize = 900_000;

/// The items in runs whose messages stay under the server's receive limit, `NNG_OPT_RECVMAXSZ` of 1 MiB, which
/// KiCad's server keeps at NNG's default. An item over the limit goes alone, and the server refuses it.
fn request_chunks(items: &[(Kiid, Any)]) -> Vec<Range<usize>> {
    let mut chunks = Vec::new();
    let (mut start, mut bytes) = (0, 0);
    for (at, (_, item)) in items.iter().enumerate() {
        let size = item.encoded_len() + 8;
        if at > start && bytes + size > REQUEST_BYTES {
            chunks.push(start..at);
            (start, bytes) = (at, 0);
        }
        bytes += size;
    }
    if start < items.len() {
        chunks.push(start..items.len());
    }
    chunks
}

fn first_line_difference(a: &str, b: &str) -> String {
    let at = a.lines().zip(b.lines()).position(|(x, y)| x != y).unwrap_or(a.lines().count().min(b.lines().count()));
    format!("line {}: {:?} vs {:?}", at + 1, a.lines().nth(at).unwrap_or(""), b.lines().nth(at).unwrap_or(""))
}
