// Port of KiCad 10.0.8 pcbnew/pcb_io/easyeda/pcb_io_easyeda_plugin.cpp (FindBoardInStream, CanReadBoard and
// LoadBoard) with common/io/easyeda/easyeda_parser_structs.cpp.

use std::collections::BTreeMap;
use std::path::Path;

use serde_json::Value;

use crate::geom::util::ki_round;
use crate::import::common::wx_log::WxLog;
use crate::geom::vector2d::V2D;
use crate::geom::V2;
use crate::pcb::board::Board;
use crate::pcb::board_bbox::board_edges_bbox;
use crate::pcb::footprint::Footprint;
use crate::pcb::layer::{Lset, PcbLayerId};
use crate::pcb::units::{mils_to_iu, mm_to_iu};

use super::base::{at, wx_atoi, wx_split};
use crate::import::common::render_cache::fill_render_caches;
use super::pcb_parser::{layer_to_ki, PcbParser};
use super::structs::{DocType, Document};
use super::{zip, IoError};

/// `FindBoardInStream`: the first board, footprint or component document in a `.json` file or in a `.zip` archive,
/// searched depth first.
pub fn find_board_in_stream(name: &str, bytes: &[u8]) -> Result<Option<(Value, Document)>, IoError> {
    let lower = name.to_lowercase();
    if lower.ends_with(".json") {
        let Ok(json) = serde_json::from_slice::<Value>(strip_bom(bytes)) else { return Ok(None) };
        let doc = Document::from_json(&json)?;
        if matches!(doc.head.doc_type, DocType::Pcb | DocType::PcbModule | DocType::PcbComponent) {
            return Ok(Some((json, doc)));
        }
    } else if lower.ends_with(".zip") {
        let Ok(entries) = zip::read_entries(bytes) else { return Ok(None) };
        for entry in entries {
            if let Some(found) = find_board_in_stream(&entry.name, &entry.data)? {
                return Ok(Some(found));
            }
        }
    }
    Ok(None)
}

/// nlohmann's parser reads a UTF-8 byte order mark as white space.
pub fn strip_bom(bytes: &[u8]) -> &[u8] {
    bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes)
}

fn file_name(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

/// `PCB_IO_EASYEDA::CanReadBoard`.
pub fn can_read_board(path: &Path) -> bool {
    let name = file_name(path);
    let lower = name.to_lowercase();
    if !lower.ends_with(".json") && !lower.ends_with(".zip") {
        return false;
    }
    std::fs::read(path).ok().is_some_and(|bytes| matches!(find_board_in_stream(&name, &bytes), Ok(Some(_))))
}

/// The `layers` and `DRCRULE` members of `DOCUMENT_PCB`.
struct DocumentPcb {
    layers: Vec<String>,
}

impl DocumentPcb {
    fn from_json(json: &Value) -> Result<DocumentPcb, IoError> {
        let layers = json.get("layers").ok_or_else(|| IoError("[json.exception.out_of_range.403] key 'layers' not found".into()))?;
        let Value::Array(items) = layers else {
            return Err(IoError("[json.exception.type_error.302] type must be array".into()));
        };
        let layers = items
            .iter()
            .map(|item| item.as_str().map(str::to_string))
            .collect::<Option<Vec<_>>>()
            .ok_or_else(|| IoError("[json.exception.type_error.302] type must be string".into()))?;
        Ok(DocumentPcb { layers })
    }
}

/// `BOARD::SetCopperLayerCount`.
fn set_copper_layer_count(board: &mut Board, count: i32) {
    let copper = Lset::all_cu();
    board.enabled_layers = board.enabled_layers.without(copper).or(Lset::all_cu_mask(count));
    board.copper_layer_count = count;
}

/// `BOARD::SetLayerName`.
fn set_layer_name(board: &mut Board, layer: PcbLayerId, name: &str) {
    if name.is_empty() {
        board.layers[layer.0 as usize].user_name.clear();
    } else if !name.contains('"') && board.is_layer_enabled(layer) {
        board.layers[layer.0 as usize].user_name = name.to_string();
    }
}

/// `BOARD::Move`.
pub(crate) fn move_board(board: &mut Board, delta: V2) {
    use crate::core::pcb_item::{move_drawing, move_footprint, move_item, move_zone, BoardItem};
    for footprint in &mut board.footprints {
        move_footprint(footprint, delta);
    }
    for drawing in &mut board.drawings {
        move_drawing(drawing, delta);
    }
    for track in &mut board.tracks {
        let mut item = BoardItem::Track(track.clone());
        move_item(&mut item, delta);
        if let BoardItem::Track(moved) = item {
            *track = moved;
        }
    }
    for zone in &mut board.zones {
        move_zone(zone, delta);
    }
    for point in &mut board.points {
        point.pos += delta;
    }
}

/// `PCB_IO_EASYEDA::LoadBoard` as `JobImport` calls it: the error is the `IO_ERROR` text.
pub fn load_board_for_job(path: &Path, log: &mut WxLog) -> Result<Board, String> {
    load_board(path, log).map_err(|error| error.0)
}

/// `PCB_IO_EASYEDA::LoadBoard`. The messages of its `LOAD_INFO_REPORTER` scope reach `wxLogMessage`.
pub fn load_board(path: &Path, log: &mut WxLog) -> Result<Board, IoError> {
    let name = file_name(path);
    let bytes = std::fs::read(path).map_err(|error| IoError(format!("Unable to read '{name}': {error}")))?;
    let wrap = |error: IoError| IoError(format!("Error loading board '{name}': {}", error.0));
    let (json, doc) = find_board_in_stream(&name, &bytes)
        .map_err(wrap)?
        .ok_or_else(|| IoError(format!("Unable to find a valid board in '{name}'")))?;
    let pcb_doc = DocumentPcb::from_json(&json).map_err(wrap)?;

    let mut board = Board::default();
    let mut parser = PcbParser::new();
    const INNER_START: i32 = 21;
    const INNER_END: i32 = 52;
    let mut max_layer = INNER_START;
    let mut layer_names: BTreeMap<PcbLayerId, String> = BTreeMap::new();
    for layer_line in &pcb_doc.layers {
        let parts = wx_split(layer_line, '~');
        let layer_id = wx_atoi(at(&parts, 0));
        let layer_name = at(&parts, 1).to_string();
        let enabled = at(&parts, 5) != "false";
        if (INNER_START..=INNER_END).contains(&layer_id) && enabled {
            max_layer = layer_id + 1;
        }
        layer_names.insert(layer_to_ki(at(&parts, 0)), layer_name);
    }
    set_copper_layer_count(&mut board, 2 + max_layer - INNER_START);
    for (layer, name) in &layer_names {
        set_layer_name(&mut board, *layer, name);
    }

    let origin = V2D::new(doc.head.x, doc.head.y);
    let mut footprints: BTreeMap<String, Footprint> = BTreeMap::new();
    let parsed = parser.parse_board(&mut board, origin, &mut footprints, &doc.shape);
    for message in &parser.load_info {
        log.message(message);
    }
    parsed?;

    let outline_bbox = board_edges_bbox(&board);
    let page_center = V2D::new(
        f64::from(mils_to_iu(f64::from((board.page.width_mils / 2.0) as i32))),
        f64::from(mils_to_iu(f64::from((board.page.height_mils / 2.0) as i32))),
    );
    let center = outline_bbox.center();
    let mut offset = V2D::new(page_center.x - f64::from(center.x), page_center.y - f64::from(center.y));
    let align_grid = mm_to_iu(10.0);
    offset.x = f64::from(ki_round(offset.x / f64::from(align_grid)) * align_grid);
    offset.y = f64::from(ki_round(offset.y / f64::from(align_grid)) * align_grid);
    let offset = V2::new(ki_round(offset.x), ki_round(offset.y));
    move_board(&mut board, offset);
    board.design.aux_origin = offset;
    fill_render_caches(&mut board);
    Ok(board)
}
