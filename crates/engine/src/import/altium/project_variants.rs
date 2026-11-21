// Port of KiCad 10.0.8 common/io/altium/altium_project_variants.cpp (AltiumUniqueIdToKiid, ParseVariationString,
// ParseAltiumProjectVariants).

use std::collections::BTreeMap;
use std::path::Path;

use crate::kiid::Kiid;

const NAMESPACE: [u8; 16] = [0x6f, 0x96, 0x19, 0xff, 0x8b, 0x86, 0xd0, 0x11, 0xb4, 0x2d, 0x00, 0xcf, 0x4f, 0xc9, 0x64, 0xff];

pub fn altium_unique_id_to_kiid(unique_id: &str) -> Kiid {
    let mut message = NAMESPACE.to_vec();
    message.extend_from_slice(unique_id.as_bytes());
    let digest = sha1(&message);
    let mut bytes = [0u8; 16];
    bytes.copy_from_slice(&digest[..16]);
    bytes[6] = (bytes[6] & 0x0f) | 0x50;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    Kiid(bytes)
}

fn sha1(message: &[u8]) -> [u8; 20] {
    let mut h: [u32; 5] = [0x67452301, 0xEFCDAB89, 0x98BADCFE, 0x10325476, 0xC3D2E1F0];
    let mut padded = message.to_vec();
    padded.push(0x80);
    while padded.len() % 64 != 56 {
        padded.push(0);
    }
    padded.extend_from_slice(&((message.len() as u64) * 8).to_be_bytes());
    for chunk in padded.chunks(64) {
        let mut w = [0u32; 80];
        for (i, word) in chunk.chunks(4).enumerate() {
            w[i] = u32::from_be_bytes([word[0], word[1], word[2], word[3]]);
        }
        for i in 16..80 {
            w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
        }
        let [mut a, mut b, mut c, mut d, mut e] = h;
        for (i, word) in w.iter().enumerate() {
            let (f, k) = match i {
                0..=19 => ((b & c) | (!b & d), 0x5A827999),
                20..=39 => (b ^ c ^ d, 0x6ED9EBA1),
                40..=59 => ((b & c) | (b & d) | (c & d), 0x8F1BBCDC),
                _ => (b ^ c ^ d, 0xCA62C1D6),
            };
            let temp = a.rotate_left(5).wrapping_add(f).wrapping_add(e).wrapping_add(k).wrapping_add(*word);
            e = d;
            d = c;
            c = b.rotate_left(30);
            b = a;
            a = temp;
        }
        for (state, value) in h.iter_mut().zip([a, b, c, d, e]) {
            *state = state.wrapping_add(value);
        }
    }
    let mut out = [0u8; 20];
    for (i, word) in h.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&word.to_be_bytes());
    }
    out
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct VariantEntry {
    pub designator: String,
    pub unique_id: String,
    pub kind: i32,
    pub alternate_fields: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ProjectVariant {
    pub name: String,
    pub description: String,
    pub variations: Vec<VariantEntry>,
}

fn wx_split(text: &str, separator: char, escape: char) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut previous = '\0';
    for character in text.chars() {
        if character == separator {
            if previous == escape {
                current.pop();
                current.push(character);
            } else {
                tokens.push(std::mem::take(&mut current));
            }
        } else {
            current.push(character);
        }
        previous = character;
    }
    if !current.is_empty() || previous == separator {
        tokens.push(current);
    }
    tokens
}

fn key_value(token: &str) -> Option<(&str, &str)> {
    let (key, value) = token.split_once('=')?;
    Some((key.trim(), value.trim()))
}

fn parse_variation_string(value: &str) -> VariantEntry {
    let mut entry = VariantEntry::default();
    let tokens = wx_split(value, '|', '\\');
    for token in &tokens {
        let Some((key, value)) = key_value(token) else { continue };
        if key.eq_ignore_ascii_case("Designator") {
            entry.designator = value.to_string();
        } else if key.eq_ignore_ascii_case("UniqueId") {
            entry.unique_id = value.rsplit_once('\\').map_or(value, |(_, last)| last).to_string();
        } else if key.eq_ignore_ascii_case("Kind") {
            entry.kind = value.parse::<i64>().map_or(0, |kind| kind as i32);
        }
    }
    let mut in_alternate_part = false;
    for token in &tokens {
        let Some((key, value)) = key_value(token) else { continue };
        if key.eq_ignore_ascii_case("AlternatePart") {
            in_alternate_part = true;
            if !value.is_empty() {
                entry.alternate_fields.insert("LibReference".to_string(), value.to_string());
            }
            continue;
        }
        if in_alternate_part && !value.is_empty() {
            entry.alternate_fields.insert(key.to_string(), value.to_string());
        }
    }
    entry
}

pub(super) struct IniGroup {
    pub name: String,
    entries: Vec<(String, String)>,
}

impl IniGroup {
    pub fn read(&self, key: &str) -> &str {
        self.entries.iter().find(|(name, _)| name.eq_ignore_ascii_case(key)).map_or("", |(_, value)| value.as_str())
    }
}

pub(super) fn read_ini(text: &str) -> Vec<IniGroup> {
    let mut groups: Vec<IniGroup> = Vec::new();
    let mut current: Option<usize> = None;
    for line in text.trim_start_matches('\u{feff}').lines() {
        let line = line.trim_start();
        if line.is_empty() || line.starts_with(';') || line.starts_with('#') {
            continue;
        }
        if let Some(rest) = line.strip_prefix('[') {
            let Some(end) = rest.find(']') else { continue };
            let name = &rest[..end];
            current = Some(match groups.iter().position(|group| group.name.eq_ignore_ascii_case(name)) {
                Some(existing) => existing,
                None => {
                    groups.push(IniGroup { name: name.to_string(), entries: Vec::new() });
                    groups.len() - 1
                }
            });
            continue;
        }
        let Some(group) = current else { continue };
        let key_end = line.find(|character: char| character == '=' || character.is_whitespace()).unwrap_or(line.len());
        let key = &line[..key_end];
        let Some(value) = line[key_end..].trim_start().strip_prefix('=') else { continue };
        let value = value.trim_start();
        if !groups[group].entries.iter().any(|(existing, _)| existing.eq_ignore_ascii_case(key)) {
            groups[group].entries.push((key.to_string(), value.to_string()));
        }
    }
    groups
}

pub fn parse_altium_project_variants(project_file: &Path) -> Vec<ProjectVariant> {
    let Ok(bytes) = std::fs::read(project_file) else { return Vec::new() };
    let mut variants = Vec::new();
    for group in read_ini(&String::from_utf8_lossy(&bytes)) {
        let Some(number) = group.name.strip_prefix("ProjectVariant") else { continue };
        if number.parse::<i64>().is_err() {
            continue;
        }
        let description = group.read("Description").to_string();
        let name = if description.is_empty() { group.name.clone() } else { description.clone() };
        let variation_count = group.read("VariationCount").parse::<i64>().unwrap_or(0);
        let mut variations = Vec::new();
        for index in 1..=variation_count {
            let value = group.read(&format!("Variation{index}"));
            if value.is_empty() {
                continue;
            }
            let entry = parse_variation_string(value);
            if !entry.designator.is_empty() {
                variations.push(entry);
            }
        }
        if !variations.is_empty() {
            variants.push(ProjectVariant { name, description, variations });
        }
    }
    variants
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha1_matches_the_standard_vector() {
        let digest = sha1(b"abc");
        let hex: String = digest.iter().map(|b| format!("{b:02x}")).collect();
        assert_eq!(hex, "a9993e364706816aba3e25717850c26c9cd0d89d");
    }
}
