use serde_json::json;

use crate::pcb::item::Drawing;

use super::pcb_tests::{board, call, footprint};
use super::*;

pub(super) fn png_header(width: u32, height: u32) -> Vec<u8> {
    let mut data = vec![0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a, 0, 0, 0, 13, b'I', b'H', b'D', b'R'];
    data.extend(width.to_be_bytes());
    data.extend(height.to_be_bytes());
    data.extend([8, 6, 0, 0, 0, 0, 0, 0, 0]);
    data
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
fn a_jpeg_file_is_kept_by_the_board_as_a_png_of_the_same_size() {
    let mut engine = board("reference-image-jpeg", &footprint(""));
    let dir = engine.design().dir.clone();
    std::fs::create_dir_all(&dir).unwrap();
    let mut jpeg = Vec::new();
    image::codecs::jpeg::JpegEncoder::new(&mut jpeg).encode(&[200u8; 4 * 2 * 3], 4, 2, image::ExtendedColorType::Rgb8).unwrap();
    std::fs::write(dir.join("ref.jpg"), &jpeg).unwrap();
    engine.apply_batch(&[call("board.add_reference_image", json!({ "layer": "F.SilkS", "file": "ref.jpg" }))]).unwrap();
    let Some(Drawing::ReferenceImage(image)) = engine.design().pcb().drawings.last() else { panic!("no reference image") };
    let kept = crate::sch::items::base64_decode(&image.data).unwrap();
    let header = crate::drawing_sheet::PngHeader::read(&kept).expect("the board keeps a PNG");
    assert_eq!((header.width, header.height), (4, 2));
    let _ = std::fs::remove_dir_all(&dir);
}

