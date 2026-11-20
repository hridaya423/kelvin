// Port of KiCad 10.0.8 thirdparty/nanosvg/nanosvg.cpp and nanosvg.h (nsvgParse: the shapes, paths and paints that the
// importer reads; nsvg__startElement, nsvg__endElement, nsvg__imageBounds, nsvg__viewAlign, nsvg__scaleToViewbox).

mod colors;
mod parser;
mod scalar;
mod shapes;
mod xform;
mod xml;

use parser::{GradientKind, Parser};
use scalar::{parse_units, Coordinate};
use xml::Event;

pub(super) const ALIGN_MID: u8 = 0;
pub(super) const ALIGN_MIN: u8 = 1;
pub(super) const ALIGN_MAX: u8 = 2;
pub(super) const ALIGN_MEET: u8 = 0;
pub(super) const ALIGN_NONE: u8 = 1;
pub(super) const ALIGN_SLICE: u8 = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Paint {
    None,
    Color(u32),
    LinearGradient,
    RadialGradient,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FillRule {
    NonZero,
    EvenOdd,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Path {
    pub pts: Vec<f32>,
    pub closed: bool,
    pub bounds: [f32; 4],
}

#[derive(Clone, Debug, PartialEq)]
pub struct Shape {
    pub fill: Paint,
    pub stroke: Paint,
    pub stroke_width: f32,
    pub stroke_dash_array: [f32; 8],
    pub stroke_dash_count: usize,
    pub fill_rule: FillRule,
    pub visible: bool,
    pub bounds: [f32; 4],
    pub paths: Vec<Path>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Image {
    pub width: f32,
    pub height: f32,
    pub shapes: Vec<Shape>,
}

fn start_element(p: &mut Parser, name: &[u8], attrs: &[(&[u8], &[u8])]) {
    if p.defs_flag {
        match name {
            b"linearGradient" => p.parse_gradient(attrs, GradientKind::Linear),
            b"radialGradient" => p.parse_gradient(attrs, GradientKind::Radial),
            b"stop" => p.parse_gradient_stop(attrs),
            b"style" => p.style_flag = true,
            _ => {}
        }
        return;
    }
    match name {
        b"g" => {
            p.push_attr();
            p.parse_attribs(attrs);
        }
        b"path" => {
            if p.path_flag {
                return;
            }
            p.push_attr();
            shapes::parse_path(p, attrs);
            p.pop_attr();
        }
        b"rect" => {
            p.push_attr();
            shapes::parse_rect(p, attrs);
            p.pop_attr();
        }
        b"circle" => {
            p.push_attr();
            shapes::parse_circle(p, attrs);
            p.pop_attr();
        }
        b"ellipse" => {
            p.push_attr();
            shapes::parse_ellipse(p, attrs);
            p.pop_attr();
        }
        b"line" => {
            p.push_attr();
            shapes::parse_line(p, attrs);
            p.pop_attr();
        }
        b"polyline" => {
            p.push_attr();
            shapes::parse_poly(p, attrs, false);
            p.pop_attr();
        }
        b"polygon" => {
            p.push_attr();
            shapes::parse_poly(p, attrs, true);
            p.pop_attr();
        }
        b"linearGradient" => p.parse_gradient(attrs, GradientKind::Linear),
        b"radialGradient" => p.parse_gradient(attrs, GradientKind::Radial),
        b"stop" => p.parse_gradient_stop(attrs),
        b"defs" => p.defs_flag = true,
        b"svg" => shapes::parse_svg(p, attrs),
        b"style" => p.style_flag = true,
        _ => {}
    }
}

fn end_element(p: &mut Parser, name: &[u8]) {
    match name {
        b"g" => p.pop_attr(),
        b"path" => p.path_flag = false,
        b"defs" => p.defs_flag = false,
        b"style" => p.style_flag = false,
        _ => {}
    }
}

fn view_align(content: f32, container: f32, kind: u8) -> f32 {
    match kind {
        ALIGN_MIN => 0.0,
        ALIGN_MAX => container - content,
        _ => (container - content) * 0.5,
    }
}

fn scale_to_viewbox(p: &mut Parser, units: &[u8]) {
    let mut bounds = [0.0f32; 4];
    if let Some(first) = p.shapes.first() {
        bounds = first.bounds;
        for shape in &p.shapes[1..] {
            bounds = [bounds[0].min(shape.bounds[0]), bounds[1].min(shape.bounds[1]), bounds[2].max(shape.bounds[2]), bounds[3].max(shape.bounds[3])];
        }
    }
    if p.view_width == 0.0 {
        if p.width > 0.0 {
            p.view_width = p.width;
        } else {
            p.view_minx = bounds[0];
            p.view_width = bounds[2] - bounds[0];
        }
    }
    if p.view_height == 0.0 {
        if p.height > 0.0 {
            p.view_height = p.height;
        } else {
            p.view_miny = bounds[1];
            p.view_height = bounds[3] - bounds[1];
        }
    }
    let (mut updw, mut updh) = (false, false);
    if p.width == 0.0 {
        p.width = p.view_width;
        updw = true;
    }
    if p.height == 0.0 {
        p.height = p.view_height;
        updh = true;
    }
    let mut tx = -p.view_minx;
    let mut ty = -p.view_miny;
    let mut sx = if p.view_width > 0.0 { p.width / p.view_width } else { 0.0 };
    let mut sy = if p.view_height > 0.0 { p.height / p.view_height } else { 0.0 };
    let us = 1.0 / p.convert_to_pixels(Coordinate { value: 1.0, units: parse_units(units) }, 0.0, 1.0);
    if p.align_type == ALIGN_MEET || p.align_type == ALIGN_SLICE {
        let s = if p.align_type == ALIGN_MEET { sx.min(sy) } else { sx.max(sy) };
        sx = s;
        sy = s;
        if updw {
            p.width = p.view_width * sx;
        }
        if updh {
            p.height = p.view_height * sy;
        }
        tx += view_align(p.view_width * sx, p.width, p.align_x) / sx;
        ty += view_align(p.view_height * sy, p.height, p.align_y) / sy;
    }
    sx *= us;
    sy *= us;
    let avgs = (sx + sy) / 2.0;
    for shape in &mut p.shapes {
        shape.bounds = [(shape.bounds[0] + tx) * sx, (shape.bounds[1] + ty) * sy, (shape.bounds[2] + tx) * sx, (shape.bounds[3] + ty) * sy];
        for path in &mut shape.paths {
            path.bounds = [(path.bounds[0] + tx) * sx, (path.bounds[1] + ty) * sy, (path.bounds[2] + tx) * sx, (path.bounds[3] + ty) * sy];
            for pt in path.pts.chunks_exact_mut(2) {
                pt[0] = (pt[0] + tx) * sx;
                pt[1] = (pt[1] + ty) * sy;
            }
        }
        shape.stroke_width *= avgs;
        for dash in &mut shape.stroke_dash_array[..shape.stroke_dash_count] {
            *dash *= avgs;
        }
    }
}

pub fn parse(input: &[u8], units: &str, dpi: f32) -> Image {
    let mut p = Parser::new(dpi);
    for event in xml::parse_xml(input) {
        match event {
            Event::Start { name, attrs } => start_element(&mut p, name, &attrs),
            Event::End { name } => end_element(&mut p, name),
            Event::Content(text) => p.content(text),
        }
    }
    scale_to_viewbox(&mut p, units.as_bytes());
    Image { width: p.width, height: p.height, shapes: p.shapes }
}
