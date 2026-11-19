// Port of KiCad 10.0.8 eeschema/sch_io/altium/altium_parser_sch.cpp and its header.

use super::binary_parser::AltiumBinaryParser;
use super::props_utils::{read_bool, read_double, read_int, read_string, Props};
use super::AltiumError;
use crate::geom::util::ki_round;
use crate::geom::vector2d::V2;
use crate::sch::format::mils_to_iu;

pub const ALTIUM_COMPONENT_NONE: i32 = -1;

pub mod record {
    pub const UNKNOWN: i32 = -1;
    pub const HEADER: i32 = 0;
    pub const COMPONENT: i32 = 1;
    pub const PIN: i32 = 2;
    pub const IEEE_SYMBOL: i32 = 3;
    pub const LABEL: i32 = 4;
    pub const BEZIER: i32 = 5;
    pub const POLYLINE: i32 = 6;
    pub const POLYGON: i32 = 7;
    pub const ELLIPSE: i32 = 8;
    pub const PIECHART: i32 = 9;
    pub const ROUND_RECTANGLE: i32 = 10;
    pub const ELLIPTICAL_ARC: i32 = 11;
    pub const ARC: i32 = 12;
    pub const LINE: i32 = 13;
    pub const RECTANGLE: i32 = 14;
    pub const SHEET_SYMBOL: i32 = 15;
    pub const SHEET_ENTRY: i32 = 16;
    pub const POWER_PORT: i32 = 17;
    pub const PORT: i32 = 18;
    pub const NO_ERC: i32 = 22;
    pub const NET_LABEL: i32 = 25;
    pub const BUS: i32 = 26;
    pub const WIRE: i32 = 27;
    pub const TEXT_FRAME: i32 = 28;
    pub const JUNCTION: i32 = 29;
    pub const IMAGE: i32 = 30;
    pub const SHEET: i32 = 31;
    pub const SHEET_NAME: i32 = 32;
    pub const FILE_NAME: i32 = 33;
    pub const DESIGNATOR: i32 = 34;
    pub const BUS_ENTRY: i32 = 37;
    pub const TEMPLATE: i32 = 39;
    pub const PARAMETER: i32 = 41;
    pub const PARAMETER_SET: i32 = 43;
    pub const IMPLEMENTATION_LIST: i32 = 44;
    pub const IMPLEMENTATION: i32 = 45;
    pub const MAP_DEFINER_LIST: i32 = 46;
    pub const MAP_DEFINER: i32 = 47;
    pub const IMPL_PARAMS: i32 = 48;
    pub const NOTE: i32 = 209;
    pub const COMPILE_MASK: i32 = 211;
    pub const HARNESS_CONNECTOR: i32 = 215;
    pub const HARNESS_ENTRY: i32 = 216;
    pub const HARNESS_TYPE: i32 = 217;
    pub const SIGNAL_HARNESS: i32 = 218;
    pub const BLANKET: i32 = 225;
    pub const HYPERLINK: i32 = 226;
}

/// `ASCH_RECORD_ORIENTATION`.
pub mod orientation {
    pub const RIGHTWARDS: i32 = 0;
    pub const UPWARDS: i32 = 1;
    pub const LEFTWARDS: i32 = 2;
    pub const DOWNWARDS: i32 = 3;
}

/// `ASCH_PIN_SYMBOL::PTYPE`.
pub mod pin_symbol {
    pub const UNKNOWN: i32 = -1;
    pub const NO_SYMBOL: i32 = 0;
    pub const NEGATED: i32 = 1;
    pub const RIGHTLEFT: i32 = 2;
    pub const CLOCK: i32 = 3;
    pub const LOW_INPUT: i32 = 4;
    pub const ANALOG_IN: i32 = 5;
    pub const NOLOGICCONNECT: i32 = 6;
    pub const POSTPONE_OUTPUT: i32 = 8;
    pub const OPEN_COLLECTOR: i32 = 9;
    pub const HIZ: i32 = 10;
    pub const HIGH_CURRENT: i32 = 11;
    pub const PULSE: i32 = 12;
    pub const SCHMITT: i32 = 13;
    pub const LOW_OUTPUT: i32 = 17;
    pub const OPEN_COLLECTOR_PULL_UP: i32 = 22;
    pub const OPEN_EMITTER: i32 = 23;
    pub const OPEN_EMITTER_PULL_UP: i32 = 24;
    pub const DIGITAL_IN: i32 = 25;
    pub const SHIFT_LEFT: i32 = 30;
    pub const OPEN_OUTPUT: i32 = 32;
    pub const LEFTRIGHT: i32 = 33;
    pub const BIDI: i32 = 34;

    /// `ASCH_PIN_SYMBOL::FromInt`.
    pub fn from_int(value: i32) -> i32 {
        match value {
            0 | 1 | 2 | 3 | 4 | 5 | 6 | 8 | 9 | 10 | 11 | 12 | 13 | 17 | 22 | 23 | 24 | 25 | 30 | 32 | 33 | 34 => value,
            _ => UNKNOWN,
        }
    }
}

/// `ASCH_PIN_ELECTRICAL`.
pub mod pin_electrical {
    pub const UNKNOWN: i32 = -1;
    pub const PIN_INPUT: i32 = 0;
    pub const BIDI: i32 = 1;
    pub const OUTPUT: i32 = 2;
    pub const OPEN_COLLECTOR: i32 = 3;
    pub const PASSIVE: i32 = 4;
    pub const TRISTATE: i32 = 5;
    pub const OPEN_EMITTER: i32 = 6;
    pub const POWER: i32 = 7;
}

/// `ASCH_LABEL_JUSTIFICATION`.
pub mod justification {
    pub const UNKNOWN: i32 = -1;
    pub const BOTTOM_LEFT: i32 = 0;
    pub const BOTTOM_CENTER: i32 = 1;
    pub const BOTTOM_RIGHT: i32 = 2;
    pub const CENTER_LEFT: i32 = 3;
    pub const CENTER_CENTER: i32 = 4;
    pub const CENTER_RIGHT: i32 = 5;
    pub const TOP_LEFT: i32 = 6;
    pub const TOP_CENTER: i32 = 7;
    pub const TOP_RIGHT: i32 = 8;
}

/// `ASCH_TEXT_FRAME_ALIGNMENT`.
pub mod frame_alignment {
    pub const LEFT: i32 = 1;
    pub const CENTER: i32 = 2;
    pub const RIGHT: i32 = 3;
}

/// `ASCH_PORT_ALIGNMENT`.
pub mod port_alignment {
    pub const CENTER: i32 = 0;
    pub const RIGHT: i32 = 1;
    pub const LEFT: i32 = 2;
}

/// `ASCH_POLYLINE_LINESTYLE`.
pub mod line_style {
    pub const SOLID: i32 = 0;
    pub const DASHED: i32 = 1;
    pub const DOTTED: i32 = 2;
    pub const DASH_DOTTED: i32 = 3;
}

/// `ASCH_SHEET_ENTRY_SIDE`.
pub mod entry_side {
    pub const LEFT: i32 = 0;
    pub const RIGHT: i32 = 1;
    pub const TOP: i32 = 2;
    pub const BOTTOM: i32 = 3;
}

/// `ASCH_PORT_IOTYPE`.
pub mod port_iotype {
    pub const UNSPECIFIED: i32 = 0;
    pub const OUTPUT: i32 = 1;
    pub const IO_INPUT: i32 = 2;
    pub const BIDI: i32 = 3;
}

/// `ASCH_PORT_STYLE`.
pub mod port_style {
    pub const NONE_HORIZONTAL: i32 = 0;
    pub const LEFT: i32 = 1;
    pub const RIGHT: i32 = 2;
    pub const LEFT_RIGHT: i32 = 3;
    pub const NONE_VERTICAL: i32 = 4;
    pub const TOP: i32 = 5;
    pub const BOTTOM: i32 = 6;
    pub const TOP_BOTTOM: i32 = 7;
}

/// `ASCH_POWER_PORT_STYLE`.
pub mod power_port_style {
    pub const UNKNOWN: i32 = -1;
    pub const CIRCLE: i32 = 0;
    pub const ARROW: i32 = 1;
    pub const BAR: i32 = 2;
    pub const WAVE: i32 = 3;
    pub const POWER_GROUND: i32 = 4;
    pub const SIGNAL_GROUND: i32 = 5;
    pub const EARTH: i32 = 6;
    pub const GOST_ARROW: i32 = 7;
    pub const GOST_POWER_GROUND: i32 = 8;
    pub const GOST_EARTH: i32 = 9;
    pub const GOST_BAR: i32 = 10;
}

/// `ASCH_SHEET_SIZE`.
pub mod sheet_size {
    pub const UNKNOWN: i32 = -1;
    pub const A4: i32 = 0;
    pub const A3: i32 = 1;
    pub const A2: i32 = 2;
    pub const A1: i32 = 3;
    pub const A0: i32 = 4;
    pub const A: i32 = 5;
    pub const B: i32 = 6;
    pub const C: i32 = 7;
    pub const D: i32 = 8;
    pub const E: i32 = 9;
    pub const LETTER: i32 = 10;
    pub const LEGAL: i32 = 11;
    pub const TABLOID: i32 = 12;
    pub const ORCAD_A: i32 = 13;
    pub const ORCAD_B: i32 = 14;
    pub const ORCAD_C: i32 = 15;
    pub const ORCAD_D: i32 = 16;
    pub const ORCAD_E: i32 = 17;
}

/// `ASCH_SHEET_WORKSPACEORIENTATION`.
pub mod workspace_orientation {
    pub const LANDSCAPE: i32 = 0;
    pub const PORTRAIT: i32 = 1;
}

/// `ReadRecord`.
pub fn read_record(props: &Props) -> i32 {
    read_int(props, "RECORD", -1)
}

/// `Altium2KiCadUnit`: `10 * MilsToIU( val )` is an `int` product, so it wraps as it does in C++.
pub fn altium_to_kicad_unit(val: i32, frac: i32) -> i32 {
    let int_limit = (i32::MAX - 10) as f64 / 2.54;
    let dbase = f64::from(10_i32.wrapping_mul(mils_to_iu(f64::from(val))));
    let dfrac = f64::from(mils_to_iu(f64::from(frac))) / 10000.0;
    ki_round(((dbase + dfrac) / 10.0).clamp(-int_limit, int_limit)).wrapping_mul(10)
}

/// `ReadKiCadUnitFrac`.
pub fn read_kicad_unit_frac(props: &Props, key: &str) -> i32 {
    let value = read_int(props, key, 0);
    let frac = read_int(props, &format!("{key}_FRAC"), 0);
    altium_to_kicad_unit(value, frac)
}

/// `ReadKiCadUnitFrac1`.
pub fn read_kicad_unit_frac1(props: &Props, key: &str) -> i32 {
    let value = read_int(props, key, 0);
    let frac = read_int(props, &format!("{key}_FRAC1"), 0);
    altium_to_kicad_unit(value.wrapping_mul(10), frac)
}

/// The `LOCATION.X` and `LOCATION.Y` pair with the y axis turned, which most records read.
fn read_location(props: &Props) -> V2 {
    V2::new(read_kicad_unit_frac(props, "LOCATION.X"), read_kicad_unit_frac(props, "LOCATION.Y").wrapping_neg())
}

fn read_corner(props: &Props) -> V2 {
    V2::new(read_kicad_unit_frac(props, "CORNER.X"), read_kicad_unit_frac(props, "CORNER.Y").wrapping_neg())
}

/// `ReadEnum`: a value outside `lower..=upper` gives the default.
pub fn read_enum(props: &Props, key: &str, lower: i32, upper: i32, default: i32) -> i32 {
    let value = read_int(props, key, default);
    if value < lower || value > upper { default } else { value }
}

fn read_points(props: &Props) -> Vec<V2> {
    let count = read_int(props, "LOCATIONCOUNT", 0);
    (1..=count)
        .map(|i| V2::new(read_kicad_unit_frac(props, &format!("X{i}")), read_kicad_unit_frac(props, &format!("Y{i}")).wrapping_neg()))
        .collect()
}

#[derive(Debug, Clone, Default)]
pub struct AschStorageFile {
    pub filename: String,
    pub data: Vec<u8>,
}

impl AschStorageFile {
    /// `ASCH_STORAGE_FILE( aProps )`: the data is a hex string.
    pub fn from_props(props: &Props) -> Result<AschStorageFile, AltiumError> {
        let filename = read_string(props, "NAME", "");
        let data_size = read_int(props, "DATA_LEN", 0) as usize;
        let hex_data: Vec<char> = read_string(props, "DATA", "").chars().collect();
        if hex_data.len() != data_size.wrapping_mul(2) {
            return Err(AltiumError(format!(
                "Invalid binary file hex data size. Chars expected: {}, hex string length: {}",
                (data_size.wrapping_mul(2)) as i32,
                hex_data.len() as i32
            )));
        }
        let mut data = vec![0_u8; data_size];
        let mut b = 0_u8;
        for (out, pair) in hex_data.chunks(2).enumerate() {
            let digits: String = pair.iter().map(|&c| c as u32 as u8 as char).take_while(char::is_ascii_hexdigit).collect();
            if !digits.is_empty() {
                b = u8::from_str_radix(&digits, 16).unwrap_or(b);
            }
            if let Some(slot) = data.get_mut(out) {
                *slot = b;
            }
        }
        Ok(AschStorageFile { filename, data })
    }

    /// `ASCH_STORAGE_FILE( aReader )`.
    pub fn from_reader(reader: &mut AltiumBinaryParser) -> Result<AschStorageFile, AltiumError> {
        reader.skip(5);
        let filename = reader.read_wx_string();
        let data_size = reader.read_u32() as usize;
        let data = reader.read_vector(data_size);
        if reader.has_parsing_error() {
            return Err(AltiumError("Storage stream was not parsed correctly".into()));
        }
        Ok(AschStorageFile { filename, data })
    }
}

#[derive(Debug, Clone, Default)]
pub struct AschAdditionalFile {
    pub file_name: String,
    pub data: Vec<u8>,
}

impl AschAdditionalFile {
    pub fn from_reader(reader: &mut AltiumBinaryParser) -> Result<AschAdditionalFile, AltiumError> {
        reader.skip(5);
        let file_name = reader.read_wx_string();
        let data_size = reader.read_u32() as usize;
        let data = reader.read_vector(data_size);
        if reader.has_parsing_error() {
            return Err(AltiumError("Additional stream was not parsed correctly".into()));
        }
        Ok(AschAdditionalFile { file_name, data })
    }
}

#[derive(Debug, Clone, Default)]
pub struct AschOwner {
    pub ownerindex: i32,
    pub ownerpartid: i32,
    pub ownerpartdisplaymode: i32,
    pub indexinsheet: i32,
    pub is_not_accesible: bool,
}

impl AschOwner {
    pub fn new(props: &Props) -> AschOwner {
        AschOwner {
            ownerindex: read_int(props, "OWNERINDEX", ALTIUM_COMPONENT_NONE),
            ownerpartid: read_int(props, "OWNERPARTID", ALTIUM_COMPONENT_NONE),
            ownerpartdisplaymode: read_int(props, "OWNERPARTDISPLAYMODE", 0),
            indexinsheet: read_int(props, "INDEXINSHEET", 0),
            is_not_accesible: read_bool(props, "ISNOTACCESIBLE", false),
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct AschFill {
    pub area_color: i32,
    pub is_solid: bool,
    pub is_transparent: bool,
}

impl AschFill {
    pub fn new(props: &Props) -> AschFill {
        AschFill {
            area_color: read_int(props, "AREACOLOR", 0),
            is_solid: read_bool(props, "ISSOLID", false),
            is_transparent: read_bool(props, "TRANSPARENT", false),
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct AschBorder {
    pub line_width: i32,
    pub color: i32,
}

impl AschBorder {
    /// Altium line width 0 means hairline, which KiCad draws as 1 mil.
    pub fn new(props: &Props) -> AschBorder {
        let mut line_width = read_kicad_unit_frac(props, "LINEWIDTH");
        if line_width == 0 {
            line_width = mils_to_iu(1.0);
        }
        AschBorder { line_width, color: read_int(props, "COLOR", 0) }
    }
}

#[derive(Debug, Clone, Default)]
pub struct AschSymbol {
    pub currentpartid: i32,
    pub index_in_sheet: i32,
    pub uniqueid: String,
    pub libreference: String,
    pub sourcelibraryname: String,
    pub componentdescription: String,
    pub orientation: i32,
    pub is_mirrored: bool,
    pub location: V2,
    pub partcount: i32,
    pub displaymodecount: i32,
    pub displaymode: i32,
}

impl AschSymbol {
    pub fn new(props: &Props) -> AschSymbol {
        let displaymode = to_c_long(&read_string(props, "DISPLAYMODE", "")).unwrap_or(0);
        AschSymbol {
            uniqueid: read_string(props, "UNIQUEID", ""),
            currentpartid: read_int(props, "CURRENTPARTID", ALTIUM_COMPONENT_NONE),
            libreference: read_string(props, "LIBREFERENCE", ""),
            sourcelibraryname: read_string(props, "SOURCELIBRARYNAME", ""),
            componentdescription: read_string(props, "COMPONENTDESCRIPTION", ""),
            orientation: read_int(props, "ORIENTATION", 0),
            is_mirrored: read_bool(props, "ISMIRRORED", false),
            location: read_location(props),
            partcount: read_int(props, "PARTCOUNT", 0),
            displaymodecount: read_int(props, "DISPLAYMODECOUNT", 0),
            index_in_sheet: read_int(props, "INDEXINSHEET", -1),
            displaymode,
        }
    }
}

/// `wxString::ToCLong( &v )` with base 10: the whole text, after leading white space, is one number that fits a
/// Windows `long`.
fn to_c_long(text: &str) -> Option<i32> {
    let trimmed = text.trim_start_matches([' ', '\t', '\n', '\r', '\u{b}', '\u{c}']);
    let digits = trimmed.strip_prefix(['+', '-']).unwrap_or(trimmed);
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    trimmed.parse::<i32>().ok()
}

#[derive(Debug, Clone, Default)]
pub struct AschTemplate {
    pub owner: AschOwner,
    pub filename: String,
}

impl AschTemplate {
    pub fn new(props: &Props) -> AschTemplate {
        AschTemplate { owner: AschOwner::new(props), filename: read_string(props, "FILENAME", "") }
    }
}

#[derive(Debug, Clone, Default)]
pub struct AschPin {
    pub owner: AschOwner,
    pub name: String,
    pub text: String,
    pub designator: String,
    pub symbol_outer: i32,
    pub symbol_inner: i32,
    pub symbol_outer_edge: i32,
    pub symbol_inner_edge: i32,
    pub electrical: i32,
    pub orientation: i32,
    pub location: V2,
    pub pinlength: i32,
    pub kicad_location: V2,
    pub show_pin_name: bool,
    pub show_designator: bool,
    pub hidden: bool,
    pub locked: bool,
}

impl AschPin {
    pub fn new(props: &Props) -> AschPin {
        let pinconglomerate = read_int(props, "PINCONGLOMERATE", 0);
        let orientation = pinconglomerate & 0x03;
        let x = read_int(props, "LOCATION.X", 0);
        let xfrac = read_int(props, "LOCATION.X_FRAC", 0);
        let y = read_int(props, "LOCATION.Y", 0);
        let yfrac = read_int(props, "LOCATION.Y_FRAC", 0);
        let p = read_int(props, "PINLENGTH", 0);
        let pfrac = read_int(props, "PINLENGTH_FRAC", 0);
        let (mut kicad_x, mut kicad_xfrac, mut kicad_y, mut kicad_yfrac) = (x, xfrac, y, yfrac);
        match orientation {
            orientation::RIGHTWARDS => {
                kicad_x = kicad_x.wrapping_add(p);
                kicad_xfrac = kicad_xfrac.wrapping_add(pfrac);
            }
            orientation::UPWARDS => {
                kicad_y = kicad_y.wrapping_add(p);
                kicad_yfrac = kicad_yfrac.wrapping_add(pfrac);
            }
            orientation::LEFTWARDS => {
                kicad_x = kicad_x.wrapping_sub(p);
                kicad_xfrac = kicad_xfrac.wrapping_sub(pfrac);
            }
            _ => {
                kicad_y = kicad_y.wrapping_sub(p);
                kicad_yfrac = kicad_yfrac.wrapping_sub(pfrac);
            }
        }
        AschPin {
            owner: AschOwner {
                ownerpartdisplaymode: read_int(props, "OWNERPARTDISPLAYMODE", 0),
                ..AschOwner::new(props)
            },
            name: read_string(props, "NAME", ""),
            text: read_string(props, "TEXT", ""),
            designator: read_string(props, "DESIGNATOR", ""),
            symbol_outer: pin_symbol::from_int(read_int(props, "SYMBOL_OUTER", 0)),
            symbol_inner: pin_symbol::from_int(read_int(props, "SYMBOL_INNER", 0)),
            symbol_outer_edge: pin_symbol::from_int(read_int(props, "SYMBOL_OUTEREDGE", 0)),
            symbol_inner_edge: pin_symbol::from_int(read_int(props, "SYMBOL_INNEREDGE", 0)),
            electrical: read_enum(props, "ELECTRICAL", 0, 7, pin_electrical::PIN_INPUT),
            orientation,
            hidden: pinconglomerate & 0x04 != 0,
            show_pin_name: pinconglomerate & 0x08 != 0,
            show_designator: pinconglomerate & 0x10 != 0,
            locked: pinconglomerate & 0x40 != 0,
            location: V2::new(altium_to_kicad_unit(x, xfrac), altium_to_kicad_unit(y, yfrac).wrapping_neg()),
            pinlength: altium_to_kicad_unit(p, pfrac),
            kicad_location: V2::new(
                altium_to_kicad_unit(kicad_x, kicad_xfrac),
                altium_to_kicad_unit(kicad_y, kicad_yfrac).wrapping_neg(),
            ),
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct AschLabel {
    pub owner: AschOwner,
    pub location: V2,
    pub text: String,
    pub text_color: i32,
    pub font_id: i32,
    pub is_mirrored: bool,
    pub justification: i32,
    pub orientation: i32,
}

impl AschLabel {
    pub fn new(props: &Props) -> AschLabel {
        AschLabel {
            owner: AschOwner::new(props),
            location: read_location(props),
            text: read_string(props, "TEXT", ""),
            text_color: 0,
            font_id: read_int(props, "FONTID", 0),
            is_mirrored: read_bool(props, "ISMIRRORED", false),
            justification: read_enum(props, "JUSTIFICATION", 0, 8, justification::BOTTOM_LEFT),
            orientation: read_enum(props, "ORIENTATION", 0, 3, orientation::RIGHTWARDS),
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct AschHyperlink {
    pub label: AschLabel,
    pub url: String,
}

impl AschHyperlink {
    pub fn new(props: &Props) -> AschHyperlink {
        AschHyperlink { label: AschLabel::new(props), url: read_string(props, "URL", "") }
    }
}

#[derive(Debug, Clone, Default)]
pub struct AschTextFrame {
    pub owner: AschOwner,
    pub location: V2,
    pub size: V2,
    pub bottom_left: V2,
    pub top_right: V2,
    pub text: String,
    pub is_word_wrapped: bool,
    pub show_border: bool,
    pub font_id: i32,
    pub text_margin: i32,
    pub area_color: i32,
    pub text_color: i32,
    pub border_color: i32,
    pub border_width: i32,
    pub is_solid: bool,
    pub alignment: i32,
}

impl AschTextFrame {
    pub fn new(props: &Props) -> AschTextFrame {
        let location = read_location(props);
        AschTextFrame {
            owner: AschOwner::new(props),
            bottom_left: read_location(props),
            top_right: read_corner(props),
            location,
            size: V2::new(
                read_kicad_unit_frac(props, "CORNER.X").wrapping_sub(location.x),
                read_kicad_unit_frac(props, "CORNER.Y").wrapping_neg().wrapping_sub(location.y),
            ),
            text: read_string(props, "TEXT", "").replace("~1", "\n"),
            font_id: read_int(props, "FONTID", 0),
            is_word_wrapped: read_bool(props, "WORDWRAP", false),
            show_border: read_bool(props, "SHOWBORDER", false),
            text_margin: read_kicad_unit_frac(props, "TEXTMARGIN"),
            area_color: read_int(props, "AREACOLOR", 0),
            border_color: read_int(props, "COLOR", 0),
            text_color: read_int(props, "TEXTCOLOR", 0),
            border_width: read_kicad_unit_frac(props, "LINEWIDTH"),
            is_solid: read_bool(props, "ISSOLID", false),
            alignment: read_enum(props, "ALIGNMENT", 1, 3, frame_alignment::LEFT),
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct AschNote {
    pub frame: AschTextFrame,
    pub author: String,
}

impl AschNote {
    pub fn new(props: &Props) -> AschNote {
        AschNote { frame: AschTextFrame::new(props), author: read_string(props, "AUTHOR", "") }
    }
}

#[derive(Debug, Clone, Default)]
pub struct AschBezier {
    pub owner: AschOwner,
    pub border: AschBorder,
    pub points: Vec<V2>,
}

impl AschBezier {
    pub fn new(props: &Props) -> AschBezier {
        AschBezier { owner: AschOwner::new(props), border: AschBorder::new(props), points: read_points(props) }
    }
}

#[derive(Debug, Clone, Default)]
pub struct AschPolyline {
    pub owner: AschOwner,
    pub border: AschBorder,
    pub points: Vec<V2>,
    pub line_style: i32,
}

impl AschPolyline {
    pub fn new(props: &Props) -> AschPolyline {
        let line_style_ext = read_enum(props, "LINESTYLEEXT", 0, 3, line_style::SOLID);
        AschPolyline {
            owner: AschOwner::new(props),
            border: AschBorder::new(props),
            points: read_points(props),
            line_style: read_enum(props, "LINESTYLE", 0, 3, line_style_ext),
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct AschPolygon {
    pub owner: AschOwner,
    pub fill: AschFill,
    pub border: AschBorder,
    pub points: Vec<V2>,
}

impl AschPolygon {
    pub fn new(props: &Props) -> AschPolygon {
        AschPolygon { owner: AschOwner::new(props), fill: AschFill::new(props), border: AschBorder::new(props), points: read_points(props) }
    }
}

#[derive(Debug, Clone, Default)]
pub struct AschRoundRectangle {
    pub owner: AschOwner,
    pub fill: AschFill,
    pub border: AschBorder,
    pub bottom_left: V2,
    pub top_right: V2,
    pub corner_radius: V2,
}

impl AschRoundRectangle {
    pub fn new(props: &Props) -> AschRoundRectangle {
        AschRoundRectangle {
            owner: AschOwner::new(props),
            fill: AschFill::new(props),
            border: AschBorder::new(props),
            bottom_left: read_location(props),
            top_right: read_corner(props),
            corner_radius: V2::new(
                read_kicad_unit_frac(props, "CORNERXRADIUS"),
                read_kicad_unit_frac(props, "CORNERYRADIUS").wrapping_neg(),
            ),
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct AschArc {
    pub owner: AschOwner,
    pub border: AschBorder,
    pub fill: AschFill,
    pub is_elliptical: bool,
    pub center: V2,
    pub radius: i32,
    pub secondary_radius: i32,
    pub start_angle: f64,
    pub end_angle: f64,
}

impl AschArc {
    pub fn new(props: &Props) -> AschArc {
        let is_elliptical = read_record(props) == record::ELLIPTICAL_ARC;
        let radius = read_kicad_unit_frac(props, "RADIUS");
        AschArc {
            owner: AschOwner::new(props),
            border: AschBorder::new(props),
            fill: AschFill::new(props),
            is_elliptical,
            center: read_location(props),
            radius,
            secondary_radius: if is_elliptical { read_kicad_unit_frac(props, "SECONDARYRADIUS") } else { radius },
            start_angle: read_double(props, "STARTANGLE", 0.0),
            end_angle: read_double(props, "ENDANGLE", 0.0),
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct AschEllipse {
    pub owner: AschOwner,
    pub fill: AschFill,
    pub border: AschBorder,
    pub center: V2,
    pub radius: i32,
    pub secondary_radius: f64,
}

impl AschEllipse {
    pub fn new(props: &Props) -> AschEllipse {
        AschEllipse {
            owner: AschOwner::new(props),
            fill: AschFill::new(props),
            border: AschBorder::new(props),
            center: read_location(props),
            radius: read_kicad_unit_frac(props, "RADIUS"),
            secondary_radius: f64::from(read_kicad_unit_frac(props, "SECONDARYRADIUS")),
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct AschLine {
    pub owner: AschOwner,
    pub border: AschBorder,
    pub point1: V2,
    pub point2: V2,
    pub line_style: i32,
}

impl AschLine {
    pub fn new(props: &Props) -> AschLine {
        let line_style_ext = read_enum(props, "LINESTYLEEXT", 0, 3, line_style::SOLID);
        AschLine {
            owner: AschOwner::new(props),
            border: AschBorder::new(props),
            point1: read_location(props),
            point2: read_corner(props),
            line_style: read_enum(props, "LINESTYLE", 0, 3, line_style_ext),
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct AschSignalHarness {
    pub owner: AschOwner,
    pub point1: V2,
    pub point2: V2,
    pub points: Vec<V2>,
    pub color: i32,
    pub line_width: i32,
}

impl AschSignalHarness {
    pub fn new(props: &Props) -> AschSignalHarness {
        AschSignalHarness {
            owner: AschOwner::new(props),
            point1: V2::default(),
            point2: V2::default(),
            points: read_points(props),
            color: read_int(props, "COLOR", 0),
            line_width: read_kicad_unit_frac(props, "LINEWIDTH"),
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct AschHarnessConnector {
    pub owner: AschOwner,
    pub location: V2,
    pub size: V2,
    pub area_color: i32,
    pub color: i32,
    pub line_width: i32,
    pub primary_connection_position: i32,
    pub harness_connector_side: i32,
}

impl AschHarnessConnector {
    pub fn new(props: &Props) -> AschHarnessConnector {
        AschHarnessConnector {
            owner: AschOwner { indexinsheet: 0, ..AschOwner::new(props) },
            location: read_location(props),
            size: V2::new(read_kicad_unit_frac(props, "XSIZE"), read_kicad_unit_frac(props, "YSIZE")),
            color: read_int(props, "COLOR", 0),
            area_color: read_int(props, "AREACOLOR", 0),
            line_width: 0,
            primary_connection_position: read_int(props, "PRIMARYCONNECTIONPOSITION", 0),
            harness_connector_side: read_enum(props, "SIDE", 0, 3, entry_side::RIGHT),
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct AschHarnessEntry {
    pub owner: AschOwner,
    pub area_color: i32,
    pub color: i32,
    pub distance_from_top: i32,
    pub text_color: i32,
    pub text_font_id: i32,
    pub text_style: i32,
    pub owner_index_additional_list: bool,
    pub name: String,
    pub side: i32,
}

impl AschHarnessEntry {
    pub fn new(props: &Props) -> AschHarnessEntry {
        AschHarnessEntry {
            owner: AschOwner::new(props),
            distance_from_top: read_kicad_unit_frac1(props, "DISTANCEFROMTOP"),
            side: read_enum(props, "SIDE", 0, 3, entry_side::LEFT),
            name: read_string(props, "NAME", ""),
            owner_index_additional_list: read_bool(props, "OWNERINDEXADDITIONALLIST", true),
            color: read_int(props, "COLOR", 0),
            area_color: read_int(props, "AREACOLOR", 0),
            text_color: read_int(props, "TEXTCOLOR", 0),
            text_font_id: read_int(props, "TEXTFONTID", 0),
            text_style: 0,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct AschHarnessType {
    pub owner: AschOwner,
    pub color: i32,
    pub font_id: i32,
    pub is_hidden: bool,
    pub owner_index_additional_list: bool,
    pub location: V2,
    pub text: String,
}

impl AschHarnessType {
    pub fn new(props: &Props) -> AschHarnessType {
        AschHarnessType {
            owner: AschOwner::new(props),
            text: read_string(props, "TEXT", ""),
            location: read_location(props),
            is_hidden: read_bool(props, "ISHIDDEN", false),
            owner_index_additional_list: read_bool(props, "OWNERINDEXADDITIONALLIST", true),
            color: read_int(props, "COLOR", 0),
            font_id: read_int(props, "TEXTFONTID", 0),
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct AschRectangle {
    pub owner: AschOwner,
    pub fill: AschFill,
    pub border: AschBorder,
    pub bottom_left: V2,
    pub top_right: V2,
}

impl AschRectangle {
    pub fn new(props: &Props) -> AschRectangle {
        AschRectangle {
            owner: AschOwner::new(props),
            fill: AschFill::new(props),
            border: AschBorder::new(props),
            bottom_left: read_location(props),
            top_right: read_corner(props),
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct AschSheetSymbol {
    pub owner: AschOwner,
    pub location: V2,
    pub size: V2,
    pub is_solid: bool,
    pub color: i32,
    pub areacolor: i32,
}

impl AschSheetSymbol {
    pub fn new(props: &Props) -> AschSheetSymbol {
        AschSheetSymbol {
            owner: AschOwner::new(props),
            location: read_location(props),
            size: V2::new(read_kicad_unit_frac(props, "XSIZE"), read_kicad_unit_frac(props, "YSIZE")),
            is_solid: read_bool(props, "ISSOLID", false),
            color: read_int(props, "COLOR", 0),
            areacolor: read_int(props, "AREACOLOR", 0),
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct AschSheetEntry {
    pub owner: AschOwner,
    pub distance_from_top: i32,
    pub side: i32,
    pub iotype: i32,
    pub style: i32,
    pub name: String,
    pub harness_type: String,
}

impl AschSheetEntry {
    pub fn new(props: &Props) -> AschSheetEntry {
        AschSheetEntry {
            owner: AschOwner::new(props),
            distance_from_top: read_kicad_unit_frac1(props, "DISTANCEFROMTOP"),
            side: read_enum(props, "SIDE", 0, 3, entry_side::LEFT),
            name: read_string(props, "NAME", ""),
            harness_type: read_string(props, "HARNESSTYPE", ""),
            iotype: read_enum(props, "IOTYPE", 0, 3, port_iotype::UNSPECIFIED),
            style: read_enum(props, "STYLE", 0, 7, port_style::NONE_HORIZONTAL),
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct AschPowerPort {
    pub owner: AschOwner,
    pub text: String,
    pub show_net_name: bool,
    pub location: V2,
    pub orientation: i32,
    pub style: i32,
}

impl AschPowerPort {
    pub fn new(props: &Props) -> AschPowerPort {
        AschPowerPort {
            owner: AschOwner::new(props),
            location: read_location(props),
            orientation: read_enum(props, "ORIENTATION", 0, 3, orientation::RIGHTWARDS),
            text: read_string(props, "TEXT", ""),
            show_net_name: read_bool(props, "SHOWNETNAME", true),
            style: read_enum(props, "STYLE", 0, 10, power_port_style::CIRCLE),
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct AschPort {
    pub owner: AschOwner,
    pub name: String,
    pub harness_type: String,
    pub location: V2,
    pub width: i32,
    pub height: i32,
    pub area_color: i32,
    pub color: i32,
    pub text_color: i32,
    pub font_id: i32,
    pub align: i32,
    pub io_type: i32,
    pub style: i32,
}

impl AschPort {
    pub fn new(props: &Props) -> AschPort {
        AschPort {
            owner: AschOwner::new(props),
            location: read_location(props),
            name: read_string(props, "NAME", ""),
            harness_type: read_string(props, "HARNESSTYPE", ""),
            width: read_kicad_unit_frac(props, "WIDTH"),
            height: read_kicad_unit_frac(props, "HEIGHT"),
            io_type: read_enum(props, "IOTYPE", 0, 3, port_iotype::UNSPECIFIED),
            style: read_enum(props, "STYLE", 0, 7, port_style::NONE_HORIZONTAL),
            area_color: read_int(props, "AREACOLOR", 0),
            color: read_int(props, "COLOR", 0),
            font_id: read_int(props, "TEXTFONTID", 0),
            text_color: read_int(props, "TEXTCOLOR", 0),
            align: read_enum(props, "ALIGNMENT", 0, 2, port_alignment::CENTER),
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct AschNoErc {
    pub location: V2,
    pub is_active: bool,
    pub suppress_all: bool,
}

impl AschNoErc {
    pub fn new(props: &Props) -> AschNoErc {
        AschNoErc {
            location: read_location(props),
            is_active: read_bool(props, "ISACTIVE", true),
            suppress_all: read_bool(props, "SUPPRESSALL", true),
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct AschNetLabel {
    pub owner: AschOwner,
    pub text: String,
    pub location: V2,
    pub justification: i32,
    pub orientation: i32,
}

impl AschNetLabel {
    pub fn new(props: &Props) -> AschNetLabel {
        AschNetLabel {
            owner: AschOwner::new(props),
            text: read_string(props, "TEXT", ""),
            location: read_location(props),
            justification: read_enum(props, "JUSTIFICATION", 0, 8, justification::BOTTOM_LEFT),
            orientation: read_enum(props, "ORIENTATION", 0, 3, orientation::RIGHTWARDS),
        }
    }
}

/// `ASCH_BUS` and `ASCH_WIRE` hold the same fields.
#[derive(Debug, Clone, Default)]
pub struct AschBus {
    pub owner: AschOwner,
    pub line_width: i32,
    pub points: Vec<V2>,
}

impl AschBus {
    pub fn new(props: &Props) -> AschBus {
        AschBus { owner: AschOwner::new(props), points: read_points(props), line_width: read_kicad_unit_frac(props, "LINEWIDTH") }
    }
}

pub type AschWire = AschBus;

#[derive(Debug, Clone, Default)]
pub struct AschJunction {
    pub owner: AschOwner,
    pub location: V2,
}

impl AschJunction {
    pub fn new(props: &Props) -> AschJunction {
        AschJunction { owner: AschOwner::new(props), location: read_location(props) }
    }
}

#[derive(Debug, Clone, Default)]
pub struct AschImage {
    pub owner: AschOwner,
    pub border: AschBorder,
    pub filename: String,
    pub location: V2,
    pub corner: V2,
    pub embedimage: bool,
    pub keepaspect: bool,
}

impl AschImage {
    pub fn new(props: &Props) -> AschImage {
        AschImage {
            owner: AschOwner::new(props),
            border: AschBorder::new(props),
            filename: read_string(props, "FILENAME", ""),
            location: read_location(props),
            corner: read_corner(props),
            embedimage: read_bool(props, "EMBEDIMAGE", false),
            keepaspect: read_bool(props, "KEEPASPECT", false),
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct AschSheetFont {
    pub owner: AschOwner,
    pub font_name: String,
    pub size: i32,
    pub rotation: i32,
    pub area_color: i32,
    pub italic: bool,
    pub bold: bool,
    pub underline: bool,
}

impl AschSheetFont {
    pub fn new(props: &Props, id: i32) -> AschSheetFont {
        AschSheetFont {
            owner: AschOwner::new(props),
            font_name: read_string(props, &format!("FONTNAME{id}"), ""),
            size: read_kicad_unit_frac(props, &format!("SIZE{id}")),
            rotation: read_int(props, &format!("ROTATION{id}"), 0),
            italic: read_bool(props, &format!("ITALIC{id}"), false),
            bold: read_bool(props, &format!("BOLD{id}"), false),
            underline: read_bool(props, &format!("UNDERLINE{id}"), false),
            area_color: read_int(props, &format!("AREACOLOR{id}"), 0),
        }
    }
}

/// `ASchSheetGetSize`, in tenths of an inch.
pub fn asch_sheet_get_size(size: i32) -> V2 {
    match size {
        sheet_size::A3 => V2::new(1550, 1110),
        sheet_size::A2 => V2::new(2230, 1570),
        sheet_size::A1 => V2::new(3150, 2230),
        sheet_size::A0 => V2::new(4460, 3150),
        sheet_size::A => V2::new(950, 750),
        sheet_size::B => V2::new(1500, 950),
        sheet_size::C => V2::new(2000, 1500),
        sheet_size::D => V2::new(3200, 2000),
        sheet_size::E => V2::new(4200, 3200),
        sheet_size::LETTER => V2::new(1100, 850),
        sheet_size::LEGAL => V2::new(1400, 850),
        sheet_size::TABLOID => V2::new(1700, 1100),
        sheet_size::ORCAD_A => V2::new(990, 790),
        sheet_size::ORCAD_B => V2::new(1540, 990),
        sheet_size::ORCAD_C => V2::new(2060, 1560),
        sheet_size::ORCAD_D => V2::new(3260, 2060),
        sheet_size::ORCAD_E => V2::new(4280, 3280),
        _ => V2::new(1150, 760),
    }
}

#[derive(Debug, Clone, Default)]
pub struct AschSheet {
    pub owner: AschOwner,
    pub fonts: Vec<AschSheetFont>,
    pub use_custom_sheet: bool,
    pub custom_size: V2,
    pub sheet_size: i32,
    pub sheet_orientation: i32,
}

impl AschSheet {
    pub fn new(props: &Props) -> AschSheet {
        let font_count = read_int(props, "FONTIDCOUNT", 0);
        AschSheet {
            owner: AschOwner::new(props),
            fonts: (1..=font_count).map(|i| AschSheetFont::new(props, i)).collect(),
            use_custom_sheet: read_bool(props, "USECUSTOMSHEET", false),
            custom_size: V2::new(read_kicad_unit_frac(props, "CUSTOMX"), read_kicad_unit_frac(props, "CUSTOMY")),
            sheet_size: read_enum(props, "SHEETSTYLE", 0, 17, sheet_size::A4),
            sheet_orientation: read_enum(props, "WORKSPACEORIENTATION", 0, 1, workspace_orientation::LANDSCAPE),
        }
    }
}

/// `ASCH_SHEET_NAME` and `ASCH_FILE_NAME` hold the same fields.
#[derive(Debug, Clone, Default)]
pub struct AschSheetName {
    pub owner: AschOwner,
    pub text: String,
    pub orientation: i32,
    pub location: V2,
    pub is_hidden: bool,
}

impl AschSheetName {
    pub fn new(props: &Props) -> AschSheetName {
        AschSheetName {
            owner: AschOwner::new(props),
            text: read_string(props, "TEXT", ""),
            orientation: read_enum(props, "ORIENTATION", 0, 3, orientation::RIGHTWARDS),
            location: read_location(props),
            is_hidden: read_bool(props, "ISHIDDEN", false),
        }
    }
}

pub type AschFileName = AschSheetName;

#[derive(Debug, Clone, Default)]
pub struct AschDesignator {
    pub owner: AschOwner,
    pub name: String,
    pub text: String,
    pub font_id: i32,
    pub orientation: i32,
    pub justification: i32,
    pub location: V2,
}

impl AschDesignator {
    pub fn new(props: &Props) -> AschDesignator {
        AschDesignator {
            owner: AschOwner::new(props),
            name: read_string(props, "NAME", ""),
            text: read_string(props, "TEXT", ""),
            font_id: read_int(props, "FONTID", 0),
            justification: read_enum(props, "JUSTIFICATION", 0, 8, justification::BOTTOM_LEFT),
            orientation: read_enum(props, "ORIENTATION", 0, 3, orientation::RIGHTWARDS),
            location: read_location(props),
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct AschImplementation {
    pub owner: AschOwner,
    pub name: String,
    pub model_type: String,
    pub libname: String,
    pub description: String,
    pub is_current: bool,
}

impl AschImplementation {
    pub fn new(props: &Props) -> AschImplementation {
        AschImplementation {
            owner: AschOwner::new(props),
            name: read_string(props, "MODELNAME", ""),
            model_type: read_string(props, "MODELTYPE", ""),
            libname: read_string(props, "MODELDATAFILE0", ""),
            description: read_string(props, "DESCRIPTION", ""),
            is_current: read_bool(props, "ISCURRENT", false),
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct AschBusEntry {
    pub owner: AschOwner,
    pub location: V2,
    pub corner: V2,
}

impl AschBusEntry {
    pub fn new(props: &Props) -> AschBusEntry {
        AschBusEntry { owner: AschOwner::new(props), location: read_location(props), corner: read_corner(props) }
    }
}

#[derive(Debug, Clone, Default)]
pub struct AschParameter {
    pub owner: AschOwner,
    pub location: V2,
    pub justification: i32,
    pub orientation: i32,
    pub name: String,
    pub text: String,
    pub is_hidden: bool,
    pub is_mirrored: bool,
    pub is_show_name: bool,
    pub font_id: i32,
}

impl AschParameter {
    pub fn new(props: &Props) -> AschParameter {
        AschParameter {
            owner: AschOwner::new(props),
            location: read_location(props),
            justification: read_enum(props, "JUSTIFICATION", 0, 8, justification::BOTTOM_LEFT),
            orientation: read_enum(props, "ORIENTATION", 0, 3, orientation::RIGHTWARDS),
            name: read_string(props, "NAME", ""),
            text: read_string(props, "TEXT", ""),
            is_hidden: read_bool(props, "ISHIDDEN", false),
            is_mirrored: read_bool(props, "ISMIRRORED", false),
            is_show_name: read_bool(props, "SHOWNAME", false),
            font_id: read_int(props, "FONTID", 0),
        }
    }
}
