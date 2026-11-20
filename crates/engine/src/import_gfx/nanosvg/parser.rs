// Port of KiCad 10.0.8 thirdparty/nanosvg/nanosvg.cpp (NSVGparser, nsvg__addPoint, nsvg__moveTo, nsvg__lineTo,
// nsvg__cubicBezTo, the attribute stack, nsvg__convertToPixels, nsvg__addShape, nsvg__addPath, nsvg__parseTransform,
// nsvg__parseAttr, nsvg__parseStyle, nsvg__parseStrokeDashArray, nsvg__parseGradient, nsvg__parseGradientStop,
// nsvg__content). A gradient keeps what the shape needs to tell its paint type: its kind, its reference and its stops.

use super::scalar::*;
use super::xform::{self, Xform, IDENTITY};
use super::{FillRule, Paint, Path, Shape};

const MAX_ATTR: usize = 128;
const MAX_DASHES: usize = 8;
const PI: f32 = 3.14159265358979323846264338327;

#[derive(Clone)]
pub(super) struct Attrib {
    pub xform: Xform,
    pub fill_color: u32,
    pub stroke_color: u32,
    pub fill_opacity: f32,
    pub stroke_opacity: f32,
    pub fill_gradient: Vec<u8>,
    pub stroke_gradient: Vec<u8>,
    pub stroke_width: f32,
    pub stroke_dash_array: [f32; MAX_DASHES],
    pub stroke_dash_count: usize,
    pub fill_rule: FillRule,
    pub font_size: f32,
    pub has_fill: u8,
    pub has_stroke: u8,
    pub visible: bool,
}

impl Attrib {
    fn initial() -> Attrib {
        Attrib {
            xform: IDENTITY,
            fill_color: 0,
            stroke_color: 0,
            fill_opacity: 1.0,
            stroke_opacity: 1.0,
            fill_gradient: Vec::new(),
            stroke_gradient: Vec::new(),
            stroke_width: 0.0,
            stroke_dash_array: [0.0; MAX_DASHES],
            stroke_dash_count: 0,
            fill_rule: FillRule::NonZero,
            font_size: 0.0,
            has_fill: 1,
            has_stroke: 0,
            visible: true,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum GradientKind {
    Linear,
    Radial,
}

struct Gradient {
    id: Vec<u8>,
    reference: Vec<u8>,
    kind: GradientKind,
    stops: usize,
}

struct Style {
    name: Vec<u8>,
    description: Option<Vec<u8>>,
}

pub(super) struct Parser {
    attrs: Vec<Attrib>,
    pub pts: Vec<f32>,
    pub plist: Vec<Path>,
    pub shapes: Vec<Shape>,
    styles: Vec<Style>,
    gradients: Vec<Gradient>,
    pub view_minx: f32,
    pub view_miny: f32,
    pub view_width: f32,
    pub view_height: f32,
    pub align_x: u8,
    pub align_y: u8,
    pub align_type: u8,
    pub dpi: f32,
    pub path_flag: bool,
    pub defs_flag: bool,
    pub style_flag: bool,
    pub width: f32,
    pub height: f32,
}

impl Parser {
    pub fn new(dpi: f32) -> Parser {
        Parser {
            attrs: vec![Attrib::initial()],
            pts: Vec::new(),
            plist: Vec::new(),
            shapes: Vec::new(),
            styles: Vec::new(),
            gradients: Vec::new(),
            view_minx: 0.0,
            view_miny: 0.0,
            view_width: 0.0,
            view_height: 0.0,
            align_x: 0,
            align_y: 0,
            align_type: 0,
            dpi,
            path_flag: false,
            defs_flag: false,
            style_flag: false,
            width: 0.0,
            height: 0.0,
        }
    }

    pub fn attr(&mut self) -> &mut Attrib {
        self.attrs.last_mut().expect("the attribute stack keeps its first entry")
    }

    pub fn push_attr(&mut self) {
        if self.attrs.len() < MAX_ATTR {
            let top = self.attrs[self.attrs.len() - 1].clone();
            self.attrs.push(top);
        }
    }

    pub fn pop_attr(&mut self) {
        if self.attrs.len() > 1 {
            self.attrs.pop();
        }
    }

    pub fn reset_path(&mut self) {
        self.pts.clear();
    }

    fn add_point(&mut self, x: f32, y: f32) {
        self.pts.push(x);
        self.pts.push(y);
    }

    pub fn move_to(&mut self, x: f32, y: f32) {
        let n = self.pts.len();
        if n > 0 {
            self.pts[n - 2] = x;
            self.pts[n - 1] = y;
        } else {
            self.add_point(x, y);
        }
    }

    pub fn line_to(&mut self, x: f32, y: f32) {
        let n = self.pts.len();
        if n > 0 {
            let (px, py) = (self.pts[n - 2], self.pts[n - 1]);
            let (dx, dy) = (x - px, y - py);
            self.add_point(px + dx / 3.0, py + dy / 3.0);
            self.add_point(x - dx / 3.0, y - dy / 3.0);
            self.add_point(x, y);
        }
    }

    pub fn cubic_bez_to(&mut self, cpx1: f32, cpy1: f32, cpx2: f32, cpy2: f32, x: f32, y: f32) {
        self.add_point(cpx1, cpy1);
        self.add_point(cpx2, cpy2);
        self.add_point(x, y);
    }

    pub fn actual_width(&self) -> f32 {
        self.view_width
    }

    pub fn actual_height(&self) -> f32 {
        self.view_height
    }

    pub fn actual_length(&self) -> f32 {
        let (w, h) = (self.view_width, self.view_height);
        (w * w + h * h).sqrt() / 2.0f32.sqrt()
    }

    pub fn convert_to_pixels(&mut self, c: Coordinate, orig: f32, length: f32) -> f32 {
        let font_size = self.attr().font_size;
        match c.units {
            Units::User | Units::Px => c.value,
            Units::Pt => c.value / 72.0 * self.dpi,
            Units::Pc => c.value / 6.0 * self.dpi,
            Units::Mm => c.value / 25.4 * self.dpi,
            Units::Cm => c.value / 2.54 * self.dpi,
            Units::In => c.value * self.dpi,
            Units::Em => c.value * font_size,
            Units::Ex => c.value * font_size * 0.52,
            Units::Percent => orig + c.value / 100.0 * length,
        }
    }

    pub fn parse_coordinate(&mut self, s: &[u8], orig: f32, length: f32) -> f32 {
        let coordinate = parse_coordinate_raw(s);
        self.convert_to_pixels(coordinate, orig, length)
    }

    fn find_gradient(&self, id: &[u8]) -> Option<&Gradient> {
        self.gradients.iter().rev().find(|gradient| gradient.id == id)
    }

    fn gradient_kind(&self, id: &[u8]) -> Option<GradientKind> {
        let data = self.find_gradient(id)?;
        let mut reference = Some(data);
        for _ in 0..=self.gradients.len() {
            let current = reference?;
            if current.stops > 0 {
                return Some(data.kind);
            }
            reference = self.find_gradient(&current.reference);
        }
        None
    }

    fn paint(&self, has: u8, color: u32, opacity: f32, gradient: &[u8]) -> Paint {
        match has {
            0 => Paint::None,
            1 => Paint::Color(color | ((opacity * 255.0) as u32) << 24),
            _ => match self.gradient_kind(gradient) {
                Some(GradientKind::Linear) => Paint::LinearGradient,
                Some(GradientKind::Radial) => Paint::RadialGradient,
                None => Paint::None,
            },
        }
    }

    pub fn add_shape(&mut self) {
        if self.plist.is_empty() {
            return;
        }
        let attr = self.attr().clone();
        let scale = {
            let t = &attr.xform;
            let sx = (t[0] * t[0] + t[2] * t[2]).sqrt();
            let sy = (t[1] * t[1] + t[3] * t[3]).sqrt();
            (sx + sy) * 0.5
        };
        let paths = std::mem::take(&mut self.plist);
        let mut bounds = paths[0].bounds;
        for path in &paths[1..] {
            bounds = [bounds[0].min(path.bounds[0]), bounds[1].min(path.bounds[1]), bounds[2].max(path.bounds[2]), bounds[3].max(path.bounds[3])];
        }
        let mut stroke_dash_array = [0.0; MAX_DASHES];
        for i in 0..attr.stroke_dash_count {
            stroke_dash_array[i] = attr.stroke_dash_array[i] * scale;
        }
        self.shapes.push(Shape {
            fill: self.paint(attr.has_fill, attr.fill_color, attr.fill_opacity, &attr.fill_gradient),
            stroke: self.paint(attr.has_stroke, attr.stroke_color, attr.stroke_opacity, &attr.stroke_gradient),
            stroke_width: attr.stroke_width * scale,
            stroke_dash_array,
            stroke_dash_count: attr.stroke_dash_count,
            fill_rule: attr.fill_rule,
            visible: attr.visible,
            bounds,
            paths,
        });
    }

    pub fn add_path(&mut self, closed: bool) {
        if self.pts.len() / 2 < 4 {
            return;
        }
        if closed {
            let (x, y) = (self.pts[0], self.pts[1]);
            self.line_to(x, y);
        }
        let attr_xform = self.attr().xform;
        let npts = self.pts.len() / 2;
        let mut pts = Vec::with_capacity(npts * 2);
        for i in 0..npts {
            let (x, y) = xform::point(self.pts[i * 2], self.pts[i * 2 + 1], &attr_xform);
            pts.push(x);
            pts.push(y);
        }
        let mut bounds = [0.0; 4];
        let mut i = 0;
        while i + 1 < npts {
            let Some(curve) = pts.get(i * 2..i * 2 + 8) else { break };
            let curve_bounds = xform::curve_bounds(curve);
            bounds = if i == 0 {
                curve_bounds
            } else {
                [bounds[0].min(curve_bounds[0]), bounds[1].min(curve_bounds[1]), bounds[2].max(curve_bounds[2]), bounds[3].max(curve_bounds[3])]
            };
            i += 3;
        }
        self.plist.insert(0, Path { pts, closed, bounds });
    }

    fn parse_transform_args(s: &[u8], args: &mut [f32]) -> (usize, usize) {
        let Some(open) = s.iter().position(|c| *c == b'(') else { return (1, 0) };
        let Some(close) = s.iter().position(|c| *c == b')') else { return (1, 0) };
        let mut ptr = open;
        let mut na = 0;
        while ptr < close {
            let c = s[ptr];
            if matches!(c, b'-' | b'+' | b'.') || is_digit(c) {
                if na >= args.len() {
                    return (close.max(1), na);
                }
                let (item, rest) = parse_number(&s[ptr..], 64);
                ptr = s.len() - rest.len();
                args[na] = atof(&item) as f32;
                na += 1;
            } else {
                ptr += 1;
            }
        }
        (close, na)
    }

    pub fn parse_transform(s: &[u8]) -> Xform {
        let mut xform = IDENTITY;
        let mut t = IDENTITY;
        let mut s = s;
        while !s.is_empty() {
            let len = if s.starts_with(b"matrix") {
                let mut args = [0.0; 6];
                let (len, na) = Self::parse_transform_args(s, &mut args);
                if na == 6 {
                    t = args;
                }
                len
            } else if s.starts_with(b"translate") {
                let mut args = [0.0; 2];
                let (len, na) = Self::parse_transform_args(s, &mut args);
                if na == 1 {
                    args[1] = 0.0;
                }
                t = xform::set_translation(args[0], args[1]);
                len
            } else if s.starts_with(b"scale") {
                let mut args = [0.0; 2];
                let (len, na) = Self::parse_transform_args(s, &mut args);
                if na == 1 {
                    args[1] = args[0];
                }
                t = xform::set_scale(args[0], args[1]);
                len
            } else if s.starts_with(b"rotate") {
                let mut args = [0.0; 3];
                let (len, na) = Self::parse_transform_args(s, &mut args);
                if na == 1 {
                    args[1] = 0.0;
                    args[2] = 0.0;
                }
                let mut m = IDENTITY;
                if na > 1 {
                    xform::multiply(&mut m, &xform::set_translation(-args[1], -args[2]));
                }
                xform::multiply(&mut m, &xform::set_rotation(args[0] / 180.0 * PI));
                if na > 1 {
                    xform::multiply(&mut m, &xform::set_translation(args[1], args[2]));
                }
                t = m;
                len
            } else if s.starts_with(b"skewX") {
                let mut args = [0.0; 1];
                let (len, _) = Self::parse_transform_args(s, &mut args);
                t = xform::set_skew_x(args[0] / 180.0 * PI);
                len
            } else if s.starts_with(b"skewY") {
                let mut args = [0.0; 1];
                let (len, _) = Self::parse_transform_args(s, &mut args);
                t = xform::set_skew_y(args[0] / 180.0 * PI);
                len
            } else {
                s = &s[1..];
                continue;
            };
            s = &s[len.clamp(1, s.len())..];
            xform::premultiply(&mut xform, &t);
        }
        xform
    }

    fn parse_url(s: &[u8]) -> Vec<u8> {
        let mut s = &s[4.min(s.len())..];
        if s.first() == Some(&b'#') {
            s = &s[1..];
        }
        s.iter().take(63).take_while(|c| **c != b')').copied().collect()
    }

    fn parse_stroke_dash_array(&mut self, s: &[u8], dashes: &mut [f32; MAX_DASHES]) -> usize {
        if byte(s, 0) == b'n' {
            return 0;
        }
        let mut count = 0;
        let mut s = s;
        while !s.is_empty() {
            let (item, rest) = next_dash_item(s);
            s = rest;
            if item.is_empty() {
                break;
            }
            if count < MAX_DASHES {
                let length = self.actual_length();
                dashes[count] = self.parse_coordinate(&item, 0.0, length).abs();
                count += 1;
            }
        }
        let sum: f32 = dashes[..count].iter().sum();
        if sum <= 1e-6 { 0 } else { count }
    }

    pub fn parse_attr(&mut self, name: &[u8], value: &[u8]) -> bool {
        match name {
            b"style" => self.parse_style(value),
            b"display" => {
                if value == b"none" {
                    self.attr().visible = false;
                }
            }
            b"fill" => {
                if value == b"none" {
                    self.attr().has_fill = 0;
                } else if value.starts_with(b"url(") {
                    self.attr().has_fill = 2;
                    self.attr().fill_gradient = Self::parse_url(value);
                } else {
                    self.attr().has_fill = 1;
                    self.attr().fill_color = parse_color(value);
                }
            }
            b"opacity" => {}
            b"fill-opacity" => self.attr().fill_opacity = parse_opacity(value),
            b"stroke" => {
                if value == b"none" {
                    self.attr().has_stroke = 0;
                } else if value.starts_with(b"url(") {
                    self.attr().has_stroke = 2;
                    self.attr().stroke_gradient = Self::parse_url(value);
                } else {
                    self.attr().has_stroke = 1;
                    self.attr().stroke_color = parse_color(value);
                }
            }
            b"stroke-width" => {
                let length = self.actual_length();
                self.attr().stroke_width = self.parse_coordinate(value, 0.0, length);
            }
            b"stroke-dasharray" => {
                let mut dashes = self.attr().stroke_dash_array;
                let count = self.parse_stroke_dash_array(value, &mut dashes);
                self.attr().stroke_dash_array = dashes;
                self.attr().stroke_dash_count = count;
            }
            b"stroke-opacity" => self.attr().stroke_opacity = parse_opacity(value),
            b"stroke-dashoffset" | b"stroke-linecap" | b"stroke-linejoin" | b"stroke-miterlimit" | b"stop-color" | b"stop-opacity" | b"offset" => {}
            b"fill-rule" => {
                self.attr().fill_rule = if value == b"evenodd" { FillRule::EvenOdd } else { FillRule::NonZero };
            }
            b"font-size" => {
                let length = self.actual_length();
                self.attr().font_size = self.parse_coordinate(value, 0.0, length);
            }
            b"transform" => {
                let t = Self::parse_transform(value);
                xform::premultiply(&mut self.attr().xform, &t);
            }
            b"id" => {}
            b"class" => {
                let descriptions: Vec<Vec<u8>> = self
                    .styles
                    .iter()
                    .rev()
                    .filter(|style| style.name.get(1..) == Some(value))
                    .filter_map(|style| style.description.clone())
                    .collect();
                for description in descriptions {
                    self.parse_style(&description);
                }
            }
            _ => return false,
        }
        true
    }

    fn parse_name_value(&mut self, start: &[u8]) -> bool {
        let colon = start.iter().position(|c| *c == b':').unwrap_or(start.len());
        let mut name_end = colon;
        while name_end > 0 && start.get(name_end).is_some_and(|c| *c == b':' || is_space(*c)) {
            name_end -= 1;
        }
        let name = &start[..(name_end + 1).min(start.len()).min(511)];
        let mut val = colon;
        while val < start.len() && (start[val] == b':' || is_space(start[val])) {
            val += 1;
        }
        let value = &start[val..start.len().min(val + 511)];
        self.parse_attr(name, value)
    }

    pub fn parse_style(&mut self, s: &[u8]) {
        let mut s = s;
        while !s.is_empty() {
            let lead = s.iter().take_while(|c| is_space(**c)).count();
            s = &s[lead..];
            let length = s.iter().take_while(|c| **c != b';').count();
            let mut end = length;
            while end > 0 && (s[end - 1] == b';' || is_space(s[end - 1])) {
                end -= 1;
            }
            self.parse_name_value(&s[..end]);
            s = &s[(length + 1).min(s.len())..];
        }
    }

    pub fn parse_attribs(&mut self, attrs: &[(&[u8], &[u8])]) {
        for (name, value) in attrs {
            if *name == b"style" {
                self.parse_style(value);
            } else {
                self.parse_attr(name, value);
            }
        }
    }

    pub fn parse_gradient(&mut self, attrs: &[(&[u8], &[u8])], kind: GradientKind) {
        let mut gradient = Gradient { id: Vec::new(), reference: Vec::new(), kind, stops: 0 };
        for (name, value) in attrs {
            if *name == b"id" {
                gradient.id = value.iter().take(63).copied().collect();
            } else if !self.parse_attr(name, value) && *name == b"xlink:href" {
                gradient.reference = value.get(1..).unwrap_or_default().iter().take(62).copied().collect();
            }
        }
        self.gradients.push(gradient);
    }

    pub fn parse_gradient_stop(&mut self, attrs: &[(&[u8], &[u8])]) {
        for (name, value) in attrs {
            self.parse_attr(name, value);
        }
        if let Some(gradient) = self.gradients.last_mut() {
            gradient.stops += 1;
        }
    }

    pub fn content(&mut self, s: &[u8]) {
        if !self.style_flag {
            return;
        }
        let mut state = 0;
        let mut class_count = 0;
        let mut start = 0;
        for (i, &c) in s.iter().enumerate() {
            if state == 2 {
                if c == b'{' {
                    start = i + 1;
                } else if c == b'}' {
                    let count = self.styles.len();
                    for style in self.styles[count - class_count..].iter_mut().rev() {
                        style.description = Some(s[start..i].to_vec());
                    }
                    class_count = 0;
                    state = 0;
                }
            } else if is_space(c) || c == b'{' || c == b',' {
                if state == 1 {
                    if s[start] == b'.' {
                        self.styles.push(Style { name: s[start..i].to_vec(), description: None });
                        class_count += 1;
                    }
                    start = i + 1;
                    state = if c == b',' { 0 } else { 2 };
                }
            } else if state == 0 {
                start = i;
                state = 1;
            }
        }
    }
}
