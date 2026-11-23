use std::collections::HashMap;
use std::sync::Arc;

use kelvin_engine::settings::color4d::Color4d;
use kelvin_engine::settings::layer_ids::{LAYER_SCHEMATIC_BACKGROUND, LAYER_SCHEMATIC_DRAWINGSHEET};

use super::{open, open_new, run, save_as, scene, set_palette, take_save_as};
use crate::shell::keymap::Action;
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

#[test]
fn the_editor_without_a_file_starts_with_the_empty_sheet_and_save_asks_for_the_file_name_and_names_the_sheet() {
    let mut s = State::blank();
    open_new(&mut s);
    assert!(s.ds.as_ref().expect("the editor is open").path.as_os_str().is_empty(), "the sheet has no name");
    assert!(run(&mut s, Action::Save));
    assert!(take_save_as(&mut s, &mut rune::Tx::default()), "Save asks for the file name");
    assert!(!take_save_as(&mut s, &mut rune::Tx::default()), "once");
    let dir = std::env::temp_dir().join(format!("kelvin-ds-new-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    save_as(&mut s, &dir.join("mine"));
    let file = dir.join("mine.kicad_wks");
    assert!(file.is_file(), "the sheet is written with the extension");
    assert_eq!(s.ds.as_ref().unwrap().path, file);
    assert_eq!(s.doc.project, "mine");
    assert!(run(&mut s, Action::Save));
    assert!(!take_save_as(&mut s, &mut rune::Tx::default()), "a named sheet saves without a question");
    let _ = std::fs::remove_dir_all(&dir);
}
