// Port of KiCad 10.0.8 pcbnew/pcb_io/odbpp/odb_feature.cpp (FEATURES_MANAGER except InitFeatureList, ODB_FEATURE
// and its records, ODB_SURFACE_DATA).

use std::collections::{BTreeMap, HashMap};

use crate::geom::corner_strategy::CornerStrategy;
use crate::geom::shape::ErrorLoc;
use crate::geom::shape_poly_set::{Polygon, ShapePolySet};
use crate::geom::V2;
use crate::pcb::board::Board;
use crate::pcb::layer::*;
use crate::pcb::pad::{Pad, RECT_CHAMFER_BOTTOM_LEFT, RECT_CHAMFER_BOTTOM_RIGHT, RECT_CHAMFER_TOP_LEFT, RECT_CHAMFER_TOP_RIGHT};
use crate::pcb::padstack::PadShape;
use crate::pcb::shape::{EdaShape, FillType, ShapeType, ARC_HIGH_DEF};
use crate::pcb::shape_geom::geom_angle;
use crate::pcb::trigo::{EdaAngle, ANGLE_0, ANGLE_360};
use crate::pcb::units::ki_round;

use super::attribute::{write_record_attributes, Attr, AttrManager, RecordAttributes};
use super::super::ipc2581::shape_poly_set;
use super::util::{CheckOnce, Units};

const RECT_CHAMFER_ALL: i32 = RECT_CHAMFER_TOP_LEFT | RECT_CHAMFER_TOP_RIGHT | RECT_CHAMFER_BOTTOM_LEFT | RECT_CHAMFER_BOTTOM_RIGHT;

/// `ODB_SURFACE_DATA`: each contour starts with its last point, as the record's start.
pub struct SurfaceData {
    polygons: Vec<Vec<V2>>,
}

fn closed_contour(points: &[V2]) -> Vec<V2> {
    let mut contour = Vec::with_capacity(points.len() + 1);
    contour.push(*points.last().expect("a contour has points"));
    contour.extend_from_slice(points);
    contour
}

impl SurfaceData {
    /// `ODB_SURFACE` and `OUTLINE_CONTOUR`: `None` for an outline of fewer than three points.
    pub fn new(polygon: &Polygon, fill: FillType) -> Option<SurfaceData> {
        if polygon.is_empty() || polygon[0].point_count() < 3 {
            return None;
        }
        let mut polygons = vec![closed_contour(polygon[0].cpoints())];
        if fill != FillType::NoFill {
            for (ii, hole) in polygon.iter().enumerate().skip(1) {
                if hole.point_count() < 3 {
                    continue;
                }
                if polygons.len() <= ii {
                    polygons.resize(ii + 1, Vec::new());
                }
                polygons[ii].extend(closed_contour(hole.cpoints()));
            }
        }
        Some(SurfaceData { polygons })
    }

    pub fn write(&self, out: &mut String, units: &Units) {
        let mut is_island = CheckOnce::new();
        for contour in &self.polygons {
            let Some(&last) = contour.last() else { continue };
            let (x, y) = units.add_xy(last);
            out.push_str(&format!("OB {x} {y} {}\n", if is_island.first() { "I" } else { "H" }));
            for &point in contour {
                let (x, y) = units.add_xy(point);
                out.push_str(&format!("OS {x} {y}\n"));
            }
            out.push_str("OE\n");
        }
    }
}

type Xy = (String, String);

enum Record {
    Line { start: Xy, end: Xy, symbol: u32 },
    Arc { start: Xy, end: Xy, center: Xy, symbol: u32, clockwise: bool },
    Pad { center: Xy, symbol: u32, angle: EdaAngle, mirror: bool },
    Surface(Option<SurfaceData>),
}

struct Feature {
    record: Record,
    attributes: RecordAttributes,
}

/// `FEATURES_MANAGER`.
pub struct FeaturesManager {
    pub units: Units,
    pub layer_name: String,
    symbols: HashMap<String, u32>,
    all_symbols: BTreeMap<u32, String>,
    features: Vec<Feature>,
    attributes: AttrManager,
}

impl FeaturesManager {
    pub fn new(units: Units, layer_name: &str) -> FeaturesManager {
        FeaturesManager {
            units,
            layer_name: layer_name.to_string(),
            symbols: HashMap::new(),
            all_symbols: BTreeMap::new(),
            features: Vec::new(),
            attributes: AttrManager::default(),
        }
    }

    pub fn feature_count(&self) -> usize {
        self.features.len()
    }

    /// `AddSystemAttribute( *m_featuresList.back(), aAttr )`, when there is a feature.
    pub fn add_attribute_to_last(&mut self, attr: Attr) {
        if let Some(feature) = self.features.last_mut() {
            self.attributes.add_system_attribute(&mut feature.attributes, attr);
        }
    }

    fn symbol_index(&mut self, key: String) -> u32 {
        if let Some(&index) = self.symbols.get(&key) {
            return index;
        }
        let index = self.all_symbols.len() as u32;
        self.symbols.insert(key.clone(), index);
        self.all_symbols.insert(index, key);
        index
    }

    fn sym(&self, value: f64) -> String {
        self.units.sym_double2string(value)
    }

    fn circle_symbol(&mut self, diameter: f64) -> u32 {
        let key = format!("r{}", self.sym(diameter));
        self.symbol_index(key)
    }

    fn push(&mut self, record: Record) {
        self.features.push(Feature { record, attributes: RecordAttributes::new() });
    }

    fn push_pad(&mut self, center: V2, symbol: u32, angle: EdaAngle, mirror: bool) {
        let center = self.units.add_xy(center);
        self.push(Record::Pad { center, symbol, angle, mirror });
    }

    pub fn add_feature_line(&mut self, start: V2, end: V2, width: i64) {
        let symbol = self.circle_symbol(width as f64);
        let (start, end) = (self.units.add_xy(start), self.units.add_xy(end));
        self.push(Record::Line { start, end, symbol });
    }

    fn add_feature_arc(&mut self, start: V2, end: V2, center: V2, width: i64, clockwise: bool) {
        let symbol = self.circle_symbol(width as f64);
        let (start, end, center) = (self.units.add_xy(start), self.units.add_xy(end), self.units.add_xy(center));
        self.push(Record::Arc { start, end, center, symbol, clockwise });
    }

    pub fn add_feature_surface(&mut self, polygon: &Polygon, fill: FillType) {
        self.push(Record::Surface(SurfaceData::new(polygon, fill)));
    }

    pub fn add_contour(&mut self, poly_set: &ShapePolySet, outline: i32, fill: FillType) -> bool {
        if poly_set.outline_count() < outline + 1 {
            return false;
        }
        self.add_feature_surface(poly_set.cpolygon(outline), fill);
        true
    }

    fn add_poly_set_outlines(&mut self, poly_set: &ShapePolySet, width: i64) {
        for ii in 0..poly_set.outline_count() {
            let outline = poly_set.coutline(ii);
            for jj in 0..outline.segment_count() {
                let seg = outline.csegment(jj);
                self.add_feature_line(seg.a, seg.b, width);
            }
        }
    }

    /// `AddShape( const PCB_SHAPE&, aLayer )`.
    pub fn add_shape(&mut self, board: &Board, shape: &EdaShape, layer: PcbLayerId) {
        let stroke_width = shape.width();
        match shape.shape {
            ShapeType::Circle => {
                let diameter = shape.radius() as i64 * 2;
                let inner_diameter = diameter - stroke_width as i64;
                let outer = self.sym((diameter + stroke_width as i64) as f64);
                let symbol = if shape.is_solid_fill() || inner_diameter <= 0 {
                    self.symbol_index(format!("r{outer}"))
                } else {
                    let inner = self.sym(inner_diameter as f64);
                    self.symbol_index(format!("donut_r{outer}x{inner}"))
                };
                self.push_pad(shape.start, symbol, ANGLE_0, false);
            }
            ShapeType::Rectangle => {
                if shape.is_solid_fill() {
                    let width = (shape.end.x - shape.start.x).abs();
                    let height = (shape.end.y - shape.start.y).abs();
                    let center = V2::new(
                        shape.start.x + ((shape.end.x - shape.start.x) as f64 / 2.0) as i32,
                        shape.start.y + ((shape.end.y - shape.start.y) as f64 / 2.0) as i32,
                    );
                    let key = format!("rect{}x{}", self.sym(width as f64), self.sym(height as f64));
                    let symbol = self.symbol_index(key);
                    self.push_pad(center, symbol, ANGLE_0, false);
                }
                if stroke_width > 0 {
                    let corners = shape.rect_corners();
                    for ii in 0..corners.len() {
                        self.add_feature_line(corners[ii], corners[(ii + 1) % corners.len()], stroke_width as i64);
                    }
                }
            }
            ShapeType::Poly => {
                let mask_min_thickness = if layer == F_MASK || layer == B_MASK { stroke_width } else { 0 };
                let max_error = board.design.max_error;
                let mut poly_set;
                if mask_min_thickness == 0 {
                    poly_set = shape_poly_set(&shape.poly);
                    poly_set.fracture(true);
                } else {
                    let mut initial = ShapePolySet::new();
                    shape.transform_shape_to_polygon(&mut initial, 0, max_error, ErrorLoc::Outside, false);
                    poly_set = ShapePolySet::new();
                    shape.transform_shape_to_polygon(&mut poly_set, mask_min_thickness / 2 - 1, max_error, ErrorLoc::Outside, false);
                    poly_set.simplify();
                    poly_set.deflate(mask_min_thickness / 2 - 1, CornerStrategy::ChamferAllCorners, max_error);
                    poly_set.boolean_add(&initial);
                    poly_set.fracture(true);
                }
                if shape.is_solid_fill() {
                    for ii in 0..poly_set.outline_count() {
                        self.add_contour(&poly_set, ii, FillType::FilledShape);
                        if stroke_width != 0 {
                            let outline = poly_set.coutline(ii);
                            for jj in 0..outline.segment_count() {
                                let seg = outline.csegment(jj);
                                self.add_feature_line(seg.a, seg.b, stroke_width as i64);
                            }
                        }
                    }
                } else {
                    self.add_poly_set_outlines(&poly_set, stroke_width as i64);
                }
            }
            ShapeType::Arc => {
                let mid = shape.arc_mid();
                let orient = (mid.x as f64 - shape.start.x as f64) * (shape.end.y as f64 - shape.start.y as f64)
                    - (mid.y as f64 - shape.start.y as f64) * (shape.end.x as f64 - shape.start.x as f64);
                let is_clockwise_arc = orient < 0.0;
                self.add_feature_arc(shape.start, shape.end, shape.arc_center, stroke_width as i64, !is_clockwise_arc);
            }
            ShapeType::Bezier => {
                let points = shape.bezier_points(ARC_HIGH_DEF);
                for pair in points.windows(2) {
                    self.add_feature_line(pair[0], pair[1], stroke_width as i64);
                }
            }
            ShapeType::Segment => self.add_feature_line(shape.start, shape.end, stroke_width as i64),
        }
    }

    /// `AddPadShape`. `expansion` is the mask or paste margin of `layer`, which the caller takes from the pad, or from
    /// the board-less pad that a via becomes.
    pub fn add_pad_shape(&mut self, board: &Board, pad: &Pad, flipped: bool, layer: PcbLayerId, expansion: V2) {
        let orientation = pad.padstack.orientation;
        let mirror = orientation != ANGLE_0 && flipped;
        let max_error = board.design.max_error;
        let mask_clearance = expansion.x;
        let plot_size = pad.size(layer) + expansion * 2;
        let center = pad.shape_pos(layer);
        let width = self.sym(plot_size.x.abs() as f64);
        let height = self.sym(plot_size.y.abs() as f64);
        match pad.shape(layer) {
            PadShape::Circle => {
                let symbol = self.circle_symbol(plot_size.x as f64);
                self.push_pad(center, symbol, orientation, mirror);
            }
            PadShape::Rectangle => {
                let key = if mask_clearance > 0 {
                    format!("rect{width}x{height}xr{}", self.sym(mask_clearance as f64))
                } else {
                    format!("rect{width}x{height}")
                };
                let symbol = self.symbol_index(key);
                self.push_pad(center, symbol, orientation, mirror);
            }
            PadShape::Oval => {
                let symbol = self.symbol_index(format!("oval{width}x{height}"));
                self.push_pad(center, symbol, orientation, mirror);
            }
            PadShape::RoundRect => {
                let radius = self.sym(pad.padstack.round_rect_radius(layer) as f64);
                let symbol = self.symbol_index(format!("rect{width}x{height}xr{radius}"));
                self.push_pad(center, symbol, orientation, mirror);
            }
            PadShape::ChamferedRect => {
                let props = &pad.padstack.copper_layer(layer).shape;
                let shorter_side = plot_size.x.min(plot_size.y);
                let chamfer = ki_round(props.chamfered_rect_ratio * shorter_side as f64).max(0);
                let mut key = format!("rect{width}x{height}xc{}", self.sym(chamfer as f64));
                let positions = props.chamfered_rect_positions;
                if positions != RECT_CHAMFER_ALL {
                    key.push('x');
                    for (flag, digit) in [
                        (RECT_CHAMFER_TOP_RIGHT, '1'),
                        (RECT_CHAMFER_TOP_LEFT, '2'),
                        (RECT_CHAMFER_BOTTOM_LEFT, '3'),
                        (RECT_CHAMFER_BOTTOM_RIGHT, '4'),
                    ] {
                        if positions & flag != 0 {
                            key.push(digit);
                        }
                    }
                }
                let symbol = self.symbol_index(key);
                self.push_pad(center, symbol, orientation, mirror);
            }
            PadShape::Trapezoid => {
                let mut outline = ShapePolySet::new();
                pad.transform_shape_to_polygon(&mut outline, layer, 0, max_error, ErrorLoc::Inside, max_error);
                if mask_clearance != 0 {
                    outline.inflate_with_linked_holes(expansion.x, CornerStrategy::RoundAllCorners, max_error);
                }
                for ii in 0..outline.outline_count() {
                    self.add_contour(&outline, ii, FillType::FilledShape);
                }
            }
            PadShape::Custom => {
                let mut shape = pad.merge_primitives_as_polygon(layer, max_error, ErrorLoc::Inside);
                shape.rotate(geom_angle(orientation), V2::ZERO);
                shape.move_by(center);
                if expansion != V2::ZERO {
                    shape.inflate_with_linked_holes(expansion.x.max(expansion.y), CornerStrategy::RoundAllCorners, max_error);
                }
                for ii in 0..shape.outline_count() {
                    self.add_contour(&shape, ii, FillType::FilledShape);
                }
            }
        }
    }

    fn write_feature(&self, out: &mut String, feature: &Feature) {
        let attributes = &feature.attributes;
        match &feature.record {
            Record::Line { start, end, symbol } => {
                out.push_str(&format!("L {} {} {} {} {symbol} P 0", start.0, start.1, end.0, end.1));
                write_record_attributes(out, attributes);
            }
            Record::Arc { start, end, center, symbol, clockwise } => {
                out.push_str(&format!(
                    "A {} {} {} {} {} {} {symbol} P 0 {}",
                    start.0,
                    start.1,
                    end.0,
                    end.1,
                    center.0,
                    center.1,
                    if *clockwise { "Y" } else { "N" }
                ));
                write_record_attributes(out, attributes);
            }
            Record::Pad { center, symbol, angle, mirror } => {
                out.push_str(&format!("P {} {} {symbol} P 0 ", center.0, center.1));
                if *mirror {
                    out.push_str(&format!("9 {}", self.units.double2string(angle.normalized().degrees())));
                } else {
                    out.push_str(&format!("8 {}", self.units.double2string((ANGLE_360 - *angle).normalized().degrees())));
                }
                write_record_attributes(out, attributes);
            }
            Record::Surface(data) => {
                out.push_str("S P 0");
                write_record_attributes(out, attributes);
                out.push('\n');
                if let Some(data) = data {
                    data.write(out, &self.units);
                }
                out.push_str("SE");
            }
        }
        out.push('\n');
    }

    pub fn generate_profile_features(&self) -> String {
        let mut out = format!("UNITS={}\n#\n#Num Features\n#\nF {}\n", self.units.units_str, self.features.len());
        if self.features.is_empty() {
            return out;
        }
        out.push_str("#\n#Layer features\n#\n");
        for feature in &self.features {
            self.write_feature(&mut out, feature);
        }
        out
    }

    pub fn generate_feature_file(&self) -> String {
        let mut out = format!("UNITS={}\n#\n#Num Features\n#\nF {}\n\n", self.units.units_str, self.features.len());
        if self.features.is_empty() {
            return out;
        }
        out.push_str("#\n#Feature symbol names\n#\n");
        for (n, name) in &self.all_symbols {
            out.push_str(&format!("${n} {name}\n"));
        }
        self.attributes.write_attributes(&mut out);
        out.push_str("#\n#Layer features\n#\n");
        for feature in &self.features {
            self.write_feature(&mut out, feature);
        }
        out
    }
}
