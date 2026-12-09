use std::path::Path;

use kelvin_engine::bitmap2component::image::SizeUnit;

use super::{Format, Settings, Tab, scenes};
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

