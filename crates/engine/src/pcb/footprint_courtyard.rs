// Port of KiCad 10.0.8 pcbnew/footprint.cpp (BuildCourtyardCaches, GetCourtyard).

use std::collections::BTreeMap;

use crate::geom::corner_strategy::CornerStrategy;
use crate::geom::shape_poly_set::ShapePolySet;

use super::board_outline::convert_outline_to_polygon;
use super::footprint::Footprint;
use super::item::Drawing;
use super::layer::PcbLayerId;
use super::units::mm_to_iu;

const DEFAULT_COURTYARD_WIDTH_MM: f64 = 0.05;

/// `FOOTPRINT::GetCourtyard( aLayer )` after `BuildCourtyardCaches`. The first outline carries the most common stroke
/// width of the courtyard shapes, the smallest of equally common ones.
pub fn courtyard(footprint: &Footprint, layer: PcbLayerId) -> ShapePolySet {
    courtyard_and_flag(footprint, layer).0
}

/// `FOOTPRINT::GetCourtyard` after `BuildCourtyardCaches`, or `None` when the `MALFORMED_*_COURTYARD` flag is set.
pub fn courtyard_cache(footprint: &Footprint, layer: PcbLayerId) -> Option<ShapePolySet> {
    let (polygon, well_formed) = courtyard_and_flag(footprint, layer);
    well_formed.then_some(polygon)
}

fn courtyard_and_flag(footprint: &Footprint, layer: PcbLayerId) -> (ShapePolySet, bool) {
    let mut widths = BTreeMap::new();
    let shapes: Vec<_> = footprint
        .drawings
        .iter()
        .filter_map(|drawing| match drawing {
            Drawing::Shape(shape) if shape.layer == layer => {
                *widths.entry(shape.base.stroke.width).or_insert(0) += 1;
                Some(&shape.base)
            }
            _ => None,
        })
        .collect();
    let mut polygon = ShapePolySet::new();
    if shapes.is_empty() {
        return (polygon, true);
    }
    let max_error = mm_to_iu(0.005);
    let well_formed = convert_outline_to_polygon(&shapes, &mut polygon, max_error, max_error, mm_to_iu(0.02));
    if well_formed {
        polygon.inflate(-max_error, CornerStrategy::ChamferAcuteCorners, max_error, false);
        let mut width = 0;
        let mut count = 0;
        for (&w, &c) in &widths {
            if c > count {
                (width, count) = (w, c);
            }
        }
        if width == 0 {
            width = mm_to_iu(DEFAULT_COURTYARD_WIDTH_MM);
        }
        if polygon.outline_count() > 0 {
            polygon.outline_mut(0).set_width(width);
        }
    }
    (polygon, well_formed)
}
