use std::path::PathBuf;

use serde_json::Value;

use crate::sch::items::base64_decode;

use super::gfx_import_utils::Pixels;

fn bytes(value: &Value) -> Vec<u8> {
    base64_decode(value.as_str().expect("a base64 string")).expect("the base64 decodes")
}

fn triples(data: &[u8]) -> Vec<[u8; 3]> {
    data.chunks_exact(3).map(|pixel| [pixel[0], pixel[1], pixel[2]]).collect()
}

#[test]
fn rescale_gives_the_pixels_that_wximage_rescale_gives() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/data/wximage/golden_rescale.json");
    let cases: Value = serde_json::from_str(&std::fs::read_to_string(path).expect("the golden file is read")).expect("JSON");
    let cases = cases.as_array().expect("an array");
    assert_eq!(cases.len(), 54);
    for case in cases {
        let number = |name: &str| case[name].as_i64().expect("a number") as i32;
        let alpha = (!case["alpha"].is_null()).then(|| bytes(&case["alpha"]));
        let input = Pixels { width: number("w"), height: number("h"), rgb: triples(&bytes(&case["rgb"])), alpha };
        let output = input.rescale(number("nw"), number("nh"));
        let label = format!("{}x{} to {}x{}", number("w"), number("h"), number("nw"), number("nh"));
        assert_eq!(output.rgb, triples(&bytes(&case["out_rgb"])), "{label}");
        assert_eq!(output.alpha, (!case["out_alpha"].is_null()).then(|| bytes(&case["out_alpha"])), "{label}");
    }
}
