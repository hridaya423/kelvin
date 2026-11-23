use std::collections::HashMap;
use std::sync::Arc;

use kelvin_engine::settings::color4d::Color4d;
use kelvin_engine::settings::layer_ids::{LAYER_SCHEMATIC_BACKGROUND, LAYER_SCHEMATIC_DRAWINGSHEET};

use super::{open, scene, set_palette};
use crate::shell::State;
use crate::theme::LayerPalette;

#[test]
fn the_colours_of_the_editor_list_the_user_theme_when_there_is_one_and_the_sheet_takes_its_colours() {
    let file = std::env::temp_dir().join(format!("kelvin-ds-theme-{}.kicad_wks", std::process::id()));
    std::fs::write(&file, kelvin_engine::project::drawing_sheet::DEFAULT_DRAWING_SHEET).unwrap();
    let mut s = State::blank();
    open(&mut s, &file).expect("the drawing sheet opens");
    let _ = std::fs::remove_file(&file);
    assert_eq!(s.layer_palettes(), LayerPalette::ALL, "no user theme, the three themes");

    let background = Color4d { r: 0.1, g: 0.2, b: 0.3, a: 1.0, m_text: None };
    let line = Color4d { r: 0.9, g: 0.8, b: 0.1, a: 1.0, m_text: None };
    s.ui.user_theme = Some(Arc::new(HashMap::from([(LAYER_SCHEMATIC_BACKGROUND, background.clone()), (LAYER_SCHEMATIC_DRAWINGSHEET, line.clone())])));
    assert_eq!(s.layer_palettes().last(), Some(&LayerPalette::User), "the user theme is listed last");
    set_palette(&mut s, LayerPalette::User);
    let look = scene::look(&s);
    assert_eq!((look.background.r, look.background.g, look.background.b), (0.1, 0.2, 0.3));
    assert_eq!((look.line.r, look.line.g, look.line.b), (0.9, 0.8, 0.1));
    assert_ne!(look.page_limits.r, 0.0, "a colour that the theme lacks is the one of the KiCad theme");
}
