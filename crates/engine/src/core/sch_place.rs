// Port of KiCad 10.0.8 eeschema/tools/sch_drawing_tools.cpp (DrawTable with DIALOG_TABLE_PROPERTIES::TransferDataFromWindow
// of eeschema/dialogs/dialog_table_properties.cpp, DrawRuleArea, PlaceImage), eeschema/tools/rule_area_create_helper.cpp
// (createNewRuleArea, OnComplete), and common/preview_items/polygon_geom_manager.cpp (AddPoint, updateTemporaryLines,
// build45DegLeader).

#[cfg(test)]
mod tests;

use std::path::Path;

use crate::geom::V2;
use crate::geom::eda_angle::{ANGLE_45, EdaAngle};
use crate::geom::geometry_utils::get_vector_snapped45;
use crate::geom::seg::Seg;
use crate::geom::shape_line_chain::ShapeLineChain;
use crate::geom::util::ki_round;
use crate::kiid::Kiid;
use crate::sch::bounding_box::png_size;
use crate::sch::common::{LineStyle, Stroke};
use crate::sch::items::{Bitmap, RuleArea, Table, png_ppi};
use crate::sch::screen::SchItem;
use crate::sch::shape::{Shape, ShapeKind};
use crate::sch::text::TextBox;

use super::CommandError;
use super::args::{ArgDef, ArgKind, Args};
use super::commands::CommandDef;
use super::commit::Commit;
use super::design::Item;
use super::sch_create::{DOCUMENT, NEW_ID, new_id, point_iu, screen_document};
use super::sch_edit::grid;
use super::sch_properties::convert_refs_to_kiids;

pub(super) const TABLE_ADD: CommandDef = CommandDef {
    name: "table.add",
    title: "Add table",
    description: "Draws a table as KiCad's table tool does from its first click to the cursor at the second click: \
                  a column for each 15 default text heights of width and a row for each 2 of height (at least one \
                  of each), every cell the same size, a multiple of the grid of at least 5 grid steps wide and 2 \
                  high, with the project's default text size. Then the table dialog's OK with the cell texts given: \
                  the border and the separators become solid lines of the default width.",
    args: &[
        DOCUMENT.required(),
        ArgDef::new("start", ArgKind::Point, "The first click, the table's top-left corner, in nanometres.").required(),
        ArgDef::new("end", ArgKind::Point, "The cursor at the second click, in nanometres.").required(),
        ArgDef::new("cells", ArgKind::Texts, "The cell texts row by row; the cells after the last text stay empty."),
        NEW_ID,
    ],
    kicad_actions: &["eeschema.InteractiveDrawing.drawTable"],
    run: table_add,
};

pub(super) const RULE_AREA_ADD: CommandDef = CommandDef {
    name: "rule_area.add",
    title: "Add rule area",
    description: "Draws a rule area as KiCad's rule area tool does in its default line mode: each click after the \
                  first locks in a corner and a 45-degree bend toward it, a click on the first corner closes the \
                  outline, and otherwise the last click is a double click, which closes the outline with 45-degree \
                  bends back to the first corner. The outline is then simplified. The border is dashed.",
    args: &[
        DOCUMENT.required(),
        ArgDef::new("points", ArgKind::Points, "The clicks in nanometres; at least three corners.").required(),
        NEW_ID,
    ],
    kicad_actions: &["eeschema.InteractiveDrawing.drawRuleArea"],
    run: rule_area_add,
};

pub(super) const IMAGE_ADD: CommandDef = CommandDef {
    name: "image.add",
    title: "Add image",
    description: "Places a PNG image file centred on a point at its own resolution, as KiCad's image tool does; the \
                  schematic keeps the file's bytes.",
    args: &[
        DOCUMENT.required(),
        ArgDef::new("file", ArgKind::Text, "The PNG file; a relative name is relative to the project folder.").required(),
        ArgDef::new("at", ArgKind::Point, "The centre of the image in nanometres.").required(),
        NEW_ID,
    ],
    kicad_actions: &["eeschema.InteractiveDrawing.placeImage"],
    run: image_add,
};

fn table_add(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let design = commit.design();
    let doc = screen_document(design, args.text("document"))?;
    let origin = point_iu("start", args.point("start"))?;
    let requested = point_iu("end", args.point("end"))? - origin;
    let grid = grid();
    let font_size = design.drawing.default_text_size;
    let col_count = (requested.x / (font_size * 15)).max(1);
    let row_count = (requested.y / (font_size * 2)).max(1);
    let mut cell_size = V2::new((grid * 5).max(requested.x / col_count), (grid * 2).max(requested.y / row_count));
    cell_size.x = ki_round(f64::from(cell_size.x) / f64::from(grid)) * grid;
    cell_size.y = ki_round(f64::from(cell_size.y) / f64::from(grid)) * grid;
    let texts = args.opt_texts("cells").unwrap_or(&[]);
    if texts.len() > (row_count * col_count) as usize {
        return Err(CommandError::argument("cells", format!("{} texts for a table of {row_count} rows and {col_count} columns", texts.len())));
    }
    let mut table = Table::new(0);
    table.uuid = new_id(args);
    table.column_count = col_count;
    for col in 0..col_count {
        table.column_widths.insert(col, cell_size.x);
    }
    for row in 0..row_count {
        table.row_heights.insert(row, cell_size.y);
        for col in 0..col_count {
            let mut cell = TextBox::new_cell(Kiid::random());
            cell.text.size = V2::new(font_size, font_size);
            cell.start = origin + V2::new(col * cell_size.x, row * cell_size.y);
            cell.end = cell.start + cell_size;
            if let Some(text) = texts.get(table.cells.len()) {
                cell.text.text = convert_refs_to_kiids(design, text);
            }
            table.cells.push(cell);
        }
    }
    table.border_stroke = Stroke::new(0, LineStyle::Solid);
    table.separators_stroke = Stroke::new(0, LineStyle::Solid);
    commit.add(doc, Item::Sch(SchItem::Table(table)))
}

/// `build45DegLeader`: from the last locked point to the cursor, with a 45-degree bend.
fn build_45_deg_leader(end_point: V2, last_points: &[V2]) -> Vec<V2> {
    let Some(&last_pt) = last_points.last() else { return Vec::new() };
    let line_vec = end_point - last_pt;
    if last_points.len() < 2 {
        return vec![last_pt, last_pt + get_vector_snapped45(line_vec, false)];
    }
    let line_a = EdaAngle::from_vector(line_vec);
    let prev_a = EdaAngle::from_vector(get_vector_snapped45(last_pt - last_points[last_points.len() - 2], false));
    let vertical = line_vec.y.abs() > line_vec.x.abs();
    let horizontal = line_vec.y.abs() < line_vec.x.abs();
    let ang_diff = (line_a - prev_a).normalized180().as_degrees().abs();
    let mut bend_end = ang_diff < 45.0 || (ang_diff > 90.0 && ang_diff < 135.0);
    if prev_a.normalized90() == ANGLE_45 || prev_a.normalized90() == -ANGLE_45 {
        bend_end = !bend_end;
    }
    let (dx, dy) = (line_vec.x.abs(), line_vec.y.abs());
    let mid = match (bend_end, vertical, horizontal) {
        (true, true, _) => V2::new(last_pt.x, if line_vec.y > 0 { end_point.y - dx } else { end_point.y + dx }),
        (true, _, true) => V2::new(if line_vec.x > 0 { end_point.x - dy } else { end_point.x + dy }, last_pt.y),
        (false, true, _) => V2::new(end_point.x, if line_vec.y > 0 { last_pt.y + dx } else { last_pt.y - dx }),
        (false, _, true) => V2::new(if line_vec.x > 0 { last_pt.x + dy } else { last_pt.x - dy }, end_point.y),
        _ => end_point,
    };
    vec![last_pt, mid, end_point]
}

/// `POLYGON_GEOM_MANAGER` in its 45-degree leader mode.
#[derive(Default)]
struct PolygonGeom {
    locked: Vec<V2>,
    leader: Vec<V2>,
    loop_pts: Vec<V2>,
}

impl PolygonGeom {
    /// `updateTemporaryLines`.
    fn update_temporary_lines(&mut self, end_point: V2) {
        self.leader = build_45_deg_leader(end_point, &self.locked);
        let reversed: Vec<V2> = self.locked.iter().rev().copied().collect();
        self.loop_pts = build_45_deg_leader(end_point, &reversed).into_iter().rev().collect();
    }

    /// `AddPoint`: the end of the leader, or the cursor for the first point. `SHAPE_LINE_CHAIN::Append` skips a point
    /// equal to the last one.
    fn add_point(&mut self, point: V2) {
        let new_points = match self.leader[..] {
            [.., bend, end] => vec![bend, end],
            _ => vec![point],
        };
        for new_point in new_points {
            if self.locked.last() != Some(&new_point) {
                self.locked.push(new_point);
            }
        }
        self.update_temporary_lines(point);
    }

    /// `RULE_AREA_CREATE_HELPER::OnComplete`: the outline of a finished polygon.
    fn outline(&self) -> Vec<V2> {
        let mut outline = ShapeLineChain::new();
        for &point in &self.locked {
            outline.append(point, false);
        }
        for &point in self.leader.iter().skip(1) {
            outline.append(point, false);
        }
        for &point in self.loop_pts.iter().skip(1).take(self.loop_pts.len().saturating_sub(2)) {
            outline.append(point, false);
        }
        outline.set_closed(true);
        outline.simplify(1);
        let count = outline.point_count();
        if count >= 3 {
            let seg = Seg::new(outline.cpoint(count - 1), outline.cpoint(1));
            if seg.line_distance(outline.cpoint(0), false) <= 1 {
                outline.remove_one(0);
            }
        }
        outline.cpoints().to_vec()
    }
}

fn rule_area_add(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let doc = screen_document(commit.design(), args.text("document"))?;
    let points: Vec<V2> = args.points("points").iter().map(|&point| point_iu("points", point)).collect::<Result<_, _>>()?;
    let mut geom = PolygonGeom::default();
    for (index, &point) in points.iter().enumerate() {
        if let Some(&first) = geom.locked.first() {
            geom.update_temporary_lines(point);
            if first == point {
                if index + 1 != points.len() {
                    return Err(CommandError::argument("points", format!("point {index} closes the outline; no point may follow it")));
                }
                break;
            }
        }
        geom.add_point(point);
    }
    if geom.locked.len() < 3 {
        return Err(CommandError::argument("points", "a rule area needs at least three corners".to_string()));
    }
    let mut polyline = Shape::new(ShapeKind::Poly, new_id(args));
    polyline.points = geom.outline();
    polyline.stroke = Stroke::new(0, LineStyle::Dash);
    let area = RuleArea { polyline, excluded_from_sim: false, excluded_from_bom: false, excluded_from_board: false, dnp: false };
    commit.add(doc, Item::Sch(SchItem::RuleArea(area)))
}

fn image_add(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let design = commit.design();
    let doc = screen_document(design, args.text("document"))?;
    let path = Path::new(args.text("file"));
    let path = if path.is_absolute() { path.to_path_buf() } else { design.dir.join(path) };
    let refused = || CommandError::argument("file", format!("Could not load image from '{}'.", path.display()));
    let data = std::fs::read(&path).map_err(|_| refused())?;
    if !matches!(png_size(&data), Some(size) if size.x > 0 && size.y > 0) {
        return Err(refused());
    }
    let bitmap = Bitmap {
        position: point_iu("at", args.point("at"))?,
        scale: 1.0,
        uuid: new_id(args),
        ppi: png_ppi(&data),
        data,
        transform_origin_offset: V2::ZERO,
    };
    commit.add(doc, Item::Sch(SchItem::Bitmap(bitmap)))
}
