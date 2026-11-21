// Port of KiCad 10.0.8 eeschema/import_gfx/graphics_importer_sch.cpp and eeschema/import_gfx/graphics_importer_lib_symbol.cpp
// (MapCoordinate, MapLineWidth, MapStrokeParams, AddLine, AddCircle, AddArc, AddPolygon, AddText, AddSpline), with
// common/import_gfx/graphics_importer.cpp (setupSplineOrLine).

use crate::font::bezier::flatten;
use crate::font::geometry::V2D as FontV2D;
use crate::geom::eda_angle::EdaAngle;
use crate::geom::seg::Seg;
use crate::geom::trigo::{calc_arc_center_angle, rotate_point_d_around};
use crate::geom::util::ki_round;
use crate::geom::vector2d::{V2, V2D};
use crate::kiid::Kiid;
use crate::pcb::shape::LineStyle as PcbLineStyle;
use crate::pcb::text::{HAlign as PcbHAlign, VAlign as PcbVAlign};
use crate::sch::common::{Color, Fill, FillType, HAlign, LineStyle, Stroke, VAlign};
use crate::sch::format::IU_PER_MM;
use crate::sch::items::{Line, LineLayer};
use crate::sch::lib_symbol::LibItem;
use crate::sch::screen::SchItem;
use crate::sch::shape::{Shape, ShapeKind};
use crate::sch::text::Text;

use super::buffer::{Color4, ImportedStroke};
use super::importer::GraphicsImporter;

const ARC_LOW_DEF_MM: f64 = 0.02;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Sheet,
    Symbol { unit: i32 },
}

enum Imported {
    Line(Line),
    Shape(Shape),
    Text(Text),
}

pub struct SchImporter {
    target: Target,
    pub scale: V2D,
    pub import_offset_mm: V2D,
    pub line_width_mm: f64,
    pub messages: Vec<String>,
    items: Vec<Imported>,
}

impl SchImporter {
    pub fn new(target: Target) -> SchImporter {
        SchImporter { target, scale: V2D::new(1.0, 1.0), import_offset_mm: V2D::new(0.0, 0.0), line_width_mm: 1.0, messages: Vec::new(), items: Vec::new() }
    }

    pub fn into_sheet_items(self) -> Vec<SchItem> {
        self.items
            .into_iter()
            .map(|item| match item {
                Imported::Line(line) => SchItem::Line(line),
                Imported::Shape(shape) => SchItem::Shape(shape),
                Imported::Text(text) => SchItem::Text(text),
            })
            .collect()
    }

    pub fn into_symbol_items(self) -> Vec<LibItem> {
        self.items
            .into_iter()
            .filter_map(|item| match item {
                Imported::Shape(shape) => Some(LibItem::Shape(shape)),
                Imported::Text(text) => Some(LibItem::Text(text)),
                Imported::Line(_) => None,
            })
            .collect()
    }

    fn unit(&self) -> i32 {
        match self.target {
            Target::Sheet => 0,
            Target::Symbol { unit } => unit,
        }
    }

    fn import_scaling_factor(&self) -> V2D {
        self.scale * IU_PER_MM
    }

    fn map_coordinate(&self, coordinate: V2D) -> V2 {
        let mut coord = V2D::new(coordinate.x * self.scale.x, coordinate.y * self.scale.y);
        coord += self.import_offset_mm;
        coord = coord * IU_PER_MM;
        V2::new(ki_round(coord.x), ki_round(coord.y))
    }

    fn map_line_width(&self, line_width: f64) -> i32 {
        let factor = self.import_scaling_factor();
        let scale = (factor.x.abs() + factor.y.abs()) * 0.5;
        if line_width <= 0.0 {
            return (self.line_width_mm * scale) as i32;
        }
        (line_width * scale) as i32
    }

    fn map_stroke_params(&self, stroke: ImportedStroke) -> Stroke {
        let width = if stroke.width == -1.0 { -1 } else { self.map_line_width(stroke.width) };
        Stroke { width, style: line_style(stroke.style), color: color(stroke.color) }
    }

    fn new_shape(&self, kind: ShapeKind) -> Shape {
        let mut shape = Shape::new(kind, Kiid::random());
        shape.unit = self.unit();
        shape
    }

    fn append_point(points: &mut Vec<V2>, point: V2) {
        if points.last() != Some(&point) {
            points.push(point);
        }
    }

    fn add_flat_line(&mut self, start: V2, end: V2, stroke: Stroke) {
        if start == end {
            return;
        }
        match self.target {
            Target::Sheet => self.items.push(Imported::Line(Line { layer: LineLayer::Notes, start, end, stroke, uuid: Kiid::random() })),
            Target::Symbol { .. } => {
                let mut line = self.new_shape(ShapeKind::Poly);
                line.stroke = stroke;
                line.points = vec![start, end];
                self.items.push(Imported::Shape(line));
            }
        }
    }
}

fn line_style(style: PcbLineStyle) -> LineStyle {
    match style {
        PcbLineStyle::Default => LineStyle::Default,
        PcbLineStyle::Solid => LineStyle::Solid,
        PcbLineStyle::Dash => LineStyle::Dash,
        PcbLineStyle::Dot => LineStyle::Dot,
        PcbLineStyle::DashDot => LineStyle::DashDot,
        PcbLineStyle::DashDotDot => LineStyle::DashDotDot,
    }
}

fn color(color: Color4) -> Color {
    Color { r: color.r, g: color.g, b: color.b, a: color.a }
}

fn h_align(align: PcbHAlign) -> HAlign {
    match align {
        PcbHAlign::Left => HAlign::Left,
        PcbHAlign::Center => HAlign::Center,
        PcbHAlign::Right => HAlign::Right,
    }
}

fn v_align(align: PcbVAlign) -> VAlign {
    match align {
        PcbVAlign::Top => VAlign::Top,
        PcbVAlign::Center => VAlign::Center,
        PcbVAlign::Bottom => VAlign::Bottom,
    }
}

fn bezier_points(shape: &Shape, max_error: i32) -> Vec<V2> {
    let control = [shape.start, shape.bezier_c1, shape.bezier_c2, shape.end].iter().map(|p| FontV2D::new(f64::from(p.x), f64::from(p.y))).collect();
    flatten(control, f64::from(max_error)).into_iter().map(|p| V2::new(ki_round(p.x), ki_round(p.y))).collect()
}

fn setup_spline_or_line(spline: &mut Shape, accuracy: i32) -> bool {
    spline.kind = ShapeKind::Bezier;
    let mut degenerate = false;
    let s_e = Seg::new(spline.start, spline.end);
    let s_c1 = Seg::new(spline.start, spline.bezier_c1);
    let e_c2 = Seg::new(spline.end, spline.bezier_c2);
    if s_e.approx_collinear(&s_c1, 1) && s_e.approx_collinear(&e_c2, 1) {
        degenerate = true;
    }
    if !degenerate && bezier_points(spline, accuracy).len() <= 2 {
        degenerate = true;
    }
    if degenerate {
        spline.kind = ShapeKind::Poly;
        const MIN_SEG_LEN_ACCEPTABLE_NM: i32 = 20;
        if s_e.length() < MIN_SEG_LEN_ACCEPTABLE_NM {
            return false;
        }
    }
    true
}

impl GraphicsImporter for SchImporter {
    fn scale(&self) -> V2D {
        self.scale
    }

    fn import_offset_mm(&self) -> V2D {
        self.import_offset_mm
    }

    fn set_import_offset_mm(&mut self, offset: V2D) {
        self.import_offset_mm = offset;
    }

    fn millimeter_to_iu(&self) -> f64 {
        IU_PER_MM
    }

    fn report_msg(&mut self, message: String) {
        self.messages.push(message);
    }

    fn add_line(&mut self, start: V2D, end: V2D, stroke: ImportedStroke) {
        let (start, end) = (self.map_coordinate(start), self.map_coordinate(end));
        let stroke = self.map_stroke_params(stroke);
        self.add_flat_line(start, end, stroke);
    }

    fn add_circle(&mut self, center: V2D, radius: f64, stroke: ImportedStroke, filled: bool, fill_color: Color4) {
        let mut circle = self.new_shape(ShapeKind::Circle);
        circle.fill = Fill { kind: if filled { FillType::Outline } else { FillType::None }, color: color(fill_color) };
        circle.stroke = self.map_stroke_params(stroke);
        circle.start = self.map_coordinate(center);
        circle.end = self.map_coordinate(V2D::new(center.x + radius, center.y));
        self.items.push(Imported::Shape(circle));
    }

    fn add_arc(&mut self, center: V2D, start: V2D, angle: EdaAngle, stroke: ImportedStroke) {
        let mut end = start;
        let mut mid = start;
        rotate_point_d_around(&mut end, center, -angle);
        rotate_point_d_around(&mut mid, center, -angle / 2.0);
        let mut arc = self.new_shape(ShapeKind::Arc);
        arc.set_arc_geometry(self.map_coordinate(start), self.map_coordinate(mid), self.map_coordinate(end));
        let arc_center = calc_arc_center_angle(V2D::new(f64::from(arc.start.x), f64::from(arc.start.y)), V2D::new(f64::from(arc.end.x), f64::from(arc.end.y)), angle);
        let radius = (arc_center - V2D::new(f64::from(arc.start.x), f64::from(arc.start.y))).euclidean_norm();
        if radius >= f64::from(i32::MAX) / 2.0 {
            self.add_line(start, end, stroke);
            return;
        }
        arc.stroke = self.map_stroke_params(stroke);
        self.items.push(Imported::Shape(arc));
    }

    fn add_text(&mut self, origin: V2D, text: &str, height: f64, width: f64, thickness: f64, orientation: f64, h_justify: PcbHAlign, v_justify: PcbVAlign) {
        let mut item = Text::new(Kiid::random());
        item.unit = self.unit();
        item.text.text = text.to_string();
        item.text.pos = self.map_coordinate(origin);
        item.text.thickness = self.map_line_width(thickness);
        item.text.angle = orientation;
        let factor = self.import_scaling_factor();
        item.text.size.x = (width * factor.x) as i32;
        item.text.size.y = (height * factor.y) as i32;
        item.text.v_align = v_align(v_justify);
        item.text.h_align = h_align(h_justify);
        self.items.push(Imported::Text(item));
    }

    fn add_polygon(&mut self, vertices: &[V2D], stroke: ImportedStroke, filled: bool, fill_color: Color4) {
        let mut converted = Vec::new();
        for &vertex in vertices {
            SchImporter::append_point(&mut converted, self.map_coordinate(vertex));
        }
        if converted.is_empty() {
            return;
        }
        let mut polygon = self.new_shape(ShapeKind::Poly);
        if filled {
            polygon.fill.kind = if fill_color != Color4::UNSPECIFIED { FillType::Color } else { FillType::Outline };
        }
        polygon.fill.color = color(fill_color);
        polygon.points = converted.clone();
        SchImporter::append_point(&mut polygon.points, converted[0]);
        polygon.stroke = self.map_stroke_params(stroke);
        if matches!(self.target, Target::Symbol { .. }) && polygon.points.len() <= 2 {
            return;
        }
        self.items.push(Imported::Shape(polygon));
    }

    fn add_spline(&mut self, start: V2D, control1: V2D, control2: V2D, end: V2D, stroke: ImportedStroke) {
        let mut spline = self.new_shape(ShapeKind::Bezier);
        spline.stroke = self.map_stroke_params(stroke);
        spline.start = self.map_coordinate(start);
        spline.bezier_c1 = self.map_coordinate(control1);
        spline.bezier_c2 = self.map_coordinate(control2);
        spline.end = self.map_coordinate(end);
        match self.target {
            Target::Symbol { .. } => {
                if bezier_points(&spline, ki_round(ARC_LOW_DEF_MM * IU_PER_MM)).len() <= 2 {
                    self.add_line(start, end, stroke);
                    return;
                }
                self.items.push(Imported::Shape(spline));
            }
            Target::Sheet => {
                if setup_spline_or_line(&mut spline, (stroke.width / 2.0) as i32) {
                    if spline.kind == ShapeKind::Poly {
                        self.add_line(start, end, stroke);
                    } else {
                        self.items.push(Imported::Shape(spline));
                    }
                }
            }
        }
    }
}
