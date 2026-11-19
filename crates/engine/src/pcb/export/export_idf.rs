// Port of KiCad 10.0.8 pcbnew/exporters/export_idf.cpp, with the board and library file writers of utils/idftools/idf_parser.cpp (IDF3_BOARD) and idf_outlines.cpp (BOARD_OUTLINE).

use std::collections::BTreeMap;
use std::f64::consts::{FRAC_PI_2, PI};
use std::fmt::Write;
use std::path::Path;

use crate::pcb::board::Board;
use crate::pcb::board_bbox::board_edges_bbox;
use crate::pcb::footprint::{Footprint, FP_SMD, FP_THROUGH_HOLE};
use crate::pcb::item::Drawing;
use crate::pcb::layer::EDGE_CUTS;
use crate::pcb::pad::PadAttrib;
use crate::pcb::padstack::DrillShape;
use crate::pcb::shape::ShapeType;
use crate::pcb::text::FieldId;
use crate::pcb::text_vars::field_shown_text;

use super::idf_common::{compare_token, get_outline, is_line_angle, IdfDrillData, IdfOutline, IdfPoint, IdfSegment, IdfUnit, Plating, IDF_MIN_DIA_MM, IDF_THOU_TO_MM};
use super::{DateTime, ExportError, BUILD_VERSION};

const MM_PER_IU: f64 = 1.0 / 1e6;
const LINE_WIDTH: i64 = 100_000;

/// The settings of the Export IDFv3 dialog. `x_ref` and `y_ref` are the board reference point in mm.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct IdfOptions {
    pub unit: IdfUnit,
    pub x_ref: f64,
    pub y_ref: f64,
    pub include_unspecified: bool,
    pub include_dnp: bool,
}

/// The `.emn` board file and the `.emp` library file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IdfFiles {
    pub board: String,
    pub library: String,
}

/// The board reference point when the dialog sets none: the centre of the board edges, in mm.
pub fn board_reference_point(board: &Board) -> (f64, f64) {
    let centre = board_edges_bbox(board).centre();
    (f64::from(centre.x) * MM_PER_IU, f64::from(centre.y) * MM_PER_IU)
}

/// `IDF3_BOARD` as the exporter fills it: the board outline and cutouts, and the drilled holes of the board and of
/// each reference designator.
struct Idf3Board {
    user_x_off: f64,
    user_y_off: f64,
    outlines: Vec<IdfOutline>,
    drills: Vec<IdfDrillData>,
    components: BTreeMap<String, Vec<IdfDrillData>>,
}

impl Idf3Board {
    fn add_drill(&mut self, drill: IdfDrillData) {
        let ref_des = drill.drill_ref_des();
        if compare_token("BOARD", ref_des) || compare_token("PANEL", ref_des) {
            self.drills.push(drill);
        } else {
            self.components.entry(ref_des.to_string()).or_default().push(drill);
        }
    }

    /// `AddSlot`: a slot is a board cutout of two lines and two half circles. The exporter ignores a refusal.
    fn add_slot(&mut self, width: f64, length: f64, orientation: f64, x: f64, y: f64) {
        if width < IDF_MIN_DIA_MM || length < IDF_MIN_DIA_MM {
            return;
        }
        let a1 = orientation / 180.0 * PI;
        let a2 = a1 + FRAC_PI_2;
        let (d1, d2) = (length / 2.0, width / 2.0);
        let (sa1, ca1) = (a1.sin(), a1.cos());
        let (dsa2, dca2) = (d2 * a2.sin(), d2 * a2.cos());
        let c0 = IdfPoint::new(x + d1 * ca1, y + d1 * sa1);
        let c1 = IdfPoint::new(x - d1 * ca1, y - d1 * sa1);
        let pt = [
            IdfPoint::new(c0.x - dca2, c0.y - dsa2),
            IdfPoint::new(c1.x - dca2, c1.y - dsa2),
            IdfPoint::new(c1.x + dca2, c1.y + dsa2),
            IdfPoint::new(c0.x + dca2, c0.y + dsa2),
        ];
        let mut outline = IdfOutline::default();
        outline.push(IdfSegment::line(pt[0], pt[1]));
        outline.push(IdfSegment::arc(c1, pt[1], -180.0, true));
        outline.push(IdfSegment::line(pt[2], pt[3]));
        outline.push(IdfSegment::arc(c0, pt[3], -180.0, true));
        self.outlines.push(outline);
    }
}

fn point_text(point: IdfPoint, unit: IdfUnit) -> String {
    match unit {
        IdfUnit::Mm => format!("{:.5} {:.5}", point.x, point.y),
        IdfUnit::Thou => format!("{:.1} {:.1}", point.x / IDF_THOU_TO_MM, point.y / IDF_THOU_TO_MM),
    }
}

fn outline_point(out: &mut String, index: usize, point: IdfPoint, unit: IdfUnit, angle: f64) {
    let angle = if is_line_angle(angle) { "0".to_string() } else { format!("{angle:.3}") };
    let _ = writeln!(out, "{index} {} {angle}", point_text(point, unit));
}

/// `BOARD_OUTLINE::writeOutline`: the board (index 0) runs counterclockwise, a cutout clockwise; a loop that runs the
/// other way is written backwards.
fn write_outline(out: &mut String, outline: &mut IdfOutline, index: usize, unit: IdfUnit) -> Result<(), ExportError> {
    if outline.outline.len() == 1 {
        let circle = outline.outline[0];
        if !circle.is_circle() {
            return Err(ExportError { message: "bad outline (single segment item, not circle)".to_string() });
        }
        let _ = writeln!(out, "{index} {} 0", point_text(circle.start_point, unit));
        let _ = writeln!(out, "{index} {} 360", point_text(circle.end_point, unit));
        return Ok(());
    }
    let ccw = outline.is_ccw();
    let segments = &mut outline.outline;
    let Some(&front) = segments.first() else { return Ok(()) };
    if (ccw && index > 0) || (!ccw && index == 0) {
        segments[1].start_point = front.end_point;
        outline_point(out, index, front.end_point, unit, 0.0);
        outline_point(out, index, front.start_point, unit, -front.angle);
        for seg in segments[1..].iter().rev() {
            outline_point(out, index, seg.start_point, unit, -seg.angle);
        }
    } else {
        let last = segments.len() - 1;
        segments[last].end_point = front.start_point;
        outline_point(out, index, front.start_point, unit, 0.0);
        outline_point(out, index, segments[0].end_point, unit, front.angle);
        for seg in &segments[1..] {
            outline_point(out, index, seg.end_point, unit, seg.angle);
        }
    }
    Ok(())
}

/// The KiCad point `(x, y)` in IDF coordinates: millimetres, y up, from the board reference point.
fn idf_point(x: i32, y: i32, x_off: f64, y_off: f64) -> IdfPoint {
    IdfPoint::new(f64::from(x) * MM_PER_IU + x_off, (-i64::from(y)) as f64 * MM_PER_IU + y_off)
}

/// `idf_export_outline`: the board outline and its cutouts from the board's Edge.Cuts shapes, else the box of the
/// board edges.
fn idf_export_outline(board: &Board, idf: &mut Idf3Board) {
    let (off_x, off_y) = (idf.user_x_off, idf.user_y_off);
    let mut lines = Vec::new();
    for drawing in &board.drawings {
        let Drawing::Shape(shape) = drawing else { continue };
        if shape.layer != EDGE_CUTS {
            continue;
        }
        let graphic = &shape.base;
        match graphic.shape {
            ShapeType::Segment if graphic.start != graphic.end => {
                lines.push(IdfSegment::line(idf_point(graphic.start.x, graphic.start.y, off_x, off_y), idf_point(graphic.end.x, graphic.end.y, off_x, off_y)));
            }
            ShapeType::Rectangle if graphic.start != graphic.end => {
                let top = f64::from(graphic.start.y) * MM_PER_IU + off_y;
                let left = f64::from(graphic.start.x) * MM_PER_IU + off_x;
                let bottom = f64::from(graphic.end.y) * MM_PER_IU + off_y;
                let right = f64::from(graphic.end.x) * MM_PER_IU + off_x;
                let corners = [IdfPoint::new(left, top), IdfPoint::new(right, top), IdfPoint::new(right, bottom), IdfPoint::new(left, bottom)];
                for i in 0..4 {
                    lines.push(IdfSegment::line(corners[i], corners[(i + 1) % 4]));
                }
            }
            ShapeType::Arc if graphic.arc_center != graphic.start => {
                let center = idf_point(graphic.arc_center.x, graphic.arc_center.y, off_x, off_y);
                let start = idf_point(graphic.start.x, graphic.start.y, off_x, off_y);
                lines.push(IdfSegment::arc(center, start, -graphic.arc_angle().degrees(), true));
            }
            ShapeType::Circle if graphic.radius() != 0 => {
                let center = idf_point(graphic.start.x, graphic.start.y, off_x, off_y);
                let edge = IdfPoint::new(center.x - f64::from(graphic.radius()) * MM_PER_IU, center.y);
                lines.push(IdfSegment::arc(center, edge, 360.0, true));
            }
            _ => {}
        }
    }
    if !lines.is_empty() {
        let mut outline = IdfOutline::default();
        get_outline(&mut lines, &mut outline);
        if !outline.outline.is_empty() {
            idf.outlines.push(outline);
            while !lines.is_empty() {
                let mut cutout = IdfOutline::default();
                get_outline(&mut lines, &mut cutout);
                if !cutout.outline.is_empty() {
                    idf.outlines.push(cutout);
                }
            }
            return;
        }
    }
    let bbox = board_edges_bbox(board);
    let x = (i64::from(bbox.origin().x) + LINE_WIDTH / 2) as f64 * MM_PER_IU + off_x;
    let y = (i64::from(bbox.origin().y) + LINE_WIDTH / 2) as f64 * MM_PER_IU + off_y;
    let dx = (bbox.size().x - LINE_WIDTH) as f64 * MM_PER_IU;
    let dy = (bbox.size().y - LINE_WIDTH) as f64 * MM_PER_IU;
    let p = [IdfPoint::new(x, y), IdfPoint::new(x, y + dy), IdfPoint::new(x + dx, y + dy), IdfPoint::new(x + dx, y)];
    let mut outline = IdfOutline::default();
    outline.push(IdfSegment::line(p[3], p[0]));
    for i in 1..4 {
        outline.push(IdfSegment::line(p[i - 1], p[i]));
    }
    idf.outlines.push(outline);
}

fn shown_field(board: &Board, footprint: &Footprint, id: FieldId) -> String {
    let field = footprint.fields.iter().find(|field| field.id == id).expect("mandatory fields exist");
    field_shown_text(board, footprint, field, 0)
}

/// `idf_export_footprint`: the drilled holes and slots of the footprint's pads. A footprint whose shown 3D model is
/// an `.idf` component outline would also be placed; reading those files is not ported.
fn idf_export_footprint(board: &Board, footprint: &Footprint, idf: &mut Idf3Board, options: &IdfOptions) -> Result<(), ExportError> {
    let mut crefdes = shown_field(board, footprint, FieldId::Reference);
    if crefdes.is_empty() || crefdes == "~" {
        let cvalue = shown_field(board, footprint, FieldId::Value);
        crefdes = if cvalue.is_empty() || cvalue == "~" { "BOARD".to_string() } else { "NOREFDES".to_string() };
    }
    for pad in &footprint.pads {
        let drill_size = pad.padstack.drill.size;
        let oblong = pad.padstack.drill.shape == DrillShape::Oblong;
        let mut drill = f64::from(drill_size.x) * MM_PER_IU;
        let point = idf_point(pad.pos.x, pad.pos.y, idf.user_x_off, idf.user_y_off);
        if drill <= 0.0 {
            continue;
        }
        let plating = if pad.attribute == PadAttrib::Npth { Plating::Npth } else { Plating::Pth };
        let number = pad.number.as_str();
        let mounting = number.is_empty() || number == "0" || number == "~" || plating == Plating::Npth || oblong;
        let pin_type = if mounting { "MTG" } else { "PIN" };
        if oblong && drill_size.x != drill_size.y {
            let mut length = f64::from(drill_size.y) * MM_PER_IU;
            let mut angle = pad.padstack.orientation.degrees();
            if length < drill {
                std::mem::swap(&mut drill, &mut length);
            } else {
                angle += 90.0;
            }
            length -= drill;
            idf.add_slot(drill, length, angle, point.x, point.y);
        } else {
            idf.add_drill(IdfDrillData::new(drill, point.x, point.y, plating, &crefdes, pin_type));
        }
    }
    if footprint.attributes & (FP_THROUGH_HOLE | FP_SMD) == 0 && !options.include_unspecified {
        return Ok(());
    }
    if footprint.dnp_for_variant(&board.current_variant) && !options.include_dnp {
        return Ok(());
    }
    for model in footprint.models.iter().filter(|model| model.show) {
        let extension = Path::new(&model.filename).extension().and_then(|e| e.to_str()).unwrap_or("");
        if extension == "idf" || extension == "IDF" {
            return Err(ExportError {
                message: format!("{}: the 3D model {} is an IDF component outline; Kelvin does not read .idf files yet", footprint.reference(), model.filename),
            });
        }
    }
    Ok(())
}

/// `wxDateTime` as `writeBoardFile` prints it: the month counts from 0, and only the month is padded.
fn idf_date(date: &DateTime) -> String {
    format!("{:04}/{:02}/{}.{}:{}:{}", date.year, date.month - 1, date.day, date.hour, date.minute, date.second)
}

/// `PCB_EDIT_FRAME::Export_IDF3`: the `.emn` and `.emp` files of the board. `file_name` is the board file
/// (`BOARD::GetFileName`); the error is the text after KiCad's "IDF Export Failed:".
pub fn export_idf3(board: &Board, file_name: &Path, options: &IdfOptions, date: &DateTime) -> Result<IdfFiles, ExportError> {
    let mut idf = Idf3Board { user_x_off: -options.x_ref, user_y_off: options.y_ref, outlines: Vec::new(), drills: Vec::new(), components: BTreeMap::new() };
    let thickness = f64::from(board.design.board_thickness) * MM_PER_IU;
    let thickness = if thickness > 0.0 { thickness } else { 1.6 };
    let board_name = file_name.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
    let source = format!("KiCad {BUILD_VERSION}");
    idf_export_outline(board, &mut idf);
    for footprint in &board.footprints {
        idf_export_footprint(board, footprint, &mut idf, options)?;
    }
    let date = idf_date(date);
    let library = format!(".HEADER\nLIBRARY_FILE 3.0 \"Created by {source}\" {date} 1\n.END_HEADER\n\n");
    let mut out = format!(".HEADER\nBOARD_FILE 3.0 \"Created by {source}\" {date} 1\n");
    let name = if board_name.is_empty() { "BOARD WITH NO NAME" } else { &board_name };
    let _ = writeln!(out, "\"{name}\" {}", if options.unit == IdfUnit::Mm { "MM" } else { "THOU" });
    out.push_str(".END_HEADER\n\n.BOARD_OUTLINE UNOWNED\n");
    let _ = match options.unit {
        IdfUnit::Mm => writeln!(out, "{thickness:.5}"),
        IdfUnit::Thou => writeln!(out, "{:.1}", thickness / IDF_THOU_TO_MM),
    };
    for (index, outline) in idf.outlines.iter_mut().enumerate() {
        write_outline(&mut out, outline, index, options.unit)?;
    }
    out.push_str(".END_BOARD_OUTLINE\n\n.DRILLED_HOLES\n");
    for drill in idf.drills.iter().chain(idf.components.values().flatten()) {
        drill.write(&mut out, options.unit);
    }
    out.push_str(".END_DRILLED_HOLES\n\n");
    Ok(IdfFiles { board: out, library })
}

#[cfg(test)]
mod tests;
