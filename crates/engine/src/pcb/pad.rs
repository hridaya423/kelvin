// Port of KiCad 10.0.8 pcbnew/pad.cpp, pcbnew/padstack.cpp, pcbnew/teardrop/teardrop_parameters.h and the pad parts of pcbnew/pcb_io/kicad_sexpr.

use std::collections::BTreeMap;

use crate::geom::V2;
use crate::kiid::Kiid;

use super::layer::*;
use super::lexer::{Lexer, Result, Tok};
use super::out::{iu, quote, xy, Out, CTL_OMIT_PAD_NETS};
use super::parser::{FpFrame, Parser};
use super::shape::{FillType, Shape, ShapeType};
use super::trigo::{rotate_point, EdaAngle, ANGLE_45, ANGLE_90};
use super::units::{format_angle, format_double2str, ki_round, mils_to_iu, mm_to_iu};

pub const INNER_LAYERS: PcbLayerId = IN1_CU;
pub const RECT_CHAMFER_TOP_LEFT: i32 = 1;
pub const RECT_CHAMFER_TOP_RIGHT: i32 = 2;
pub const RECT_CHAMFER_BOTTOM_LEFT: i32 = 4;
pub const RECT_CHAMFER_BOTTOM_RIGHT: i32 = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PadShape {
    Circle,
    Rectangle,
    Oval,
    Trapezoid,
    RoundRect,
    ChamferedRect,
    Custom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PadAttrib {
    Pth,
    Smd,
    Conn,
    Npth,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PadProp {
    None,
    Bga,
    FiducialGlbl,
    FiducialLocal,
    Testpoint,
    Heatsink,
    Castellated,
    Mechanical,
    Pressfit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DrillShape {
    Undefined,
    Circle,
    Oblong,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PadstackMode {
    Normal,
    FrontInnerBack,
    Custom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PostMachiningMode {
    Counterbore,
    Countersink,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct PostMachining {
    pub mode: Option<PostMachiningMode>,
    pub size: i32,
    pub depth: i32,
    pub angle: i32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DrillProps {
    pub size: V2,
    pub shape: DrillShape,
    pub start: PcbLayerId,
    pub end: PcbLayerId,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ShapeProps {
    pub shape: PadShape,
    pub anchor_shape: PadShape,
    pub size: V2,
    pub offset: V2,
    pub round_rect_radius_ratio: f64,
    pub chamfered_rect_ratio: f64,
    pub chamfered_rect_positions: i32,
    pub trapezoid_delta_size: V2,
}

impl Default for ShapeProps {
    fn default() -> ShapeProps {
        ShapeProps {
            shape: PadShape::Circle,
            anchor_shape: PadShape::Rectangle,
            size: V2::default(),
            offset: V2::default(),
            round_rect_radius_ratio: 0.0,
            chamfered_rect_ratio: 0.0,
            chamfered_rect_positions: 0,
            trapezoid_delta_size: V2::default(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct CopperLayerProps {
    pub shape: ShapeProps,
    pub zone_connection: Option<i32>,
    pub thermal_spoke_width: Option<i32>,
    pub thermal_spoke_angle: Option<EdaAngle>,
    pub thermal_gap: Option<i32>,
    pub clearance: Option<i32>,
    pub custom_shapes: Vec<Primitive>,
}

/// A custom pad primitive; `proxy` marks a number box or a thermal spoke template.
#[derive(Debug, Clone, PartialEq)]
pub struct Primitive {
    pub shape: Shape,
    pub proxy: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Padstack {
    pub mode: PadstackMode,
    pub orientation: EdaAngle,
    pub layer_set: Lset,
    pub copper_props: BTreeMap<PcbLayerId, CopperLayerProps>,
    pub front_mask: Option<bool>,
    pub back_mask: Option<bool>,
    pub solder_mask_margin: Option<i32>,
    pub solder_paste_margin: Option<i32>,
    pub solder_paste_margin_ratio: Option<f64>,
    pub drill: DrillProps,
    pub secondary_drill: DrillProps,
    pub tertiary_drill: DrillProps,
    pub front_post_machining: PostMachining,
    pub back_post_machining: PostMachining,
    pub custom_shape_in_zone_convexhull: bool,
}

impl Padstack {
    fn new() -> Padstack {
        let all = CopperLayerProps {
            zone_connection: Some(ZONE_CONNECTION_INHERITED),
            thermal_spoke_angle: Some(ANGLE_45),
            ..CopperLayerProps::default()
        };
        let undefined_drill = DrillProps { size: V2::default(), shape: DrillShape::Undefined, start: UNDEFINED_LAYER, end: UNDEFINED_LAYER };
        Padstack {
            mode: PadstackMode::Normal,
            orientation: EdaAngle(0.0),
            layer_set: Lset::EMPTY,
            copper_props: BTreeMap::from([(F_CU, all)]),
            front_mask: None,
            back_mask: None,
            solder_mask_margin: None,
            solder_paste_margin: None,
            solder_paste_margin_ratio: None,
            drill: DrillProps { size: V2::default(), shape: DrillShape::Circle, start: F_CU, end: B_CU },
            secondary_drill: undefined_drill,
            tertiary_drill: undefined_drill,
            front_post_machining: PostMachining::default(),
            back_post_machining: PostMachining::default(),
            custom_shape_in_zone_convexhull: false,
        }
    }

    /// `PADSTACK::CopperLayer`, the non-const form that creates a missing entry.
    pub fn copper_layer_mut(&mut self, layer: PcbLayerId) -> &mut CopperLayerProps {
        let key = match self.mode {
            PadstackMode::Normal => F_CU,
            PadstackMode::FrontInnerBack if is_front_layer(layer) => F_CU,
            PadstackMode::FrontInnerBack if layer.is_back() => B_CU,
            PadstackMode::FrontInnerBack => INNER_LAYERS,
            PadstackMode::Custom => layer,
        };
        self.copper_props.entry(key).or_default()
    }

    /// `PADSTACK::CopperLayer`, the const form with its fallbacks.
    pub fn copper_layer(&self, layer: PcbLayerId) -> &CopperLayerProps {
        let props = &self.copper_props;
        match self.mode {
            PadstackMode::FrontInnerBack => {
                if is_front_layer(layer) && props.contains_key(&F_CU) {
                    return &props[&F_CU];
                } else if layer.is_back() && props.contains_key(&B_CU) {
                    return &props[&B_CU];
                } else if let Some(inner) = props.get(&INNER_LAYERS) {
                    return inner;
                }
            }
            PadstackMode::Custom => {
                if is_front_layer(layer) && props.contains_key(&F_CU) {
                    return &props[&F_CU];
                } else if layer.is_back() && props.contains_key(&B_CU) {
                    return &props[&B_CU];
                }
                if let Some(found) = props.get(&layer).or_else(|| props.get(&F_CU)) {
                    return found;
                }
                return props.values().next().expect("a padstack has a copper layer");
            }
            PadstackMode::Normal => {}
        }
        &props[&F_CU]
    }

    pub fn unique_layers(&self) -> Vec<PcbLayerId> {
        match self.mode {
            PadstackMode::Normal => vec![F_CU],
            PadstackMode::FrontInnerBack => vec![F_CU, INNER_LAYERS, B_CU],
            PadstackMode::Custom => self.copper_props.keys().copied().collect(),
        }
    }

    pub fn thermal_spoke_angle(&self, layer: PcbLayerId) -> EdaAngle {
        let props = self.copper_layer(layer);
        props.thermal_spoke_angle.unwrap_or_else(|| default_spoke_angle(&props.shape))
    }
}

fn default_spoke_angle(shape: &ShapeProps) -> EdaAngle {
    if shape.shape == PadShape::Circle || (shape.shape == PadShape::Custom && shape.anchor_shape == PadShape::Circle) {
        ANGLE_45
    } else {
        ANGLE_90
    }
}

pub fn is_front_layer(layer: PcbLayerId) -> bool {
    matches!(layer, F_CU | F_ADHES | F_PASTE | F_SILKS | F_MASK | F_CRTYD | F_FAB)
}

pub const ZONE_CONNECTION_INHERITED: i32 = -1;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Teardrop {
    pub max_len: i32,
    pub max_width: i32,
    pub best_length_ratio: f64,
    pub best_width_ratio: f64,
    pub filter_ratio: f64,
    pub curved_edges: bool,
    pub enabled: bool,
    pub allow_two_tracks: bool,
    pub on_pads_in_zones: bool,
}

impl Default for Teardrop {
    fn default() -> Teardrop {
        Teardrop {
            max_len: mm_to_iu(1.0),
            max_width: mm_to_iu(2.0),
            best_length_ratio: 0.5,
            best_width_ratio: 1.0,
            filter_ratio: 0.9,
            curved_edges: false,
            enabled: false,
            allow_two_tracks: true,
            on_pads_in_zones: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Pad {
    pub number: String,
    pub pos: V2,
    pub attribute: PadAttrib,
    pub property: PadProp,
    pub padstack: Padstack,
    pub net: i32,
    pub pin_function: String,
    pub pin_type: String,
    pub pad_to_die_length: i32,
    pub pad_to_die_delay: i32,
    pub remove_unconnected: bool,
    pub keep_top_bottom: bool,
    pub zone_layer_overrides: BTreeMap<PcbLayerId, ZoneLayerOverride>,
    pub teardrop: Teardrop,
    pub uuid: Kiid,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ZoneLayerOverride {
    None,
    ForceFlashed,
    ForceNoZoneConnection,
}

impl Pad {
    /// `PAD( FOOTPRINT* )`.
    pub fn new(fp_pos: V2, board_copper_layers: i32) -> Pad {
        let mut padstack = Padstack::new();
        padstack.copper_layer_mut(F_CU).shape.size = V2 { x: mils_to_iu(60.0), y: mils_to_iu(60.0) };
        padstack.drill.size = V2 { x: mils_to_iu(30.0), y: mils_to_iu(30.0) };
        {
            let shape = &mut padstack.copper_layer_mut(F_CU).shape;
            shape.shape = PadShape::Circle;
            shape.anchor_shape = PadShape::Circle;
            shape.round_rect_radius_ratio = 0.25;
            shape.chamfered_rect_ratio = 0.2;
            shape.chamfered_rect_positions = 0;
        }
        padstack.layer_set = Pad::pth_mask();
        Pad {
            number: String::new(),
            pos: fp_pos,
            attribute: PadAttrib::Pth,
            property: PadProp::None,
            padstack,
            net: -1,
            pin_function: String::new(),
            pin_type: String::new(),
            pad_to_die_length: 0,
            pad_to_die_delay: 0,
            remove_unconnected: false,
            keep_top_bottom: false,
            zone_layer_overrides: copper_stack(board_copper_layers).into_iter().map(|l| (l, ZoneLayerOverride::None)).collect(),
            teardrop: Teardrop::default(),
            uuid: Kiid::random(),
        }
    }

    pub fn pth_mask() -> Lset {
        Lset::all_cu().or(Lset::of(&[F_MASK, B_MASK]))
    }

    pub fn shape(&self, layer: PcbLayerId) -> PadShape {
        self.padstack.copper_layer(layer).shape.shape
    }

    pub fn size(&self, layer: PcbLayerId) -> V2 {
        self.padstack.copper_layer(layer).shape.size
    }

    pub fn is_aperture_pad(&self) -> bool {
        !self.padstack.layer_set.and(Lset::all_cu()).any()
    }

    pub fn can_have_number(&self) -> bool {
        !self.is_aperture_pad() && self.attribute != PadAttrib::Npth
    }

    /// `PAD::SetAttribute`.
    pub fn set_attribute(&mut self, attribute: PadAttrib) {
        if self.attribute == attribute {
            return;
        }
        self.attribute = attribute;
        let mask = &mut self.padstack.layer_set;
        match attribute {
            PadAttrib::Pth => *mask = mask.or(Lset::all_cu()),
            PadAttrib::Smd | PadAttrib::Conn => {
                let copper = mask.and(Lset::all_cu());
                if copper.count() > 1 {
                    *mask = mask.without(Lset::all_cu());
                    if copper.contains(B_CU) {
                        mask.set(B_CU);
                    } else {
                        mask.set(copper.seq()[0]);
                    }
                }
                self.padstack.drill.size = V2::default();
            }
            PadAttrib::Npth => {
                self.number.clear();
                self.net = 0;
            }
        }
    }

    pub fn set_orientation(&mut self, angle: EdaAngle) {
        self.padstack.orientation = angle.normalized();
    }

    pub fn rotate(&mut self, centre: V2, angle: EdaAngle) {
        self.pos = super::trigo::rotate_point_about(self.pos, centre, angle);
        self.set_orientation(self.padstack.orientation + angle);
    }

    pub fn fp_relative_position(&self, frame: Option<&FpFrame>) -> V2 {
        match frame {
            Some(frame) => rotate_point(self.pos - frame.pos, -frame.orient),
            None => self.pos,
        }
    }

    /// `PAD::SetNetCode` with KiCad's rule that an item off copper has net 0.
    fn set_net_code(&mut self, code: i32, net_count: usize) -> bool {
        let code = if self.padstack.layer_set.and(Lset::all_cu()).any() { code } else { 0 };
        if code >= 0 && (code as usize) < net_count {
            self.net = code;
            true
        } else {
            self.net = -1;
            false
        }
    }
}

fn parse_pad_shape(text: &str) -> Option<PadShape> {
    Some(match text {
        "circle" => PadShape::Circle,
        "rect" => PadShape::Rectangle,
        "oval" => PadShape::Oval,
        "trapezoid" => PadShape::Trapezoid,
        "roundrect" => PadShape::RoundRect,
        "custom" => PadShape::Custom,
        _ => return None,
    })
}

impl Parser<'_> {
    /// `parseTEARDROP_PARAMETERS`: the current token is `teardrops`.
    pub fn parse_teardrop_parameters(&mut self, td: &mut Teardrop) -> Result<()> {
        td.enabled = false;
        td.allow_two_tracks = false;
        td.on_pads_in_zones = true;
        while self.next()? != Tok::Right {
            if self.lx.cur_tok() == Tok::Left {
                self.next()?;
            }
            let token = self.text();
            match token.as_str() {
                "enabled" => td.enabled = self.parse_maybe_absent_bool(true)?,
                "allow_two_segments" => td.allow_two_tracks = self.parse_maybe_absent_bool(true)?,
                "prefer_zone_connections" => td.on_pads_in_zones = !self.parse_maybe_absent_bool(false)?,
                "best_length_ratio" => {
                    td.best_length_ratio = self.parse_double("teardrop best length ratio")?;
                    self.need_right()?;
                }
                "max_length" => {
                    td.max_len = self.parse_board_units("teardrop max length")?;
                    self.need_right()?;
                }
                "best_width_ratio" => {
                    td.best_width_ratio = self.parse_double("teardrop best width ratio")?;
                    self.need_right()?;
                }
                "max_width" => {
                    td.max_width = self.parse_board_units("teardrop max width")?;
                    self.need_right()?;
                }
                "curve_points" => {
                    td.curved_edges = self.parse_int("teardrop curve points count")? > 0;
                    self.need_right()?;
                }
                "curved_edges" => td.curved_edges = self.parse_maybe_absent_bool(true)?,
                "filter_ratio" => {
                    td.filter_ratio = self.parse_double("teardrop filter ratio")?;
                    self.need_right()?;
                }
                _ => return Err(self.lx.expecting("enabled, allow_two_segments, prefer_zone_connections, best_length_ratio, max_length, best_width_ratio, max_width, curve_points or filter_ratio")),
            }
        }
        Ok(())
    }

    /// `parseFrontBackOptBool`.
    pub fn parse_front_back_opt_bool(&mut self, allow_legacy: bool) -> Result<(Option<bool>, Option<bool>)> {
        let mut tok = self.next()?;
        let (mut front, mut back) = (None, None);
        if tok != Tok::Left && allow_legacy {
            while tok != Tok::Right {
                if self.is("front") {
                    front = Some(true);
                } else if self.is("back") {
                    back = Some(true);
                } else if self.is("none") {
                    front = None;
                    back = None;
                } else {
                    return Err(self.lx.expecting("front, back or none"));
                }
                tok = self.next()?;
            }
            return Ok((front, back));
        }
        while tok != Tok::Right {
            if tok != Tok::Left {
                return Err(self.lx.expecting("("));
            }
            self.next()?;
            if self.is("front") {
                front = self.parse_opt_bool()?;
            } else if self.is("back") {
                back = self.parse_opt_bool()?;
            } else {
                return Err(self.lx.expecting("front or back"));
            }
            self.need_right()?;
            tok = self.next()?;
        }
        Ok((front, back))
    }

    fn parse_drill_layers(&mut self, drill: &mut DrillProps, what: &str) -> Result<()> {
        while self.next()? != Tok::Right {
            if self.lx.cur_tok() != Tok::Left {
                return Err(self.lx.expecting("("));
            }
            self.next()?;
            if self.is("size") {
                let size = self.parse_board_units(what)?;
                drill.size = V2 { x: size, y: size };
                self.need_right()?;
            } else if self.is("layers") {
                drill.start = self.parse_board_item_layer()?;
                drill.end = self.parse_board_item_layer()?;
                self.need_right()?;
            } else {
                return Err(self.lx.expecting("size or layers"));
            }
        }
        Ok(())
    }

    fn parse_post_machining(&mut self, props: &mut PostMachining) -> Result<()> {
        self.next()?;
        props.mode = Some(if self.is("counterbore") {
            PostMachiningMode::Counterbore
        } else if self.is("countersink") {
            PostMachiningMode::Countersink
        } else {
            return Err(self.lx.expecting("counterbore or countersink"));
        });
        while self.next()? != Tok::Right {
            if self.lx.cur_tok() != Tok::Left {
                return Err(self.lx.expecting("("));
            }
            self.next()?;
            if self.is("size") {
                props.size = self.parse_board_units("post machining size")?;
            } else if self.is("depth") {
                props.depth = self.parse_board_units("post machining depth")?;
            } else if self.is("angle") {
                props.angle = ki_round(self.parse_double("post machining angle")? * 10.0);
            } else {
                return Err(self.lx.expecting("size, depth, or angle"));
            }
            self.need_right()?;
        }
        Ok(())
    }

    fn parse_chamfer_positions(&mut self) -> Result<i32> {
        let mut chamfers = 0;
        loop {
            if self.next()? == Tok::Right {
                return Ok(chamfers);
            }
            chamfers |= match self.lx.text() {
                "top_left" => RECT_CHAMFER_TOP_LEFT,
                "top_right" => RECT_CHAMFER_TOP_RIGHT,
                "bottom_left" => RECT_CHAMFER_BOTTOM_LEFT,
                "bottom_right" => RECT_CHAMFER_BOTTOM_RIGHT,
                _ => return Err(self.lx.expecting("chamfer_top_left chamfer_top_right chamfer_bottom_left or chamfer_bottom_right")),
            };
        }
    }

    fn parse_primitives(&mut self) -> Result<Vec<Primitive>> {
        let mut primitives = Vec::new();
        while self.next()? != Tok::Right {
            if self.lx.cur_tok() == Tok::Left {
                self.next()?;
            }
            let proxy = match self.lx.text() {
                "gr_arc" | "gr_line" | "gr_circle" | "gr_rect" | "gr_poly" | "gr_curve" => false,
                "gr_bbox" | "gr_vector" => true,
                _ => return Err(self.lx.expecting("gr_line, gr_arc, gr_circle, gr_curve, gr_rect, gr_bbox or gr_poly")),
            };
            let shape = self.parse_pcb_shape(None)?;
            primitives.push(Primitive { shape, proxy });
        }
        Ok(primitives)
    }

    /// `parsePAD`: the current token is `pad`.
    pub fn parse_pad(&mut self, frame: &FpFrame) -> Result<Pad> {
        let copper_count = self.board.as_ref().map(|b| b.copper_layer_count).unwrap_or(MAX_CU_LAYERS);
        let mut pad = Pad::new(frame.pos, copper_count);
        let mut found_net = false;
        let mut found_netcode = false;
        self.lx.need_symbol_or_number()?;
        pad.number = self.text();
        self.next()?;
        match self.lx.text() {
            "thru_hole" => {
                pad.set_attribute(PadAttrib::Pth);
                pad.padstack.drill.size = V2 { x: 1, y: 1 };
            }
            "smd" => {
                pad.set_attribute(PadAttrib::Smd);
                pad.padstack.drill.size = V2::default();
            }
            "connect" => {
                pad.set_attribute(PadAttrib::Conn);
                pad.padstack.drill.size = V2::default();
            }
            "np_thru_hole" => pad.set_attribute(PadAttrib::Npth),
            _ => return Err(self.lx.expecting("thru_hole, smd, connect, or np_thru_hole")),
        }
        self.next()?;
        let shape = parse_pad_shape(self.lx.text()).ok_or_else(|| self.lx.expecting("circle, rectangle, roundrect, oval, trapezoid or custom"))?;
        pad.padstack.copper_layer_mut(F_CU).shape.shape = shape;
        let mut thermal_angle_override = None;

        while self.next()? != Tok::Right {
            if self.is("locked") {
                self.next()?;
            }
            if self.lx.cur_tok() != Tok::Left {
                return Err(self.lx.expecting("("));
            }
            self.next()?;
            let token = self.text();
            match token.as_str() {
                "size" => {
                    let size = self.parse_xy_values()?;
                    pad.padstack.copper_layer_mut(F_CU).shape.size = V2 { x: size.x.max(0), y: size.y.max(0) };
                    self.need_right()?;
                }
                "at" => {
                    let pt = self.parse_xy_values()?;
                    pad.pos = rotate_point(pt, frame.orient) + frame.pos;
                    self.next()?;
                    if self.lx.cur_tok() == Tok::Number {
                        pad.set_orientation(EdaAngle(self.lx.parse_double_cur()?));
                        self.need_right()?;
                    } else if self.lx.cur_tok() != Tok::Right {
                        return Err(self.lx.expecting(") or angle value"));
                    }
                }
                "rect_delta" => {
                    pad.padstack.copper_layer_mut(F_CU).shape.trapezoid_delta_size = self.parse_xy_values()?;
                    self.need_right()?;
                }
                "drill" => {
                    let mut have_width = false;
                    let mut drill = pad.padstack.drill.size;
                    while self.next()? != Tok::Right {
                        if self.lx.cur_tok() == Tok::Left {
                            self.next()?;
                        }
                        if self.is("oval") {
                            pad.padstack.drill.shape = DrillShape::Oblong;
                        } else if self.lx.cur_tok() == Tok::Number {
                            let value = self.parse_board_units_cur()?;
                            if !have_width {
                                drill = V2 { x: value, y: value };
                                have_width = true;
                            } else {
                                drill.y = value;
                            }
                        } else if self.is("offset") {
                            pad.padstack.copper_layer_mut(F_CU).shape.offset = self.parse_xy_values()?;
                            self.need_right()?;
                        } else {
                            return Err(self.lx.expecting("oval, size, or offset"));
                        }
                    }
                    pad.padstack.drill.size = if matches!(pad.attribute, PadAttrib::Smd | PadAttrib::Conn) { V2::default() } else { drill };
                }
                "backdrill" => {
                    let mut drill = pad.padstack.secondary_drill;
                    self.parse_drill_layers(&mut drill, "backdrill size")?;
                    pad.padstack.secondary_drill = drill;
                }
                "tertiary_drill" => {
                    let mut drill = pad.padstack.tertiary_drill;
                    self.parse_drill_layers(&mut drill, "tertiary drill size")?;
                    pad.padstack.tertiary_drill = drill;
                }
                "layers" => pad.padstack.layer_set = self.parse_board_item_layers_as_mask()?,
                "net" => {
                    found_net = true;
                    let mut tok = self.next()?;
                    if tok == Tok::Number {
                        let code = self.get_net_code(self.lx.parse_int_cur());
                        let net_count = self.board.as_ref().map(|b| b.nets.len()).unwrap_or(0);
                        found_netcode = pad.set_net_code(code, net_count);
                        tok = self.next()?;
                    }
                    if !Lexer::is_symbol(tok) {
                        return Err(self.lx.expecting("net name"));
                    }
                    let mut name = self.text();
                    if self.required_version < 20210606 {
                        name = super::overbar::convert_to_new_overbar_notation(&name);
                    }
                    if let Some(board) = self.board.as_mut() {
                        if found_netcode {
                            if board.net_name(pad.net) != name {
                                pad.net = -1;
                            }
                        } else {
                            pad.net = board.find_or_add_net(&name);
                        }
                    }
                    self.need_right()?;
                }
                "pinfunction" => {
                    self.lx.need_symbol_or_number()?;
                    pad.pin_function = self.text();
                    self.need_right()?;
                }
                "pintype" => {
                    self.lx.need_symbol_or_number()?;
                    pad.pin_type = self.text();
                    self.need_right()?;
                }
                "die_length" => {
                    pad.pad_to_die_length = self.parse_board_units("die_length")?;
                    self.need_right()?;
                }
                "die_delay" => {
                    pad.pad_to_die_delay = self.parse_board_units("die_delay")?;
                    self.need_right()?;
                }
                "solder_mask_margin" => {
                    let value = self.parse_board_units("local solder mask margin value")?;
                    self.need_right()?;
                    pad.padstack.solder_mask_margin = Some(value).filter(|v| !(self.required_version <= 20240201 && *v == 0));
                }
                "solder_paste_margin" => {
                    let value = self.parse_board_units("local solder paste margin value")?;
                    self.need_right()?;
                    pad.padstack.solder_paste_margin = Some(value).filter(|v| !(self.required_version <= 20240201 && *v == 0));
                }
                "solder_paste_margin_ratio" => {
                    let value = self.parse_double("local solder paste margin ratio value")?;
                    self.need_right()?;
                    pad.padstack.solder_paste_margin_ratio = Some(value).filter(|v| !(self.required_version <= 20240201 && *v == 0.0));
                }
                "clearance" => {
                    let value = self.parse_board_units("local clearance value")?;
                    self.need_right()?;
                    let keep = !(self.required_version <= 20240201 && value == 0);
                    pad.padstack.copper_layer_mut(F_CU).clearance = Some(value).filter(|_| keep);
                }
                "teardrops" => {
                    let mut td = pad.teardrop;
                    self.parse_teardrop_parameters(&mut td)?;
                    pad.teardrop = td;
                }
                "zone_connect" => {
                    pad.padstack.copper_layer_mut(F_CU).zone_connection = Some(self.parse_int("zone connection value")?);
                    self.need_right()?;
                }
                "thermal_width" | "thermal_bridge_width" => {
                    pad.padstack.copper_layer_mut(F_CU).thermal_spoke_width = Some(self.parse_board_units(&token)?);
                    self.need_right()?;
                }
                "thermal_bridge_angle" => {
                    thermal_angle_override = Some(EdaAngle(self.parse_double("thermal spoke angle")?));
                    self.need_right()?;
                }
                "thermal_gap" => {
                    pad.padstack.copper_layer_mut(F_CU).thermal_gap = Some(self.parse_board_units("thermal relief gap value")?);
                    self.need_right()?;
                }
                "roundrect_rratio" => {
                    let ratio = self.parse_double("roundrect radius ratio")?;
                    pad.padstack.copper_layer_mut(F_CU).shape.round_rect_radius_ratio = ratio.clamp(0.0, 0.5);
                    self.need_right()?;
                }
                "chamfer_ratio" => {
                    let ratio = self.parse_double("chamfer ratio")?;
                    let shape = &mut pad.padstack.copper_layer_mut(F_CU).shape;
                    shape.chamfered_rect_ratio = ratio;
                    if ratio > 0.0 {
                        shape.shape = PadShape::ChamferedRect;
                    }
                    self.need_right()?;
                }
                "chamfer" => {
                    let chamfers = self.parse_chamfer_positions()?;
                    let shape = &mut pad.padstack.copper_layer_mut(F_CU).shape;
                    shape.chamfered_rect_positions = chamfers;
                    if chamfers != 0 {
                        shape.shape = PadShape::ChamferedRect;
                    }
                }
                "property" => loop {
                    if self.next()? == Tok::Right {
                        break;
                    }
                    pad.property = match self.lx.text() {
                        "pad_prop_bga" => PadProp::Bga,
                        "pad_prop_fiducial_glob" => PadProp::FiducialGlbl,
                        "pad_prop_fiducial_loc" => PadProp::FiducialLocal,
                        "pad_prop_testpoint" => PadProp::Testpoint,
                        "pad_prop_castellated" => PadProp::Castellated,
                        "pad_prop_heatsink" => PadProp::Heatsink,
                        "pad_prop_mechanical" => PadProp::Mechanical,
                        "pad_prop_pressfit" => PadProp::Pressfit,
                        "none" => PadProp::None,
                        _ => pad.property,
                    };
                },
                "options" => self.parse_pad_option(&mut pad)?,
                "padstack" => self.parse_padstack(&mut pad)?,
                "primitives" => {
                    let primitives = self.parse_primitives()?;
                    pad.padstack.copper_layer_mut(F_CU).custom_shapes.extend(primitives);
                }
                "remove_unused_layers" => pad.remove_unconnected = self.parse_maybe_absent_bool(true)?,
                "keep_end_layers" => pad.keep_top_bottom = self.parse_maybe_absent_bool(true)?,
                "tenting" => {
                    let (front, back) = self.parse_front_back_opt_bool(true)?;
                    pad.padstack.front_mask = front;
                    pad.padstack.back_mask = back;
                }
                "zone_layer_connections" => {
                    for layer in pad.padstack.layer_set.and(Lset::all_cu()).seq() {
                        pad.zone_layer_overrides.insert(layer, ZoneLayerOverride::ForceNoZoneConnection);
                    }
                    while self.next()? != Tok::Right {
                        let layer = self.layer_indices.get(self.lx.text()).copied().unwrap_or(RESCUE);
                        if !layer.is_copper() {
                            return Err(self.lx.expecting("copper layer name"));
                        }
                        pad.zone_layer_overrides.insert(layer, ZoneLayerOverride::ForceFlashed);
                    }
                }
                "locked" => {
                    self.parse_maybe_absent_bool(true)?;
                }
                "tstamp" | "uuid" => pad.uuid = self.parse_uuid()?,
                "front_post_machining" => {
                    let mut props = pad.padstack.front_post_machining;
                    self.parse_post_machining(&mut props)?;
                    pad.padstack.front_post_machining = props;
                }
                "back_post_machining" => {
                    let mut props = pad.padstack.back_post_machining;
                    self.parse_post_machining(&mut props)?;
                    pad.padstack.back_post_machining = props;
                }
                _ => return Err(self.lx.expecting("at, locked, drill, layers, net, die_length, roundrect_rratio, solder_mask_margin, solder_paste_margin, solder_paste_margin_ratio, uuid, clearance, tstamp, primitives, remove_unused_layers, keep_end_layers, pinfunction, pintype, zone_connect, thermal_width, thermal_gap, padstack, teardrops, front_post_machining, or back_post_machining")),
            }
        }

        if !found_net {
            let net_count = self.board.as_ref().map(|b| b.nets.len()).unwrap_or(1);
            pad.set_net_code(0, net_count);
        }
        let angle = match thermal_angle_override {
            Some(angle) => angle,
            None => {
                let shape = &pad.padstack.copper_layer(F_CU).shape;
                if shape.shape == PadShape::Circle {
                    ANGLE_45
                } else if shape.shape == PadShape::Custom && shape.anchor_shape == PadShape::Circle {
                    if self.required_version <= 20211014 { ANGLE_90 } else { ANGLE_45 }
                } else {
                    ANGLE_90
                }
            }
        };
        pad.padstack.copper_layer_mut(F_CU).thermal_spoke_angle = Some(angle);
        if !pad.can_have_number() {
            pad.number.clear();
        }
        let size = pad.size(F_CU);
        if size.x <= 0 || size.y <= 0 {
            pad.padstack.copper_layer_mut(F_CU).shape.size = V2 { x: mm_to_iu(0.001), y: mm_to_iu(0.001) };
        }
        Ok(pad)
    }

    fn parse_pad_option(&mut self, pad: &mut Pad) -> Result<()> {
        while self.next()? != Tok::Right {
            if self.lx.cur_tok() != Tok::Left {
                return Err(self.lx.expecting("("));
            }
            self.next()?;
            if self.is("anchor") {
                self.next()?;
                let anchor = match self.lx.text() {
                    "circle" => PadShape::Circle,
                    "rect" => PadShape::Rectangle,
                    _ => return Err(self.lx.expecting("circle or rect")),
                };
                pad.padstack.copper_layer_mut(F_CU).shape.anchor_shape = anchor;
                self.need_right()?;
            } else if self.is("clearance") {
                self.next()?;
                pad.padstack.custom_shape_in_zone_convexhull = match self.lx.text() {
                    "outline" => false,
                    "convexhull" => true,
                    _ => return Err(self.lx.expecting("outline or convexhull")),
                };
                self.need_right()?;
            } else {
                return Err(self.lx.expecting("anchor or clearance"));
            }
        }
        Ok(())
    }

    fn parse_padstack(&mut self, pad: &mut Pad) -> Result<()> {
        while self.next()? != Tok::Right {
            if self.lx.cur_tok() != Tok::Left {
                return Err(self.lx.expecting("("));
            }
            self.next()?;
            if self.is("mode") {
                self.next()?;
                pad.padstack.mode = match self.lx.text() {
                    "front_inner_back" => PadstackMode::FrontInnerBack,
                    "custom" => PadstackMode::Custom,
                    _ => return Err(self.lx.expecting("front_inner_back or custom")),
                };
                self.need_right()?;
            } else if self.is("layer") {
                self.next()?;
                let layer = if self.lx.text() == "Inner" {
                    if pad.padstack.mode != PadstackMode::FrontInnerBack {
                        return Err(self.lx.error("Invalid padstack layer"));
                    }
                    INNER_LAYERS
                } else {
                    self.layer_indices.get(self.lx.text()).copied().unwrap_or(RESCUE)
                };
                if !layer.is_copper() {
                    return Err(self.lx.error(format!("Invalid padstack layer '{}'", self.lx.text())));
                }
                {
                    let props = pad.padstack.copper_layer_mut(layer);
                    props.shape.offset = V2::default();
                    props.shape.trapezoid_delta_size = V2::default();
                }
                self.parse_padstack_layer(pad, layer)?;
            } else {
                return Err(self.lx.expecting("mode or layer"));
            }
        }
        Ok(())
    }

    fn parse_padstack_layer(&mut self, pad: &mut Pad, layer: PcbLayerId) -> Result<()> {
        while self.next()? != Tok::Right {
            if self.lx.cur_tok() != Tok::Left {
                return Err(self.lx.expecting("("));
            }
            self.next()?;
            let token = self.text();
            match token.as_str() {
                "shape" => {
                    self.next()?;
                    let shape = parse_pad_shape(self.lx.text()).ok_or_else(|| self.lx.expecting("circle, rectangle, roundrect, oval, trapezoid or custom"))?;
                    pad.padstack.copper_layer_mut(layer).shape.shape = shape;
                    self.need_right()?;
                }
                "size" => {
                    let size = self.parse_xy_values()?;
                    pad.padstack.copper_layer_mut(layer).shape.size = V2 { x: size.x.max(0), y: size.y.max(0) };
                    self.need_right()?;
                }
                "offset" => {
                    pad.padstack.copper_layer_mut(layer).shape.offset = self.parse_xy_values()?;
                    self.need_right()?;
                }
                "rect_delta" => {
                    pad.padstack.copper_layer_mut(layer).shape.trapezoid_delta_size = self.parse_xy_values()?;
                    self.need_right()?;
                }
                "roundrect_rratio" => {
                    let ratio = self.parse_double("roundrect radius ratio")?;
                    pad.padstack.copper_layer_mut(layer).shape.round_rect_radius_ratio = ratio.clamp(0.0, 0.5);
                    self.need_right()?;
                }
                "chamfer_ratio" => {
                    let ratio = self.parse_double("chamfer ratio")?;
                    let shape = &mut pad.padstack.copper_layer_mut(layer).shape;
                    shape.chamfered_rect_ratio = ratio;
                    if ratio > 0.0 {
                        shape.shape = PadShape::ChamferedRect;
                    }
                    self.need_right()?;
                }
                "chamfer" => {
                    let chamfers = self.parse_chamfer_positions()?;
                    let shape = &mut pad.padstack.copper_layer_mut(layer).shape;
                    shape.chamfered_rect_positions = chamfers;
                    if chamfers != 0 {
                        shape.shape = PadShape::ChamferedRect;
                    }
                }
                "thermal_bridge_width" => {
                    pad.padstack.copper_layer_mut(layer).thermal_spoke_width = Some(self.parse_board_units("thermal relief spoke width")?);
                    self.need_right()?;
                }
                "thermal_gap" => {
                    pad.padstack.copper_layer_mut(layer).thermal_gap = Some(self.parse_board_units("thermal relief gap value")?);
                    self.need_right()?;
                }
                "thermal_bridge_angle" => {
                    let angle = EdaAngle(self.parse_double("thermal spoke angle")?);
                    pad.padstack.copper_layer_mut(F_CU).thermal_spoke_angle = Some(angle);
                    self.need_right()?;
                }
                "zone_connect" => {
                    let value = self.parse_int("zone connection value")?;
                    pad.padstack.copper_layer_mut(layer).zone_connection = (-1..=4).contains(&value).then_some(value);
                    self.need_right()?;
                }
                "clearance" => {
                    pad.padstack.copper_layer_mut(layer).clearance = Some(self.parse_board_units("local clearance value")?);
                    self.need_right()?;
                }
                "tenting" => {
                    let (front, back) = self.parse_front_back_opt_bool(true)?;
                    pad.padstack.front_mask = front;
                    pad.padstack.back_mask = back;
                }
                "options" => {
                    while self.next()? != Tok::Right {
                        if self.lx.cur_tok() != Tok::Left {
                            return Err(self.lx.expecting("("));
                        }
                        self.next()?;
                        if self.is("anchor") {
                            self.next()?;
                            let anchor = match self.lx.text() {
                                "circle" => Some(PadShape::Circle),
                                "rect" => Some(PadShape::Rectangle),
                                _ => None,
                            };
                            if let Some(anchor) = anchor {
                                pad.padstack.copper_layer_mut(layer).shape.anchor_shape = anchor;
                            }
                            self.need_right()?;
                        } else if self.is("clearance") {
                            self.next()?;
                            self.need_right()?;
                        } else {
                            while self.next()? != Tok::Right {}
                        }
                    }
                }
                "primitives" => {
                    let primitives = self.parse_primitives()?;
                    pad.padstack.copper_layer_mut(layer).custom_shapes.extend(primitives);
                }
                _ => continue,
            }
        }
        Ok(())
    }
}

fn shape_name(shape: PadShape) -> &'static str {
    match shape {
        PadShape::Circle => "circle",
        PadShape::Rectangle => "rect",
        PadShape::Oval => "oval",
        PadShape::Trapezoid => "trapezoid",
        PadShape::ChamferedRect | PadShape::RoundRect => "roundrect",
        PadShape::Custom => "custom",
    }
}

fn anchor_name(shape: PadShape) -> &'static str {
    if shape == PadShape::Rectangle { "rect" } else { "circle" }
}

impl Out<'_> {
    pub fn format_teardrop_parameters(&mut self, td: &Teardrop) {
        self.print(&format!(
            "(teardrops (best_length_ratio {}) (max_length {}) (best_width_ratio {}) (max_width {})",
            format_double2str(td.best_length_ratio),
            iu(td.max_len),
            format_double2str(td.best_width_ratio),
            iu(td.max_width)
        ));
        self.format_bool("curved_edges", td.curved_edges);
        self.print(&format!("(filter_ratio {})", format_double2str(td.filter_ratio)));
        self.format_bool("enabled", td.enabled);
        self.format_bool("allow_two_segments", td.allow_two_tracks);
        self.format_bool("prefer_zone_connections", !td.on_pads_in_zones);
        self.print(")");
    }

    fn format_corner_properties(&mut self, props: &ShapeProps) {
        if matches!(props.shape, PadShape::RoundRect | PadShape::ChamferedRect) {
            self.print(&format!("(roundrect_rratio {})", format_double2str(props.round_rect_radius_ratio)));
        }
        if props.shape == PadShape::ChamferedRect {
            self.print(&format!("(chamfer_ratio {})", format_double2str(props.chamfered_rect_ratio)));
            self.print("(chamfer");
            for (bit, name) in [
                (RECT_CHAMFER_TOP_LEFT, " top_left"),
                (RECT_CHAMFER_TOP_RIGHT, " top_right"),
                (RECT_CHAMFER_BOTTOM_LEFT, " bottom_left"),
                (RECT_CHAMFER_BOTTOM_RIGHT, " bottom_right"),
            ] {
                if props.chamfered_rect_positions & bit != 0 {
                    self.print(name);
                }
            }
            self.print(")");
        }
    }

    fn format_primitives(&mut self, primitives: &[Primitive]) {
        self.print("(primitives");
        for primitive in primitives {
            let s = &primitive.shape.base;
            match s.shape {
                ShapeType::Segment => {
                    let name = if primitive.proxy { "gr_vector" } else { "gr_line" };
                    self.print(&format!("({name} (start {}) (end {})", xy(s.start), xy(s.end)));
                }
                ShapeType::Rectangle => {
                    if primitive.proxy {
                        self.print(&format!("(gr_bbox (start {}) (end {})", xy(s.start), xy(s.end)));
                    } else {
                        self.print(&format!("(gr_rect (start {}) (end {})", xy(s.start), xy(s.end)));
                        if s.corner_radius > 0 {
                            self.print(&format!(" (radius {})", iu(s.corner_radius)));
                        }
                    }
                }
                ShapeType::Arc => self.print(&format!("(gr_arc (start {}) (mid {}) (end {})", xy(s.start), xy(s.arc_mid()), xy(s.end))),
                ShapeType::Circle => self.print(&format!("(gr_circle (center {}) (end {})", xy(s.start), xy(s.end))),
                ShapeType::Bezier => self.print(&format!(
                    "(gr_curve (pts (xy {}) (xy {}) (xy {}) (xy {}))",
                    xy(s.start),
                    xy(s.bezier_c1),
                    xy(s.bezier_c2),
                    xy(s.end)
                )),
                ShapeType::Poly => {
                    if s.is_poly_shape_valid() {
                        self.print("(gr_poly");
                        self.format_poly_pts(&s.poly[0][0], None);
                    }
                }
            }
            if !primitive.proxy {
                self.print(&format!("(width {})", iu(s.stroke.width)));
            }
            if matches!(s.shape, ShapeType::Poly | ShapeType::Rectangle | ShapeType::Circle) {
                self.format_bool("fill", s.fill == FillType::FilledShape);
            }
            self.print(")");
        }
        self.print(")");
    }

    fn format_pad_layer(&mut self, pad: &Pad, layer: PcbLayerId) {
        let props = pad.padstack.copper_layer(layer);
        self.print(&format!("(shape {})", shape_name(props.shape.shape)));
        self.print(&format!("(size {})", xy(props.shape.size)));
        let delta = props.shape.trapezoid_delta_size;
        if delta != V2::default() {
            self.print(&format!("(rect_delta {})", xy(delta)));
        }
        if props.shape.offset != V2::default() {
            self.print(&format!("(offset {})", xy(props.shape.offset)));
        }
        self.format_corner_properties(&props.shape);
        if props.shape.shape == PadShape::Custom {
            self.print("(options");
            self.print(&format!("(anchor {})", anchor_name(props.shape.anchor_shape)));
            self.print(")");
            self.format_primitives(&props.custom_shapes);
        }
        let angle = pad.padstack.thermal_spoke_angle(layer);
        if angle != default_spoke_angle(&props.shape) {
            self.print(&format!("(thermal_bridge_angle {})", format_angle(angle.0)));
        }
        if let Some(gap) = props.thermal_gap {
            self.print(&format!("(thermal_gap {})", iu(gap)));
        }
        if let Some(width) = props.thermal_spoke_width {
            self.print(&format!("(thermal_bridge_width {})", iu(width)));
        }
        if let Some(clearance) = props.clearance {
            self.print(&format!("(clearance {})", iu(clearance)));
        }
        if let Some(zc) = props.zone_connection {
            self.print(&format!("(zone_connect {zc})"));
        }
    }

    /// `format( const PAD* )`; `board_cu_stack` is the enabled copper of the board, absent in a library.
    pub fn format_pad(&mut self, pad: &Pad, frame: Option<&FpFrame>, board_cu_stack: Option<&[PcbLayerId]>) {
        let ps = &pad.padstack;
        let all = ps.copper_layer(F_CU);
        let kind = match pad.attribute {
            PadAttrib::Pth => "thru_hole",
            PadAttrib::Smd => "smd",
            PadAttrib::Conn => "connect",
            PadAttrib::Npth => "np_thru_hole",
        };
        let property = match pad.property {
            PadProp::None => None,
            PadProp::Bga => Some("pad_prop_bga"),
            PadProp::FiducialGlbl => Some("pad_prop_fiducial_glob"),
            PadProp::FiducialLocal => Some("pad_prop_fiducial_loc"),
            PadProp::Testpoint => Some("pad_prop_testpoint"),
            PadProp::Heatsink => Some("pad_prop_heatsink"),
            PadProp::Castellated => Some("pad_prop_castellated"),
            PadProp::Mechanical => Some("pad_prop_mechanical"),
            PadProp::Pressfit => Some("pad_prop_pressfit"),
        };
        self.print(&format!("(pad {} {kind} {}", quote(&pad.number), shape_name(all.shape.shape)));
        let angle = if ps.orientation.is_zero() { String::new() } else { format_angle(ps.orientation.0) };
        self.print(&format!("(at {} {angle})", xy(pad.fp_relative_position(frame))));
        self.print(&format!("(size {})", xy(all.shape.size)));
        if all.shape.trapezoid_delta_size != V2::default() {
            self.print(&format!("(rect_delta {})", xy(all.shape.trapezoid_delta_size)));
        }
        let drill = ps.drill.size;
        let shape_offset = all.shape.offset;
        let force_offset = ps.unique_layers().iter().any(|l| ps.copper_layer(*l).shape.offset != shape_offset);
        if drill.x > 0 || drill.y > 0 || shape_offset != V2::default() || force_offset {
            self.print("(drill");
            if ps.drill.shape == DrillShape::Oblong {
                self.print(" oval");
            }
            if drill.x > 0 {
                self.print(&format!(" {}", iu(drill.x)));
            }
            if drill.y > 0 && drill.x != drill.y {
                self.print(&format!(" {}", iu(drill.y)));
            }
            if shape_offset != V2::default() || force_offset {
                self.print(&format!("(offset {})", xy(shape_offset)));
            }
            self.print(")");
        }
        for (name, drill) in [("backdrill", &ps.secondary_drill), ("tertiary_drill", &ps.tertiary_drill)] {
            if drill.size.x > 0 {
                self.print(&format!(
                    "({name} (size {}) (layers {} {}))",
                    iu(drill.size.x),
                    quote(&drill.start.name()),
                    quote(&drill.end.name())
                ));
            }
        }
        for (name, props) in [("front_post_machining", &ps.front_post_machining), ("back_post_machining", &ps.back_post_machining)] {
            let Some(mode) = props.mode else { continue };
            let mode = if mode == PostMachiningMode::Counterbore { "counterbore" } else { "countersink" };
            self.print(&format!("({name} {mode}"));
            if props.size > 0 {
                self.print(&format!(" (size {})", iu(props.size)));
            }
            if props.depth > 0 {
                self.print(&format!(" (depth {})", iu(props.depth)));
            }
            if props.angle > 0 {
                self.print(&format!(" (angle {})", format_double2str(props.angle as f64 / 10.0)));
            }
            self.print(")");
        }
        if let Some(property) = property {
            self.print(&format!("(property {property})"));
        }
        self.format_layers(ps.layer_set, false, false);
        if pad.attribute == PadAttrib::Pth {
            self.format_bool("remove_unused_layers", pad.remove_unconnected);
            if pad.remove_unconnected {
                self.format_bool("keep_end_layers", pad.keep_top_bottom);
                if let Some(stack) = board_cu_stack {
                    self.print("(zone_layer_connections");
                    for layer in stack {
                        if pad.zone_layer_overrides.get(layer) == Some(&ZoneLayerOverride::ForceFlashed) {
                            self.print(&format!(" {}", quote(&layer.name())));
                        }
                    }
                    self.print(")");
                }
            }
        }
        self.format_corner_properties(&all.shape);
        if self.ctl & CTL_OMIT_PAD_NETS == 0 {
            if pad.net > 0 {
                let name = quote(self.net_name(pad.net));
                self.print(&format!("(net {name})"));
            }
            if !pad.pin_function.is_empty() {
                self.print(&format!("(pinfunction {})", quote(&pad.pin_function)));
            }
            if !pad.pin_type.is_empty() {
                self.print(&format!("(pintype {})", quote(&pad.pin_type)));
            }
        }
        if pad.pad_to_die_length != 0 {
            self.print(&format!("(die_length {})", iu(pad.pad_to_die_length)));
        }
        if pad.pad_to_die_delay != 0 {
            self.print(&format!("(die_delay {})", iu(pad.pad_to_die_delay)));
        }
        if let Some(v) = ps.solder_mask_margin {
            self.print(&format!("(solder_mask_margin {})", iu(v)));
        }
        if let Some(v) = ps.solder_paste_margin {
            self.print(&format!("(solder_paste_margin {})", iu(v)));
        }
        if let Some(v) = ps.solder_paste_margin_ratio {
            self.print(&format!("(solder_paste_margin_ratio {})", format_double2str(v)));
        }
        if let Some(v) = all.clearance {
            self.print(&format!("(clearance {})", iu(v)));
        }
        if let Some(zc) = all.zone_connection.filter(|zc| *zc != ZONE_CONNECTION_INHERITED) {
            self.print(&format!("(zone_connect {zc})"));
        }
        if let Some(v) = all.thermal_spoke_width {
            self.print(&format!("(thermal_bridge_width {})", iu(v)));
        }
        let spoke_angle = ps.thermal_spoke_angle(F_CU);
        if spoke_angle != default_spoke_angle(&all.shape) {
            self.print(&format!("(thermal_bridge_angle {})", format_angle(spoke_angle.0)));
        }
        if let Some(v) = all.thermal_gap {
            self.print(&format!("(thermal_gap {})", iu(v)));
        }
        if all.shape.shape == PadShape::Custom {
            self.print("(options");
            self.print(if ps.custom_shape_in_zone_convexhull { "(clearance convexhull)" } else { "(clearance outline)" });
            self.print(&format!("(anchor {})", anchor_name(all.shape.anchor_shape)));
            self.print(")");
            self.format_primitives(&all.custom_shapes);
        }
        if pad.teardrop != Teardrop::default() {
            self.format_teardrop_parameters(&pad.teardrop);
        }
        if ps.front_mask.is_some() || ps.back_mask.is_some() {
            self.print(" (tenting ");
            self.format_opt_bool("front", ps.front_mask);
            self.format_opt_bool("back", ps.back_mask);
            self.print(")");
        }
        self.format_uuid(&pad.uuid);
        match ps.mode {
            PadstackMode::Normal => {}
            PadstackMode::FrontInnerBack => {
                self.print("(padstack (mode front_inner_back)");
                self.print("(layer \"Inner\"");
                self.format_pad_layer(pad, INNER_LAYERS);
                self.print(")");
                self.print("(layer \"B.Cu\"");
                self.format_pad_layer(pad, B_CU);
                self.print(")");
                self.print(")");
            }
            PadstackMode::Custom => {
                self.print("(padstack (mode custom)");
                let count = self.copper_layer_count.unwrap_or(MAX_CU_LAYERS);
                for layer in copper_stack(count) {
                    if layer == F_CU {
                        continue;
                    }
                    self.print(&format!("(layer {}", quote(&layer.name())));
                    self.format_pad_layer(pad, layer);
                    self.print(")");
                }
                self.print(")");
            }
        }
        self.print(")");
    }
}
