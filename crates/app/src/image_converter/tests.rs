use std::path::Path;

use kelvin_engine::bitmap2component::image::SizeUnit;

use super::{Axis, Format, Settings, Tab, scenes};
use crate::shell::State;

fn opened() -> State {
    let mut s = State::blank();
    s.open_image_converter();
    s.image_converter_load_image(Path::new("logo.png"), scenes::logo());
    s
}

fn black(s: &State) -> usize {
    let bitmap = &s.image_converter.as_ref().unwrap().image.as_ref().unwrap().bitmap;
    (0..bitmap.h).map(|y| (0..bitmap.w).filter(|x| bitmap.get(*x, y)).count()).sum()
}

fn written(s: &mut State, format: Format) -> String {
    s.image_converter_format(format);
    let file = std::env::temp_dir().join(format!("kelvin-image-converter-{}.{}", std::process::id(), format.extension()));
    s.image_converter_write(&file);
    let text = std::fs::read_to_string(&file).expect("the converter writes the file");
    let _ = std::fs::remove_file(&file);
    text
}

#[test]
fn the_size_follows_the_dpi_the_unit_and_the_locked_ratio() {
    let mut s = opened();
    let panel = s.image_converter.as_ref().unwrap();
    assert_eq!((panel.size_x.text.as_str(), panel.size_y.text.as_str()), ("16.3", "12.2"), "192 by 144 pixels at 300 PPI");
    s.image_converter.as_mut().unwrap().size_x.replace_text("32.512");
    s.image_converter_size_edited(Axis::X);
    let panel = s.image_converter.as_ref().unwrap();
    assert_eq!(panel.size_y.text, "24.4", "the locked ratio sets the height");
    assert_eq!((panel.sx.output_dpi(), panel.sy.output_dpi()), (150, 150));
    s.image_converter_lock();
    s.image_converter.as_mut().unwrap().size_y.replace_text("10");
    s.image_converter_size_edited(Axis::Y);
    assert_eq!(s.image_converter.as_ref().unwrap().size_x.text, "32.512", "an unlocked height leaves the width");
    s.image_converter_unit(1);
    assert_eq!(s.image_converter.as_ref().unwrap().size_x.text, "1.28");
    s.image_converter_unit(2);
    assert_eq!(s.image_converter.as_ref().unwrap().size_x.text, "150");
}

#[test]
fn the_threshold_and_the_negative_change_the_black_and_white_picture() {
    let mut s = opened();
    let dark = black(&s);
    assert!(dark > 0);
    s.image_converter_threshold(0);
    assert_eq!(black(&s), 0, "no pixel is darker than level 0");
    s.image_converter_threshold(100);
    assert_eq!(black(&s), 192 * 144, "every pixel is darker than level 255 except the light end of the gradient");
    s.image_converter_threshold(50);
    s.image_converter_negative();
    assert_ne!(black(&s), dark);
    s.image_converter_tab(Tab::Greyscale);
    assert_eq!(s.image_converter.as_ref().unwrap().tab, Tab::Greyscale);
}

#[test]
fn the_export_writes_the_chosen_format_and_the_footprint_layer() {
    let mut s = opened();
    let symbol = written(&mut s, Format::Symbol);
    assert!(symbol.starts_with("(kicad_symbol_lib (version 20220914)") && symbol.contains("(polyline"));
    s.image_converter_layer(7);
    let footprint = written(&mut s, Format::Footprint);
    assert!(footprint.contains("(fp_poly") && footprint.contains("(layer \"F.Fab\") (uuid "), "{footprint}");
    assert!(footprint.contains("(fp_text reference \"G***\" (at 0 0) (layer \"F.SilkS\")"), "the two texts stay on the silkscreen");
    let sheet = written(&mut s, Format::DrawingSheet);
    assert!(sheet.starts_with("(kicad_wks (version 20220228)"));
    let postscript = written(&mut s, Format::PostScript);
    assert!(postscript.starts_with("%!PS-Adobe-3.0 EPSF-3.0\n%%BoundingBox: 0 0 192 144\n"));
    s.image_converter_threshold(0);
    written(&mut s, Format::PostScript);
    assert_eq!(s.image_converter.as_ref().unwrap().status.as_ref().map(|(_, error)| *error), Some(true), "an empty picture reports that it has no shape");
}

#[test]
fn the_settings_stay_for_the_session() {
    let mut s = opened();
    s.image_converter_format(Format::Footprint);
    s.image_converter_threshold(70);
    s.close_image_converter();
    s.open_image_converter();
    let panel = s.image_converter.as_ref().unwrap();
    assert_eq!((panel.settings.format, panel.settings.threshold), (Format::Footprint, 70));
    assert!(panel.image.is_none(), "the image does not stay");
}

#[test]
fn the_settings_file_of_kicad_maps_to_the_controls_and_back_and_a_value_out_of_range_keeps_the_default() {
    use kelvin_engine::settings::bitmap2cmp_settings::new_bitmap2cmp_settings;
    let mut config = new_bitmap2cmp_settings().values;
    let kept = Settings::from_config(&config);
    assert_eq!((kept.threshold, kept.negative, kept.format, kept.layer, kept.unit), (50, false, Format::Symbol, 0, SizeUnit::Mm));
    config.units = 1;
    config.threshold = 80;
    config.negative = true;
    config.last_format = 2;
    config.last_layer = 7;
    let read = Settings::from_config(&config);
    assert_eq!((read.threshold, read.negative, read.format, read.layer, read.unit), (80, true, Format::Footprint, 7, SizeUnit::Inch));
    let mut written = new_bitmap2cmp_settings().values;
    read.write_to(&mut written);
    assert_eq!((written.units, written.threshold, written.negative, written.last_format, written.last_layer), (1, 80, true, 2, 7));
    config.units = 9;
    config.last_layer = 99;
    config.last_format = 1;
    let out_of_range = Settings::from_config(&config);
    assert_eq!((out_of_range.unit, out_of_range.layer, out_of_range.format), (SizeUnit::Mm, 0, Format::Symbol));
}

#[test]
fn a_loaded_image_goes_to_the_top_of_the_recent_list_and_a_click_or_a_drop_loads_a_file() {
    let dir = std::env::temp_dir().join(format!("kelvin-image-recent-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let (a, b, text) = (dir.join("a.png"), dir.join("b.png"), dir.join("note.png"));
    image::RgbaImage::from_pixel(4, 4, image::Rgba([0, 0, 0, 255])).save(&a).unwrap();
    image::RgbaImage::from_pixel(6, 3, image::Rgba([255, 255, 255, 255])).save(&b).unwrap();
    std::fs::write(&text, "not an image").unwrap();
    let (a_text, b_text) = (a.to_string_lossy().into_owned(), b.to_string_lossy().into_owned());
    let mut s = State::blank();
    s.open_image_converter();
    s.image_converter_load(&a);
    s.image_converter_load(&b);
    assert_eq!(s.image_converter_history, [b_text.clone(), a_text.clone()]);
    s.image_converter_recent(1);
    assert!(s.image_converter.as_ref().unwrap().image.as_ref().is_some_and(|loaded| loaded.file == a));
    assert_eq!(s.image_converter_history, [a_text.clone(), b_text.clone()]);
    s.image_converter_drop(&[b.clone(), a.clone()]);
    assert!(s.image_converter.as_ref().unwrap().image.as_ref().is_some_and(|loaded| loaded.file == b), "the first dropped file opens");
    s.image_converter_drop(&[text]);
    assert!(s.image_converter.as_ref().unwrap().status.as_ref().is_some_and(|(_, error)| *error));
    assert_eq!(s.image_converter_history.len(), 2, "a file that is no image stays out of the list");
    s.image_converter_clear_history();
    assert!(s.image_converter_history.is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}
