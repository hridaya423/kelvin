use std::io::Cursor;

use image::{ImageFormat, RgbImage, RgbaImage};

use crate::geom::vector2d::V2D;
use crate::geom::V2;
use crate::import_gfx::gfx_import_utils::{convert_image_to_lib_shapes, Pixels};
use crate::sch::bounding_box::png_size;
use crate::sch::common::FillType;
use crate::sch::lib_symbol::{LibItem, LibSymbol};
use crate::sch::screen::SchItem;

use super::svg_picture::{mirror_horizontally, rotate_clockwise, sheet_bitmap};

fn encoded(write: impl FnOnce(&mut Cursor<Vec<u8>>)) -> Vec<u8> {
    let mut bytes = Cursor::new(Vec::new());
    write(&mut bytes);
    bytes.into_inner()
}

fn two_by_one_png() -> Vec<u8> {
    let image = RgbImage::from_fn(2, 1, |x, _| if x == 0 { image::Rgb([255, 0, 0]) } else { image::Rgb([0, 0, 255]) });
    encoded(|bytes| image.write_to(bytes, ImageFormat::Png).expect("the PNG is written"))
}

fn shapes(symbol: &LibSymbol) -> Vec<&crate::sch::shape::Shape> {
    symbol.items.iter().filter_map(|item| if let LibItem::Shape(shape) = item { Some(shape) } else { None }).collect()
}

#[test]
fn an_image_of_a_symbol_becomes_one_filled_polygon_for_each_colour_at_the_offset_of_the_picture() {
    let image = Pixels::decode(&two_by_one_png()).expect("the PNG decodes");
    let mut symbol = LibSymbol::new("S");
    convert_image_to_lib_shapes(&mut symbol, 0, &image, V2D::new(1000.0, 500.0), V2::new(10_000, 20_000));
    let polygons = shapes(&symbol);
    assert_eq!(polygons.len(), 2);
    let find = |red: f64| polygons.iter().find(|shape| shape.fill.color.r == red).expect("one polygon of the colour");
    let full = 224.0 / 255.0;
    let (red, blue) = (find(full), find(0.0));
    assert_eq!((blue.fill.color.g, blue.fill.color.b, blue.fill.color.a), (0.0, full, 1.0));
    assert_eq!(red.fill.kind, FillType::Color);
    assert_eq!(red.stroke.width, -1);
    let bounds = |shape: &crate::sch::shape::Shape| {
        (
            shape.points.iter().map(|point| point.x).min().unwrap(),
            shape.points.iter().map(|point| point.x).max().unwrap(),
            shape.points.iter().map(|point| point.y).min().unwrap(),
            shape.points.iter().map(|point| point.y).max().unwrap(),
        )
    };
    assert_eq!(bounds(red), (10_000, 11_000, 20_000, 20_500));
    assert_eq!(bounds(blue), (11_000, 12_000, 20_000, 20_500));
}

#[test]
fn a_transparent_pixel_gives_no_polygon_and_a_colour_is_rounded_down_to_32_levels() {
    let mut image = RgbaImage::new(2, 1);
    image.put_pixel(0, 0, image::Rgba([100, 200, 255, 255]));
    image.put_pixel(1, 0, image::Rgba([9, 9, 9, 20]));
    let png = encoded(|bytes| image.write_to(bytes, ImageFormat::Png).expect("the PNG is written"));
    let pixels = Pixels::decode(&png).expect("the PNG decodes");
    let mut symbol = LibSymbol::new("S");
    convert_image_to_lib_shapes(&mut symbol, 0, &pixels, V2D::new(10.0, 10.0), V2::ZERO);
    let polygons = shapes(&symbol);
    assert_eq!(polygons.len(), 1, "an alpha under 32 is rounded to nothing");
    assert_eq!((polygons[0].fill.color.r, polygons[0].fill.color.g, polygons[0].fill.color.b), (96.0 / 255.0, 192.0 / 255.0, 224.0 / 255.0));
}

#[test]
fn an_image_over_30000_pixels_is_shrunk_to_the_budget_by_nearest_neighbour_sampling() {
    let image = RgbImage::from_fn(300, 200, |x, _| image::Rgb([(x % 256) as u8, 0, 0]));
    let png = encoded(|bytes| image.write_to(bytes, ImageFormat::Png).expect("the PNG is written"));
    let pixels = Pixels::decode(&png).expect("the PNG decodes").within_pixel_budget();
    assert_eq!((pixels.width, pixels.height), (212, 141));
    assert_eq!(pixels.rgb[1][0], 1, "the second pixel of a line is the one at 300 / 212");
    let small = Pixels::decode(&two_by_one_png()).expect("the PNG decodes");
    assert_eq!(small.clone().within_pixel_budget(), small);
}

#[test]
fn a_picture_of_a_sheet_that_is_not_svg_becomes_an_image_centred_on_its_box_that_turns_and_mirrors_with_its_pixels() {
    let png = two_by_one_png();
    let size = V2D::new(20.0, 10.0);
    let SchItem::Bitmap(plain) = sheet_bitmap(&png, size, V2D::new(0.0, 0.0), V2D::new(2_000_000.0, 1_000_000.0)).expect("the picture is read") else { panic!("an image") };
    assert_eq!(png_size(&plain.data).map(|size| (size.x, size.y)), Some((2, 1)));
    assert_eq!(plain.position, V2::new(1_000_000, 500_000));
    assert!(plain.scale > 0.0);

    let mut item = SchItem::Bitmap(plain.clone());
    rotate_clockwise(&mut item, V2::ZERO);
    let SchItem::Bitmap(turned) = &item else { panic!("an image") };
    assert_eq!(png_size(&turned.data).map(|size| (size.x, size.y)), Some((1, 2)));
    assert_eq!(turned.position, V2::new(-500_000, 1_000_000));

    let mut item = SchItem::Bitmap(plain.clone());
    mirror_horizontally(&mut item, 0);
    let SchItem::Bitmap(mirrored) = &item else { panic!("an image") };
    assert_eq!(mirrored.position, V2::new(-1_000_000, 500_000));
    let pixels = image::load_from_memory(&mirrored.data).expect("the PNG decodes").to_rgb8();
    assert_eq!(pixels.get_pixel(0, 0).0, [0, 0, 255]);

    assert!(sheet_bitmap(b"not a picture", size, V2D::new(0.0, 0.0), size).is_none());
}

#[test]
fn the_density_of_a_jpeg_sets_the_resolution_of_the_image_as_wx_hands_it_to_updateppi() {
    use image::codecs::jpeg::{JpegEncoder, PixelDensity, PixelDensityUnit};
    let size = V2D::new(20.0, 10.0);
    let picture = RgbImage::from_fn(8, 8, |x, y| image::Rgb([(x * 30) as u8, (y * 30) as u8, 90]));
    let ppi_of = |density: PixelDensity| {
        let jpeg = encoded(|bytes| {
            let mut encoder = JpegEncoder::new_with_quality(bytes, 90);
            encoder.set_pixel_density(density);
            encoder.encode_image(&picture).expect("the JPEG is written");
        });
        let SchItem::Bitmap(bitmap) = sheet_bitmap(&jpeg, size, V2D::new(0.0, 0.0), size).expect("the picture is read") else { panic!("an image") };
        bitmap.ppi
    };
    assert_eq!(ppi_of(PixelDensity { density: (150, 150), unit: PixelDensityUnit::Inches }), 150);
    assert_eq!(ppi_of(PixelDensity { density: (59, 59), unit: PixelDensityUnit::Centimeters }), 150);
    assert_eq!(ppi_of(PixelDensity { density: (1, 1), unit: PixelDensityUnit::PixelAspectRatio }), 300, "a JPEG without a unit keeps the default");
}
