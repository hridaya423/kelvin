use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

use kelvin_engine::settings::color4d::Color4d;
use kelvin_engine::settings::layer_ids::*;
use kelvin_render::LayerId;

use super::pages::PAGES;
use crate::shell::{SHEET, State, View, open};
use crate::theme::LayerPalette;
use crate::theme::schematic::sheet_colors;

const PIC: &str = "D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro";

fn page() -> usize {
    PAGES.iter().position(|page| page.group == "Colors" && page.title == "Schematic Editor").expect("the Colors group has a Schematic Editor page")
}

fn wire_of(s: &State) -> Color4d {
    sheet_colors(s.ui.layer_colors, &s.theme.c, s.ui.user_theme.as_deref()).into_iter().find(|(layer, _)| *layer == LAYER_WIRE).expect("the theme has a wire colour").1
}

fn layer_colors(s: &State) -> Vec<String> {
    let scene = &s.canvases[SHEET].scene;
    (0..scene.layer_count() as u32).map(|layer| format!("{:?}", scene.layer_style(LayerId(layer)).color)).collect()
}

#[test]
fn the_schematic_colors_page_lists_the_layers_of_the_theme_and_a_user_colour_reaches_the_wires_of_the_sheet() {
    let mut s = State::blank();
    s.open_preferences();
    s.preferences_page(page());
    let colors = &s.preferences.as_ref().unwrap().colors;
    let names: Vec<&str> = colors.schematic.iter().map(|(_, name, _)| name.as_str()).collect();
    assert!(names.contains(&"Wires") && names.contains(&"Junctions") && names.contains(&"Background"), "the schematic layers are listed: {names:?}");
    assert!(!colors.schematic.iter().any(|(layer, _, _)| [LAYER_NOTES_BACKGROUND, LAYER_DANGLING, LAYER_NET_COLOR_HIGHLIGHT, LAYER_GROUP].contains(layer)), "the four layers that KiCad excludes are not listed");
    let before = colors.schematic.iter().find(|(layer, _, _)| *layer == LAYER_WIRE).unwrap().2.clone();
    let other = [LayerPalette::Kelvin, LayerPalette::KiCad, LayerPalette::KiCadClassic].into_iter().find(|palette| *palette != s.ui.layer_colors && sheet_colors(*palette, &s.theme.c, None).into_iter().find(|(layer, _)| *layer == LAYER_WIRE).unwrap().1 != before).unwrap();
    s.preferences_theme(other);
    let kelvin = s.preferences.as_ref().unwrap().colors.schematic.iter().find(|(layer, _, _)| *layer == LAYER_WIRE).unwrap().2.clone();
    assert_ne!(before, kelvin, "a theme choice changes the swatches of the schematic page");
    s.press_swatch(LAYER_WIRE);
    assert!(s.ui.layer_picker.is_none(), "a read-only theme opens no picker");

    let red = Color4d::new(0.9, 0.1, 0.2, 1.0);
    let mut own = HashMap::new();
    own.insert(LAYER_WIRE, red.clone());
    s.ui.layer_colors = LayerPalette::User;
    s.ui.user_theme = Some(Arc::new(own));
    assert_eq!(wire_of(&s), red, "the user theme gives the wire colour of the sheet");
    assert_eq!(sheet_colors(LayerPalette::User, &s.theme.c, None).into_iter().find(|(layer, _)| *layer == LAYER_WIRE).unwrap().1, sheet_colors(LayerPalette::KiCad, &s.theme.c, None).into_iter().find(|(layer, _)| *layer == LAYER_WIRE).unwrap().1, "a user theme without a wire colour keeps the default");
    s.press_swatch(LAYER_WIRE);
    let picker = s.ui.layer_picker.as_ref().expect("an editable theme opens the picker for a schematic layer");
    assert_eq!(picker.color(), red);
}

#[test]
fn a_colour_of_the_user_theme_reaches_the_wire_layer_of_the_painted_sheet() {
    if !Path::new(PIC).is_file() {
        return crate::test_skip::skipped();
    }
    let mut s = State::blank();
    s.install(open::open(Path::new(PIC), s.look(), None).unwrap());
    s.set_view(View::Schematic);
    s.ui.layer_colors = LayerPalette::KiCad;
    s.rebuild_sheet();
    let before = layer_colors(&s);
    let mut own = HashMap::new();
    own.insert(LAYER_WIRE, Color4d::new(0.9, 0.1, 0.2, 1.0));
    s.ui.layer_colors = LayerPalette::User;
    s.ui.user_theme = Some(Arc::new(own));
    s.rebuild_sheet();
    let after = layer_colors(&s);
    assert_eq!(before.len(), after.len());
    assert_eq!(before.iter().zip(&after).filter(|(a, b)| a != b).count(), 1, "one layer of the scene (the wires) takes the new colour");
}

#[test]
fn the_footprint_editor_and_gerber_viewer_pages_choose_kicad_classic_for_their_program_only() {
    let mut s = State::blank();
    s.open_preferences();
    let theme_row = |page: usize| PAGES[page].rows.iter().position(|row| matches!(row, super::pages::Row::Name("Color theme", "appearance.color_theme", _))).expect("the page has the theme choice");
    let footprint = PAGES.iter().position(|page| page.group == "Colors" && page.title == "Footprint Editor").expect("a Footprint Editor colour page");
    let gerber = PAGES.iter().position(|page| page.group == "Colors" && page.title == "Gerber Viewer").expect("a Gerber Viewer colour page");
    let classic = crate::shell::gerbview::background(LayerPalette::Kelvin, true, crate::theme::Appearance::Cold, &crate::shell::gerbview::effective_theme(true, LayerPalette::Kelvin, None));
    assert_ne!(classic, crate::shell::gerbview::background(LayerPalette::Kelvin, false, crate::theme::Appearance::Cold, &crate::shell::gerbview::effective_theme(false, LayerPalette::Kelvin, None)), "the classic theme has its own gerber background");
    s.preferences_page(footprint);
    s.preferences_name(footprint, theme_row(footprint), "_builtin_classic");
    s.preferences_page(gerber);
    s.preferences_name(gerber, theme_row(gerber), "_builtin_classic");
    s.preferences_ok();
    assert_eq!(s.ui.footprint_editor.base.params.appearance_color_theme, "_builtin_classic");
    assert_eq!(s.gerbview.settings.base.params.appearance_color_theme, "_builtin_classic");
    assert_eq!(s.ui.layer_colors, LayerPalette::Kelvin, "the PCB editor keeps its theme");
}

#[test]
fn the_gerber_page_lists_the_viewer_colours_and_a_colour_of_the_user_theme_reaches_the_viewer() {
    let mut s = State::blank();
    s.open_preferences();
    let gerber = PAGES.iter().position(|page| page.group == "Colors" && page.title == "Gerber Viewer").expect("a Gerber Viewer colour page");
    s.preferences_page(gerber);
    let names: Vec<String> = s.preferences.as_ref().unwrap().colors.gerber.iter().map(|(_, name, _)| name.clone()).collect();
    assert!(names.contains(&"Graphic Layer 1".to_owned()) && names.contains(&"Background".to_owned()) && names.contains(&"DCodes".to_owned()), "{names:?}");
    let green = Color4d::new(0.1, 0.8, 0.2, 1.0);
    let mut own = HashMap::new();
    own.insert(LAYER_GERBVIEW_BACKGROUND, green.clone());
    own.insert(GERBVIEW_LAYER_ID_START, green.clone());
    s.ui.layer_colors = LayerPalette::User;
    s.ui.user_theme = Some(Arc::new(own));
    s.sync_gerber_theme();
    assert_eq!(s.gerbview.theme_color(LAYER_GERBVIEW_BACKGROUND), green);
    assert_eq!(s.gerbview.layer_color(0), green, "the first graphic layer takes the colour of the user theme");
    assert_ne!(s.gerbview.layer_color(1), green, "the other layers keep the default");
    s.press_swatch(GERBVIEW_LAYER_ID_START);
    assert!(s.ui.layer_picker.is_some(), "an editable theme opens the picker for a gerber layer");
}

#[test]
fn the_footprint_editor_page_lists_the_copper_labels_and_the_objects_that_kicad_lists_for_it() {
    let mut s = State::blank();
    s.open_preferences();
    let footprint = PAGES.iter().position(|page| page.group == "Colors" && page.title == "Footprint Editor").expect("a Footprint Editor colour page");
    s.preferences_page(footprint);
    let listed: Vec<(i32, &str)> = s.preferences.as_ref().unwrap().colors.footprint_layers().into_iter().map(|(layer, name, _)| (layer, name)).collect();
    let names: Vec<&str> = listed.iter().map(|(_, name)| *name).collect();
    assert_eq!(&names[..3], ["F.Cu", "Internal Layers", "B.Cu"]);
    assert!(listed.iter().skip(3).all(|(layer, _)| (GAL_LAYER_ID_START..GAL_LAYER_ID_END).contains(layer) && ![LAYER_VIAS, LAYER_VIA_HOLES, LAYER_PAD_PLATEDHOLES].contains(layer)), "{names:?}");
    assert!(names.len() > 10, "{names:?}");
}

#[test]
fn the_footprint_editor_reads_its_own_theme_file_once_the_page_chooses_it() {
    let mut s = State::blank();
    s.open_preferences();
    let footprint = PAGES.iter().position(|page| page.group == "Colors" && page.title == "Footprint Editor").expect("a Footprint Editor colour page");
    s.preferences_page(footprint);
    let before = s.preferences.as_ref().unwrap().colors.footprint_layers()[0].2.clone();
    s.press_footprint_swatch(F_CU);
    assert!(s.ui.layer_picker.is_none(), "a built-in theme is read-only");
    let green = Color4d::new(0.1, 0.8, 0.2, 1.0);
    let mut own = HashMap::new();
    own.insert(F_CU, green.clone());
    s.ui.footprint_theme = Some(Arc::new(own));
    assert!(s.footprint_theme_chosen().is_none(), "the file is not read until the page names it");
    s.choose_footprint_theme();
    assert_eq!(s.footprint_theme_chosen().map(|theme| theme[&F_CU].clone()), Some(green.clone()));
    let colors = &s.preferences.as_ref().unwrap().colors;
    assert!(colors.footprint_editable);
    assert_ne!(before, green);
    assert_eq!(colors.footprint_layers()[0].2, &green);
    s.press_footprint_swatch(F_CU);
    assert!(s.ui.layer_picker.is_some(), "the user theme opens the picker");
}

#[test]
fn the_override_item_colors_checkbox_of_the_schematic_colors_page_follows_the_setting_of_the_sheets() {
    if !Path::new(PIC).is_file() {
        return crate::test_skip::skipped();
    }
    let mut s = State::blank();
    s.install(open::open(Path::new(PIC), s.look(), None).unwrap());
    s.set_view(View::Schematic);
    s.open_preferences();
    s.preferences_page(page());
    assert!(!s.preferences.as_ref().unwrap().colors.override_item_colors);
    s.toggle_override_item_colors();
    assert!(s.sheets.as_ref().unwrap().override_item_colors, "the toggle reaches the sheets");
    assert!(s.preferences.as_ref().unwrap().colors.override_item_colors, "the page shows the new state");
}

#[test]
fn the_schematic_colors_page_draws_the_sample_sheet_and_follows_the_colour_theme() {
    use crate::shell::PREVIEW;
    let mut s = State::blank();
    s.ui.layer_colors = LayerPalette::Kelvin;
    s.open_preferences();
    s.preferences_page(page());
    let first = &s.canvases[PREVIEW].scene;
    assert!(first.layer_count() > 4, "the sample sheet has wires, buses, labels, a symbol and a sheet: {} layers", first.layer_count());
    let (kelvin, wires) = (first.background, (0..first.layer_count() as u32).map(|layer| format!("{:?}", first.layer_style(LayerId(layer)).color)).collect::<Vec<_>>());
    s.preferences_theme(LayerPalette::KiCadClassic);
    let again = &s.canvases[PREVIEW].scene;
    let after = (0..again.layer_count() as u32).map(|layer| format!("{:?}", again.layer_style(LayerId(layer)).color)).collect::<Vec<_>>();
    assert!(again.background != kelvin || after != wires, "a theme change redraws the sample sheet");
}
