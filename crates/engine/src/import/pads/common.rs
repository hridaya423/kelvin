// Port of KiCad 10.0.8 common/io/pads/pads_common.cpp.

use super::stream::{stod, stoi};
use crate::import::cadstar::archive::decode_windows_1252;
use crate::pcb::shape::LineStyle;

/// `PADS_COMMON::GenerateDeterministicUuid`.
pub fn generate_deterministic_uuid(identifier: &str) -> String {
    const FNV_PRIME: u64 = 0x0000_0100_0000_01B3;
    const FNV_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
    let hash = |salt: &str| {
        let mut value = FNV_OFFSET;
        for byte in format!("{salt}{identifier}").bytes() {
            value ^= byte as u64;
            value = value.wrapping_mul(FNV_PRIME);
        }
        value
    };
    let hash1 = hash("PADS1:");
    let hash2 = hash("PADS2:");
    let version = ((hash1 & 0xFFFF) & 0x0FFF) | 0x4000;
    let variant = ((hash2 >> 48) & 0x3FFF) | 0x8000;
    format!("{:08x}-{:04x}-{:04x}-{:04x}-{:012x}", hash1 >> 32, (hash1 >> 16) & 0xFFFF, version, variant, hash2 & 0xFFFF_FFFF_FFFF)
}

/// `PADS_COMMON::ParseInt`.
pub fn parse_int(text: &str, default: i32) -> i32 {
    stoi(text).map_or(default, |(value, _)| value)
}

/// `PADS_COMMON::ParseDouble`.
pub fn parse_double(text: &str, default: f64) -> f64 {
    stod(text).map_or(default, |(value, _)| value)
}

/// `PADS_COMMON::ConvertInvertedNetName`.
pub fn convert_inverted_net_name(net_name: &str) -> String {
    match net_name.strip_prefix('/') {
        Some(rest) if !net_name.is_empty() => format!("~{{{rest}}}"),
        _ => net_name.to_string(),
    }
}

/// `PADS_COMMON::ConvertText`. The parsers keep each byte of the file as one `char` (`bytes_to_text`), as a
/// `std::string` holds it; the text is UTF-8 when the bytes are valid, else Windows-1252.
pub fn convert_text(text: &str) -> String {
    let bytes: Vec<u8> = text.chars().map(|c| c as u32 as u8).collect();
    match std::str::from_utf8(&bytes) {
        Ok(decoded) => decoded.to_string(),
        Err(_) => decode_windows_1252(&bytes),
    }
}

/// The bytes of a file as the parsers hold them: one `char` per byte.
pub fn bytes_to_text(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| *byte as char).collect()
}

/// `PADS_COMMON::PadsLineStyleToKiCad`.
pub fn pads_line_style_to_kicad(pads_style: i32) -> LineStyle {
    match (pads_style & 0xFF) as u8 as i8 {
        0 => LineStyle::Dash,
        1 | -1 => LineStyle::Solid,
        -2 => LineStyle::Dash,
        -3 => LineStyle::Dot,
        -4 => LineStyle::DashDot,
        -5 => LineStyle::DashDotDot,
        _ => LineStyle::Solid,
    }
}
