// Port of KiCad 10.0.8 common/io/easyeda/easyeda_parser_base.cpp.

use crate::font::bezier::flatten;
use crate::geom::shape_arc::ShapeArc;
use crate::geom::shape_line_chain::ShapeLineChain;
use crate::geom::util::ki_round;
use crate::geom::vector2d::V2D;
use crate::geom::V2;
use crate::pcb::text::EdaText;
use crate::pcb::trigo::{rotate_point, EdaAngle};

use super::IoError;

/// `wxString::ToCDouble`: the whole string, after leading white space, is one C-locale number.
pub fn to_c_double(value: &str) -> Option<f64> {
    let text = value.trim_start();
    if text.is_empty() || text.ends_with(char::is_whitespace) {
        return None;
    }
    text.parse::<f64>().ok()
}

/// `EASYEDA_PARSER_BASE::Convert`.
pub fn convert(value: &str) -> Result<f64, IoError> {
    to_c_double(value).ok_or_else(|| IoError(format!("Failed to parse number from '{value}'")))
}

/// `wxAtoi`: the leading decimal digits, 0 when there are none.
pub fn wx_atoi(value: &str) -> i32 {
    let text = value.trim_start();
    let (negative, digits) = match text.as_bytes().first() {
        Some(b'-') => (true, &text[1..]),
        Some(b'+') => (false, &text[1..]),
        _ => (false, text),
    };
    let mut result: i64 = 0;
    for byte in digits.bytes().take_while(u8::is_ascii_digit) {
        result = (result * 10 + i64::from(byte - b'0')).min(i64::from(i32::MAX) + 1);
    }
    (if negative { -result } else { result }) as i32
}

/// `wxSplit( aStr, aSep, '\0' )`: an empty string gives no parts.
pub fn wx_split(text: &str, separator: char) -> Vec<String> {
    if text.is_empty() {
        return Vec::new();
    }
    text.split(separator).map(str::to_string).collect()
}

/// `wxArrayString::operator[]`, reading past the end as an empty string.
pub fn at(parts: &[String], index: usize) -> &str {
    parts.get(index).map(String::as_str).unwrap_or("")
}

/// The state of `EASYEDA_PARSER_BASE`: the relative origin and the `ScaleSize` of the subclass.
#[derive(Debug, Clone, Copy)]
pub struct ParserBase {
    pub rel_origin: V2D,
    pub scale: fn(f64) -> f64,
}

impl ParserBase {
    pub fn scale_size(&self, value: f64) -> f64 {
        (self.scale)(value)
    }

    pub fn convert_size(&self, value: &str) -> Result<f64, IoError> {
        Ok(self.scale_size(convert(value)?))
    }

    pub fn scale_pos(&self, value: V2D) -> V2D {
        V2D::new(self.scale_size(value.x), self.scale_size(value.y))
    }

    pub fn rel_pos_x(&self, value: f64) -> f64 {
        self.scale_size(value - self.rel_origin.x)
    }

    pub fn rel_pos_y(&self, value: f64) -> f64 {
        self.scale_size(value - self.rel_origin.y)
    }

    pub fn rel_pos_x_str(&self, value: &str) -> Result<f64, IoError> {
        Ok(self.rel_pos_x(convert(value)?))
    }

    pub fn rel_pos_y_str(&self, value: &str) -> Result<f64, IoError> {
        Ok(self.rel_pos_y(convert(value)?))
    }

    pub fn rel_pos(&self, value: V2D) -> V2D {
        self.scale_pos(V2D::new(value.x - self.rel_origin.x, value.y - self.rel_origin.y))
    }

    /// `RelPos` of a double vector converted to `VECTOR2I`.
    pub fn rel_pos_i(&self, value: V2D) -> V2 {
        to_v2(self.rel_pos(value))
    }

    /// `ParseLineChains`.
    pub fn parse_line_chains(&self, data: &str, max_error: i32, force_closed: bool) -> Result<Vec<ShapeLineChain>, IoError> {
        let data: Vec<char> = data.chars().collect();
        let char_at = |pos: usize| data.get(pos).copied().unwrap_or('\0');
        let mut result = Vec::new();
        let mut prev_pt = V2D::new(0.0, 0.0);
        let mut chain = ShapeLineChain::new();
        let mut pos = 0usize;

        let read_number = |pos: &mut usize, out: &mut String| {
            let mut ch = char_at(*pos);
            while ch == ' ' || ch == ',' {
                *pos += 1;
                ch = char_at(*pos);
            }
            while ch.is_ascii_digit() || ch == '.' || ch == '-' {
                out.push(ch);
                *pos += 1;
                if *pos == data.len() {
                    break;
                }
                ch = char_at(*pos);
            }
        };
        let skip_separators = |pos: &mut usize| -> bool {
            let mut ch = char_at(*pos);
            while ch == ' ' || ch == ',' {
                *pos += 1;
                if *pos >= data.len() {
                    break;
                }
                ch = char_at(*pos);
            }
            ch.is_ascii_digit() || ch == '-'
        };

        loop {
            let sym = char_at(pos);
            pos += 1;

            if sym == ' ' {
            } else if sym == 'M' {
                let (mut x, mut y) = (String::new(), String::new());
                read_number(&mut pos, &mut x);
                read_number(&mut pos, &mut y);
                if chain.point_count() > 1 {
                    if force_closed {
                        chain.set_closed(true);
                    }
                    result.push(chain.clone());
                }
                chain = ShapeLineChain::new();
                let pt = V2D::new(convert(&x)?, convert(&y)?);
                chain.append(self.rel_pos_i(pt), false);
                prev_pt = pt;
            } else if sym == 'Z' {
                if chain.point_count() > 2 {
                    chain.set_closed(true);
                    result.push(chain.clone());
                }
                chain = ShapeLineChain::new();
            } else if sym == 'L' || sym.is_ascii_digit() || sym == '-' {
                if sym.is_ascii_digit() || sym == '-' {
                    pos -= 1;
                }
                while pos < data.len() {
                    if !skip_separators(&mut pos) {
                        break;
                    }
                    let (mut x, mut y) = (String::new(), String::new());
                    read_number(&mut pos, &mut x);
                    read_number(&mut pos, &mut y);
                    let pt = V2D::new(convert(&x)?, convert(&y)?);
                    chain.append(self.rel_pos_i(pt), false);
                    prev_pt = pt;
                }
            } else if sym == 'A' {
                while pos < data.len() {
                    if !skip_separators(&mut pos) {
                        break;
                    }
                    let mut fields: [String; 7] = Default::default();
                    for field in &mut fields {
                        read_number(&mut pos, field);
                    }
                    let [rad_x, rad_y, _unknown, far_flag, cw_flag, end_x, end_y] = fields;
                    let is_far = far_flag == "1";
                    let cw = cw_flag == "1";
                    let rad = V2D::new(convert(&rad_x)?, convert(&rad_y)?);
                    let end = V2D::new(convert(&end_x)?, convert(&end_y)?);
                    let start = prev_pt;
                    let arc_center = arc_center(start, end, rad, is_far, cw);
                    let mut arc = ShapeArc::default();
                    arc.construct_from_start_end_center(self.rel_pos_i(start), self.rel_pos_i(end), self.rel_pos_i(arc_center), !cw, 0.0);
                    chain.append_arc_with_error(&arc, max_error);
                    prev_pt = end;
                }
            } else if sym == 'C' {
                let mut fields: [String; 6] = Default::default();
                for field in &mut fields {
                    read_number(&mut pos, field);
                }
                let pt1 = V2D::new(convert(&fields[0])?, convert(&fields[1])?);
                let pt2 = V2D::new(convert(&fields[2])?, convert(&fields[3])?);
                let pt3 = V2D::new(convert(&fields[4])?, convert(&fields[5])?);
                let control: Vec<crate::font::V2D> = [prev_pt, pt1, pt2, pt3]
                    .iter()
                    .map(|&p| self.rel_pos_i(p))
                    .map(|p| crate::font::V2D { x: p.x as f64, y: p.y as f64 })
                    .collect();
                let points: Vec<V2> = flatten(control, max_error as f64).into_iter().map(|p| V2::new(ki_round(p.x), ki_round(p.y))).collect();
                chain.append_chain(&ShapeLineChain::from_points(&points, false));
                prev_pt = pt3;
            }

            if pos >= data.len() {
                break;
            }
        }

        if chain.point_count() > 1 {
            if force_closed {
                chain.set_closed(true);
            }
            result.push(chain);
        }
        Ok(result)
    }
}

/// The centre of an SVG arc of radius `rad.x` from `start` to `end`, as the EasyEDA parsers compute it.
pub fn arc_center(start: V2D, end: V2D, rad: V2D, is_far: bool, cw: bool) -> V2D {
    let delta = V2D::new(end.x - start.x, end.y - start.y);
    let d = delta.euclidean_norm();
    let h = (rad.x * rad.x - d * d / 4.0).max(0.0).sqrt();
    let offset = delta.perpendicular().resize(if is_far ^ cw { h } else { -h });
    V2D::new(start.x + delta.x / 2.0 + offset.x, start.y + delta.y / 2.0 + offset.y)
}

/// The conversion of `VECTOR2D` to `VECTOR2I`.
pub fn to_v2(value: V2D) -> V2 {
    V2::new(ki_round(value.x), ki_round(value.y))
}

/// `TransformTextToBaseline`.
pub fn transform_text_to_baseline(text: &mut EdaText, baseline_align: &str) {
    text.pos = text.pos + baseline_offset(text.size.y, text.angle, baseline_align);
}

/// The move of `TransformTextToBaseline` for a text of height `size_y` at `angle`.
pub fn baseline_offset(size_y: i32, angle: EdaAngle, baseline_align: &str) -> V2 {
    let up_offset = match baseline_align {
        "" | "auto" | "use-script" | "no-change" | "reset-size" | "alphabetic" | "inherit" => size_y,
        "ideographic" | "text-after-edge" => (f64::from(size_y) * 1.2) as i32,
        "central" => (f64::from(size_y) * 0.5) as i32,
        "middle" => (f64::from(size_y) * 0.6) as i32,
        "mathematical" => (f64::from(size_y) * 0.1) as i32,
        _ => 0,
    };
    rotate_point(V2::new(0, -up_offset), angle)
}
