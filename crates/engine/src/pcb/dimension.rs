// Port of KiCad 10.0.8 pcbnew/pcb_dimension.cpp, with parseDIMENSION from pcbnew/pcb_io/kicad_sexpr/pcb_io_kicad_sexpr_parser.cpp and format( const PCB_DIMENSION_BASE* ) of pcb_io_kicad_sexpr.cpp.

use crate::geom::V2;

use super::item::{PCB_DIM_ALIGNED_T, PCB_DIM_CENTER_T, PCB_DIM_LEADER_T, PCB_DIM_ORTHOGONAL_T, PCB_DIM_RADIAL_T};
use super::layer::DWGS_USER;
use super::lexer::{Result, Tok};
use super::out::{iu, quote, xy, Out};
use super::parser::{FpFrame, Parser};
use super::text::Text;
use super::trigo::{euclidean_norm, rotate_point, rotate_point_about, EdaAngle, ANGLE_180, ANGLE_270, ANGLE_360, ANGLE_90};
use super::units::{ki_round, mils_to_iu, mm_to_iu, IU_PER_MILS, IU_PER_MM};

pub(super) const ARROW_ANGLE_DEGREES: f64 = 27.5;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DimUnits {
    Inch,
    Mils,
    Mm,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArrowDirection {
    Inward,
    Outward,
}

#[derive(Debug, Clone, PartialEq)]
pub enum DimensionKind {
    Aligned { height: i32, extension_height: i32 },
    Orthogonal { height: i32, extension_height: i32, vertical: bool },
    Leader { text_border: i32 },
    Center,
    Radial { leader_length: i32 },
}

/// `PCB_DIMENSION_BASE` and its subclasses. The dimension is its own text: `text` holds the layer, the uuid and
/// the lock, and `update` rewrites its value, and its position and angle unless they are manual.
#[derive(Debug, Clone, PartialEq)]
pub struct Dimension {
    pub kind: DimensionKind,
    pub text: Text,
    pub start: V2,
    pub end: V2,
    pub prefix: String,
    pub suffix: String,
    pub units: DimUnits,
    pub auto_units: bool,
    pub units_format: i32,
    pub precision: i32,
    pub override_text: Option<String>,
    pub suppress_zeroes: bool,
    pub line_thickness: i32,
    pub arrow_length: i32,
    pub arrow_direction: ArrowDirection,
    pub extension_offset: i32,
    pub text_position: i32,
    pub keep_text_aligned: bool,
}

const TEXT_POSITION_OUTSIDE: i32 = 0;
const TEXT_POSITION_INLINE: i32 = 1;
const TEXT_POSITION_MANUAL: i32 = 2;

impl Dimension {
    pub fn new(kind: DimensionKind) -> Dimension {
        let arrow_length = mils_to_iu(50.0);
        let extension_height = (arrow_length as f64 * EdaAngle(ARROW_ANGLE_DEGREES).sin()) as i32;
        let kind = match kind {
            DimensionKind::Aligned { height, .. } => DimensionKind::Aligned { height, extension_height },
            DimensionKind::Orthogonal { height, vertical, .. } => DimensionKind::Orthogonal { height, extension_height, vertical },
            DimensionKind::Radial { .. } => DimensionKind::Radial { leader_length: arrow_length * 3 },
            other => other,
        };
        let mut text = Text::new_on_board();
        text.layer = DWGS_USER;
        let mut dimension = Dimension {
            kind,
            text,
            start: V2::default(),
            end: V2::default(),
            prefix: String::new(),
            suffix: String::new(),
            units: DimUnits::Inch,
            auto_units: false,
            units_format: 1,
            precision: 4,
            override_text: None,
            suppress_zeroes: false,
            line_thickness: mm_to_iu(0.2),
            arrow_length,
            arrow_direction: ArrowDirection::Outward,
            extension_offset: 0,
            text_position: TEXT_POSITION_OUTSIDE,
            keep_text_aligned: true,
        };
        match dimension.kind {
            DimensionKind::Leader { .. } => {
                dimension.units_format = 0;
                dimension.override_text = Some("Leader".into());
                dimension.keep_text_aligned = false;
            }
            DimensionKind::Center => {
                dimension.units_format = 0;
                dimension.override_text = Some(String::new());
            }
            DimensionKind::Radial { .. } => {
                dimension.units_format = 0;
                dimension.prefix = "R ".into();
            }
            _ => {}
        }
        dimension
    }

    pub fn kicad_type(&self) -> i32 {
        match self.kind {
            DimensionKind::Aligned { .. } => PCB_DIM_ALIGNED_T,
            DimensionKind::Orthogonal { .. } => PCB_DIM_ORTHOGONAL_T,
            DimensionKind::Leader { .. } => PCB_DIM_LEADER_T,
            DimensionKind::Center => PCB_DIM_CENTER_T,
            DimensionKind::Radial { .. } => PCB_DIM_RADIAL_T,
        }
    }

    /// `GetUnitsMode`, as the file writes it.
    pub fn units_mode(&self) -> i32 {
        match (self.auto_units, self.units) {
            (true, _) => 3,
            (false, DimUnits::Inch) => 0,
            (false, DimUnits::Mils) => 1,
            (false, DimUnits::Mm) => 2,
        }
    }

    /// `SetUnitsMode`. Automatic units take the board's user units, which are millimetres outside the editor.
    pub fn set_units_mode(&mut self, mode: i32) {
        match mode {
            0 => (self.auto_units, self.units) = (false, DimUnits::Inch),
            1 => (self.auto_units, self.units) = (false, DimUnits::Mils),
            2 => (self.auto_units, self.units) = (false, DimUnits::Mm),
            3 => (self.auto_units, self.units) = (true, DimUnits::Mm),
            _ => {}
        }
    }

    /// `PCB_DIM_ALIGNED::UpdateHeight`, without its `Update()`: the parser calls `update` once, after the last token.
    fn update_height(&mut self, crossbar_start: V2, crossbar_end: V2) {
        let DimensionKind::Aligned { height, .. } = &mut self.kind else {
            return;
        };
        let (hx, hy) = ((crossbar_start.x - self.start.x) as f64, (crossbar_start.y - self.start.y) as f64);
        let (cx, cy) = ((crossbar_end.x - crossbar_start.x) as f64, (crossbar_end.y - crossbar_start.y) as f64);
        let norm = euclidean_norm(hx, hy);
        *height = (if hx * cy - hy * cx > 0.0 { -norm } else { norm }) as i32;
    }

    /// `Update`: `updateGeometry` of the dimension's kind, for the parts that decide the text.
    pub fn update(&mut self) {
        match self.kind {
            DimensionKind::Aligned { height, .. } => {
                let dimension = self.end - self.start;
                let measured = vector_norm(dimension);
                let extension =
                    if height > 0 { V2 { x: -dimension.y, y: dimension.x } } else { V2 { x: dimension.y, y: -dimension.x } };
                let distance = scale(resize(extension, height), height.signum());
                self.update_aligned_text(self.start + distance, self.end + distance, measured);
            }
            DimensionKind::Orthogonal { height, vertical, .. } => {
                let measurement = if vertical { self.end.y - self.start.y } else { self.end.x - self.start.x };
                let extension = if vertical { V2 { x: height, y: 0 } } else { V2 { x: 0, y: height } };
                let crossbar_start = self.start + scale(resize(extension, height), height.signum());
                let crossbar_end = if vertical {
                    V2 { x: crossbar_start.x, y: self.end.y }
                } else {
                    V2 { x: self.end.x, y: crossbar_start.y }
                };
                self.update_aligned_text(crossbar_start, crossbar_end, measurement.abs());
            }
            DimensionKind::Leader { .. } => self.update_base_text(0),
            DimensionKind::Center => {
                self.text.base.pos = self.start;
                self.update_base_text(0);
            }
            DimensionKind::Radial { leader_length } => {
                let measured = vector_norm(self.end - self.start);
                if self.keep_text_aligned {
                    let knee = self.end + resize(self.end - self.start, leader_length);
                    let line = self.text.base.pos - knee;
                    let mut angle = (ANGLE_360 - EdaAngle::from_vector(line.x as f64, line.y as f64)).normalized();
                    if angle > ANGLE_90 && angle <= ANGLE_270 {
                        angle = angle - ANGLE_180;
                    }
                    self.set_text_angle(EdaAngle(ki_round(angle.degrees()) as f64));
                }
                self.update_base_text(measured);
            }
        }
    }

    /// `PCB_DIMENSION_BASE::Rotate`, with the orientation and height changes of `PCB_DIM_ORTHOGONAL::Rotate`.
    pub fn rotate(&mut self, centre: V2, angle: EdaAngle) {
        let mut angle = angle;
        if let DimensionKind::Orthogonal { height, vertical, .. } = &mut self.kind {
            angle.normalize180();
            let (a45, a135) = (EdaAngle(45.0), EdaAngle(135.0));
            if angle > a45 && angle <= a135 {
                if !*vertical {
                    *vertical = true;
                } else {
                    *vertical = false;
                    *height = -*height;
                }
            } else if angle < -a45 && angle >= -a135 {
                if !*vertical {
                    *vertical = true;
                    *height = -*height;
                } else {
                    *vertical = false;
                }
            } else if angle > a135 || angle < -a135 {
                *height = -*height;
            }
        }
        let new_angle = (self.text.base.angle + angle).normalized();
        self.set_text_angle(new_angle);
        self.text.base.pos = rotate_point_about(self.text.base.pos, centre, angle);
        self.start = rotate_point_about(self.start, centre, angle);
        self.end = rotate_point_about(self.end, centre, angle);
        self.update();
    }

    /// `PCB_DIMENSION_BASE::Mirror( aCentre, FLIP_DIRECTION::TOP_BOTTOM )`, with the height changes of the aligned
    /// and orthogonal dimensions. `side_specific` is `IsSideSpecific()`.
    pub fn mirror_top_bottom(&mut self, centre: V2, side_specific: bool) {
        match &mut self.kind {
            DimensionKind::Aligned { height, .. } => *height = -*height,
            DimensionKind::Orthogonal { height, vertical: false, .. } => *height = -*height,
            _ => {}
        }
        let mirror = |p: V2| V2 { x: p.x, y: -(p.y - centre.y) + centre.y };
        self.text.base.pos = mirror(self.text.base.pos);
        self.set_text_angle(-self.text.base.angle);
        self.start = mirror(self.start);
        self.end = mirror(self.end);
        if side_specific {
            self.text.base.mirrored = !self.text.base.mirrored;
        }
        self.update();
    }

    /// `PCB_DIM_ALIGNED::updateText`. `PCB_DIM_ORTHOGONAL::updateText` ends in this call, which overwrites the
    /// position and angle that it sets, so the orthogonal dimension uses it directly.
    fn update_aligned_text(&mut self, crossbar_start: V2, crossbar_end: V2, measured: i32) {
        let delta = crossbar_end - crossbar_start;
        let center = V2 { x: ki_round(delta.x as f64 / 2.0), y: ki_round(delta.y as f64 / 2.0) };
        if self.text_position == TEXT_POSITION_OUTSIDE {
            let distance = self.text.base.effective_pen_width() + self.text.base.size.y;
            let rotation = if center.x == 0 {
                EdaAngle(90.0 * (-center.y).signum() as f64)
            } else if center.x < 0 {
                EdaAngle(-90.0)
            } else {
                ANGLE_90
            };
            let offset = center + resize(rotate_point(center, rotation), distance);
            self.text.base.pos = crossbar_start + offset;
        } else if self.text_position == TEXT_POSITION_INLINE {
            self.text.base.pos = crossbar_start + center;
        }
        if self.keep_text_aligned {
            let mut angle = (ANGLE_360 - EdaAngle::from_vector(center.x as f64, center.y as f64)).normalized();
            if angle > ANGLE_90 && angle <= ANGLE_270 {
                angle = angle - ANGLE_180;
            }
            self.set_text_angle(angle);
        }
        self.update_base_text(measured);
    }

    /// `EDA_TEXT::SetTextAngle`. The render cache survives an unchanged angle, because the port cannot regenerate it.
    fn set_text_angle(&mut self, angle: EdaAngle) {
        if self.text.base.angle != angle {
            self.text.base.set_text_angle(angle);
        }
    }

    /// `PCB_DIMENSION_BASE::updateText`.
    fn update_base_text(&mut self, measured: i32) {
        let mut text = match &self.override_text {
            Some(value) => value.clone(),
            None => self.value_text(measured),
        };
        let units = match self.units {
            DimUnits::Mm => " mm",
            DimUnits::Mils => " mils",
            DimUnits::Inch => " in",
        };
        match self.units_format {
            1 => text.push_str(units),
            2 => text.push_str(&format!(" ({})", units.trim_start())),
            _ => {}
        }
        self.text.base.text = format!("{}{text}{}", self.prefix, self.suffix);
    }

    /// `GetValueText` of the value that `updateGeometry` measures; a leader and a center mark measure nothing.
    pub fn get_value_text(&self) -> String {
        let measured = match self.kind {
            DimensionKind::Aligned { .. } | DimensionKind::Radial { .. } => vector_norm(self.end - self.start),
            DimensionKind::Orthogonal { vertical: true, .. } => (self.end.y - self.start.y).abs(),
            DimensionKind::Orthogonal { vertical: false, .. } => (self.end.x - self.start.x).abs(),
            DimensionKind::Leader { .. } | DimensionKind::Center => 0,
        };
        self.value_text(measured)
    }

    /// `GetValueText`, in the C locale.
    fn value_text(&self, measured: i32) -> String {
        let mut precision = self.precision;
        if precision >= 6 {
            precision = match self.units {
                DimUnits::Inch => precision - 4,
                DimUnits::Mils => (precision - 7).max(0),
                DimUnits::Mm => precision - 5,
            };
        }
        let value = match self.units {
            DimUnits::Mm => measured as f64 / IU_PER_MM,
            DimUnits::Mils => measured as f64 / IU_PER_MILS,
            DimUnits::Inch => measured as f64 / IU_PER_MILS / 1000.0,
        };
        let mut text = format!("{value:.0$}", precision.max(0) as usize);
        if self.suppress_zeroes {
            while text.ends_with('0') {
                text.pop();
                if text.ends_with('.') {
                    text.pop();
                    break;
                }
            }
        }
        text
    }
}

/// `EDA_UNIT_UTILS::FetchUnitsFromString`, for the units a dimension holds. KiCad's `if( cm )` starts a second
/// `if`/`else` chain, so "mm" and "um" end in its `return false`: the units are set and the result is "not found".
/// A designator that names a unit outside `DimUnits` is returned as the error.
fn fetch_units_from_string(text: &str) -> std::result::Result<(DimUnits, bool), String> {
    let stripped = text.trim_matches(|c: char| c.is_ascii_whitespace());
    let rest = stripped.trim_start_matches(|c: char| c.is_ascii_digit() || matches!(c, '.' | ',' | '-' | '+'));
    let unit: String = rest.trim_start().chars().take(2).collect::<String>().to_lowercase();
    match unit.as_str() {
        "mm" => Ok((DimUnits::Mm, false)),
        "mi" | "th" => Ok((DimUnits::Mils, true)),
        "in" | "\"" => Ok((DimUnits::Inch, true)),
        "um" | "\u{b5}m" | "\u{3bc}m" | "cm" | "de" | "ra" | "fs" | "ps" => Err(unit),
        _ => Ok((DimUnits::Mm, false)),
    }
}

/// `VECTOR2I::EuclideanNorm`.
pub(super) fn vector_norm(v: V2) -> i32 {
    ki_round(euclidean_norm(v.x as f64, v.y as f64))
}

pub(super) fn scale(v: V2, factor: i32) -> V2 {
    V2 { x: v.x * factor, y: v.y * factor }
}

/// `rescale` for 64-bit values: `value * numerator / denominator`, rounded half away from zero.
fn rescale(numerator: i64, value: i64, denominator: i64) -> i64 {
    let product = numerator as i128 * value as i128;
    let half = denominator as i128 / 2;
    let rounding = if (product < 0) ^ (denominator < 0) { -half } else { half };
    ((product + rounding) / denominator as i128) as i64
}

/// `VECTOR2I::Resize`.
pub(super) fn resize(v: V2, length: i32) -> V2 {
    if v.x == 0 && v.y == 0 {
        return V2::default();
    }
    let (new_x, new_y) = if v.x.abs() == v.y.abs() {
        let side = length.abs() as f64 * std::f64::consts::FRAC_1_SQRT_2;
        (side, side)
    } else {
        let (x_sq, y_sq) = (v.x as i64 * v.x as i64, v.y as i64 * v.y as i64);
        let length_sq = length as i64 * length as i64;
        let l_sq = x_sq + y_sq;
        ((rescale(length_sq, x_sq, l_sq) as f64).sqrt(), (rescale(length_sq, y_sq, l_sq) as f64).sqrt())
    };
    let signed = |coord: i32, magnitude: f64| if coord < 0 { -ki_round(magnitude) } else { ki_round(magnitude) };
    scale(V2 { x: signed(v.x, new_x), y: signed(v.y, new_y) }, length.signum())
}

impl Parser<'_> {
    /// `parseDIMENSION`: the current token is `dimension`. `frame` is the parent footprint, if any.
    pub fn parse_dimension(&mut self, frame: Option<&FpFrame>) -> Result<Dimension> {
        let mut locked = false;
        let mut tok = self.next()?;
        if self.is("locked") {
            locked = true;
            tok = self.next()?;
        }
        if tok != Tok::Left {
            self.need_left()?;
        }
        self.next()?;
        let legacy = self.is("width");
        let mut dim = if legacy {
            let mut dim = Dimension::new(DimensionKind::Aligned { height: 0, extension_height: 0 });
            dim.line_thickness = self.parse_board_units("dimension width value")?;
            self.need_right()?;
            dim
        } else {
            if !self.is("type") {
                return Err(self.lx.expecting("type"));
            }
            self.next()?;
            let kind = match self.lx.text() {
                "aligned" => DimensionKind::Aligned { height: 0, extension_height: 0 },
                "orthogonal" => DimensionKind::Orthogonal { height: 0, extension_height: 0, vertical: false },
                "leader" => DimensionKind::Leader { text_border: 0 },
                "center" => DimensionKind::Center,
                "radial" => DimensionKind::Radial { leader_length: 0 },
                other => return Err(self.lx.error(format!("Cannot parse unknown dimension type {other}"))),
            };
            self.need_right()?;
            Dimension::new(kind)
        };
        let mut style_known = false;
        while self.next()? != Tok::Right {
            if self.lx.cur_tok() != Tok::Left {
                return Err(self.lx.expecting("("));
            }
            self.next()?;
            let key = self.text();
            match key.as_str() {
                "layer" => {
                    dim.text.layer = self.parse_board_item_layer()?;
                    self.need_right()?;
                }
                "tstamp" | "uuid" => dim.text.uuid = self.parse_uuid()?,
                "gr_text" => {
                    let (was_aligned, was_position) = (dim.keep_text_aligned, dim.text_position);
                    if !style_known {
                        dim.text_position = TEXT_POSITION_MANUAL;
                        dim.keep_text_aligned = false;
                    }
                    self.parse_dimension_text(&mut dim.text, frame)?;
                    if legacy {
                        // Forced by KiCad: SetText clears the render cache, which calls Update() on a dimension, and
                        // Update() replaces the text with the value in the dimension's units (inches, still).
                        dim.update();
                        let (units, found) = fetch_units_from_string(&dim.text.base.text)
                            .map_err(|unit| self.lx.error(format!("dimension units {unit} are not supported")))?;
                        dim.auto_units = !found;
                        dim.units = units;
                    }
                    if !style_known {
                        dim.keep_text_aligned = was_aligned;
                        dim.text_position = was_position;
                    }
                }
                "feature1" | "feature2" => {
                    self.need_left()?;
                    self.next()?;
                    if !self.is("pts") {
                        return Err(self.lx.expecting("pts"));
                    }
                    let point = self.parse_xy()?;
                    self.parse_xy()?;
                    self.need_right()?;
                    self.need_right()?;
                    if key == "feature1" {
                        dim.start = point;
                    } else {
                        dim.end = point;
                    }
                }
                "crossbar" => {
                    self.need_left()?;
                    self.next()?;
                    if self.is("pts") {
                        let point1 = self.parse_xy()?;
                        let point2 = self.parse_xy()?;
                        dim.update_height(point2, point1);
                        self.need_right()?;
                    }
                    self.need_right()?;
                }
                "arrow1a" | "arrow1b" | "arrow2a" | "arrow2b" => {
                    self.need_left()?;
                    self.next()?;
                    if !self.is("pts") {
                        return Err(self.lx.expecting("pts"));
                    }
                    self.parse_xy()?;
                    self.parse_xy()?;
                    self.need_right()?;
                    self.need_right()?;
                }
                "pts" => {
                    dim.start = self.parse_xy()?;
                    dim.end = self.parse_xy()?;
                    self.need_right()?;
                }
                "height" => {
                    let value = self.parse_board_units("dimension height value")?;
                    self.need_right()?;
                    if let DimensionKind::Aligned { height, .. } | DimensionKind::Orthogonal { height, .. } = &mut dim.kind {
                        *height = value;
                    }
                }
                "leader_length" => {
                    let value = self.parse_board_units("leader length value")?;
                    self.need_right()?;
                    if let DimensionKind::Radial { leader_length } = &mut dim.kind {
                        *leader_length = value;
                    }
                }
                "orientation" => {
                    let value = self.parse_int("orthogonal dimension orientation")?;
                    self.need_right()?;
                    if let DimensionKind::Orthogonal { vertical, .. } = &mut dim.kind {
                        *vertical = value.clamp(0, 1) == 1;
                    }
                }
                "format" => self.parse_dimension_format(&mut dim)?,
                "style" => {
                    style_known = true;
                    self.parse_dimension_style(&mut dim)?
                }
                "locked" => dim.text.locked = self.parse_maybe_absent_bool(true)?,
                _ => {
                    return Err(self.lx.expecting(
                        "layer, tstamp, uuid, gr_text, feature1, feature2, crossbar, arrow1a, arrow1b, arrow2a, or arrow2b",
                    ));
                }
            }
        }
        if locked {
            dim.text.locked = true;
        }
        dim.update();
        Ok(dim)
    }

    /// `parsePCB_TEXT( m_board, dim )`: the dimension's own text. Its position is absolute, also in a footprint.
    fn parse_dimension_text(&mut self, text: &mut Text, frame: Option<&FpFrame>) -> Result<()> {
        let mut tok = self.next()?;
        if self.is("locked") {
            text.locked = true;
            tok = self.next()?;
        }
        if !super::lexer::Lexer::is_symbol(tok) && tok != Tok::Number {
            return Err(self.lx.expecting("text value"));
        }
        text.base.text = self.text();
        self.need_left()?;
        self.parse_pcb_text_effects(text, frame, true)?;
        text.base.visible = true;
        Ok(())
    }

    fn parse_dimension_format(&mut self, dim: &mut Dimension) -> Result<()> {
        while self.next()? != Tok::Right {
            if self.lx.cur_tok() == Tok::Left {
                continue;
            }
            match self.lx.text() {
                "prefix" => {
                    self.lx.need_symbol_or_number()?;
                    dim.prefix = self.text();
                    self.need_right()?;
                }
                "suffix" => {
                    self.lx.need_symbol_or_number()?;
                    dim.suffix = self.text();
                    self.need_right()?;
                }
                "units" => {
                    let mode = self.parse_int("dimension units mode")?.clamp(0, 4);
                    dim.set_units_mode(mode);
                    self.need_right()?;
                }
                "units_format" => {
                    dim.units_format = self.parse_int("dimension units format")?.clamp(0, 3);
                    self.need_right()?;
                }
                "precision" => {
                    dim.precision = self.parse_int("dimension precision")?;
                    self.need_right()?;
                }
                "override_value" => {
                    self.lx.need_symbol_or_number()?;
                    dim.override_text = Some(self.text());
                    self.need_right()?;
                }
                "suppress_zeroes" => dim.suppress_zeroes = self.parse_maybe_absent_bool(true)?,
                _ => {
                    return Err(self.lx.expecting("prefix, suffix, units, units_format, precision, override_value, suppress_zeroes"));
                }
            }
        }
        Ok(())
    }

    fn parse_dimension_style(&mut self, dim: &mut Dimension) -> Result<()> {
        dim.keep_text_aligned = false;
        while self.next()? != Tok::Right {
            if self.lx.cur_tok() == Tok::Left {
                continue;
            }
            match self.lx.text() {
                "thickness" => {
                    dim.line_thickness = self.parse_board_units("extension line thickness value")?;
                    self.need_right()?;
                }
                "arrow_direction" => {
                    self.next()?;
                    dim.arrow_direction = if self.is("inward") {
                        ArrowDirection::Inward
                    } else if self.is("outward") {
                        ArrowDirection::Outward
                    } else {
                        return Err(self.lx.expecting("inward or outward"));
                    };
                    self.need_right()?;
                }
                "arrow_length" => {
                    dim.arrow_length = self.parse_board_units("arrow length value")?;
                    self.need_right()?;
                }
                "text_position_mode" => {
                    dim.text_position = self.parse_int("text position mode")?.clamp(0, 3);
                    self.need_right()?;
                }
                "extension_height" => {
                    let value = self.parse_board_units("extension height value")?;
                    match &mut dim.kind {
                        DimensionKind::Aligned { extension_height, .. } | DimensionKind::Orthogonal { extension_height, .. } => {
                            *extension_height = value;
                        }
                        _ => return Err(self.lx.error("Invalid extension_height token")),
                    }
                    self.need_right()?;
                }
                "extension_offset" => {
                    dim.extension_offset = self.parse_board_units("extension offset value")?;
                    self.need_right()?;
                }
                "keep_text_aligned" => dim.keep_text_aligned = self.parse_maybe_absent_bool(true)?,
                "text_frame" => {
                    let DimensionKind::Leader { text_border } = &mut dim.kind else {
                        return Err(self.lx.error("Invalid text_frame token"));
                    };
                    *text_border = self.lx.parse_int("text frame mode")?.clamp(0, 3);
                    self.need_right()?;
                }
                _ => {
                    return Err(self.lx.expecting(
                        "thickness, arrow_length, arrow_direction, text_position_mode, extension_height, extension_offset",
                    ));
                }
            }
        }
        Ok(())
    }
}

impl Out<'_> {
    /// `format( const PCB_DIMENSION_BASE* )`.
    pub fn format_dimension(&mut self, dim: &Dimension) {
        let kind = match dim.kind {
            DimensionKind::Aligned { .. } => "aligned",
            DimensionKind::Orthogonal { .. } => "orthogonal",
            DimensionKind::Leader { .. } => "leader",
            DimensionKind::Center => "center",
            DimensionKind::Radial { .. } => "radial",
        };
        self.print(&format!("(dimension (type {kind})"));
        if dim.text.locked || self.group_locked.contains(&dim.text.uuid) {
            self.format_bool("locked", true);
        }
        self.format_layer(dim.text.layer, false);
        self.format_uuid(&dim.text.uuid);
        self.print(&format!("(pts (xy {}) (xy {}))", xy(dim.start), xy(dim.end)));
        if let DimensionKind::Aligned { height, .. } | DimensionKind::Orthogonal { height, .. } = dim.kind {
            self.print(&format!("(height {})", iu(height)));
        }
        if let DimensionKind::Radial { leader_length } = dim.kind {
            self.print(&format!("(leader_length {})", iu(leader_length)));
        }
        if let DimensionKind::Orthogonal { vertical, .. } = dim.kind {
            self.print(&format!("(orientation {})", vertical as i32));
        }
        let is_center = dim.kind == DimensionKind::Center;
        if !is_center {
            self.print(&format!(
                "(format (prefix {}) (suffix {}) (units {}) (units_format {}) (precision {})",
                quote(&dim.prefix),
                quote(&dim.suffix),
                dim.units_mode(),
                dim.units_format,
                dim.precision
            ));
            if let Some(value) = &dim.override_text {
                self.print(&format!("(override_value {})", quote(value)));
            }
            if dim.suppress_zeroes {
                self.format_bool("suppress_zeroes", true);
            }
            self.print(")");
        }
        self.print(&format!(
            "(style (thickness {}) (arrow_length {}) (text_position_mode {})",
            iu(dim.line_thickness),
            iu(dim.arrow_length),
            dim.text_position
        ));
        if let DimensionKind::Aligned { extension_height, .. } | DimensionKind::Orthogonal { extension_height, .. } = dim.kind {
            let direction = if dim.arrow_direction == ArrowDirection::Inward { "inward" } else { "outward" };
            self.print(&format!("(arrow_direction {direction})"));
            self.print(&format!("(extension_height {})", iu(extension_height)));
        }
        if let DimensionKind::Leader { text_border } = dim.kind {
            self.print(&format!("(text_frame {text_border})"));
        }
        self.print(&format!("(extension_offset {})", iu(dim.extension_offset)));
        if dim.keep_text_aligned {
            self.format_bool("keep_text_aligned", true);
        }
        self.print(")");
        if !is_center {
            self.format_text(&dim.text, None, None, false);
        }
        self.print(")");
    }
}
