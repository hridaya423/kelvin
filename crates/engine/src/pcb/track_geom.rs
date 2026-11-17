// Port of KiCad 10.0.8 pcbnew/pcb_track.cpp (GetEffectiveShape, GetBoundingBox, IsOnLayer, IsTented, HitTest, GetSolderMaskExpansion, GetDrillValue, IsBackdrilledOrPostMachined, GetZoneLayerOverride) and pcbnew/pcb_track.h (ConditionallyFlashed), with LAYER_RANGE::Contains from include/layer_range.h.

use crate::geom::box2::Box2I;
use crate::geom::eda_angle::{EdaAngle as GeomAngle, ANGLE_0, ANGLE_360};
use crate::geom::shape::Shape as GeomShape;
use crate::geom::shape_arc::ShapeArc;
use crate::geom::shape_circle::ShapeCircle;
use crate::geom::shape_segment::ShapeSegment;
use crate::geom::trigo::{calc_arc_center, test_segment_hit};
use crate::geom::{V2, V2D, V2L};

use super::board::Board;
use super::layer::*;
use super::pad::ZoneLayerOverride;
use super::padstack::UnconnectedLayerMode;
use super::track::{Track, Via, ViaType};

/// `LAYER_RANGE::Contains`: B_Cu is the bottom of the copper stack.
pub fn layer_range_contains(start: PcbLayerId, end: PcbLayerId, test: PcbLayerId) -> bool {
    let z = |l: PcbLayerId| if l == B_CU { i32::MAX } else { l.0 };
    let (mut s, mut e) = (z(start), z(end));
    if s > e {
        std::mem::swap(&mut s, &mut e);
    }
    let t = z(test);
    t >= s && t <= e
}

pub fn is_solder_mask_layer(layer: PcbLayerId) -> bool {
    layer == F_MASK || layer == B_MASK
}

impl Track {
    pub fn is_arc(&self) -> bool {
        self.mid.is_some()
    }

    /// `PCB_TRACK::IsOnLayer`.
    pub fn is_on_layer(&self, layer: PcbLayerId) -> bool {
        layer == self.layer
            || (self.has_solder_mask && ((layer == F_MASK && self.layer == F_CU) || (layer == B_MASK && self.layer == B_CU)))
    }

    /// `PCB_TRACK::GetSolderMaskExpansion` without custom rules.
    pub fn solder_mask_expansion(&self, board: &Board) -> i32 {
        let mut margin = self.local_solder_mask_margin.unwrap_or(board.design.solder_mask_expansion);
        if margin < 0 {
            margin = margin.max(-self.width / 2);
        }
        margin
    }

    /// `PCB_TRACK::GetEffectiveShape` and `PCB_ARC::GetEffectiveShape`.
    pub fn effective_shape(&self, layer: PcbLayerId, board: &Board) -> GeomShape {
        let mut width = self.width;
        if is_solder_mask_layer(layer) {
            width += 2 * self.solder_mask_expansion(board);
        }
        if let Some(mid) = self.mid {
            let arc = ShapeArc::new(self.start, mid, self.end, width);
            if !arc.is_effective_line() {
                return GeomShape::Arc(arc);
            }
        }
        GeomShape::Segment(ShapeSegment::new(self.start, self.end, width))
    }

    /// `PCB_TRACK::GetBoundingBox` for a segment or an arc.
    pub fn bounding_box(&self, board: &Board) -> Box2I {
        let radius = (self.width + 1) / 2;
        let (mut xmin, mut ymin, mut xmax, mut ymax);
        if self.is_arc() {
            let bbox = self.effective_shape(UNDEFINED_LAYER, board).as_ref().bbox(0);
            (xmin, xmax, ymin, ymax) = (bbox.left(), bbox.right(), bbox.top(), bbox.bottom());
        } else {
            ymax = self.start.y.max(self.end.y);
            xmax = self.start.x.max(self.end.x);
            ymin = self.start.y.min(self.end.y);
            xmin = self.start.x.min(self.end.x);
        }
        ymax += radius;
        xmax += radius;
        ymin -= radius;
        xmin -= radius;
        box2i_safe(V2::new(xmin, ymin), V2L::new(xmax as i64 - xmin as i64 + 1, ymax as i64 - ymin as i64 + 1))
    }

    /// `PCB_TRACK::HitTest` and `PCB_ARC::HitTest` for a point.
    pub fn hit_test(&self, position: V2, accuracy: i32) -> bool {
        let Some(mid) = self.mid else {
            return test_segment_hit(position, self.start, self.end, accuracy + self.width / 2);
        };
        let max_dist = accuracy as f64 + self.width as f64 / 2.0;
        if self.start.distance(position) <= max_dist || self.end.distance(position) <= max_dist {
            return true;
        }
        let center = calc_arc_center(self.start, mid, self.end);
        let relpos = V2L::new(position.x as i64 - center.x as i64, position.y as i64 - center.y as i64);
        let dist = relpos.euclidean_norm();
        let radius = center.distance(self.start).min(i32::MAX as f64 / 2.0);
        if (dist as f64 - radius).abs() > max_dist {
            return false;
        }
        let angle_of = |p: V2| GeomAngle::from_vector_d(V2D::new(p.x as f64 - center.x as f64, p.y as f64 - center.y as f64));
        let arc_angle = (angle_of(mid) - angle_of(self.start)).normalized180() + (angle_of(self.end) - angle_of(mid)).normalized180();
        let arc_angle_start = angle_of(self.start).normalized();
        let hittest = (GeomAngle::from_vector_d(V2D::new(relpos.x as f64, relpos.y as f64)) - arc_angle_start).normalized();
        if arc_angle < ANGLE_0 {
            return hittest >= ANGLE_360 + arc_angle;
        }
        hittest <= arc_angle
    }
}

/// `BOX2ISafe`: a box whose size is clamped to the int range.
fn box2i_safe(pos: V2, size: V2L) -> Box2I {
    let clamp = |v: i64| v.clamp(i32::MIN as i64, i32::MAX as i64);
    Box2I::new(pos, V2L::new(clamp(size.x), clamp(size.y)))
}

impl Via {
    pub fn top_layer(&self) -> PcbLayerId {
        self.padstack.drill.start
    }

    pub fn bottom_layer(&self) -> PcbLayerId {
        self.padstack.drill.end
    }

    /// `PCB_VIA::GetWidth( aLayer )`.
    pub fn width(&self, layer: PcbLayerId) -> i32 {
        self.padstack.copper_layer(layer).shape.size.x
    }

    /// `PCB_VIA::IsTented`.
    pub fn is_tented(&self, layer: PcbLayerId, board: &Board) -> bool {
        if super::padstack::is_front_layer(layer) {
            self.padstack.front_mask.unwrap_or(board.design.tent_vias_front)
        } else {
            self.padstack.back_mask.unwrap_or(board.design.tent_vias_back)
        }
    }

    /// `PCB_VIA::IsOnLayer`.
    pub fn is_on_layer(&self, layer: PcbLayerId, board: &Board) -> bool {
        let drill = &self.padstack.drill;
        if layer.is_copper() && layer_range_contains(drill.start, drill.end, layer) {
            return true;
        }
        if layer == F_MASK {
            return drill.start == F_CU && !self.is_tented(F_MASK, board);
        }
        if layer == B_MASK {
            return drill.end == B_CU && !self.is_tented(B_MASK, board);
        }
        false
    }

    /// `PCB_VIA::GetLayerSet`.
    pub fn board_layer_set(&self, board: &Board) -> Lset {
        self.layer_set(board.copper_layer_count, board.design.tent_vias_front, board.design.tent_vias_back)
    }

    /// `PCB_VIA::ConditionallyFlashed`.
    pub fn conditionally_flashed(&self, layer: PcbLayerId) -> bool {
        match self.padstack.unconnected_layer_mode {
            UnconnectedLayerMode::KeepAll => false,
            UnconnectedLayerMode::RemoveAll => true,
            UnconnectedLayerMode::RemoveExceptStartAndEnd | UnconnectedLayerMode::StartEndOnly => {
                layer != self.padstack.drill.start && layer != self.padstack.drill.end
            }
        }
    }

    /// `PCB_VIA::GetZoneLayerOverride`: the file holds only forced-flashed layers.
    pub fn zone_layer_override(&self, layer: PcbLayerId) -> ZoneLayerOverride {
        if self.flashed_layers.contains(layer) { ZoneLayerOverride::ForceFlashed } else { ZoneLayerOverride::None }
    }

    /// `PCB_VIA::GetDrillValue`. An unset drill takes KiCad's default net class drill, because the project's net classes are not read.
    pub fn drill_value_or_default(&self) -> i32 {
        let drill = self.padstack.drill.size.x;
        if drill > 0 {
            drill
        } else if self.via_type == ViaType::Micro {
            100_000
        } else {
            300_000
        }
    }

    /// `PCB_VIA::IsBackdrilledOrPostMachined`. Post-machining needs the stackup's layer distances; no corpus via has it.
    pub fn is_backdrilled_or_post_machined(&self, layer: PcbLayerId) -> bool {
        if !layer.is_copper() {
            return false;
        }
        [&self.padstack.secondary_drill, &self.padstack.tertiary_drill].iter().any(|d| {
            d.size.x > 0 && d.start != UNDEFINED_LAYER && d.end != UNDEFINED_LAYER && layer_range_contains(d.start, d.end, layer)
        })
    }

    /// `PCB_VIA::GetEffectiveShape` for a layer whose flashing the caller has decided.
    pub fn effective_shape(&self, layer: PcbLayerId, flash: bool) -> ShapeCircle {
        if layer != UNDEFINED_LAYER && self.is_backdrilled_or_post_machined(layer) {
            let ps = &self.padstack;
            let mut hole_size = 0;
            if ps.front_post_machining.mode.is_some() {
                hole_size = hole_size.max(ps.front_post_machining.size);
            }
            if ps.back_post_machining.mode.is_some() {
                hole_size = hole_size.max(ps.back_post_machining.size);
            }
            if ps.secondary_drill.start != UNDEFINED_LAYER && ps.secondary_drill.end != UNDEFINED_LAYER {
                hole_size = hole_size.max(ps.secondary_drill.size.x);
            }
            let radius = if hole_size > 0 { hole_size / 2 } else { self.drill_value_or_default() / 2 };
            return ShapeCircle::new(self.pos, radius);
        }
        if !flash {
            return ShapeCircle::new(self.pos, self.drill_value_or_default() / 2);
        }
        let width = if layer == UNDEFINED_LAYER {
            self.padstack.unique_layers().into_iter().map(|l| self.width(l)).max().unwrap_or(0) / 2
        } else {
            self.width(self.padstack.effective_layer_for(layer)) / 2
        };
        ShapeCircle::new(self.pos, width)
    }

    /// `PCB_VIA::GetBoundingBox`.
    pub fn bounding_box(&self) -> Box2I {
        let widest = self.padstack.unique_layers().into_iter().map(|l| self.width(l)).fold(0, i32::max);
        let radius = (widest + 1) / 2;
        let (xmin, ymin) = (self.pos.x - radius, self.pos.y - radius);
        let (xmax, ymax) = (self.pos.x + radius, self.pos.y + radius);
        box2i_safe(V2::new(xmin, ymin), V2L::new(xmax as i64 - xmin as i64 + 1, ymax as i64 - ymin as i64 + 1))
    }

    /// `PCB_VIA::HitTest` for a point.
    pub fn hit_test(&self, position: V2, accuracy: i32) -> bool {
        self.padstack.unique_layers().into_iter().any(|l| {
            let max_dist = (accuracy + self.width(l) / 2) as f64;
            let dx = position.x as f64 - self.pos.x as f64;
            let dy = position.y as f64 - self.pos.y as f64;
            dx * dx + dy * dy <= max_dist * max_dist
        })
    }
}
