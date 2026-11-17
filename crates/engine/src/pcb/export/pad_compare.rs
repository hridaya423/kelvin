// Port of KiCad 10.0.8 pcbnew/pad.cpp (Compare, FlashLayer) and pcbnew/padstack.cpp (Compare of the padstack and
// its property groups).

use std::cmp::Ordering;

use crate::pcb::layer::*;
use crate::pcb::pad::{Pad, PadAttrib, ZoneLayerOverride};
use crate::pcb::padstack::*;
use crate::pcb::units::ki_round;

macro_rules! test {
    ($a:expr, $b:expr) => {
        if $a != $b {
            return ($a as i32).wrapping_sub($b as i32);
        }
    };
}

macro_rules! test_opt {
    ($a:expr, $b:expr, $v:expr) => {
        if $a.is_some() != $b.is_some() {
            return $a.is_some() as i32 - $b.is_some() as i32;
        }
        let (a, b) = ($a.map_or($v as i32, |x| x as i32), $b.map_or($v as i32, |x| x as i32));
        if a.wrapping_sub(b) != 0 {
            return a.wrapping_sub(b);
        }
    };
}

fn mode_index(mode: PadstackMode) -> i32 {
    match mode {
        PadstackMode::Normal => 0,
        PadstackMode::FrontInnerBack => 1,
        PadstackMode::Custom => 2,
    }
}

fn unconnected_index(mode: UnconnectedLayerMode) -> i32 {
    match mode {
        UnconnectedLayerMode::KeepAll => 0,
        UnconnectedLayerMode::StartEndOnly => 1,
        UnconnectedLayerMode::RemoveAll => 2,
        UnconnectedLayerMode::RemoveExceptStartAndEnd => 3,
    }
}

fn drill_shape_index(shape: DrillShape) -> i32 {
    match shape {
        DrillShape::Undefined => 0,
        DrillShape::Circle => 1,
        DrillShape::Oblong => 2,
    }
}

fn post_machining_index(mode: Option<PostMachiningMode>) -> Option<i32> {
    mode.map(|mode| match mode {
        PostMachiningMode::Counterbore => 2,
        PostMachiningMode::Countersink => 3,
    })
}

fn shape_props_compare(a: &ShapeProps, b: &ShapeProps) -> i32 {
    test!(a.shape as i32, b.shape as i32);
    test!(a.anchor_shape as i32, b.anchor_shape as i32);
    test!(a.size.x, b.size.x);
    if a.shape != PadShape::Circle && (a.shape != PadShape::Custom || a.anchor_shape != PadShape::Circle) {
        test!(a.size.y, b.size.y);
    }
    test!(a.offset.x, b.offset.x);
    test!(a.offset.y, b.offset.y);
    if (a.round_rect_radius_ratio - b.round_rect_radius_ratio).abs() > 0.0001 {
        return if a.round_rect_radius_ratio > b.round_rect_radius_ratio { 1 } else { -1 };
    }
    if (a.chamfered_rect_ratio - b.chamfered_rect_ratio).abs() > 0.0001 {
        return if a.chamfered_rect_ratio > b.chamfered_rect_ratio { 1 } else { -1 };
    }
    test!(a.chamfered_rect_positions, b.chamfered_rect_positions);
    0
}

fn copper_props_compare(a: &CopperLayerProps, b: &CopperLayerProps) -> i32 {
    let diff = shape_props_compare(&a.shape, &b.shape);
    if diff != 0 {
        return diff;
    }
    test_opt!(a.zone_connection, b.zone_connection, 0);
    test_opt!(a.thermal_spoke_width, b.thermal_spoke_width, 0);
    if a.thermal_spoke_angle.is_some() != b.thermal_spoke_angle.is_some() {
        return a.thermal_spoke_angle.is_some() as i32 - b.thermal_spoke_angle.is_some() as i32;
    }
    let (angle_a, angle_b) = (a.thermal_spoke_angle.map_or(0.0, |x| x.degrees()), b.thermal_spoke_angle.map_or(0.0, |x| x.degrees()));
    if (angle_a - angle_b).abs() > 0.001 {
        return if angle_a > angle_b { 1 } else { -1 };
    }
    test_opt!(a.thermal_gap, b.thermal_gap, 0);
    test_opt!(a.clearance, b.clearance, 0);
    test!(a.custom_shapes.len() as i32, b.custom_shapes.len() as i32);
    for (x, y) in a.custom_shapes.iter().zip(&b.custom_shapes) {
        let diff = x.shape.base.compare(&y.shape.base);
        if diff != 0 {
            return diff;
        }
    }
    0
}

struct MaskProps {
    solder_mask_margin: Option<i32>,
    solder_paste_margin: Option<i32>,
    solder_paste_margin_ratio: Option<f64>,
    has_solder_mask: Option<bool>,
    has_covering: Option<bool>,
    has_plugging: Option<bool>,
}

fn mask_props(padstack: &Padstack, front: bool) -> MaskProps {
    MaskProps {
        solder_mask_margin: padstack.solder_mask_margin,
        solder_paste_margin: padstack.solder_paste_margin,
        solder_paste_margin_ratio: padstack.solder_paste_margin_ratio,
        has_solder_mask: if front { padstack.front_mask } else { padstack.back_mask },
        has_covering: if front { padstack.front_covering } else { padstack.back_covering },
        has_plugging: if front { padstack.front_plugging } else { padstack.back_plugging },
    }
}

fn mask_props_compare(a: &MaskProps, b: &MaskProps) -> i32 {
    test_opt!(a.solder_mask_margin, b.solder_mask_margin, 0);
    test_opt!(a.solder_paste_margin, b.solder_paste_margin, 0);
    if a.solder_paste_margin_ratio.is_some() != b.solder_paste_margin_ratio.is_some() {
        return a.solder_paste_margin_ratio.is_some() as i32 - b.solder_paste_margin_ratio.is_some() as i32;
    }
    let (ratio_a, ratio_b) = (a.solder_paste_margin_ratio.unwrap_or(0.0), b.solder_paste_margin_ratio.unwrap_or(0.0));
    if (ratio_a - ratio_b).abs() > 0.0001 {
        return if ratio_a > ratio_b { 1 } else { -1 };
    }
    test_opt!(a.has_solder_mask, b.has_solder_mask, false);
    test_opt!(a.has_covering, b.has_covering, false);
    test_opt!(a.has_plugging, b.has_plugging, false);
    0
}

fn drill_props_compare(a: &DrillProps, b: &DrillProps) -> i32 {
    test!(drill_shape_index(a.shape), drill_shape_index(b.shape));
    test!(a.size.x, b.size.x);
    if a.shape != DrillShape::Circle {
        test!(a.size.y, b.size.y);
    }
    test!(a.start.0, b.start.0);
    test!(a.end.0, b.end.0);
    test_opt!(a.is_filled, b.is_filled, false);
    test_opt!(a.is_capped, b.is_capped, false);
    0
}

fn post_machining_compare(a: &PostMachining, b: &PostMachining) -> i32 {
    test_opt!(post_machining_index(a.mode), post_machining_index(b.mode), 0);
    test!(a.size, b.size);
    test!(a.depth, b.depth);
    test!(a.angle, b.angle);
    0
}

/// `PADSTACK::Compare`. A different layer set returns the `bool` of `Seq() < Seq()`, as KiCad does.
fn padstack_compare(a: &Padstack, b: &Padstack) -> i32 {
    test!(mode_index(a.mode), mode_index(b.mode));
    if a.layer_set != b.layer_set {
        return (a.layer_set.seq().cmp(&b.layer_set.seq()) == Ordering::Less) as i32;
    }
    test!(ki_round(a.orientation.degrees() * 10.0), ki_round(b.orientation.degrees() * 10.0));
    let diff = mask_props_compare(&mask_props(a, true), &mask_props(b, true));
    if diff != 0 {
        return diff;
    }
    let diff = mask_props_compare(&mask_props(a, false), &mask_props(b, false));
    if diff != 0 {
        return diff;
    }
    test!(unconnected_index(a.unconnected_layer_mode), unconnected_index(b.unconnected_layer_mode));
    test!(a.custom_shape_in_zone_convexhull as i32, b.custom_shape_in_zone_convexhull as i32);
    for (x, y) in [(&a.drill, &b.drill), (&a.secondary_drill, &b.secondary_drill), (&a.tertiary_drill, &b.tertiary_drill)] {
        let diff = drill_props_compare(x, y);
        if diff != 0 {
            return diff;
        }
    }
    for (x, y) in [(&a.front_post_machining, &b.front_post_machining), (&a.back_post_machining, &b.back_post_machining)] {
        let diff = post_machining_compare(x, y);
        if diff != 0 {
            return diff;
        }
    }
    for layer in a.unique_layers() {
        let diff = copper_props_compare(a.copper_layer(layer), b.copper_layer(layer));
        if diff != 0 {
            return diff;
        }
    }
    0
}

fn attribute_index(attribute: PadAttrib) -> i32 {
    match attribute {
        PadAttrib::Pth => 0,
        PadAttrib::Smd => 1,
        PadAttrib::Conn => 2,
        PadAttrib::Npth => 3,
    }
}

/// `PAD::Compare`.
pub fn pad_compare(a: &Pad, b: &Pad) -> i32 {
    test!(attribute_index(a.attribute), attribute_index(b.attribute));
    padstack_compare(&a.padstack, &b.padstack)
}

/// `PAD::FlashLayer( aLayer, false )`. A plated pad that removes unconnected layers asks `CONNECTIVITY_DATA`
/// whether the layer has a connection; Kelvin answers yes.
pub fn pad_flash_layer(pad: &Pad, layer: PcbLayerId) -> bool {
    let padstack = &pad.padstack;
    if !padstack.layer_set.contains(layer) {
        return false;
    }
    let shape = &padstack.copper_layer(layer).shape;
    let drill = &padstack.drill;
    if pad.attribute == PadAttrib::Npth && layer.is_copper() {
        let centred = shape.offset.x == 0 && shape.offset.y == 0;
        if shape.shape == PadShape::Circle && drill.shape == DrillShape::Circle {
            if centred && drill.size.x >= shape.size.x {
                return false;
            }
        } else if shape.shape == PadShape::Oval && drill.shape == DrillShape::Oblong && centred && drill.size.x >= shape.size.x && drill.size.y >= shape.size.y {
            return false;
        }
    }
    if pad.attribute == PadAttrib::Pth && (layer == F_MASK || layer == B_MASK) {
        return true;
    }
    let board_layer = if Lset::of(&[F_SILKS, F_MASK, F_PASTE, F_ADHES]).contains(layer) {
        F_CU
    } else if Lset::of(&[B_SILKS, B_MASK, B_PASTE, B_ADHES]).contains(layer) {
        B_CU
    } else {
        layer
    };
    if pad.attribute == PadAttrib::Pth && board_layer.is_copper() {
        match padstack.unconnected_layer_mode {
            UnconnectedLayerMode::KeepAll => return true,
            UnconnectedLayerMode::StartEndOnly => return board_layer == drill.start || board_layer == drill.end,
            UnconnectedLayerMode::RemoveExceptStartAndEnd if board_layer.is_external_copper() => return true,
            _ => {}
        }
        if pad.zone_layer_overrides.get(&layer) == Some(&ZoneLayerOverride::ForceFlashed) {
            return true;
        }
    }
    true
}
