use std::collections::BTreeMap;
use std::io::Cursor;

use image::{ImageFormat, RgbImage};

use crate::sch::bitmap_base::{mirror_png, rotate_png};
use crate::sch::bounding_box::png_size;
use crate::sch::items::{Bitmap, base64_encode};
use crate::sch::screen::SchItem;

use super::load_schematic_file;

fn picture(width: u32, height: u32) -> RgbImage {
    RgbImage::from_fn(width, height, |x, y| image::Rgb([(x * 40) as u8, (y * 90) as u8, 200]))
}

fn encoded(image: &RgbImage, format: ImageFormat) -> Vec<u8> {
    let mut bytes = Cursor::new(Vec::new());
    image.write_to(&mut bytes, format).expect("the picture is encoded");
    bytes.into_inner()
}

fn pixels(png: &[u8]) -> RgbImage {
    image::load_from_memory(png).expect("the PNG decodes").to_rgb8()
}

fn imported(angle: i32, mirror: i32, format: ImageFormat) -> (Vec<u8>, Bitmap) {
    static COUNT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let serial = COUNT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let directory = std::env::temp_dir().join(format!("kelvin-geda-picture-{angle}-{mirror}-{format:?}-{}-{serial}", std::process::id()));
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(&directory).expect("the folder is created");
    let source = encoded(&picture(3, 2), format);
    let text = format!("v 20130925 2\nG 1000 1000 600 400 {angle} {mirror} 1\npicture\n{}\n.\n", base64_encode(&source));
    let file = directory.join("picture.sch");
    std::fs::write(&file, text).expect("the schematic is written");
    let loaded = load_schematic_file(&file, "", BTreeMap::new()).expect("the schematic loads");
    let bitmap = loaded.schematic.screens[0].screen.items.iter().find_map(|item| if let SchItem::Bitmap(bitmap) = item { Some(bitmap.clone()) } else { None });
    let _ = std::fs::remove_dir_all(&directory);
    (source, bitmap.expect("the picture is imported"))
}

#[test]
fn a_picture_of_gif_or_jpeg_comes_in_as_png_and_the_angle_and_the_mirror_turn_its_pixels() {
    let (_, plain) = imported(0, 0, ImageFormat::Png);
    assert_eq!(png_size(&plain.data).map(|size| (size.x, size.y)), Some((3, 2)));

    let (_, jpeg) = imported(0, 0, ImageFormat::Jpeg);
    assert_eq!(png_size(&jpeg.data).map(|size| (size.x, size.y)), Some((3, 2)), "a JPEG picture is kept as PNG");
    assert_eq!(jpeg.position, plain.position);

    let (_, turned) = imported(90, 0, ImageFormat::Png);
    assert_eq!(png_size(&turned.data).map(|size| (size.x, size.y)), Some((2, 3)), "a quarter turn swaps the sides");
    assert_eq!(turned.data, rotate_png(&plain.data, false).expect("the picture turns"), "the angle of gEDA turns the picture clockwise, once for each 90 degrees");
    assert_eq!(turned.position, plain.position, "the turn is about the centre of the picture");

    let (_, mirrored) = imported(0, 1, ImageFormat::Png);
    assert_eq!(mirrored.data, mirror_png(&plain.data, crate::geom::shape::FlipDirection::LeftRight).expect("the picture is mirrored"));
    assert_eq!(pixels(&mirrored.data).get_pixel(0, 0), pixels(&plain.data).get_pixel(2, 0));

    let (_, both) = imported(270, 1, ImageFormat::Png);
    let expected = (0..3).fold(mirror_png(&plain.data, crate::geom::shape::FlipDirection::LeftRight).expect("mirrored"), |data, _| rotate_png(&data, false).expect("turned"));
    assert_eq!(both.data, expected, "the mirror comes before the turns");
}

#[test]
fn four_quarter_turns_and_two_mirrors_give_the_picture_back_with_its_resolution() {
    let (_, bitmap) = imported(0, 0, ImageFormat::Png);
    let mut moved = bitmap.clone();
    let centre = crate::geom::V2::new(5_000_000, 2_000_000);
    for _ in 0..4 {
        assert!(moved.rotate(centre, true));
    }
    assert_eq!((moved.position, pixels(&moved.data)), (bitmap.position, pixels(&bitmap.data)));
    assert!(moved.mirror(0, crate::geom::shape::FlipDirection::TopBottom) && moved.mirror(0, crate::geom::shape::FlipDirection::TopBottom));
    assert_eq!((moved.position, pixels(&moved.data)), (bitmap.position, pixels(&bitmap.data)));
}

#[test]
fn a_turn_keeps_the_resolution_chunk_of_the_picture() {
    let source = encoded(&picture(3, 2), ImageFormat::Png);
    let mut data = vec![0, 0, 0, 9];
    data.extend_from_slice(b"pHYs");
    data.extend_from_slice(&11_811u32.to_be_bytes());
    data.extend_from_slice(&11_811u32.to_be_bytes());
    data.push(1);
    let mut checksum = flate2::Crc::new();
    checksum.update(&data[4..]);
    data.extend_from_slice(&checksum.sum().to_be_bytes());
    let mut with_resolution = source.clone();
    with_resolution.splice(33..33, data);
    assert_eq!(crate::sch::items::png_ppi(&with_resolution), 300);
    let turned = rotate_png(&with_resolution, true).expect("the picture turns");
    assert_eq!(crate::sch::items::png_ppi(&turned), 300, "the resolution stays through the turn");
    assert_eq!(png_size(&turned).map(|size| (size.x, size.y)), Some((2, 3)));
}
