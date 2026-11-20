// Port of KiCad 10.0.8 common/import_gfx/dxf_import_plugin.cpp (the entity callbacks, the units, the arbitrary axis, the
// blocks) and dxf_import_plugin.h (DXF2BRD_ENTITY_DATA, the layer, block and style helpers).

use crate::geom::bezier_curves::{Bezier, transform_ellipse_to_beziers};
use crate::geom::box2::Box2D;
use crate::geom::eda_angle::{ANGLE_0, ANGLE_180, ANGLE_360, EdaAngle};
use crate::geom::ellipse::Ellipse;
use crate::geom::matrix3x3::Matrix3x3D;
use crate::geom::trigo::rotate_point_d;
use crate::geom::vector2d::V2D;
use crate::geom::vector3::Vector3D;

use super::buffer::{Buffer, Color4, ImportedShape, ImportedStroke};
use super::tinyspline::{BSpline, BSplineType, SplineError, TS_POINT_EPSILON};
use super::dxflib::{
    ArcData, Attributes, CircleData, ControlPointData, Creation, EllipseData, Extrusion, InsertData, LineData, ObjectType, PointData, PolylineData, SplineData, VertexData,
};

const MIN_BULGE: f64 = 0.0218;

pub const DXF_IMPORT_LINEWEIGHT_BY_LAYER: i32 = -1;
pub const DXF_IMPORT_LINEWEIGHT_BY_LW_DEFAULT: i32 = -3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DxfImportUnits {
    Default,
    Inch,
    Feet,
    Mm,
    Cm,
    Meters,
    Microinches,
    Mils,
    Yards,
    Angstroms,
    Nanometers,
    Microns,
    Decimeters,
}

pub const DXF_IMPORT_UNIT_CHOICES: [(DxfImportUnits, &str); 5] = [
    (DxfImportUnits::Inch, "Inches"),
    (DxfImportUnits::Feet, "Feet"),
    (DxfImportUnits::Mm, "Millimeters"),
    (DxfImportUnits::Cm, "Centimeter"),
    (DxfImportUnits::Mils, "Mils"),
];

pub fn dxf_import_unit_from_choice(selection: i32) -> DxfImportUnits {
    usize::try_from(selection).ok().and_then(|index| DXF_IMPORT_UNIT_CHOICES.get(index)).map_or(DxfImportUnits::Default, |choice| choice.0)
}

struct ImportLayer {
    name: String,
    line_weight: i32,
}

struct ImportBlock {
    name: String,
    base_x: f64,
    base_y: f64,
    buffer: Buffer,
}

#[derive(Default)]
struct EntityData {
    entity_type: Option<ObjectType>,
    parse_status: i32,
    flag: i32,
    last_coordinate: V2D,
    polyline_start: V2D,
    bulge_vertex: f64,
    spline_degree: u32,
    spline_knots: Vec<f64>,
    spline_control_points: Vec<ControlPointData>,
}

pub struct DxfPlugin {
    x_offset: f64,
    y_offset: f64,
    default_thickness: f64,
    current_unit: DxfImportUnits,
    layers: Vec<ImportLayer>,
    blocks: Vec<ImportBlock>,
    current_block: Option<usize>,
    internal: Buffer,
    curr_entity: EntityData,
    min_x: f64,
    min_y: f64,
    max_x: f64,
    max_y: f64,
    attributes: Attributes,
    extrusion: Extrusion,
    pub messages: Vec<String>,
}

impl DxfPlugin {
    pub fn new(default_thickness_mm: f64, unit: DxfImportUnits) -> DxfPlugin {
        DxfPlugin {
            x_offset: 0.0,
            y_offset: 0.0,
            default_thickness: default_thickness_mm,
            current_unit: unit,
            layers: vec![ImportLayer { name: String::new(), line_weight: DXF_IMPORT_LINEWEIGHT_BY_LW_DEFAULT }],
            blocks: Vec::new(),
            current_block: None,
            internal: Buffer::default(),
            curr_entity: EntityData::default(),
            min_x: f64::MAX,
            min_y: f64::MAX,
            max_x: f64::MIN,
            max_y: f64::MIN,
            attributes: Attributes::default(),
            extrusion: Extrusion::default(),
            messages: Vec::new(),
        }
    }

    pub fn into_buffer(self) -> (Buffer, Vec<String>) {
        (self.internal, self.messages)
    }

    pub fn image_bbox(&self) -> Box2D {
        let mut bbox = Box2D::default();
        bbox.set_origin(V2D::new(self.min_x, self.min_y));
        bbox.set_end(V2D::new(self.max_x, self.max_y));
        bbox
    }

    fn unit_scale(&self) -> f64 {
        match self.current_unit {
            DxfImportUnits::Inch => 25.4,
            DxfImportUnits::Feet => 304.8,
            DxfImportUnits::Mm => 1.0,
            DxfImportUnits::Cm => 10.0,
            DxfImportUnits::Meters => 1000.0,
            DxfImportUnits::Microinches => 2.54e-5,
            DxfImportUnits::Mils => 0.0254,
            DxfImportUnits::Yards => 914.4,
            DxfImportUnits::Angstroms => 1.0e-7,
            DxfImportUnits::Nanometers => 1.0e-6,
            DxfImportUnits::Microns => 1.0e-3,
            DxfImportUnits::Decimeters => 100.0,
            DxfImportUnits::Default => 1.0,
        }
    }

    fn map_x(&self, x: f64) -> f64 {
        self.x_offset + x * self.unit_scale()
    }

    fn map_y(&self, y: f64) -> f64 {
        self.y_offset - y * self.unit_scale()
    }

    fn map_dim(&self, value: f64) -> f64 {
        value * self.unit_scale()
    }

    fn line_weight_to_width(&self, mut line_weight: i32, layer: usize) -> f64 {
        if line_weight == DXF_IMPORT_LINEWEIGHT_BY_LAYER {
            line_weight = self.layers[layer].line_weight;
        }
        if line_weight >= 0 { f64::from(line_weight) / 100.0 } else { self.default_thickness }
    }

    fn import_layer(&self, name: &str) -> usize {
        if name.is_empty() {
            return 0;
        }
        self.layers.iter().position(|layer| layer.name == name).unwrap_or(0)
    }

    fn current_width(&self) -> f64 {
        let layer = self.import_layer(&self.attributes.layer);
        self.line_weight_to_width(self.attributes.width, layer)
    }

    fn buffer(&mut self) -> &mut Buffer {
        match self.current_block {
            Some(index) => &mut self.blocks[index].buffer,
            None => &mut self.internal,
        }
    }

    fn update_image_limits(&mut self, point: V2D) {
        self.min_x = point.x.min(self.min_x);
        self.max_x = point.x.max(self.max_x);
        self.min_y = point.y.min(self.min_y);
        self.max_y = point.y.max(self.max_y);
    }

    fn arbitrary_axis(&self) -> Matrix3x3D {
        let direction = self.extrusion.direction;
        let arb_z = Vector3D::new(direction[0], direction[1], direction[2]).normalize();
        let arb_x = if arb_z.x.abs() < 1.0 / 64.0 && arb_z.y.abs() < 1.0 / 64.0 {
            Vector3D::new(0.0, 1.0, 0.0).cross(arb_z).normalize()
        } else {
            Vector3D::new(0.0, 0.0, 1.0).cross(arb_z).normalize()
        };
        let arb_y = arb_z.cross(arb_x).normalize();
        Matrix3x3D::from_rows(arb_x, arb_y, arb_z)
    }

    fn wcs_to_ocs(axis: &Matrix3x3D, point: Vector3D) -> Vector3D {
        *axis * point
    }

    fn ocs_to_wcs(axis: &Matrix3x3D, point: Vector3D) -> Vector3D {
        let world_x = Self::wcs_to_ocs(axis, Vector3D::new(1.0, 0.0, 0.0));
        let world_y = Self::wcs_to_ocs(axis, Vector3D::new(0.0, 1.0, 0.0));
        let world_z = Self::wcs_to_ocs(axis, Vector3D::new(0.0, 0.0, 1.0));
        Matrix3x3D::from_rows(world_x, world_y, world_z) * point
    }

    fn insert_line(&mut self, start: V2D, end: V2D, width: f64) {
        self.buffer().add_line(start, end, ImportedStroke::width(width));
        self.update_image_limits(start);
        self.update_image_limits(end);
    }

    fn insert_arc(&mut self, seg_start: V2D, seg_end: V2D, bulge: f64, width: f64) {
        let bulge = bulge.clamp(-2000.0, 2000.0);
        let ang = 4.0 * bulge.atan();
        let sp = V2D::new(seg_start.x, -seg_start.y);
        let ep = V2D::new(seg_end.x, -seg_end.y);
        let mut off_ang = (ep.y - sp.y).atan2(ep.x - sp.x);
        let d = 0.5 * ((sp.x - ep.x) * (sp.x - ep.x) + (sp.y - ep.y) * (sp.y - ep.y)).sqrt();
        let xm = (sp.x + ep.x) * 0.5;
        let ym = (sp.y + ep.y) * 0.5;
        let mut radius = d / (ang * 0.5).sin();
        if radius < 0.0 {
            radius = -radius;
        }
        let mut dh2 = radius * radius - d * d;
        if dh2 < 0.0 {
            dh2 = 0.0;
        }
        let h = dh2.sqrt();
        if ang < 0.0 {
            off_ang -= std::f64::consts::FRAC_PI_2;
        } else {
            off_ang += std::f64::consts::FRAC_PI_2;
        }
        if ang < -std::f64::consts::PI {
            off_ang += std::f64::consts::PI;
        } else if ang > std::f64::consts::PI {
            off_ang -= std::f64::consts::PI;
        }
        let cx = h * off_ang.cos() + xm;
        let cy = h * off_ang.sin() + ym;
        let center = V2D::new(cx, -cy);
        let mut angle = EdaAngle::radians(ang);
        let arc_start = if ang < 0.0 {
            V2D::new(ep.x, -ep.y)
        } else {
            angle = -angle;
            V2D::new(sp.x, -sp.y)
        };
        self.buffer().add_arc(center, arc_start, angle, ImportedStroke::width(width));
        let radius_delta = V2D::new(radius, radius);
        self.update_image_limits(center + radius_delta);
        self.update_image_limits(center - radius_delta);
    }

    fn add_ellipse_data(&mut self, data: &EllipseData) {
        let arb_axis = self.arbitrary_axis();
        let center_coords = Self::ocs_to_wcs(&arb_axis, Vector3D::new(data.cx, data.cy, data.cz));
        let major_coords = Self::ocs_to_wcs(&arb_axis, Vector3D::new(data.mx, data.my, data.mz));
        let center = V2D::new(self.map_x(center_coords.x), self.map_y(center_coords.y));
        let major = V2D::new(self.map_x(major_coords.x), self.map_y(major_coords.y));
        let mut start_angle = EdaAngle::radians(data.angle1);
        let mut end_angle = EdaAngle::radians(data.angle2);
        if start_angle > end_angle {
            end_angle += ANGLE_360;
        }
        if data.ratio == 1.0 {
            let radius = major.euclidean_norm();
            if start_angle == end_angle {
                self.add_circle_data(&CircleData { cx: data.cx, cy: data.cy, cz: data.cz, radius });
            } else {
                let major_angle = EdaAngle::from_vector_d(major);
                start_angle -= major_angle;
                end_angle -= major_angle;
                self.add_arc_data(&ArcData { cx: data.cx, cy: data.cy, cz: data.cz, radius, angle1: start_angle.as_degrees(), angle2: end_angle.as_degrees() });
            }
            return;
        }
        let mut splines: Vec<Bezier> = Vec::new();
        let ellipse = Ellipse::from_major_axis(center, major, data.ratio, start_angle, end_angle);
        transform_ellipse_to_beziers(&ellipse, &mut splines);
        let line_width = self.current_width();
        for bezier in &splines {
            self.buffer().add_spline(bezier.start, bezier.c1, bezier.c2, bezier.end, ImportedStroke::width(line_width));
        }
        self.update_image_limits(center + major);
        self.update_image_limits(center - major);
    }

    fn add_circle_data(&mut self, data: &CircleData) {
        let arb_axis = self.arbitrary_axis();
        let center_coords = Self::ocs_to_wcs(&arb_axis, Vector3D::new(data.cx, data.cy, data.cz));
        let center = V2D::new(self.map_x(center_coords.x), self.map_y(center_coords.y));
        let line_width = self.current_width();
        let radius = self.map_dim(data.radius);
        self.buffer().add_circle(center, radius, ImportedStroke::width(line_width), false, Color4::UNSPECIFIED);
        let radius_delta = V2D::new(radius, radius);
        self.update_image_limits(center + radius_delta);
        self.update_image_limits(center - radius_delta);
    }

    fn add_arc_data(&mut self, data: &ArcData) {
        let arb_axis = self.arbitrary_axis();
        let center_coords = Self::ocs_to_wcs(&arb_axis, Vector3D::new(data.cx, data.cy, data.cz));
        let center = V2D::new(self.map_x(center_coords.x), self.map_y(center_coords.y));
        let mut start_angle = EdaAngle::degrees(data.angle1);
        let mut end_angle = EdaAngle::degrees(data.angle2);
        let scale = arb_axis.scale();
        if (scale.x < 0.0) != (scale.y < 0.0) {
            start_angle = ANGLE_180 - start_angle;
            end_angle = ANGLE_180 - end_angle;
            std::mem::swap(&mut start_angle, &mut end_angle);
        }
        let mut start_point = V2D::new(data.radius, 0.0);
        rotate_point_d(&mut start_point, -start_angle);
        let arc_start = V2D::new(self.map_x(start_point.x + center_coords.x), self.map_y(start_point.y + center_coords.y));
        let mut angle = -(end_angle - start_angle);
        if angle > ANGLE_0 {
            angle -= ANGLE_360;
        }
        let line_width = self.current_width();
        self.buffer().add_arc(center, arc_start, angle, ImportedStroke::width(line_width));
        let radius = self.map_dim(data.radius);
        let radius_delta = V2D::new(radius, radius);
        self.update_image_limits(center + radius_delta);
        self.update_image_limits(center - radius_delta);
    }
}

impl Creation for DxfPlugin {
    fn set_attributes(&mut self, attributes: &Attributes) {
        self.attributes = attributes.clone();
    }

    fn set_extrusion(&mut self, extrusion: Extrusion) {
        self.extrusion = extrusion;
    }

    fn set_variable_int(&mut self, key: &str, value: i32, _code: i32) {
        if key == "$INSUNITS" {
            self.current_unit = match value {
                1 => DxfImportUnits::Inch,
                2 => DxfImportUnits::Feet,
                4 => DxfImportUnits::Mm,
                5 => DxfImportUnits::Cm,
                6 => DxfImportUnits::Meters,
                8 => DxfImportUnits::Microinches,
                9 => DxfImportUnits::Mils,
                10 => DxfImportUnits::Yards,
                11 => DxfImportUnits::Angstroms,
                12 => DxfImportUnits::Nanometers,
                13 => DxfImportUnits::Microns,
                14 => DxfImportUnits::Decimeters,
                _ => DxfImportUnits::Default,
            };
        }
    }

    fn add_layer(&mut self, name: &str, _flags: i32) {
        let mut line_weight = self.attributes.width;
        if line_weight == DXF_IMPORT_LINEWEIGHT_BY_LAYER {
            line_weight = DXF_IMPORT_LINEWEIGHT_BY_LW_DEFAULT;
        }
        self.layers.push(ImportLayer { name: name.to_string(), line_weight });
    }

    fn add_line(&mut self, data: &LineData) {
        let line_width = self.current_width();
        let start = V2D::new(self.map_x(data.x1), self.map_y(data.y1));
        let end = V2D::new(self.map_x(data.x2), self.map_y(data.y2));
        self.buffer().add_line(start, end, ImportedStroke::width(line_width));
        self.update_image_limits(start);
        self.update_image_limits(end);
    }

    fn add_polyline(&mut self, data: &PolylineData) {
        self.curr_entity = EntityData { parse_status: 1, flag: data.flags, entity_type: Some(ObjectType::Polyline), spline_degree: 1, ..EntityData::default() };
    }

    fn add_vertex(&mut self, data: &VertexData) {
        if self.curr_entity.parse_status == 0 {
            return;
        }
        let mut line_width = self.current_width();
        if data.start_width > 0.0 {
            line_width = data.start_width / 100.0;
        } else if data.end_width > 0.0 {
            line_width = data.end_width / 100.0;
        }
        let arb_axis = self.arbitrary_axis();
        let vertex_coords = Self::ocs_to_wcs(&arb_axis, Vector3D::new(data.x, data.y, data.z));
        if self.curr_entity.parse_status == 1 {
            let last = V2D::new(self.map_x(vertex_coords.x), self.map_y(vertex_coords.y));
            self.curr_entity.last_coordinate = last;
            self.curr_entity.polyline_start = last;
            self.curr_entity.bulge_vertex = data.bulge;
            self.curr_entity.parse_status = 2;
            return;
        }
        let seg_end = V2D::new(self.map_x(vertex_coords.x), self.map_y(vertex_coords.y));
        let last = self.curr_entity.last_coordinate;
        if self.curr_entity.bulge_vertex.abs() < MIN_BULGE {
            self.insert_line(last, seg_end, line_width);
        } else {
            let bulge = self.curr_entity.bulge_vertex;
            self.insert_arc(last, seg_end, bulge, line_width);
        }
        self.curr_entity.last_coordinate = seg_end;
        self.curr_entity.bulge_vertex = data.bulge;
    }

    fn end_entity(&mut self) {
        let line_width = self.current_width();
        if matches!(self.curr_entity.entity_type, Some(ObjectType::Polyline | ObjectType::LwPolyline)) && (self.curr_entity.flag & 1) != 0 {
            let (last, start, bulge) = (self.curr_entity.last_coordinate, self.curr_entity.polyline_start, self.curr_entity.bulge_vertex);
            if bulge.abs() < MIN_BULGE {
                self.insert_line(last, start, line_width);
            } else {
                self.insert_arc(last, start, bulge, line_width);
            }
        }
        if self.curr_entity.entity_type == Some(ObjectType::Spline) {
            self.insert_spline(line_width);
        }
        self.curr_entity = EntityData { spline_degree: 1, ..EntityData::default() };
    }

    fn add_spline(&mut self, data: &SplineData) {
        self.curr_entity = EntityData {
            parse_status: 1,
            flag: data.flags,
            entity_type: Some(ObjectType::Spline),
            spline_degree: data.degree as u32,
            ..EntityData::default()
        };
    }

    fn add_control_point(&mut self, data: &ControlPointData) {
        self.curr_entity.spline_control_points.push(*data);
    }

    fn add_knot(&mut self, k: f64) {
        self.curr_entity.spline_knots.push(k);
    }

    fn add_block(&mut self, name: &str, _flags: i32, bpx: f64, bpy: f64, _bpz: f64) {
        self.blocks.push(ImportBlock { name: name.to_string(), base_x: bpx, base_y: bpy, buffer: Buffer::default() });
        self.current_block = Some(self.blocks.len() - 1);
    }

    fn end_block(&mut self) {
        self.current_block = None;
    }

    fn add_insert(&mut self, data: &InsertData) {
        let Some(block) = self.blocks.iter().position(|block| !data.name.is_empty() && block.name == data.name) else { return };
        let arb_axis = self.arbitrary_axis();
        let mut rotation = Matrix3x3D::zero();
        rotation.set_rotation(-data.angle * std::f64::consts::PI / 180.0);
        let mut scale = Matrix3x3D::zero();
        scale.set_scale(V2D::new(data.sx, data.sy));
        let transform = arb_axis.mul_matrix(&rotation).mul_matrix(&scale);
        let insert_coords = Self::ocs_to_wcs(&arb_axis, Vector3D::new(data.ipx, data.ipy, data.ipz));
        let mut translation = V2D::new(self.map_x(insert_coords.x), self.map_y(insert_coords.y));
        translation -= V2D::new(self.map_x(self.blocks[block].base_x), self.map_y(self.blocks[block].base_y));
        let shapes: Vec<ImportedShape> = self.blocks[block].buffer.shapes.clone();
        for mut shape in shapes {
            shape.transform(&transform, translation);
            self.internal.add_shape(shape);
        }
    }

    fn add_point(&mut self, data: &PointData) {
        let arb_axis = self.arbitrary_axis();
        let center_coords = Self::ocs_to_wcs(&arb_axis, Vector3D::new(data.x, data.y, data.z));
        let center = V2D::new(self.map_x(center_coords.x), self.map_y(center_coords.y));
        let thickness = self.map_dim(data.thickness.max(0.01));
        self.buffer().add_circle(center, thickness, ImportedStroke::width(0.0001), true, Color4::UNSPECIFIED);
        let radius_delta = V2D::new(thickness, thickness);
        self.update_image_limits(center + radius_delta);
        self.update_image_limits(center - radius_delta);
    }

    fn add_circle(&mut self, data: &CircleData) {
        self.add_circle_data(data);
    }

    fn add_arc(&mut self, data: &ArcData) {
        self.add_arc_data(data);
    }

    fn add_ellipse(&mut self, data: &EllipseData) {
        self.add_ellipse_data(data);
    }
}

impl DxfPlugin {
    fn insert_spline(&mut self, width: f64) {
        let imax = self.curr_entity.spline_control_points.len();
        if imax < 2 {
            return;
        }
        let mut ctrlp = Vec::with_capacity(imax * 2);
        for point in &self.curr_entity.spline_control_points {
            ctrlp.push(point.x);
            ctrlp.push(point.y);
        }
        let degree = self.curr_entity.spline_degree as usize;
        let knots = &self.curr_entity.spline_knots;
        let beziers = (|| -> Result<BSpline, SplineError> {
            let mut spline = BSpline::new(imax, 2, degree, BSplineType::Clamped)?;
            spline.set_control_points(&ctrlp)?;
            spline.set_knots(knots)?;
            if spline.deg < 3 {
                spline = spline.elevate_degree(3 - spline.deg, TS_POINT_EPSILON)?;
            }
            spline.to_beziers()
        })();
        let Ok(beziers) = beziers else {
            self.messages.push("Invalid spline definition encountered".to_string());
            return;
        };
        let coords = &beziers.ctrlp;
        let order = beziers.order();
        let dim = beziers.dim;
        let num_beziers = (coords.len() / dim) / order;
        for i in 0..num_beziers {
            let ii = i * dim * order;
            let start = V2D::new(self.map_x(coords[ii]), self.map_y(coords[ii + 1]));
            let bezier_control1 = V2D::new(self.map_x(coords[ii + 2]), self.map_y(coords[ii + 3]));
            let bezier_control2 = if ii + 5 >= coords.len() { bezier_control1 } else { V2D::new(self.map_x(coords[ii + 4]), self.map_y(coords[ii + 5])) };
            let end = if ii + 7 >= coords.len() { bezier_control2 } else { V2D::new(self.map_x(coords[ii + 6]), self.map_y(coords[ii + 7])) };
            self.buffer().add_spline(start, bezier_control1, bezier_control2, end, ImportedStroke::width(width));
        }
    }
}
