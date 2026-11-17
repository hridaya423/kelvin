use std::collections::HashMap;

use kelvin_engine::settings::builtin_color_themes::default_theme;
use kelvin_engine::settings::color4d::Color4d;
use kelvin_engine::settings::layer_ids::*;

use super::layers::is_copper_layer;

const HUE: f64 = 258.0;
const COPPER_L: f64 = 0.72;
const COPPER_C: f64 = 0.13;
const INNER_HUES: [f64; 6] = [180.0, 305.0, 145.0, 215.0, 340.0, 105.0];
pub const ZONE_FILL_MIX: f64 = 0.28;
/// Text shorter on screen than this many points draws at `FAINT_TEXT_ALPHA` of its layer's alpha.
pub const READABLE_TEXT_POINTS: f64 = 5.0;
pub const FAINT_TEXT_ALPHA: f64 = 0.35;

pub fn oklch(l: f64, c: f64, h: f64) -> Color4d {
    oklcha(l, c, h, 1.0)
}

pub fn oklcha(l: f64, c: f64, h: f64, alpha: f64) -> Color4d {
    let (a, b) = (c * h.to_radians().cos(), c * h.to_radians().sin());
    let l_ = (l + 0.396_337_777_4 * a + 0.215_803_757_3 * b).powi(3);
    let m_ = (l - 0.105_561_345_8 * a - 0.063_854_172_8 * b).powi(3);
    let s_ = (l - 0.089_484_177_5 * a - 1.291_485_548 * b).powi(3);
    let r = 4.076_741_662_1 * l_ - 3.307_711_591_3 * m_ + 0.230_969_929_2 * s_;
    let g = -1.268_438_004_6 * l_ + 2.609_757_401_1 * m_ - 0.341_319_396_5 * s_;
    let bl = -0.004_196_086_3 * l_ - 0.703_418_614_7 * m_ + 1.707_614_701 * s_;
    let encode = |v: f64| {
        let v = v.clamp(0.0, 1.0);
        if v <= 0.003_130_8 { 12.92 * v } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 }
    };
    Color4d::new(encode(r), encode(g), encode(bl), alpha)
}

pub fn ground() -> Color4d {
    oklch(0.16, 0.013, HUE)
}

fn copper(layer: i32) -> Color4d {
    let hue = match layer {
        F_CU => 25.0,
        B_CU => 270.0,
        _ => INNER_HUES[((layer - IN1_CU) / 2) as usize % INNER_HUES.len()],
    };
    oklch(COPPER_L, COPPER_C, hue)
}

fn board_layer(layer: i32) -> Color4d {
    match layer {
        l if is_copper_layer(l) => copper(l),
        F_SILKS => oklch(0.9, 0.014, 95.0),
        B_SILKS => oklch(0.8, 0.035, 290.0),
        F_MASK => oklcha(0.72, 0.07, 25.0, 0.35),
        B_MASK => oklcha(0.72, 0.07, 270.0, 0.35),
        F_PASTE => oklcha(0.78, 0.025, 60.0, 0.8),
        B_PASTE => oklcha(0.78, 0.025, 250.0, 0.8),
        F_ADHES | B_ADHES => oklch(0.62, 0.1, 330.0),
        F_CRTYD | MARGIN => oklcha(0.62, 0.1, 340.0, 0.6),
        B_CRTYD => oklcha(0.6, 0.07, 195.0, 0.55),
        F_FAB => oklcha(0.52, 0.012, HUE, 0.5),
        B_FAB => oklcha(0.47, 0.035, 270.0, 0.45),
        EDGE_CUTS => oklch(0.88, 0.06, 92.0),
        DWGS_USER => oklcha(0.62, 0.01, HUE, 0.6),
        CMTS_USER => oklcha(0.6, 0.06, 270.0, 0.6),
        ECO1_USER => oklch(0.74, 0.07, 170.0),
        ECO2_USER => oklch(0.8, 0.1, 95.0),
        _ => oklcha(0.62, 0.01, HUE, 0.6),
    }
}

/// The Kelvin theme: KiCad's default theme with Kelvin's board layers, ground, holes, and marks.
pub fn theme() -> HashMap<i32, Color4d> {
    let mut theme: HashMap<i32, Color4d> = default_theme().into_iter().collect();
    for l in 0..PCB_LAYER_ID_COUNT {
        theme.insert(l, board_layer(l));
    }
    theme.insert(LAYER_PCB_BACKGROUND, ground());
    theme.insert(LAYER_PAD_PLATEDHOLES, oklch(0.13, 0.012, HUE));
    theme.insert(LAYER_VIA_HOLES, oklch(0.13, 0.012, HUE));
    theme.insert(LAYER_VIA_HOLEWALLS, oklch(0.8, 0.012, HUE));
    theme.insert(LAYER_NON_PLATEDHOLES, oklch(0.62, 0.05, 220.0));
    theme.insert(LAYER_ANCHOR, oklcha(0.82, 0.085, 232.0, 0.7));
    theme.insert(LAYER_LOCKED_ITEM_SHADOW, oklcha(0.82, 0.085, 232.0, 0.25));
    theme.insert(LAYER_POINTS, oklch(0.82, 0.085, 232.0));
    theme.insert(LAYER_BOARD_OUTLINE_AREA, oklcha(0.185, 0.011, HUE, 1.0));
    theme.insert(LAYER_DRAWINGSHEET, oklch(0.5, 0.02, HUE));
    theme.insert(LAYER_RATSNEST, oklcha(0.82, 0.085, 232.0, 0.45));
    theme.insert(NETNAMES_LAYER_ID_START, oklch(0.97, 0.006, HUE));
    theme.insert(LAYER_VIA_NETNAMES, oklcha(0.2, 0.01, HUE, 0.9));
    theme
}
