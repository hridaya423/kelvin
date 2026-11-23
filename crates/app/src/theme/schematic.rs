use std::collections::HashMap;

use kelvin_engine::settings::builtin_color_themes::{classic_theme, default_theme};
use kelvin_engine::settings::color4d::Color4d;
use kelvin_engine::settings::layer_ids::*;
use rune::{Color, color, oklch};

use super::{Colors, LayerPalette};

pub fn to_color4d(c: Color) -> Color4d {
    let e = |v: f32| f64::from(color::srgb_encode(v));
    Color4d::new(e(c.r), e(c.g), e(c.b), f64::from(c.a))
}

pub fn sheet_colors(palette: LayerPalette, c: &Colors, user: Option<&HashMap<i32, Color4d>>) -> Vec<(i32, Color4d)> {
    match palette {
        LayerPalette::KiCad => default_theme(),
        LayerPalette::User => {
            let mut theme = default_theme();
            for (layer, color) in &mut theme {
                if let Some(own) = user.and_then(|user| user.get(layer)).filter(|_| (SCH_LAYER_ID_START..SCH_LAYER_ID_END).contains(layer)) {
                    *color = own.clone();
                }
            }
            theme
        }
        LayerPalette::KiCadClassic => classic_theme(),
        LayerPalette::Kelvin => kelvin(c),
    }
}

fn kelvin(c: &Colors) -> Vec<(i32, Color4d)> {
    let body = oklch(0.74, 0.025, 250.0);
    let quiet = oklch(0.6, 0.014, 258.0);
    let global = oklch(0.8, 0.07, 70.0);
    let hierarchical = oklch(0.78, 0.07, 300.0);
    let overrides = [
        (LAYER_SCHEMATIC_BACKGROUND, c.ground),
        (LAYER_WIRE, c.wire),
        (LAYER_JUNCTION, c.wire),
        (LAYER_BUS, c.bus),
        (LAYER_BUS_JUNCTION, c.bus),
        (LAYER_NOCONNECT, c.bus),
        (LAYER_DEVICE, body),
        (LAYER_PIN, body),
        (LAYER_DEVICE_BACKGROUND, oklch(0.205, 0.014, 258.0)),
        (LAYER_PINNUM, quiet),
        (LAYER_PINNAM, c.ink_muted),
        (LAYER_REFERENCEPART, c.ink),
        (LAYER_VALUEPART, c.ink_muted),
        (LAYER_FIELDS, quiet),
        (LAYER_LOCLABEL, c.ink),
        (LAYER_GLOBLABEL, global),
        (LAYER_HIERLABEL, hierarchical),
        (LAYER_INTERSHEET_REFS, quiet),
        (LAYER_NETCLASS_REFS, quiet),
        (LAYER_SHEET, oklch(0.62, 0.02, 258.0)),
        (LAYER_SHEET_BACKGROUND, Color::TRANSPARENT),
        (LAYER_SHEETNAME, c.ink),
        (LAYER_SHEETFILENAME, c.ink_muted),
        (LAYER_SHEETLABEL, hierarchical),
        (LAYER_SHEETFIELDS, quiet),
        (LAYER_NOTES, oklch(0.72, 0.05, 230.0)),
        (LAYER_PRIVATE_NOTES, oklch(0.66, 0.05, 280.0)),
        (LAYER_NOTES_BACKGROUND, Color::TRANSPARENT),
        (LAYER_SCHEMATIC_DRAWINGSHEET, oklch(0.5, 0.015, 258.0)),
        (LAYER_SCHEMATIC_PAGE_LIMITS, oklch(0.3, 0.012, 258.0)),
        (LAYER_SELECTION_SHADOWS, c.accent.alpha(0.7)),
        (LAYER_BRIGHTENED, c.accent),
        (LAYER_HOVERED, c.accent),
        (LAYER_SCHEMATIC_ANCHOR, c.accent),
        (LAYER_HIDDEN, oklch(0.45, 0.01, 258.0)),
        (LAYER_SCHEMATIC_AUX_ITEMS, c.ink_muted),
        (LAYER_EXCLUDED_FROM_SIM, oklch(0.45, 0.01, 258.0).alpha(0.95)),
        (LAYER_ERC_ERR, c.error.alpha(0.8)),
        (LAYER_ERC_WARN, c.warning.alpha(0.8)),
        (LAYER_ERC_EXCLUSION, quiet.alpha(0.8)),
        (LAYER_DNP_MARKER, c.error.alpha(0.85)),
        (LAYER_RULE_AREAS, c.error),
    ];
    let mut theme = default_theme();
    for (layer, color) in overrides {
        let color = to_color4d(color);
        match theme.iter_mut().find(|(l, _)| *l == layer) {
            Some(entry) => entry.1 = color,
            None => theme.push((layer, color)),
        }
    }
    theme
}
