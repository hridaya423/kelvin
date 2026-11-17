// Port of KiCad 10.0.8 eeschema/sch_painter.cpp (draw( SCH_SHEET )) and eeschema/sch_sheet.cpp (ViewGetLayers,
// GetPenWidth, GetBodyBoundingBox).

use kelvin_engine::geom::box2::Box2I;
use kelvin_engine::geom::V2D;
use kelvin_engine::sch::format::mils_to_iu;
use kelvin_engine::sch::sheet::Sheet;
use kelvin_engine::settings::color4d::Color4d;
use kelvin_engine::settings::layer_ids::*;

use super::gal::Prim;
use super::painter::{color4d, ColorKey, Painter};
use super::settings::EXCLUDE_FROM_SIMULATION_LINE_WIDTH_MILS;
use super::text::{is_fields_layer, FieldOwner};

/// `SCH_SHEET::ViewGetLayers`.
pub const SHEET_LAYERS: [i32; 8] = [
    LAYER_DANGLING,
    LAYER_HIERLABEL,
    LAYER_SHEETNAME,
    LAYER_SHEETFILENAME,
    LAYER_SHEETFIELDS,
    LAYER_SHEET,
    LAYER_SHEET_BACKGROUND,
    LAYER_SELECTION_SHADOWS,
];

impl Painter<'_> {
    /// `SCH_SHEET::GetPenWidth`.
    fn sheet_pen_width(&self, sheet: &Sheet) -> i32 {
        if sheet.border_width > 0 { sheet.border_width } else { self.schematic.default_line_width }
    }

    /// `draw( SCH_SHEET )`.
    pub fn draw_sheet(&self, out: &mut Vec<Prim>, item: usize, sheet: &Sheet, layer: i32) {
        let shadows = layer == LAYER_SELECTION_SHADOWS;
        let dnp = sheet.dnp;
        let mark_exclusion = self.settings.mark_sim_exclusions && sheet.excluded_from_sim;
        if self.settings.is_printing && shadows {
            return;
        }
        if !shadows || self.settings.draw_selected_children {
            for field in &sheet.fields {
                self.draw_field(out, item, field, FieldOwner::Sheet(sheet), layer, dnp);
            }
            for pin in &sheet.pins {
                self.draw_sheet_pin(out, item, pin, layer, dnp);
            }
        }
        if is_fields_layer(layer) {
            return;
        }
        let state = self.state(sheet.uuid);
        let key = ColorKey::Sheet { border: color4d(sheet.border_color), background: color4d(sheet.background_color) };
        let pos = V2D::from(sheet.position);
        let end = V2D::from(sheet.position + sheet.size);
        if layer == LAYER_SHEET_BACKGROUND && !self.settings.print_black_and_white {
            let mut background = color4d(sheet.background_color);
            if self.settings.override_item_colors || background == Color4d::UNSPECIFIED {
                background = self.settings.layer_color(LAYER_SHEET_BACKGROUND);
            }
            if background.a > 0.0 {
                let mut gal = self.gal(out, layer, item);
                gal.fill_color = self.render_color(&key, LAYER_SHEET_BACKGROUND, state, false, false, false);
                gal.is_fill = true;
                gal.is_stroke = false;
                gal.draw_rectangle(pos, end);
            }
        }
        if layer == LAYER_SHEET || shadows {
            let mut gal = self.gal(out, layer, item);
            gal.stroke_color = self.render_color(&key, LAYER_SHEET, state, shadows, dnp, false);
            gal.is_stroke = true;
            gal.line_width = self.line_width(self.effective_pen_width(self.sheet_pen_width(sheet), false), state, shadows);
            gal.is_fill = false;
            gal.draw_rectangle(pos, end);
        }
        if mark_exclusion {
            let color = self.settings.layer_color(LAYER_EXCLUDED_FROM_SIM);
            let mut bbox = Box2I::by_corners(sheet.position, sheet.position + sheet.size);
            bbox.inflate_by(self.sheet_pen_width(sheet) / 2);
            let stroke_width = f64::from(mils_to_iu(EXCLUDE_FROM_SIMULATION_LINE_WIDTH_MILS));
            bbox.inflate_by((stroke_width * 0.5).round() as i32);
            let mut gal = self.gal(out, layer, item);
            gal.is_stroke = true;
            gal.is_fill = true;
            gal.stroke_color = color.with_alpha(0.5);
            gal.fill_color = color.with_alpha(0.5);
            let (x0, y0) = (f64::from(bbox.x()), f64::from(bbox.y()));
            let (x1, y1) = (f64::from(bbox.end().x), f64::from(bbox.end().y));
            gal.draw_segment(V2D::new(x0, y0), V2D::new(x1, y0), stroke_width);
            gal.draw_segment(V2D::new(x1, y0), V2D::new(x1, y1), stroke_width);
            gal.draw_segment(V2D::new(x1, y1), V2D::new(x0, y1), stroke_width);
            gal.draw_segment(V2D::new(x0, y1), V2D::new(x0, y0), stroke_width);
            let offset = 2.0 * stroke_width;
            let center = V2D::new(x1, y1) + V2D::new(offset + stroke_width, -offset);
            gal.fill_color = color.with_alpha(0.1);
            gal.draw_circle(center, offset);
            gal.fill_color = color.with_alpha(0.5);
            gal.draw_curve(center + V2D::new(-offset, 0.0), center + V2D::new(0.0, offset), center + V2D::new(0.0, -offset), center + V2D::new(offset, 0.0), 1.0);
        }
    }
}
