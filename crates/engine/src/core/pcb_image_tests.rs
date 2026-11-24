use serde_json::json;

use crate::pcb::item::Drawing;

use super::pcb_tests::{board, call, footprint};
use super::*;

pub(super) fn png_header(width: u32, height: u32) -> Vec<u8> {
    let image = crate::sch::wx_image::WxImage {
        width: width as usize,
        height: height as usize,
        rgb: vec![200; width as usize * height as usize * 3],
        alpha: Some(vec![255; width as usize * height as usize]),
        mask: None,
        palette: false,
        resolution: Default::default(),
    };
    crate::sch::wx_image::encode_png(&image)
}

#[test]
fn a_reference_image_keeps_the_file_and_refuses_what_is_not_a_png() {
    let mut engine = board("reference-image", &footprint(""));
    let dir = engine.design().dir.clone();
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("ref.png"), png_header(40, 20)).unwrap();
    std::fs::write(dir.join("ref.txt"), b"not a png").unwrap();
    let before = engine.design().render(DocId::Board);

    engine.apply_batch(&[call("board.add_reference_image", json!({ "layer": "F.SilkS", "at": [1_000_000, 2_000_000], "file": "ref.png" }))]).unwrap();
    let Some(Drawing::ReferenceImage(image)) = engine.design().pcb().drawings.last() else { panic!("no reference image") };
    assert_eq!((image.pos.x, image.pos.y, image.scale, image.locked), (1_000_000, 2_000_000, 1.0, false));
    assert_eq!(crate::sch::items::base64_decode(&image.data), Some(png_header(40, 20)));

    for file in ["ref.txt", "missing.png"] {
        let refused = engine.apply_batch(&[call("board.add_reference_image", json!({ "layer": "F.SilkS", "at": [0, 0], "file": file }))]);
        assert!(format!("{refused:?}").contains("Could not load image"), "{refused:?}");
    }
    engine.undo().unwrap();
    assert_eq!(engine.design().render(DocId::Board), before);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_jpeg_file_is_kept_by_the_board_as_it_is_with_its_size_and_its_density() {
    let mut engine = board("reference-image-jpeg", &footprint(""));
    let dir = engine.design().dir.clone();
    std::fs::create_dir_all(&dir).unwrap();
    let mut jpeg = Vec::new();
    image::codecs::jpeg::JpegEncoder::new(&mut jpeg).encode(&[200u8; 4 * 2 * 3], 4, 2, image::ExtendedColorType::Rgb8).unwrap();
    std::fs::write(dir.join("ref.jpg"), &jpeg).unwrap();
    engine.apply_batch(&[call("board.add_reference_image", json!({ "layer": "F.SilkS", "file": "ref.jpg" }))]).unwrap();
    let Some(Drawing::ReferenceImage(image)) = engine.design().pcb().drawings.last() else { panic!("no reference image") };
    let kept = crate::sch::items::base64_decode(&image.data).unwrap();
    assert_eq!(kept, jpeg, "ReadImageFile keeps the bytes of the file");
    let header = crate::drawing_sheet::PngHeader::read(&kept).expect("the size of the JPEG is read");
    assert_eq!((header.width, header.height, header.ppi), (4, 2, 300));
    assert_eq!(image.scale, 1.0, "the density 1:1 of the encoder is a shape ratio, not a resolution");
    let mut dense = jpeg.clone();
    dense[13] = 1;
    dense[14..16].copy_from_slice(&150u16.to_be_bytes());
    dense[16..18].copy_from_slice(&150u16.to_be_bytes());
    std::fs::write(dir.join("dense.jpg"), &dense).unwrap();
    engine.apply_batch(&[call("board.add_reference_image", json!({ "layer": "F.SilkS", "file": "dense.jpg" }))]).unwrap();
    let Some(Drawing::ReferenceImage(image)) = engine.design().pcb().drawings.last() else { panic!("no reference image") };
    let kept = crate::sch::items::base64_decode(&image.data).unwrap();
    assert_eq!(crate::drawing_sheet::PngHeader::read(&kept).map(|header| header.ppi), Some(150));
    assert_eq!(image.scale, 1.0, "the density of the file sets the size, not the scale");
    let _ = std::fs::remove_dir_all(&dir);
}


#[test]
fn the_image_editor_checks_the_scale_and_converts_the_pixels_of_a_reference_image_to_grey() {
    let mut engine = board("reference-image-edit", &footprint(""));
    let dir = engine.design().dir.clone();
    std::fs::create_dir_all(&dir).unwrap();
    let mut png = std::io::Cursor::new(Vec::new());
    image::RgbaImage::from_pixel(40, 20, image::Rgba([200, 100, 50, 128])).write_to(&mut png, image::ImageFormat::Png).unwrap();
    std::fs::write(dir.join("ref.png"), png.into_inner()).unwrap();
    engine.apply_batch(&[call("board.add_reference_image", json!({ "layer": "F.SilkS", "file": "ref.png" }))]).unwrap();
    let Some(Drawing::ReferenceImage(image)) = engine.design().pcb().drawings.last() else { panic!("no reference image") };
    let id = image.uuid.to_string();

    let refused = |engine: &mut Engine, args: serde_json::Value| format!("{:?}", engine.apply_batch(&[call("image.edit", args)]));
    assert!(refused(&mut engine, json!({ "ids": [id.clone()], "scale": -1.0 })).contains("Scale must be a positive number."));
    assert!(refused(&mut engine, json!({ "ids": [id.clone()], "scale": 0.5 })).contains("too small (0.85 mm or 33.3 mil)"));
    assert!(refused(&mut engine, json!({ "ids": [id.clone()], "scale": 200.0 })).contains("very large (677.3 mm or 26.67 in). Are you sure?"));

    engine.apply_batch(&[call("image.edit", json!({ "ids": [id.clone()], "scale": 2.0, "greyscale": true }))]).unwrap();
    let Some(Drawing::ReferenceImage(image)) = engine.design().pcb().drawings.last() else { panic!("no reference image") };
    assert_eq!(image.scale, 2.0);
    let pixels = image::load_from_memory(&crate::sch::items::base64_decode(&image.data).unwrap()).unwrap().to_rgba8();
    assert_eq!(pixels.get_pixel(0, 0).0, [124, 124, 124, 128], "0.299 * 200 + 0.587 * 100 + 0.114 * 50 + 0.5 = 124.4, and the transparency stays");

    engine.apply_batch(&[call("image.edit", json!({ "ids": [id], "scale": 200.0, "confirm_large": true }))]).unwrap();
    let Some(Drawing::ReferenceImage(image)) = engine.design().pcb().drawings.last() else { panic!("no reference image") };
    assert_eq!(image.scale, 200.0);
    let _ = std::fs::remove_dir_all(&dir);
}
