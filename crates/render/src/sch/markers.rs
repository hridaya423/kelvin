// Port of KiCad 10.0.8 eeschema/sch_painter.cpp (draw( SCH_MARKER )), eeschema/sch_marker.cpp (ViewGetLayers,
// GetColorLayer, SCALING_FACTOR) and common/marker_base.cpp (MarkerShapeCorners, ShapeToPolygon).

use kelvin_engine::geom::{V2, V2D};
use kelvin_engine::kiid::Kiid;
use kelvin_engine::settings::layer_ids::*;

use super::gal::Prim;
use super::painter::{ColorKey, Painter};

/// `SCALING_FACTOR`: 0.15 mm in schematic units.
const MARKER_SCALE: i32 = 1500;

const MARKER_SHAPE_CORNERS: [(i32, i32); 9] = [(0, 0), (8, 1), (4, 3), (13, 8), (9, 9), (8, 13), (3, 4), (1, 8), (0, 0)];

/// An ERC marker on the shown sheet. `layer` is `GetColorLayer`: `LAYER_ERC_EXCLUSION` for an excluded marker, else
/// `LAYER_ERC_ERR` or `LAYER_ERC_WARN` by severity. The caller leaves out ignored markers and markers specific to
/// another sheet, as `ViewGetLayers` gives them no layer.
#[derive(Clone, Debug, PartialEq)]
pub struct ErcMarker {
    pub uuid: Kiid,
    pub position: V2,
    pub layer: i32,
}

impl Painter<'_> {
    pub fn marker_view_layers(&self, marker: &ErcMarker) -> Vec<i32> {
        let shown = match marker.layer {
            LAYER_ERC_ERR => self.settings.show_erc_errors,
            LAYER_ERC_WARN => self.settings.show_erc_warnings,
            _ => self.settings.show_erc_exclusions,
        };
        if shown { vec![marker.layer, LAYER_SELECTION_SHADOWS] } else { Vec::new() }
    }

    /// `draw( SCH_MARKER )`.
    pub fn draw_marker(&self, out: &mut Vec<Prim>, item: usize, marker: &ErcMarker, layer: i32) {
        let shadows = layer == LAYER_SELECTION_SHADOWS;
        let state = self.state(marker.uuid);
        if (self.settings.is_printing && shadows) || (shadows && !(state.brightened || state.selected)) {
            return;
        }
        let color = self.render_color(&ColorKey::Plain, marker.layer, state, shadows, false, false);
        let points: Vec<V2D> =
            MARKER_SHAPE_CORNERS.iter().map(|&(x, y)| V2D::from(marker.position + V2::new(x * MARKER_SCALE, y * MARKER_SCALE))).collect();
        let mut gal = self.gal(out, layer, item);
        gal.is_fill = !shadows;
        gal.fill_color = color.clone();
        gal.is_stroke = shadows;
        gal.line_width = self.line_width(self.effective_pen_width(0, false), state, shadows);
        gal.stroke_color = color;
        gal.draw_polygon(&points);
    }
}
