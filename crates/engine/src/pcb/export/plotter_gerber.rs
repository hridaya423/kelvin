// Port of KiCad 10.0.8 common/plotters/GERBER_plotter.cpp (the subset that drill and position files use),
// common/gbr_metadata.cpp and AddGerberX2Header of pcbnew/pcbplot.cpp.

use std::fmt::Write as _;

use crate::geom::V2;
use crate::pcb::board::Board;
use crate::pcb::trigo::EdaAngle;
use crate::pcb::units::{ki_round, IU_PER_MILS};

use super::{BoardFile, DateTime, BUILD_VERSION};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApertureAttrib {
    None,
    CastellatedDrill,
    ViaDrill,
    BackDrill,
    CmpDrill,
    PressfitDrill,
    CmpOblongDrill,
    CmpPosition,
    Pad1Pos,
    PadOtherPos,
    CmpFootprint,
    CmpCourtyard,
    EdgeCut,
    Other,
}

impl ApertureAttrib {
    /// `GBR_APERTURE_METADATA::FormatAttribute`.
    pub fn format(self, use_x1_structured_comment: bool, custom: &str) -> String {
        let (attribute, comment) = match self {
            ApertureAttrib::None => return String::new(),
            ApertureAttrib::CastellatedDrill => ("TA.AperFunction,CastellatedDrill".to_string(), ""),
            ApertureAttrib::ViaDrill => ("TA.AperFunction,ViaDrill".to_string(), ""),
            ApertureAttrib::BackDrill => ("TA.AperFunction,BackDrill".to_string(), ""),
            ApertureAttrib::CmpDrill => ("TA.AperFunction,ComponentDrill".to_string(), ""),
            ApertureAttrib::PressfitDrill => ("TA.AperFunction,ComponentDrill,PressFit".to_string(), ""),
            ApertureAttrib::CmpOblongDrill => ("TA.AperFunction,ComponentDrill".to_string(), "aperture for slot hole"),
            ApertureAttrib::CmpPosition => ("TA.AperFunction,ComponentMain".to_string(), ""),
            ApertureAttrib::Pad1Pos | ApertureAttrib::PadOtherPos => ("TA.AperFunction,ComponentPin".to_string(), ""),
            ApertureAttrib::CmpFootprint => ("TA.AperFunction,ComponentOutline,Footprint".to_string(), ""),
            ApertureAttrib::CmpCourtyard => ("TA.AperFunction,ComponentOutline,Courtyard".to_string(), ""),
            ApertureAttrib::EdgeCut => ("TA.AperFunction,Profile".to_string(), ""),
            ApertureAttrib::Other => (format!("TA.AperFunction,Other,{custom}"), ""),
        };
        let mut text = String::new();
        if !comment.is_empty() {
            let _ = writeln!(text, "G04 {comment}*");
        }
        if use_x1_structured_comment {
            let _ = writeln!(text, "G04 #@! {attribute}*");
        } else {
            let _ = writeln!(text, "%{attribute}*%");
        }
        text
    }
}

pub const GBR_NETINFO_UNSPECIFIED: u32 = 0;
pub const GBR_NETINFO_PAD: u32 = 1;
pub const GBR_NETINFO_NET: u32 = 2;
pub const GBR_NETINFO_CMP: u32 = 4;

/// `GBR_DATA_FIELD`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DataField {
    pub field: String,
    pub use_utf8: bool,
    pub escape_string: bool,
}

impl DataField {
    pub fn gerber_string(&self) -> String {
        if self.field.is_empty() { String::new() } else { convert_not_allowed_chars_in_gerber(&self.field, self.use_utf8, self.escape_string) }
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct NetlistMetadata {
    pub net_attrib_type: u32,
    pub not_in_net: bool,
    pub padname: DataField,
    pub pad_pin_function: DataField,
    pub cmpref: String,
    pub netname: String,
    pub extra_data: String,
    pub try_keep_previous_attributes: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GbrMetadata {
    pub aperture: ApertureAttrib,
    pub custom_attribute: String,
    pub netlist: NetlistMetadata,
}

impl GbrMetadata {
    pub fn new(aperture: ApertureAttrib) -> GbrMetadata {
        GbrMetadata { aperture, custom_attribute: String::new(), netlist: NetlistMetadata::default() }
    }

    pub fn set_pad_name(&mut self, name: &str, use_utf8: bool, escape: bool) {
        self.netlist.padname = DataField { field: name.to_string(), use_utf8, escape_string: escape };
    }

    pub fn set_pad_pin_function(&mut self, name: &str, use_utf8: bool, escape: bool) {
        self.netlist.pad_pin_function = DataField { field: name.to_string(), use_utf8, escape_string: escape };
    }
}

/// `ConvertNotAllowedCharsInGerber`.
pub fn convert_not_allowed_chars_in_gerber(text: &str, allow_utf8_chars: bool, quote_string: bool) -> String {
    let mut out = String::new();
    if quote_string {
        out.push('"');
    }
    for code in text.chars() {
        let mut convert = matches!(code, '\\' | '%' | '*' | ',') || (code == '"' && quote_string);
        if !allow_utf8_chars && code as u32 > 0x7F {
            convert = true;
        }
        if convert {
            let _ = write!(out, "\\u{:04X}", code as u32 & 0xFFFF);
        } else {
            out.push(code);
        }
    }
    if quote_string {
        out.push('"');
    }
    out
}

/// `FormatStringToGerber`.
pub fn format_string_to_gerber(text: &str) -> String {
    if !text.is_empty() && (!text.starts_with('"') || !text.ends_with('"')) {
        convert_not_allowed_chars_in_gerber(text, false, false)
    } else {
        text.to_string()
    }
}

/// `FormatNetAttribute`: the text to print, and whether the dictionary must be cleared first. `None` prints nothing.
fn format_net_attribute(last: &mut String, data: &NetlistMetadata, use_x1: bool) -> Option<(String, bool)> {
    let (prepend, eol) = if use_x1 { ("G04 #@! ", "*\n") } else { ("%", "*%\n") };
    if data.net_attrib_type == GBR_NETINFO_UNSPECIFIED {
        return None;
    }
    let mut pad = String::new();
    let mut net = String::new();
    let mut cmp = String::new();
    if data.net_attrib_type & GBR_NETINFO_PAD != 0 {
        pad = format!("{prepend}TO.P,{},", format_string_to_gerber(&data.cmpref));
        if data.padname.field.is_empty() {
            pad.push_str(&format_string_to_gerber(""));
        } else {
            pad.push_str(&data.padname.gerber_string());
            if !data.pad_pin_function.field.is_empty() {
                pad.push(',');
                pad.push_str(&data.pad_pin_function.gerber_string());
            }
        }
        pad.push_str(eol);
    }
    if data.net_attrib_type & GBR_NETINFO_NET != 0 {
        net = format!("{prepend}TO.N,");
        if data.netname.is_empty() {
            if !data.not_in_net {
                net.push_str(&format_string_to_gerber("N/C"));
            }
        } else {
            net.push_str(&format_string_to_gerber(&data.netname));
        }
        net.push_str(eol);
    }
    if data.net_attrib_type & GBR_NETINFO_CMP != 0 && data.net_attrib_type & GBR_NETINFO_PAD == 0 {
        cmp = format!("{prepend}TO.C,{}{eol}", format_string_to_gerber(&data.cmpref));
    }
    let full = format!("{pad}{net}{cmp}");
    let mut short = String::new();
    let mut clear_dict = false;
    if *last == full {
        return Some((String::new(), false));
    }
    let mut section = |key: &str, current: &str, short: &mut String, clear_dict: &mut bool, refine: bool| {
        if last.contains(&format!("{key},")) {
            if current.is_empty() {
                if data.try_keep_previous_attributes {
                    if !refine || pad.is_empty() {
                        short.insert_str(0, &format!("{prepend}{key}{eol}"));
                    }
                } else {
                    *clear_dict = true;
                }
            } else if !last.contains(current) {
                short.push_str(current);
            }
        } else {
            short.push_str(current);
        }
    };
    section("TO.P", &pad, &mut short, &mut clear_dict, false);
    section("TO.N", &net, &mut short, &mut clear_dict, false);
    section("TO.C", &cmp, &mut short, &mut clear_dict, true);
    *last = full.clone();
    Some((if clear_dict { full } else { short }, clear_dict))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ApertureType {
    Circle,
    Plotting,
    RegularPoly(i32),
}

#[derive(Debug, Clone)]
struct Aperture {
    kind: ApertureType,
    size: V2,
    radius: i32,
    rotation: EdaAngle,
    dcode: i32,
    attribute: ApertureAttrib,
    custom_attribute: String,
}

pub struct GerberPlotter {
    header_lines: Vec<String>,
    body: String,
    apertures: Vec<Aperture>,
    current_aperture: Option<usize>,
    object_attributes: String,
    offset: V2,
    ius_per_decimil: f64,
    iu_per_device_unit: f64,
    unit_fmt: i32,
    unit_inch: bool,
    use_x2_format: bool,
    use_net_attributes: bool,
    creator: String,
    pen_state: char,
}

impl Default for GerberPlotter {
    fn default() -> GerberPlotter {
        GerberPlotter::new()
    }
}

impl GerberPlotter {
    pub fn new() -> GerberPlotter {
        GerberPlotter {
            header_lines: Vec::new(),
            body: String::new(),
            apertures: Vec::new(),
            current_aperture: None,
            object_attributes: String::new(),
            offset: V2::default(),
            ius_per_decimil: 1.0,
            iu_per_device_unit: 1.0,
            unit_fmt: 6,
            unit_inch: false,
            use_x2_format: true,
            use_net_attributes: true,
            creator: String::new(),
            pen_state: 'Z',
        }
    }

    pub fn use_x2_format(&mut self, enable: bool) {
        self.use_x2_format = enable;
    }

    pub fn use_x2_net_attributes(&mut self, enable: bool) {
        self.use_net_attributes = enable;
    }

    pub fn set_creator(&mut self, creator: &str) {
        self.creator = creator.to_string();
    }

    pub fn add_line_to_header(&mut self, line: &str) {
        self.header_lines.push(line.to_string());
    }

    pub fn set_viewport(&mut self, offset: V2, ius_per_decimil: f64) {
        self.offset = offset;
        self.ius_per_decimil = ius_per_decimil;
        self.iu_per_device_unit = 10f64.powi(self.unit_fmt) / (self.ius_per_decimil * 10000.0);
    }

    pub fn set_gerber_coordinates_format(&mut self, resolution: i32, use_inches: bool) {
        self.unit_inch = use_inches;
        self.unit_fmt = resolution;
        self.iu_per_device_unit = 10f64.powi(self.unit_fmt) / (self.ius_per_decimil * 10000.0);
        if !self.unit_inch {
            self.iu_per_device_unit *= 25.4;
        }
    }

    fn user_to_device(&self, point: V2) -> (f64, f64) {
        let pos = point - self.offset;
        let x = pos.x as f64;
        let y = 0.0 - pos.y as f64;
        (x * self.iu_per_device_unit, y * self.iu_per_device_unit)
    }

    fn emit_dcode(&mut self, point: (f64, f64), dcode: i32) {
        let _ = writeln!(self.body, "X{}Y{}D{dcode:02}*", ki_round(point.0), ki_round(point.1));
    }

    pub fn clear_all_attributes(&mut self) {
        self.body.push_str(if self.use_x2_format { "%TD*%\n" } else { "G04 #@! TD*\n" });
        self.object_attributes.clear();
    }

    fn clear_net_attribute(&mut self) {
        if self.object_attributes.is_empty() {
            return;
        }
        self.clear_all_attributes();
    }

    pub fn end_block(&mut self) {
        self.clear_net_attribute();
    }

    fn format_net_attribute(&mut self, data: &NetlistMetadata) {
        if !self.use_net_attributes {
            return;
        }
        let Some((text, clear_dict)) = format_net_attribute(&mut self.object_attributes, data, !self.use_x2_format) else { return };
        if clear_dict {
            self.clear_net_attribute();
        }
        self.body.push_str(&text);
        if self.use_x2_format && !data.extra_data.is_empty() {
            self.body.push_str(&data.extra_data);
        }
    }

    /// `StartPlot`: the header goes in front of the body when `end_plot` assembles the file.
    pub fn start_plot(&mut self) {
        self.body.clear();
        for line in &self.header_lines {
            if !line.is_empty() {
                let _ = writeln!(self.body, "{line}");
            }
        }
        let leading = if self.unit_inch { 3 } else { 4 };
        let fmt = self.unit_fmt;
        let _ = writeln!(self.body, "%FSLAX{leading}{fmt}Y{leading}{fmt}*%");
        let _ = writeln!(self.body, "G04 Gerber Fmt {leading}.{fmt}, Leading zero omitted, Abs format (unit {})*", if self.unit_inch { "inch" } else { "mm" });
        let _ = writeln!(self.body, "G04 Created by KiCad ({} {BUILD_VERSION}) date {}*", self.creator, DateTime::now().date_time());
        self.body.push_str(if self.unit_inch { "%MOIN*%\n" } else { "%MOMM*%\n" });
        self.body.push_str("%LPD*%\n");
        self.body.push_str("G01*\n");
        self.body.push_str("G04 APERTURE LIST*\n");
    }

    /// `EndPlot`: the file text, with the aperture list inserted after `G04 APERTURE LIST*`.
    pub fn end_plot(&mut self) -> String {
        self.body.push_str("M02*\n");
        let mut out = String::with_capacity(self.body.len() + 64 * self.apertures.len());
        let body = std::mem::take(&mut self.body);
        for line in body.split_inclusive('\n') {
            out.push_str(line);
            if line.trim_end_matches(['\n', '\r']) == "G04 APERTURE LIST*" {
                self.write_aperture_list(&mut out);
                out.push_str("G04 APERTURE END LIST*\n");
            }
        }
        out
    }

    fn write_aperture_list(&self, out: &mut String) {
        let use_x1 = !self.use_x2_format;
        let mut fscale = 0.0001 / self.ius_per_decimil;
        if !self.unit_inch {
            fscale *= 25.4;
        }
        for tool in &self.apertures {
            if tool.attribute != ApertureAttrib::None {
                out.push_str(&tool.attribute.format(use_x1, &tool.custom_attribute));
            }
            let _ = write!(out, "%ADD{}", tool.dcode);
            match tool.kind {
                ApertureType::Circle => {
                    let _ = writeln!(out, "C,{:.6}*%", tool.size.x as f64 * fscale);
                }
                ApertureType::Plotting => {
                    let _ = writeln!(out, "C,{:.6}*%", tool.size.x as f64 * fscale);
                }
                ApertureType::RegularPoly(count) => {
                    let _ = writeln!(out, "P,{:.6}X{count}X{:.6}*%", tool.radius as f64 * 2.0 * fscale, tool.rotation.0);
                }
            }
            if tool.attribute != ApertureAttrib::None {
                out.push_str(if self.use_x2_format { "%TD*%\n" } else { "G04 #@! TD*\n" });
            }
        }
    }

    fn get_or_create_aperture(&mut self, kind: ApertureType, size: V2, radius: i32, rotation: EdaAngle, attribute: ApertureAttrib, custom: &str) -> usize {
        let mut last_dcode = 9;
        for (index, tool) in self.apertures.iter().enumerate() {
            last_dcode = tool.dcode;
            if tool.kind == kind && tool.size == size && tool.radius == radius && tool.rotation == rotation && tool.attribute == attribute && tool.custom_attribute == custom {
                return index;
            }
        }
        self.apertures.push(Aperture { kind, size, radius, rotation, dcode: last_dcode + 1, attribute, custom_attribute: custom.to_string() });
        self.apertures.len() - 1
    }

    fn select_aperture(&mut self, kind: ApertureType, size: V2, radius: i32, rotation: EdaAngle, attribute: ApertureAttrib, custom: &str) {
        let change = match self.current_aperture.map(|index| &self.apertures[index]) {
            None => true,
            Some(tool) => tool.kind != kind || tool.size != size || tool.radius != radius || tool.rotation != rotation || tool.attribute != attribute || tool.custom_attribute != custom,
        };
        if change {
            let index = self.get_or_create_aperture(kind, size, radius, rotation, attribute, custom);
            self.current_aperture = Some(index);
            let _ = writeln!(self.body, "D{}*", self.apertures[index].dcode);
        }
    }

    fn select_aperture_with_attributes(&mut self, pos: V2, metadata: Option<&GbrMetadata>, size: V2, radius: i32, angle: EdaAngle, kind: ApertureType) {
        let device = self.user_to_device(pos);
        let (attribute, custom) = metadata.map_or((ApertureAttrib::None, String::new()), |m| (m.aperture, m.custom_attribute.clone()));
        self.select_aperture(kind, size, radius, angle, attribute, &custom);
        if let Some(metadata) = metadata {
            self.format_net_attribute(&metadata.netlist);
        }
        self.emit_dcode(device, 3);
    }

    pub fn flash_pad_circle(&mut self, pos: V2, diameter: i32, metadata: Option<&GbrMetadata>) {
        self.select_aperture_with_attributes(pos, metadata, V2 { x: diameter, y: diameter }, 0, EdaAngle(0.0), ApertureType::Circle);
    }

    pub fn flash_regular_polygon(&mut self, pos: V2, diameter: i32, corner_count: i32, orient: EdaAngle, metadata: Option<&GbrMetadata>) {
        self.select_aperture_with_attributes(pos, metadata, V2::default(), diameter / 2, orient, ApertureType::RegularPoly(corner_count));
    }

    /// `SetCurrentLineWidth` for a width the caller gives.
    pub fn set_current_line_width(&mut self, width: i32, metadata: Option<&GbrMetadata>) {
        let (attribute, custom) = metadata.map_or((ApertureAttrib::None, String::new()), |m| (m.aperture, m.custom_attribute.clone()));
        self.select_aperture(ApertureType::Plotting, V2 { x: width, y: width }, 0, EdaAngle(0.0), attribute, &custom);
    }

    fn pen_to(&mut self, pos: V2, plume: char) {
        let device = self.user_to_device(pos);
        match plume {
            'U' => self.emit_dcode(device, 2),
            'D' => self.emit_dcode(device, 1),
            _ => {}
        }
        self.pen_state = plume;
    }

    pub fn move_to(&mut self, pos: V2) {
        self.pen_to(pos, 'U');
    }

    pub fn line_to(&mut self, pos: V2) {
        self.pen_to(pos, 'D');
    }

    pub fn finish_to(&mut self, pos: V2) {
        self.pen_to(pos, 'D');
        self.pen_to(pos, 'Z');
    }

    /// `GERBER_PLOTTER::ThickSegment`.
    pub fn thick_segment(&mut self, start: V2, end: V2, width: i32, metadata: Option<&GbrMetadata>) {
        if let Some(metadata) = metadata {
            self.format_net_attribute(&metadata.netlist);
        }
        self.set_current_line_width(width, metadata);
        self.move_to(start);
        self.finish_to(end);
    }

    /// `PLOTTER::PlotPoly` for an outline with no fill, as `GERBER_PLOTTER::PlotPoly` draws it.
    pub fn plot_poly_outline(&mut self, points: &[V2], width: i32, metadata: Option<&GbrMetadata>) {
        if points.len() <= 1 {
            return;
        }
        if let Some(metadata) = metadata {
            self.format_net_attribute(&metadata.netlist);
        }
        self.set_current_line_width(width, metadata);
        self.move_to(points[0]);
        for point in &points[1..] {
            self.line_to(*point);
        }
        self.pen_to(*points.last().expect("at least two points"), 'Z');
    }
}

/// `GbrMakeProjectGUIDfromString`.
pub fn gbr_make_project_guid_from_string(text: &str) -> String {
    let mut name: Vec<u32> = text.chars().map(|c| c as u32).collect();
    while name.len() < 16 {
        name.push('X' as u32);
    }
    let mut index = 0;
    let mut next = || {
        let c = name[index];
        index += 1;
        c
    };
    let mut guid = String::new();
    for _ in 0..4 {
        let _ = write!(guid, "{:02x}", next() & 0xFF);
    }
    guid.push('-');
    for _ in 0..2 {
        let _ = write!(guid, "{:02x}", next() & 0xFF);
    }
    guid.push_str("-4");
    let first = (next() << 4) & 0xFF0;
    let peek = name[index];
    let _ = write!(guid, "{:03x}", first + ((peek >> 4) & 0x0F));
    guid.push_str("-9");
    let mut index2 = index;
    let high = (name[index2] & 0x0F) << 8;
    index2 += 1;
    let low = name[index2] & 0xFF;
    index2 += 1;
    let _ = write!(guid, "{:03x}", high + low);
    guid.push('-');
    for offset in 0..6 {
        let _ = write!(guid, "{:02x}", name[index2 + offset] & 0xFF);
    }
    guid
}

fn replace_reserved_chars_field(text: &str) -> String {
    text.replace(',', "_").replace('*', "\\u002A").replace('%', "\\u0025")
}

fn to_ascii(text: &str) -> String {
    text.chars().map(|c| if c.is_ascii() { c } else { '_' }).collect()
}

/// `AddGerberX2Header` with X2 attributes (not the X1 compatibility mode).
pub fn add_gerber_x2_header(plotter: &mut GerberPlotter, board: &Board, board_file: &BoardFile) {
    plotter.add_line_to_header(&format!("%TF.GenerationSoftware,KiCad,Pcbnew,{BUILD_VERSION}*%"));
    plotter.add_line_to_header(&format!("%TF.CreationDate,{}*%", DateTime::now().iso8601_with_offset()));
    let guid = gbr_make_project_guid_from_string(&board_file.full_name());
    let name = replace_reserved_chars_field(&board_file.name());
    let mut rev = replace_reserved_chars_field(&board.title_block.revision);
    if rev.is_empty() {
        rev = "rev?".to_string();
    }
    plotter.add_line_to_header(&format!("%TF.ProjectId,{},{guid},{}*%", to_ascii(&name), to_ascii(&rev)));
    let aux = board.design.aux_origin;
    let registration = if board.plot_params.use_aux_origin && aux.x != 0 && aux.y != 0 {
        format!("PX{:x}PY{:x}", aux.x, aux.y)
    } else {
        "Original".to_string()
    };
    plotter.add_line_to_header(&format!("%TF.SameCoordinates,{registration}*%"));
}

/// The Gerber unit: 0.1 mil in internal units, `pcbIUScale.IU_PER_MILS / 10`.
pub fn ius_per_decimil() -> f64 {
    IU_PER_MILS / 10.0
}
