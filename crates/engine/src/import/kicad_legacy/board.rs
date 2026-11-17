// Port of KiCad 10.0.8 pcbnew/pcb_io/kicad_legacy/pcb_io_kicad_legacy.cpp (LoadBoard and the board sections).

use std::collections::HashSet;
use std::fs;
use std::path::Path;

use crate::geom::corner_strategy::CornerStrategy;
use crate::geom::shape_poly_set::ShapePolySet;
use crate::geom::V2;
use crate::kiid::Kiid;
use crate::pcb::board::Board;
use crate::pcb::dimension::{Dimension, DimensionKind};
use crate::pcb::item::Drawing;
use crate::pcb::layer::*;
use crate::pcb::overbar::convert_to_new_overbar_notation;
use crate::pcb::page::{PageInfo, PageSizeType};
use crate::pcb::page::TitleBlock;
use crate::pcb::parser::Parser;
use crate::pcb::polyline::LineChain;
use crate::pcb::shape::{FillType, LineStyle, Shape, ShapeType, Stroke, ARC_HIGH_DEF};
use crate::pcb::target::Target;
use crate::pcb::text::{HAlign, Text, VAlign};
use crate::pcb::track::{BoardTrack, Track, Via, ViaType};
use crate::pcb::trigo::EdaAngle;
use crate::pcb::units::{ki_round, mm_to_iu, IU_PER_MILS, IU_PER_MM};
use crate::pcb::zone::{CornerSmoothing, HatchStyle, Zone, ZoneConnection, ZoneFill, ZoneFillMode};

use super::cline::{from_utf8, replace_illegal_file_name_chars, str_purge, CLine, LineReader};
use super::IoError;

pub const LEGACY_BOARD_FILE_VERSION: i32 = 2;

const LAYER_N_BACK: i32 = 0;
const LAYER_N_FRONT: i32 = 15;
const FIRST_NON_COPPER_LAYER: i32 = 16;
const LAST_NON_COPPER_LAYER: i32 = 28;
const ALL_CU_LAYERS: u32 = 0x0000_FFFF;
const DEFAULT_VIA_DRILL: i32 = 300_000;
const DEFAULT_UVIA_DRILL: i32 = 100_000;
const ZONE_BORDER_HATCH_DIST: i32 = 500_000;
const ZONE_BORDER_HATCH_MIN: i32 = 100_000;
const ZONE_BORDER_HATCH_MAX: i32 = 2_000_000;

/// `PCB_IO_KICAD_LEGACY::CanReadBoard`: a `.brd` file whose first line gives a legacy board version.
pub fn can_read_board(path: &Path) -> bool {
    path.extension().is_some_and(|e| e.eq_ignore_ascii_case("brd"))
        && fs::read(path).is_ok_and(|bytes| get_version(&mut LineReader::new(&bytes), "").is_ok())
}

/// `PCB_IO_KICAD_LEGACY::LoadBoard` on a file.
pub fn load_board_file(path: &Path, warnings: &mut Vec<String>) -> Result<Board, String> {
    let source = path.display().to_string();
    let bytes = fs::read(path).map_err(|_| format!("Unable to open file '{source}'"))?;
    load_board(&source, &bytes, warnings).map_err(|error| error.0)
}

/// `PCB_IO_KICAD_LEGACY::LoadBoard`. `source` names the file in messages; `warnings` receives what KiCad logs with `wxLogWarning`.
pub fn load_board(source: &str, bytes: &[u8], warnings: &mut Vec<String>) -> Result<Board, IoError> {
    let mut reader = LineReader::new(bytes);
    let version = get_version(&mut reader, source)?;
    let mut board = Board::default();
    board.file_format_version_at_load = version;
    let mut legacy = LegacyBoard {
        reader,
        source: source.to_string(),
        board,
        cu_count: 16,
        version,
        disk_to_biu: IU_PER_MILS / 10.0,
        net_codes: Vec::new(),
        via_drill: DEFAULT_VIA_DRILL,
        uvia_drill: DEFAULT_UVIA_DRILL,
        zone_clearance: mm_to_iu(0.5),
        net_classes: HashSet::new(),
        warnings: Vec::new(),
        show_legacy_segment_zone_warning: true,
    };
    let loaded = legacy.load_all_sections();
    warnings.append(&mut legacy.warnings);
    loaded?;
    let (via_drill, uvia_drill) = (legacy.via_drill, legacy.uvia_drill);
    for track in &mut legacy.board.tracks {
        if let BoardTrack::Via(via) = track {
            if via.padstack.drill.size.x <= 0 {
                let drill = if via.via_type == ViaType::Micro { uvia_drill } else { via_drill };
                via.padstack.drill.size = V2 { x: drill, y: drill };
            }
        }
    }
    Ok(legacy.board)
}

/// `getVersion`: the format version of the first line, or an error for a file that is not a legacy board.
pub fn get_version(reader: &mut LineReader, source: &str) -> Result<i32, IoError> {
    let line = reader.read_line().unwrap_or_else(|| CLine::new(b""));
    if !line.testline("PCBNEW-BOARD") {
        return Err(IoError("Unknown file type".into()));
    }
    let rest = line.c_str(0);
    let mut version = 1;
    if let Some(after) = rest.strip_prefix(b"PCBNEW-BOARD Version ".as_slice()) {
        let line = CLine::new(after);
        let (value, end) = line.int_parse(0);
        if end > 0 {
            version = value;
        }
    }
    if version == 7 {
        version = 2;
    }
    if version > LEGACY_BOARD_FILE_VERSION {
        return Err(IoError(format!("File '{source}' has an unrecognized version: {version}.")));
    }
    Ok(version)
}

/// `BoardLayerFromLegacyId`.
fn board_layer_from_legacy_id(legacy: i32) -> PcbLayerId {
    match legacy {
        0 => F_CU,
        31 => B_CU,
        id if id < 0 => if id == -2 { PcbLayerId(-2) } else { UNDEFINED_LAYER },
        id if id < 31 => PcbLayerId(IN1_CU.0 + (id - 1) * 2),
        32 => B_ADHES,
        33 => F_ADHES,
        34 => B_PASTE,
        35 => F_PASTE,
        36 => B_SILKS,
        37 => F_SILKS,
        38 => B_MASK,
        39 => F_MASK,
        40 => DWGS_USER,
        41 => CMTS_USER,
        42 => ECO1_USER,
        43 => ECO2_USER,
        44 => EDGE_CUTS,
        _ => UNDEFINED_LAYER,
    }
}

/// `leg_layer2new`.
pub fn leg_layer2new(cu_count: i32, layer_num: i32) -> PcbLayerId {
    let old = layer_num as u32;
    if old <= LAYER_N_FRONT as u32 {
        if old == LAYER_N_FRONT as u32 {
            F_CU
        } else if old == LAYER_N_BACK as u32 {
            B_CU
        } else {
            let id = board_layer_from_legacy_id(cu_count - 1 - old as i32);
            if id.0 < 0 { PcbLayerId(0) } else { id }
        }
    } else {
        match old {
            16 => B_ADHES,
            17 => F_ADHES,
            18 => B_PASTE,
            19 => F_PASTE,
            20 => B_SILKS,
            21 => F_SILKS,
            22 => B_MASK,
            23 => F_MASK,
            24 => DWGS_USER,
            25 => CMTS_USER,
            26 => ECO1_USER,
            27 => ECO2_USER,
            28 => EDGE_CUTS,
            _ => CMTS_USER,
        }
    }
}

/// `leg_mask2new`.
pub fn leg_mask2new(cu_count: i32, mask: u32) -> Lset {
    let mut ret = Lset::EMPTY;
    let mut mask = mask;
    if mask & ALL_CU_LAYERS == ALL_CU_LAYERS {
        ret = Lset::all_cu();
        mask &= !ALL_CU_LAYERS;
    }
    let mut i = 0;
    while mask != 0 {
        if mask & 1 != 0 {
            ret.set(leg_layer2new(cu_count, i));
        }
        i += 1;
        mask >>= 1;
    }
    ret
}

/// `is_leg_copperlayer_valid`.
pub fn is_leg_copperlayer_valid(cu_count: i32, legacy_layer_num: i32) -> bool {
    legacy_layer_num == LAYER_N_FRONT || legacy_layer_num < cu_count
}

fn horiz_justify(text: &[u8]) -> HAlign {
    match text {
        b"L" => HAlign::Left,
        b"R" => HAlign::Right,
        _ => HAlign::Center,
    }
}

fn vert_justify(text: &[u8]) -> VAlign {
    match text {
        b"T" => VAlign::Top,
        b"B" => VAlign::Bottom,
        _ => VAlign::Center,
    }
}

fn shape_type_from_legacy(shape: i32) -> ShapeType {
    match shape {
        1 => ShapeType::Rectangle,
        2 => ShapeType::Arc,
        3 => ShapeType::Circle,
        4 => ShapeType::Poly,
        5 => ShapeType::Bezier,
        _ => ShapeType::Segment,
    }
}

pub struct LegacyBoard {
    pub reader: LineReader,
    pub source: String,
    pub board: Board,
    pub cu_count: i32,
    pub version: i32,
    pub disk_to_biu: f64,
    pub net_codes: Vec<i32>,
    via_drill: i32,
    uvia_drill: i32,
    zone_clearance: i32,
    net_classes: HashSet<String>,
    warnings: Vec<String>,
    show_legacy_segment_zone_warning: bool,
}

impl LegacyBoard {
    pub fn read_line(&mut self) -> Option<CLine> {
        self.reader.read_line()
    }

    fn float_error(&self, kind: &str, pos: usize) -> IoError {
        IoError(format!(
            "{kind} floating point number in file: '{}'\nline: {}, offset: {}",
            self.source,
            self.reader.line_number(),
            pos + 1
        ))
    }

    /// `biuParse`.
    pub fn biu_parse(&self, line: &CLine, pos: usize) -> Result<(i32, usize), IoError> {
        let (value, end) = line.float_parse(pos).ok_or_else(|| self.float_error("Invalid", pos))?;
        if end == pos {
            return Err(self.float_error("Missing", pos));
        }
        Ok((ki_round(value * self.disk_to_biu), end))
    }

    /// `degParse`.
    pub fn deg_parse(&self, line: &CLine, pos: usize) -> Result<(EdaAngle, usize), IoError> {
        let (value, end) = line.float_parse(pos).ok_or_else(|| self.float_error("Invalid", pos))?;
        Ok((EdaAngle(value / 10.0), end))
    }

    /// `getNetCode`.
    pub fn get_net_code(&self, code: i32) -> i32 {
        if (code as u32 as usize) < self.net_codes.len() {
            self.net_codes[code as usize]
        } else {
            code
        }
    }

    /// `BOARD::FindNet` followed by `BOARD_CONNECTED_ITEM::SetNetCode`: 0 off copper, -1 for a code without a net.
    pub fn connected_net(&self, code: i32, on_copper: bool) -> i32 {
        let code = if on_copper { code } else { 0 };
        if code >= 0 && (code as usize) < self.board.nets.len() { code } else { -1 }
    }

    fn load_all_sections(&mut self) -> Result<(), IoError> {
        while let Some(line) = self.read_line() {
            if line.testline("$MODULE") {
                let name = replace_illegal_file_name_chars(str_purge(line.c_str(7)));
                let footprint = self.load_footprint(&from_utf8(&name))?;
                self.board.footprints.push(footprint);
            } else if line.testline("$DRAWSEGMENT") {
                self.load_pcb_line()?;
            } else if line.testline("$EQUIPOT") {
                self.load_netinfo_item()?;
            } else if line.testline("$TEXTPCB") {
                self.load_pcb_text()?;
            } else if line.testline("$TRACK") {
                self.load_track_list(true)?;
            } else if line.testline("$NCLASS") {
                self.load_netclass()?;
            } else if line.testline("$CZONE_OUTLINE") {
                self.load_zone_container()?;
            } else if line.testline("$COTATION") {
                self.load_dimension()?;
            } else if line.testline("$PCB_TARGET") || line.testline("$MIREPCB") {
                self.load_pcb_target()?;
            } else if line.testline("$ZONE") {
                self.load_track_list(false)?;
            } else if line.testline("$GENERAL") {
                self.load_general()?;
            } else if line.testline("$SHEETDESCR") {
                self.load_sheet()?;
            } else if line.testline("$SETUP") {
                self.load_setup()?;
            } else if line.testline("$EndBOARD") {
                return Ok(());
            }
        }
        Err(IoError("Missing '$EndBOARD'".into()))
    }

    /// `BOARD_DESIGN_SETTINGS::SetCopperLayerCount`.
    fn set_copper_layer_count(&mut self, count: i32) {
        let board = &mut self.board;
        board.copper_layer_count = count;
        board.enabled_layers = board.enabled_layers.without(Lset::all_cu());
        if count > 0 {
            board.enabled_layers = board.enabled_layers.or(Lset::all_cu_mask(count));
        }
    }

    fn load_general(&mut self) -> Result<(), IoError> {
        let mut saw_layer_count = false;
        while let Some(mut line) = self.read_line() {
            if line.testline("Units") {
                let mut save = 0;
                if let Some(token) = line.strtok(Some(5), &mut save) {
                    if line.c_str(token) == b"mm" {
                        self.disk_to_biu = IU_PER_MM;
                    }
                }
            } else if line.testline("LayerCount") {
                let count = line.int_parse(10).0;
                self.set_copper_layer_count(count);
                self.cu_count = count;
                saw_layer_count = true;
            } else if line.testline("EnabledLayers") {
                if !saw_layer_count {
                    return Err(IoError("Missing '$GENERAL's LayerCount".into()));
                }
                let enabled = line.hex_parse(13).0;
                let mask = leg_mask2new(self.cu_count, enabled);
                self.board.set_enabled_layers(mask);
                let count = self.cu_count;
                self.set_copper_layer_count(count);
            } else if line.testline("VisibleLayers") {
            } else if line.testline("Ly") {
                if !saw_layer_count {
                    let mask = line.hex_parse(2).0;
                    self.cu_count = (mask & ALL_CU_LAYERS).count_ones() as i32;
                    let count = self.cu_count;
                    self.set_copper_layer_count(count);
                    saw_layer_count = true;
                }
            } else if line.testline("BoardThickness") {
                self.board.design.board_thickness = self.biu_parse(&line, 14)?.0;
            } else if line.testline("NoConn") {
            } else if line.testline("Di") {
                let (_, end) = self.biu_parse(&line, 2)?;
                let (_, end) = self.biu_parse(&line, end)?;
                let (_, end) = self.biu_parse(&line, end)?;
                self.biu_parse(&line, end)?;
            } else if line.testline("Nnets") {
                let count = line.int_parse(5).0;
                self.net_codes.resize(count.max(0) as usize, 0);
            } else if line.testline("Nn") {
                let count = line.int_parse(2).0;
                self.net_codes.resize(count.max(0) as usize, 0);
            } else if line.testline("$EndGENERAL") {
                return Ok(());
            }
        }
        Err(IoError("Missing '$EndGENERAL'".into()))
    }

    fn load_sheet(&mut self) -> Result<(), IoError> {
        let mut tb = TitleBlock::default();
        while let Some(mut line) = self.read_line() {
            let text = |line: &CLine| from_utf8(&line.read_delimited_text_limited(0, 260).0);
            if line.testline("Sheet") {
                let mut save = 0;
                let Some(name_at) = line.strtok(Some(5), &mut save) else { continue };
                let name = from_utf8(line.c_str(name_at));
                let Some(mut page) = PageInfo::from_name(&name) else {
                    return Err(IoError(format!("Unknown sheet type '{name}' on line: {}.", self.reader.line_number())));
                };
                let width = line.strtok(None, &mut save);
                let height = line.strtok(None, &mut save);
                let orient = line.strtok(None, &mut save);
                if page.page_type == PageSizeType::User {
                    if let (Some(w), Some(h)) = (width, height) {
                        page.set_width_mils(line.int_parse(w).0 as f64);
                        page.set_height_mils(line.int_parse(h).0 as f64);
                    }
                }
                if orient.is_some_and(|o| line.c_str(o) == b"portrait") {
                    page.set_portrait(true);
                }
                self.board.page = page;
            } else if line.testline("Title") {
                tb.title = text(&line);
            } else if line.testline("Date") {
                tb.date = text(&line);
            } else if line.testline("Rev") {
                tb.revision = text(&line);
            } else if line.testline("Comp") {
                tb.company = text(&line);
            } else if let Some(index) = (1..=9).find(|i| line.testline(&format!("Comment{i}"))) {
                tb.comments[index - 1] = text(&line);
            } else if line.testline("$EndSHEETDESCR") {
                self.board.title_block = tb;
                return Ok(());
            }
        }
        Err(IoError("Missing '$EndSHEETDESCR'".into()))
    }

    fn load_setup(&mut self) -> Result<(), IoError> {
        let mut zone_clearance = self.zone_clearance;
        while let Some(mut line) = self.read_line() {
            if line.testline("PcbPlotParams") {
                let rest = from_utf8(line.c_str(13));
                let mut parser = Parser::new(&rest);
                let params = parser.parse_plot_params().map_err(|e| IoError(e.message))?;
                if let Some(tent) = params.legacy_plot_via_on_mask_layer {
                    self.board.design.tent_vias_front = tent;
                    self.board.design.tent_vias_back = tent;
                }
                self.board.plot_params = params;
            } else if line.testline("AuxiliaryAxisOrg") {
                let (x, end) = self.biu_parse(&line, 16)?;
                let (y, _) = self.biu_parse(&line, end)?;
                self.board.design.aux_origin = V2 { x, y };
            } else if line.starts_with_ci("Layer[") {
                let (layer_num, end) = line.int_parse(6);
                let layer = leg_layer2new(self.cu_count, layer_num);
                let mut save = 0;
                if let Some(name_at) = line.strtok(Some(end + 1), &mut save) {
                    let name = from_utf8(line.c_str(name_at));
                    self.set_layer_name(layer, &name);
                    if let Some(type_at) = line.strtok(None, &mut save) {
                        let layer_type = crate::pcb::layer::LayerType::parse(&from_utf8(line.c_str(type_at)));
                        if self.board.is_layer_enabled(layer) {
                            self.board.layers[layer.0 as usize].layer_type = layer_type;
                        }
                    }
                }
            } else if line.testline("ZoneClearence") {
                zone_clearance = self.biu_parse(&line, 13)?.0;
            } else if line.testline("Zone_45_Only") || line.testline("MicroViasAllowed") {
            } else if line.testline("ViaSizeList") {
                let (_, mut end) = self.biu_parse(&line, 11)?;
                let mut save = end;
                if let Some(drill) = line.strtok(Some(end), &mut save) {
                    end = drill;
                    self.biu_parse(&line, end)?;
                }
            } else if line.testline("ViaDrill") {
                self.via_drill = self.biu_parse(&line, 8)?.0;
            } else if line.testline("MicroViaDrill") {
                self.uvia_drill = self.biu_parse(&line, 13)?.0;
            } else if line.testline("Pad2MaskClearance") {
                self.board.design.solder_mask_expansion = self.biu_parse(&line, 17)?.0;
            } else if line.testline("SolderMaskMinWidth") {
                self.board.design.solder_mask_min_width = self.biu_parse(&line, 18)?.0;
            } else if line.testline("Pad2PasteClearance") {
                self.board.design.solder_paste_margin = self.biu_parse(&line, 18)?.0;
            } else if line.testline("Pad2PasteClearanceRatio") {
                self.board.design.solder_paste_margin_ratio = atof(&line, 23);
            } else if line.testline("GridOrigin") {
                let (x, end) = self.biu_parse(&line, 10)?;
                let (y, _) = self.biu_parse(&line, end)?;
                self.board.design.grid_origin = V2 { x, y };
            } else if let Some(key) = ["TextPcbSize", "TextModSize", "PadSize"].into_iter().find(|key| line.testline(key)) {
                let (_, end) = self.biu_parse(&line, key.len())?;
                self.biu_parse(&line, end)?;
            } else if let Some(key) = [
                "TrackWidth",
                "TrackWidthList",
                "TrackClearence",
                "TrackMinWidth",
                "DrawSegmWidth",
                "EdgeSegmWidth",
                "ViaMinSize",
                "MicroViaMinSize",
                "ViaSize",
                "ViaMinDrill",
                "MicroViaSize",
                "MicroViaMinDrill",
                "TextPcbWidth",
                "EdgeModWidth",
                "TextModWidth",
                "PadDrill",
            ]
            .into_iter()
            .find(|key| line.testline(key))
            {
                self.biu_parse(&line, key.len())?;
            } else if line.testline("$EndSETUP") {
                self.zone_clearance = zone_clearance;
                return Ok(());
            }
        }
        Err(IoError("Missing '$EndSETUP'".into()))
    }

    /// `BOARD::SetLayerName`.
    fn set_layer_name(&mut self, layer: PcbLayerId, name: &str) {
        if name.is_empty() {
            self.board.layers[layer.0 as usize].user_name.clear();
        } else if !name.contains('"') && self.board.is_layer_enabled(layer) {
            self.board.layers[layer.0 as usize].user_name = name.to_string();
        }
    }

    fn load_pcb_line(&mut self) -> Result<(), IoError> {
        let mut dseg = Shape::new(ShapeType::Segment);
        while let Some(mut line) = self.read_line() {
            if line.testline("Po") {
                let (shape, end) = line.int_parse(2);
                let (start_x, end) = self.biu_parse(&line, end)?;
                let (start_y, end) = self.biu_parse(&line, end)?;
                let (end_x, end) = self.biu_parse(&line, end)?;
                let (end_y, end) = self.biu_parse(&line, end)?;
                let (width, _) = self.biu_parse(&line, end)?;
                dseg.base.shape = shape_type_from_legacy(shape);
                dseg.base.fill = FillType::NoFill;
                dseg.base.stroke = Stroke::new(width.max(0), LineStyle::Solid);
                if dseg.base.shape == ShapeType::Arc {
                    dseg.base.arc_center = V2 { x: start_x, y: start_y };
                    dseg.base.start = V2 { x: end_x, y: end_y };
                } else if dseg.base.shape == ShapeType::Circle {
                    dseg.base.start = V2 { x: start_x, y: start_y };
                    dseg.base.end = V2 { x: end_x, y: end_y };
                } else {
                    dseg.base.start = V2 { x: start_x, y: start_y };
                    dseg.base.end = V2 { x: end_x, y: end_y };
                }
            } else if line.testline("De") {
                let mut save = 0;
                let mut x = 0;
                let mut token = line.strtok(Some(2), &mut save);
                let mut i = 0;
                while let Some(at) = token {
                    match i {
                        0 => {
                            let layer = line.int_parse(at).0.clamp(FIRST_NON_COPPER_LAYER, LAST_NON_COPPER_LAYER);
                            dseg.set_layer(leg_layer2new(self.cu_count, layer));
                        }
                        2 => {
                            let (angle, _) = self.deg_parse(&line, at)?;
                            if dseg.base.shape == ShapeType::Arc {
                                dseg.base.set_arc_angle_and_end(angle, false);
                            }
                        }
                        3 => dseg.uuid = Kiid::parse(&from_utf8(line.c_str(at))).unwrap_or_else(Kiid::random),
                        5 | 7 => x = self.biu_parse(&line, at)?.0,
                        6 => dseg.base.bezier_c1 = V2 { x, y: self.biu_parse(&line, at)?.0 },
                        8 => dseg.base.bezier_c2 = V2 { x, y: self.biu_parse(&line, at)?.0 },
                        _ => {}
                    }
                    i += 1;
                    token = line.strtok(None, &mut save);
                }
            } else if line.testline("$EndDRAWSEGMENT") {
                self.board.drawings.push(Drawing::Shape(dseg));
                return Ok(());
            }
        }
        Err(IoError("Missing '$EndDRAWSEGMENT'".into()))
    }

    fn load_netinfo_item(&mut self) -> Result<(), IoError> {
        let mut net: Option<(String, i32)> = None;
        let mut net_code = 0;
        while let Some(line) = self.read_line() {
            if line.testline("Na") {
                let (code, end) = line.int_parse(2);
                net_code = code;
                let name = from_utf8(&line.read_delimited_text_limited(end, 1024).0);
                if net.is_some() {
                    return Err(IoError("Two net definitions in  '$EQUIPOT' block".into()));
                }
                net = Some((convert_to_new_overbar_notation(&name), code));
            } else if line.testline("$EndEQUIPOT") {
                if let Some((name, code)) = net {
                    if code > 0 {
                        let new_code = match self.board.nets.iter().position(|n| *n == name) {
                            Some(existing) => existing as i32,
                            None => {
                                self.board.nets.push(name);
                                self.board.nets.len() as i32 - 1
                            }
                        };
                        if self.net_codes.len() as i64 <= net_code as i64 {
                            self.net_codes.resize(net_code as usize + 1, 0);
                        }
                        self.net_codes[net_code as usize] = new_code;
                    }
                }
                return Ok(());
            }
        }
        Err(IoError("Missing '$EndEQUIPOT'".into()))
    }

    fn load_pcb_text(&mut self) -> Result<(), IoError> {
        let mut text = Text::new_on_board();
        let mut result = Err(IoError("Missing '$EndTEXTPCB'".into()));
        while let Some(mut line) = self.read_line() {
            if line.testline("Te") {
                let content = from_utf8(&line.read_delimited_text_limited(2, 1024).0);
                text.base.text = convert_to_new_overbar_notation(&content);
            } else if line.testline("nl") {
                let content = from_utf8(&line.read_delimited_text_limited(2, 1024).0);
                text.base.text = format!("{}\n{content}", text.base.text);
            } else if line.testline("Po") {
                let (pos_x, end) = self.biu_parse(&line, 2)?;
                let (pos_y, end) = self.biu_parse(&line, end)?;
                let (size_x, end) = self.biu_parse(&line, end)?;
                let (size_y, end) = self.biu_parse(&line, end)?;
                let (thickness, end) = self.biu_parse(&line, end)?;
                let (angle, _) = self.deg_parse(&line, end)?;
                text.base.set_text_size(V2 { x: size_x, y: size_y });
                text.base.stroke_width = thickness;
                text.base.set_text_angle(angle);
                text.base.pos = V2 { x: pos_x, y: pos_y };
            } else if line.testline("De") {
                let (layer_num, end) = line.int_parse(2);
                let (not_mirrored, end) = line.int_parse(end);
                let mut save = end;
                let uuid = line.strtok(Some(end), &mut save);
                let style = line.strtok(None, &mut save);
                let h_justify = line.strtok(None, &mut save);
                let v_justify = line.strtok(None, &mut save);
                text.base.mirrored = not_mirrored == 0;
                text.uuid = uuid.and_then(|at| Kiid::parse(&from_utf8(line.c_str(at)))).unwrap_or_else(Kiid::random);
                text.base.italic = style.is_some_and(|at| line.c_str(at) == b"Italic");
                if let Some(at) = h_justify {
                    text.base.h_align = horiz_justify(line.c_str(at));
                }
                if let Some(at) = v_justify {
                    text.base.v_align = vert_justify(line.c_str(at));
                }
                let layer_num = layer_num.clamp(0, LAST_NON_COPPER_LAYER);
                text.layer = if layer_num >= FIRST_NON_COPPER_LAYER || is_leg_copperlayer_valid(self.cu_count, layer_num) {
                    leg_layer2new(self.cu_count, layer_num)
                } else {
                    F_CU
                };
            } else if line.testline("$EndTEXTPCB") {
                result = Ok(());
                break;
            }
        }
        self.board.drawings.push(Drawing::Text(text));
        result
    }

    /// `loadTrackList`: tracks and vias for `$TRACK`, and the discarded segment fills of `$ZONE`.
    fn load_track_list(&mut self, keep: bool) -> Result<(), IoError> {
        while let Some(mut line) = self.read_line() {
            if line.at(0) == b'$' {
                return Ok(());
            }
            let (legacy_via_type, end) = line.int_parse(2);
            let (start_x, end) = self.biu_parse(&line, end)?;
            let (start_y, end) = self.biu_parse(&line, end)?;
            let (end_x, end) = self.biu_parse(&line, end)?;
            let (end_y, end) = self.biu_parse(&line, end)?;
            let (width, end) = self.biu_parse(&line, end)?;
            let mut save = end;
            let drill = match line.strtok(Some(end), &mut save) {
                Some(at) => self.biu_parse(&line, at)?.0,
                None => -1,
            };
            let mut line = self.read_line().unwrap_or_else(|| CLine::new(b""));
            let (layer_num, end) = line.int_parse(2);
            let (item_type, end) = line.int_parse(end);
            let (net_code, end) = line.int_parse(end);
            let mut save = end;
            let uuid = line.strtok(Some(end), &mut save);
            let uuid = uuid.map(|at| from_utf8(line.c_str(at)));
            if !keep {
                continue;
            }
            let uuid = uuid.and_then(|u| Kiid::parse(&u)).unwrap_or_else(Kiid::random);
            let net = self.connected_net(self.get_net_code(net_code), true);
            if item_type == 1 {
                let mut via = Via::new();
                via.via_type = match legacy_via_type {
                    1 => ViaType::Micro,
                    2 => ViaType::Blind,
                    _ => ViaType::Through,
                };
                via.padstack.copper_layer_mut(F_CU).shape.size = V2 { x: width, y: width };
                via.uuid = uuid;
                via.pos = V2 { x: start_x, y: start_y };
                let _ = (end_x, end_y);
                via.padstack.drill.size = if drill < 0 { V2 { x: -1, y: -1 } } else { V2 { x: drill, y: drill } };
                if via.via_type == ViaType::Through {
                    self.set_via_layer_pair(&mut via, F_CU, B_CU);
                } else {
                    let back = leg_layer2new(self.cu_count, (layer_num >> 4) & 0xf);
                    let front = leg_layer2new(self.cu_count, layer_num & 0xf);
                    if !(is_leg_copperlayer_valid(self.cu_count, back.0) && is_leg_copperlayer_valid(self.cu_count, front.0)) {
                        continue;
                    }
                    self.set_via_layer_pair(&mut via, front, back);
                }
                via.net = net;
                self.board.tracks.push(BoardTrack::Via(via));
            } else {
                if !is_leg_copperlayer_valid(self.cu_count, layer_num) {
                    continue;
                }
                let track = Track {
                    start: V2 { x: start_x, y: start_y },
                    mid: None,
                    end: V2 { x: end_x, y: end_y },
                    width,
                    layer: leg_layer2new(self.cu_count, layer_num),
                    has_solder_mask: false,
                    local_solder_mask_margin: None,
                    net,
                    locked: false,
                    uuid,
                };
                self.board.tracks.push(BoardTrack::Track(track));
            }
        }
        Err(IoError("Missing '$EndTRACK'".into()))
    }

    /// `PCB_VIA::SetLayerPair`.
    fn set_via_layer_pair(&self, via: &mut Via, top: PcbLayerId, bottom: PcbLayerId) {
        via.padstack.drill.start = top;
        via.padstack.drill.end = bottom;
        via.sanitize_layers(self.board.copper_layer_count);
    }

    fn load_netclass(&mut self) -> Result<(), IoError> {
        let mut name = String::new();
        while let Some(line) = self.read_line() {
            if line.testline("AddNet") || line.testline("Desc") {
            } else if let Some(key) =
                ["Clearance", "TrackWidth", "ViaDia", "ViaDrill", "uViaDia", "uViaDrill"].into_iter().find(|key| line.testline(key))
            {
                self.biu_parse(&line, key.len())?;
            } else if line.testline("Name") {
                name = from_utf8(&line.read_delimited_text_limited(4, 1024).0);
            } else if line.testline("$EndNCLASS") {
                if !self.net_classes.insert(name.clone()) {
                    return Err(IoError(format!("Duplicate NETCLASS name '{name}'.")));
                }
                return Ok(());
            }
        }
        Err(IoError("Missing '$EndNCLASS'".into()))
    }

    fn load_zone_container(&mut self) -> Result<(), IoError> {
        let mut zone = Zone::new();
        zone.clearance = self.zone_clearance;
        let mut outline_hatch = HatchStyle::NoHatch;
        let mut end_contour = false;
        let mut outline: Vec<LineChain> = Vec::new();
        let mut fill: Option<ShapePolySet> = None;
        while let Some(mut line) = self.read_line() {
            if line.testline("ZCorner") {
                let (x, end) = self.biu_parse(&line, 7)?;
                let (y, end) = self.biu_parse(&line, end)?;
                if outline.is_empty() {
                    outline.push(LineChain { closed: true, ..LineChain::default() });
                }
                if end_contour {
                    outline.push(LineChain { closed: true, ..LineChain::default() });
                }
                outline.last_mut().expect("an outline exists").append(V2 { x, y });
                end_contour = line.int_parse(end).0 != 0;
            } else if line.testline("ZInfo") {
                let mut save = 0;
                let uuid = line.strtok(Some(5), &mut save);
                let uuid = uuid.and_then(|at| Kiid::parse(&from_utf8(line.c_str(at)))).unwrap_or_else(Kiid::random);
                let (net_code, end) = line.int_parse(save);
                let (_, consumed) = line.read_delimited_text_limited(end, 1024);
                if consumed > 1024 {
                    return Err(IoError("ZInfo netname too long".into()));
                }
                zone.uuid = uuid;
                zone.net = self.connected_net(self.get_net_code(net_code), zone.is_on_copper_layer());
            } else if line.testline("ZLayer") {
                let layer = leg_layer2new(self.cu_count, line.int_parse(6).0);
                zone.set_layer_set(Lset::of(&[layer]));
            } else if line.testline("ZAux") {
                let (_, end) = line.int_parse(4);
                let mut save = end;
                let bad = || IoError("Bad ZAux for CZONE_CONTAINER ''".into());
                let hopt = line.strtok(Some(end), &mut save).ok_or_else(bad)?;
                outline_hatch = match line.at(hopt) {
                    b'N' => HatchStyle::NoHatch,
                    b'E' => HatchStyle::DiagonalEdge,
                    b'F' => HatchStyle::DiagonalFull,
                    _ => return Err(bad()),
                };
            } else if line.testline("ZSmoothing") {
                let (smoothing, end) = line.int_parse(10);
                let (radius, _) = self.biu_parse(&line, end)?;
                zone.corner_smoothing = match smoothing {
                    0 => CornerSmoothing::None,
                    1 => CornerSmoothing::Chamfer,
                    2 => CornerSmoothing::Fillet,
                    _ => return Err(IoError("Bad ZSmoothing for CZONE_CONTAINER ''".into())),
                };
                zone.corner_radius = radius;
            } else if line.testline("ZKeepout") {
                zone.is_rule_area = true;
                zone.do_not_allow_pads = false;
                zone.do_not_allow_footprints = false;
                let mut save = 0;
                let mut token = line.strtok(Some(8), &mut save);
                while let Some(at) = token {
                    let key = line.c_str(at).to_vec();
                    if matches!(key.as_slice(), b"tracks" | b"vias" | b"copperpour") {
                        let value = line.strtok(None, &mut save);
                        let not_allowed = value.is_some_and(|v| line.at(v) == b'N');
                        match key.as_slice() {
                            b"tracks" => zone.do_not_allow_tracks = not_allowed,
                            b"vias" => zone.do_not_allow_vias = not_allowed,
                            _ => zone.do_not_allow_zone_fills = not_allowed,
                        }
                    }
                    token = line.strtok(None, &mut save);
                }
            } else if line.testline("ZOptions") {
                let (fill_mode, end) = line.int_parse(8);
                let (_, end) = line.int_parse(end);
                if fill_mode != 0 && self.show_legacy_segment_zone_warning {
                    self.warnings.push(
                        "The legacy segment zone fill mode is no longer supported.\nZone fills will be converted on a best-effort basis.".into(),
                    );
                    self.show_legacy_segment_zone_warning = false;
                }
                let fill_state = line.at(end + 1);
                let (gap, end) = self.biu_parse(&line, end + 2)?;
                let (spoke, _) = self.biu_parse(&line, end)?;
                zone.fill_mode = ZoneFillMode::Polygons;
                zone.is_filled = fill_state == b'S';
                zone.thermal_gap = gap;
                zone.thermal_spoke_width = spoke;
            } else if line.testline("ZClearance") {
                let (clearance, end) = self.biu_parse(&line, 10)?;
                let mut save = end;
                let option = line.strtok(Some(end), &mut save).map_or(0, |at| line.at(at));
                zone.pad_connection = match option {
                    b'I' => ZoneConnection::Full,
                    b'T' => ZoneConnection::Thermal,
                    b'H' => ZoneConnection::ThtThermal,
                    b'X' => ZoneConnection::None,
                    _ => return Err(IoError("Bad ZClearance padoption for CZONE_CONTAINER ''".into())),
                };
                zone.clearance = clearance;
            } else if line.testline("ZMinThickness") {
                zone.min_thickness = self.biu_parse(&line, 13)?.0;
            } else if line.testline("ZPriority") {
                zone.priority = line.int_parse(9).0 as u32;
            } else if line.testline("$POLYSCORNERS") {
                let mut polys = ShapePolySet::new();
                let mut make_new_outline = true;
                while let Some(line) = self.read_line() {
                    if line.testline("$endPOLYSCORNERS") {
                        break;
                    }
                    let (x, end) = self.biu_parse(&line, 0)?;
                    let (y, end) = self.biu_parse(&line, end)?;
                    if make_new_outline {
                        polys.new_outline();
                    }
                    polys.append(V2 { x, y }, -1, -1);
                    make_new_outline = line.int_parse(end).0 != 0;
                }
                fill = Some(polys);
            } else if line.testline("$FILLSEGMENTS") {
                while let Some(line) = self.read_line() {
                    if line.testline("$endFILLSEGMENTS") {
                        break;
                    }
                    let (_, end) = self.biu_parse(&line, 0)?;
                    let (_, end) = self.biu_parse(&line, end)?;
                    let (_, end) = self.biu_parse(&line, end)?;
                    self.biu_parse(&line, end)?;
                }
            } else if line.testline("$endCZONE_OUTLINE") {
                if zone.is_rule_area {
                    zone.net = self.connected_net(0, zone.is_on_copper_layer());
                }
                let layer = zone.first_layer();
                if let Some(mut polys) = fill {
                    if zone.min_thickness > 0 {
                        polys.inflate_with_linked_holes(zone.min_thickness / 2, CornerStrategy::RoundAllCorners, ARC_HIGH_DEF / 2);
                    }
                    let outlines = (0..polys.outline_count())
                        .map(|i| {
                            let mut chain = LineChain { closed: true, ..LineChain::default() };
                            for point in polys.coutline(i).cpoints() {
                                chain.append(*point);
                            }
                            chain
                        })
                        .collect();
                    zone.fills.insert(layer, ZoneFill { outlines, ..ZoneFill::default() });
                }
                zone.outline = outline;
                if zone.total_vertices() > 2 {
                    if !zone.is_on_copper_layer() {
                        zone.fill_mode = ZoneFillMode::Polygons;
                        zone.net = self.connected_net(0, false);
                    }
                    zone.hatch_style = outline_hatch;
                    zone.hatch_pitch = ZONE_BORDER_HATCH_DIST.clamp(ZONE_BORDER_HATCH_MIN, ZONE_BORDER_HATCH_MAX);
                    self.board.zones.push(zone);
                }
                return Ok(());
            }
        }
        Err(IoError("Missing '$endCZONE_OUTLINE'".into()))
    }

    fn load_dimension(&mut self) -> Result<(), IoError> {
        let mut dim = Dimension::new(DimensionKind::Aligned { height: 0, extension_height: 0 });
        let mut cross_bar_o = V2::default();
        let mut cross_bar_f = V2::default();
        while let Some(mut line) = self.read_line() {
            if line.testline("$endCOTATION") {
                let (crossbar_start, crossbar_end) = (cross_bar_f, cross_bar_o);
                let height = (crossbar_start.x as f64 - dim.start.x as f64, crossbar_start.y as f64 - dim.start.y as f64);
                let cross_bar =
                    (crossbar_end.x as f64 - crossbar_start.x as f64, crossbar_end.y as f64 - crossbar_start.y as f64);
                let norm = height.0.hypot(height.1);
                let value = if height.0 * cross_bar.1 - height.1 * cross_bar.0 > 0.0 { -norm } else { norm };
                if let DimensionKind::Aligned { extension_height, .. } = dim.kind {
                    dim.kind = DimensionKind::Aligned { height: value as i32, extension_height };
                }
                dim.update();
                self.board.drawings.push(Drawing::Dimension(dim));
                return Ok(());
            } else if line.testline("Va") {
                self.biu_parse(&line, 2)?;
            } else if line.testline("Ge") {
                let (_, end) = line.int_parse(2);
                let (layer_num, end) = line.int_parse(end);
                let mut save = end;
                let uuid = line.strtok(Some(end), &mut save);
                dim.text.layer = leg_layer2new(self.cu_count, layer_num);
                dim.text.uuid = uuid.and_then(|at| Kiid::parse(&from_utf8(line.c_str(at)))).unwrap_or_else(Kiid::random);
            } else if line.testline("Te") {
                let text = from_utf8(&line.read_delimited_text_limited(2, 2048).0);
                dim.override_text = Some(text);
                dim.units_format = 0;
                dim.auto_units = true;
            } else if line.testline("Po") {
                let (pos_x, end) = self.biu_parse(&line, 2)?;
                let (pos_y, end) = self.biu_parse(&line, end)?;
                let (width, end) = self.biu_parse(&line, end)?;
                let (height, end) = self.biu_parse(&line, end)?;
                let (thickness, end) = self.biu_parse(&line, end)?;
                let (orient, end) = self.deg_parse(&line, end)?;
                let mut save = end;
                let mirror = line.strtok(Some(end), &mut save);
                dim.text.base.pos = V2 { x: pos_x, y: pos_y };
                dim.text.base.set_text_size(V2 { x: width, y: height });
                dim.text.base.mirrored = mirror.is_some_and(|at| line.at(at) == b'0');
                dim.text.base.stroke_width = thickness;
                dim.text.base.set_text_angle(orient);
            } else if line.testline("Sb") {
                let (_, end) = self.biu_parse(&line, 2)?;
                let (ox, end) = self.biu_parse(&line, end)?;
                let (oy, end) = self.biu_parse(&line, end)?;
                let (fx, end) = self.biu_parse(&line, end)?;
                let (fy, end) = self.biu_parse(&line, end)?;
                let (width, _) = self.biu_parse(&line, end)?;
                dim.line_thickness = width;
                cross_bar_o = V2 { x: ox, y: oy };
                cross_bar_f = V2 { x: fx, y: fy };
            } else if line.testline("Sd") || line.testline("Sg") {
                let (_, end) = line.int_parse(2);
                let (x, end) = self.biu_parse(&line, end)?;
                let (y, end) = self.biu_parse(&line, end)?;
                let (_, end) = self.biu_parse(&line, end)?;
                self.biu_parse(&line, end)?;
                if line.testline("Sd") {
                    dim.start = V2 { x, y };
                } else {
                    dim.end = V2 { x, y };
                }
            } else if ["S1", "S2", "S3", "S4"].iter().any(|key| line.testline(key)) {
                let (_, end) = line.int_parse(2);
                let (_, end) = self.biu_parse(&line, end)?;
                let (_, end) = self.biu_parse(&line, end)?;
                let (_, end) = self.biu_parse(&line, end)?;
                self.biu_parse(&line, end)?;
            }
        }
        Err(IoError("Missing '$endCOTATION'".into()))
    }

    fn load_pcb_target(&mut self) -> Result<(), IoError> {
        while let Some(mut line) = self.read_line() {
            if line.testline("$EndPCB_TARGET") || line.testline("$EndMIREPCB") {
                return Ok(());
            } else if line.testline("Po") {
                let (shape, end) = line.int_parse(2);
                let (layer_num, end) = line.int_parse(end);
                let (pos_x, end) = self.biu_parse(&line, end)?;
                let (pos_y, end) = self.biu_parse(&line, end)?;
                let (size, end) = self.biu_parse(&line, end)?;
                let (width, end) = self.biu_parse(&line, end)?;
                let mut save = end;
                let uuid = line.strtok(Some(end), &mut save);
                let layer_num = layer_num.clamp(FIRST_NON_COPPER_LAYER, LAST_NON_COPPER_LAYER);
                self.board.drawings.push(Drawing::Target(Target {
                    is_x: shape != 0,
                    pos: V2 { x: pos_x, y: pos_y },
                    size,
                    width,
                    layer: leg_layer2new(self.cu_count, layer_num),
                    locked: false,
                    uuid: uuid.and_then(|at| Kiid::parse(&from_utf8(line.c_str(at)))).unwrap_or_else(Kiid::random),
                }));
            }
        }
        Err(IoError("Missing '$EndDIMENSION'".into()))
    }
}

/// `atof`.
pub fn atof(line: &CLine, pos: usize) -> f64 {
    let mut start = pos;
    while matches!(line.at(start), b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c) {
        start += 1;
    }
    let plus = line.at(start) == b'+';
    line.float_parse(if plus { start + 1 } else { start }).map_or(0.0, |(value, _)| value)
}
