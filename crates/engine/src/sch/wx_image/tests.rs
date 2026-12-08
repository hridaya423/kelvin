use std::collections::BTreeMap;
use std::path::PathBuf;

use serde_json::Value;

use crate::sch::items::base64_decode;

use super::{Resolution, WxImage, decode, decodes, encode_png};

fn directory() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/data/wximage")
}

fn golden() -> Value {
    serde_json::from_str(&std::fs::read_to_string(directory().join("golden.json")).expect("the golden file is read")).expect("the golden file is JSON")
}

fn bytes(value: &Value) -> Vec<u8> {
    base64_decode(value.as_str().expect("a base64 string")).expect("the base64 decodes")
}

fn resolution(value: &Value) -> Resolution {
    let field = |name: &str| value[name].as_i64().expect("an option") as i32;
    Resolution { x: field("x"), y: field("y"), unit: field("unit") }
}

fn first_difference(a: &[u8], b: &[u8]) -> Option<usize> {
    a.iter().zip(b).position(|(x, y)| x != y).or((a.len() != b.len()).then_some(a.len().min(b.len())))
}

fn kicad_rotation(image: &WxImage, clockwise: bool) -> WxImage {
    image.rotate90(clockwise)
}

fn each_fixture(check: impl Fn(&str, &Value, WxImage) -> Vec<String>) {
    let golden = golden();
    let mut failures = Vec::new();
    for (name, entry) in golden.as_object().expect("an object") {
        if name == "__sweep__" || entry["ok"] != Value::Bool(true) {
            continue;
        }
        let data = std::fs::read(directory().join(name)).expect("the fixture is read");
        match decode(&data) {
            Some(image) => failures.extend(check(name, entry, image)),
            None => failures.push(format!("{name}: does not decode")),
        }
    }
    assert!(failures.is_empty(), "{} differences:\n{}", failures.len(), failures.join("\n"));
}

#[test]
fn the_pixels_the_alpha_the_mask_and_the_resolution_of_each_fixture_are_those_that_wximage_loads() {
    each_fixture(|name, entry, image| {
        let loaded = &entry["loaded"];
        let mut failures = Vec::new();
        if (image.width as i64, image.height as i64) != (loaded["w"].as_i64().unwrap(), loaded["h"].as_i64().unwrap()) {
            failures.push(format!("{name}: size {}x{}", image.width, image.height));
        }
        let wanted = bytes(&loaded["rgb"]);
        if let Some(at) = first_difference(&image.rgb, &wanted) {
            failures.push(format!("{name}: rgb differs at byte {at}"));
        }
        let alpha = (!loaded["alpha"].is_null()).then(|| bytes(&loaded["alpha"]));
        if image.alpha != alpha {
            failures.push(format!("{name}: alpha {:?} against {:?}", image.alpha.as_ref().map(|alpha| alpha.iter().take(6).collect::<Vec<_>>()), alpha.as_ref().map(|alpha| alpha.iter().take(6).collect::<Vec<_>>())));
        }
        let mask = loaded["mask"].as_array().map(|mask| [mask[0].as_u64().unwrap() as u8, mask[1].as_u64().unwrap() as u8, mask[2].as_u64().unwrap() as u8]);
        if image.mask != mask {
            failures.push(format!("{name}: mask {:?} against {mask:?}", image.mask));
        }
        if image.resolution != resolution(&loaded["opts"]) {
            failures.push(format!("{name}: resolution {:?} against {:?}", image.resolution, resolution(&loaded["opts"])));
        }
        failures
    });
}

fn png_differences(name: &str, what: &str, mine: &[u8], wanted: &[u8]) -> Option<String> {
    first_difference(mine, wanted).map(|at| format!("{name} {what}: {} bytes against {}, first difference at {at}", mine.len(), wanted.len()))
}

#[test]
fn the_png_that_wximage_saves_is_written_byte_for_byte() {
    each_fixture(|name, entry, image| png_differences(name, "plain", &encode_png(&image), &bytes(&entry["png"])).into_iter().collect());
}

#[test]
fn the_rotated_the_mirrored_and_the_greyscale_images_are_saved_as_wximage_saves_them() {
    each_fixture(|name, entry, image| {
        let mut failures = Vec::new();
        if entry.get("rot_cw").is_none() {
            return failures;
        }
        let mut left_right = image.clone();
        left_right.mirror_left_right();
        let mut top_bottom = image.clone();
        top_bottom.mirror_top_bottom();
        let operations: BTreeMap<&str, WxImage> = BTreeMap::from([
            ("rot_cw", kicad_rotation(&image, true)),
            ("rot_ccw", kicad_rotation(&image, false)),
            ("mir_h", left_right),
            ("mir_v", top_bottom),
            ("grey", image.convert_to_greyscale()),
        ]);
        for (key, result) in operations {
            if let Some(failure) = png_differences(name, key, &encode_png(&result), &bytes(&entry[key]["png"])) {
                failures.push(failure);
            }
        }
        failures
    });
}

#[test]
fn the_resolution_is_written_as_pixels_per_metre_as_wximage_writes_it() {
    let golden = golden();
    for (unit, key) in [(1, "in"), (2, "cm")] {
        let wanted: Vec<u32> = golden["__sweep__"][key].as_array().expect("a sweep").iter().map(|value| value.as_u64().expect("a number") as u32).collect();
        for (at, expected) in wanted.iter().enumerate() {
            let value = at as i32 + 1;
            let image = WxImage { width: 2, height: 2, rgb: vec![0; 12], alpha: None, mask: None, palette: false, resolution: Resolution { x: value, y: value, unit } };
            let png = encode_png(&image);
            let at_phys = png.windows(4).position(|window| window == b"pHYs").expect("a pHYs chunk");
            let written = u32::from_be_bytes(png[at_phys + 4..at_phys + 8].try_into().unwrap());
            assert_eq!(written, *expected, "{value} {key}");
        }
    }
}

#[test]
fn the_picture_of_a_plot_is_the_png_that_wximage_saves_in_colour_and_in_grey() {
    let golden = golden();
    let mut failures = Vec::new();
    for (name, entry) in golden.as_object().expect("an object") {
        if name == "__sweep__" || entry["ok"] != Value::Bool(true) {
            continue;
        }
        let image = super::load_for_plot(&std::fs::read(directory().join(name)).expect("the fixture is read")).expect("the fixture is plotted");
        failures.extend(png_differences(name, "plot", &super::plot_png(&image, true), &bytes(&entry["png"])));
        if entry.get("grey").is_some() {
            let grey = super::plot_png(&image, false);
            failures.extend(png_differences(name, "plot in grey", &grey, &bytes(&entry["grey"]["png"])));
        }
    }
    assert!(failures.is_empty(), "{} differences:\n{}", failures.len(), failures.join("\n"));
}

#[test]
fn the_file_header_gives_the_size_and_the_resolution_of_the_picture_that_wximage_loads() {
    each_fixture(|name, _, image| {
        let header = super::header(&std::fs::read(directory().join(name)).expect("the fixture is read")).expect("the fixture has a header");
        let mut failures = Vec::new();
        if (header.width as usize, header.height as usize) != (image.width, image.height) {
            failures.push(format!("{name}: header size {}x{} against {}x{}", header.width, header.height, image.width, image.height));
        }
        if (name.ends_with(".bmp") || name.ends_with(".gif")) && header.resolution != image.resolution {
            failures.push(format!("{name}: header resolution {:?} against {:?}", header.resolution, image.resolution));
        }
        failures
    });
}

#[test]
fn a_file_that_wximage_refuses_does_not_load() {
    let golden = golden();
    for (name, entry) in golden.as_object().expect("an object") {
        if name != "__sweep__" && entry["ok"] == Value::Bool(false) {
            assert!(decode(&std::fs::read(directory().join(name)).expect("the fixture is read")).is_none(), "{name} loads");
        }
    }
}

const INTERLACED_PNG: &str = "iVBORw0KGgoAAAANSUhEUgAAAAkAAAAHCAIAAAEi/sChAAAAi0lEQVR42g2MERYEQQwFPw+Hw+Hmz83hcHg4vNwc7kPkgDuvpEoKAC78w4AyL79Vn0uBsGJVAhSjOVn0y6+HNu6TNXXnQPAQmlgHG0IlV3IfxndZrJ0Vp17IbE7kvGd+gD6iYqpUc12pLN1H/WoAoRJmsRj02BleESfyxgv0kqb1Zrt3ZGf1e7pu//5NZDsR9XJ7HgAAAABJRU5ErkJggg==";

#[test]
fn the_check_without_pixels_accepts_exactly_the_files_that_decode_also_when_they_are_damaged() {
    let mut files: Vec<(String, Vec<u8>)> = std::fs::read_dir(directory())
        .expect("the fixtures are listed")
        .map(|entry| entry.expect("a fixture").path())
        .filter(|path| path.extension().is_some_and(|extension| ["png", "jpg", "gif", "bmp"].iter().any(|kind| extension == *kind)))
        .filter(|path| std::fs::metadata(path).expect("a fixture").len() < 20_000)
        .map(|path| (path.display().to_string(), std::fs::read(&path).expect("the fixture is read")))
        .collect();
    files.push(("interlaced".to_string(), base64_decode(INTERLACED_PNG).expect("the base64 decodes")));
    assert!(decodes(&files.last().expect("the interlaced file").1));
    let mut accepted = 0;
    let mut refused = 0;
    let mut differences = Vec::new();
    for (name, data) in &files {
        let mut check = |damage: String, bytes: &[u8]| {
            let wanted = decode(bytes).is_some();
            if wanted { accepted += 1 } else { refused += 1 }
            if decodes(bytes) != wanted {
                differences.push(format!("{name} {damage}: decode says {wanted}"));
            }
        };
        check("whole".to_string(), data);
        for length in (0..data.len()).step_by(data.len() / 97 + 1).chain(data.len().saturating_sub(20)..data.len()) {
            check(format!("cut at {length}"), &data[..length]);
        }
        let after_the_size = 33.min(data.len());
        for at in (after_the_size..data.len()).step_by(data.len() / 149 + 1) {
            let mut bytes = data.clone();
            bytes[at] ^= 0x55;
            check(format!("flipped at {at}"), &bytes);
        }
    }
    assert!(differences.is_empty(), "{} differences:\n{}", differences.len(), differences.join("\n"));
    assert!(accepted > 100 && refused > 100, "{accepted} accepted, {refused} refused");
}
