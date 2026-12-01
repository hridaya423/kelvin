use std::path::{Path, PathBuf};

fn sources(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).expect("the source folder reads") {
        let path = entry.expect("an entry").path();
        if path.is_dir() {
            if path.file_name().is_some_and(|name| name != "theme" && name != "tests" && name != "bin") {
                sources(&path, out);
            }
        } else if path.extension().is_some_and(|e| e == "rs") && !path.file_stem().and_then(|s| s.to_str()).is_some_and(|stem| stem == "tests" || stem.ends_with("_tests")) {
            out.push(path);
        }
    }
}

fn starts_number(rest: &str) -> bool {
    rest.trim_start().starts_with(|c: char| c.is_ascii_digit() || c == '.' || c == '-')
}

fn literals(line: &str) -> Vec<&'static str> {
    let mut found = Vec::new();
    for (call, kind) in [(".radius(", "radius"), ("oklch(", "colour"), ("oklcha(", "colour"), ("Color::rgb(", "colour"), ("Color::rgba(", "colour"), ("Color::from_rgb(", "colour")] {
        let mut from = 0;
        while let Some(at) = line[from..].find(call) {
            let end = from + at + call.len();
            if starts_number(&line[end..]) {
                found.push(kind);
            }
            from = end;
        }
    }
    if line.contains("TextStyle::new(") || line.contains("TextStyle {") {
        found.push("type size");
    }
    found
}

fn button_faults(line: &str) -> Vec<&'static str> {
    let mut found = Vec::new();
    let mut from = 0;
    while let Some(at) = line[from..].find("ButtonVariant::") {
        let end = from + at + "ButtonVariant::".len();
        let name: String = line[end..].chars().take_while(|c| c.is_ascii_alphanumeric()).collect();
        if !matches!(name.as_str(), "Submit" | "Neutral" | "Ghost" | "Danger" | "Loading") {
            found.push("button variant outside the three weights");
        }
        from = end;
    }
    if line.contains("ControlSize::Small") || line.contains("ControlSize::Mini") {
        found.push("control under 24 px");
    }
    found
}

fn dialog_faults(line: &str) -> Vec<&'static str> {
    let mut found = Vec::new();
    for name in ["const HEADER_H: f32 = ", "const FOOTER_H: f32 = "] {
        if line.trim_start().starts_with(name) && !line.contains("space::DIALOG_") {
            found.push("dialog bar height");
        }
    }
    found
}

fn faults(check: fn(&str) -> Vec<&'static str>, fix: &str) -> Vec<String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    sources(&root, &mut files);
    let mut faults = Vec::new();
    for file in files {
        let text = std::fs::read_to_string(&file).expect("a source file reads");
        let lines: Vec<&str> = text.lines().collect();
        let mut in_tests = false;
        for (no, line) in lines.iter().enumerate() {
            if line.trim_start().starts_with("#[cfg(test)]") && lines.get(no + 1).is_some_and(|next| next.trim_end().ends_with('{')) {
                in_tests = true;
            }
            if in_tests {
                continue;
            }
            for kind in check(line) {
                faults.push(format!("{}:{}: {kind}; {fix}", file.strip_prefix(&root).unwrap_or(&file).display(), no + 1));
            }
        }
    }
    faults
}

#[test]
fn radii_type_sizes_and_colours_come_from_the_theme() {
    let faults = faults(literals, "use a token of crate::theme");
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

#[test]
fn buttons_take_one_of_the_three_weights_at_full_size() {
    let faults = faults(button_faults, "use shell::chrome::Weight");
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

#[test]
fn dialog_bars_take_their_heights_from_the_theme() {
    let faults = faults(dialog_faults, "use space::DIALOG_HEADER_H or space::DIALOG_FOOTER_H");
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

fn be16(b: &[u8], at: usize) -> u32 {
    u32::from(u16::from_be_bytes([b[at], b[at + 1]]))
}

fn be32(b: &[u8], at: usize) -> u32 {
    u32::from_be_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
}

fn covers(font: &[u8], ch: char) -> bool {
    let code = ch as u32;
    let tables = be16(font, 4) as usize;
    let Some(cmap) = (0..tables).map(|i| 12 + 16 * i).find(|&r| &font[r..r + 4] == b"cmap").map(|r| be32(font, r + 8) as usize) else { return false };
    let mut best = None;
    for i in 0..be16(font, cmap + 2) as usize {
        let r = cmap + 4 + 8 * i;
        let at = cmap + be32(font, r + 4) as usize;
        match (be16(font, r), be16(font, r + 2), be16(font, at)) {
            (3, 10, 12) | (0, 4, 12) => best = Some(at),
            (3, 1, 4) | (0, 3, 4) if best.is_none() => best = Some(at),
            _ => {}
        }
    }
    let Some(sub) = best else { return false };
    if be16(font, sub) == 12 {
        return (0..be32(font, sub + 12) as usize).map(|g| sub + 16 + 12 * g).any(|g| be32(font, g) <= code && code <= be32(font, g + 4) && (be32(font, g + 8) + code - be32(font, g)) != 0);
    }
    let segs = be16(font, sub + 6) as usize / 2;
    let (ends, starts, deltas, ranges) = (sub + 14, sub + 16 + 2 * segs, sub + 16 + 4 * segs, sub + 16 + 6 * segs);
    (0..segs).any(|i| {
        let (start, end) = (be16(font, starts + 2 * i), be16(font, ends + 2 * i));
        if code < start || code > end || end == 0xFFFF && code == 0xFFFF {
            return false;
        }
        let offset = be16(font, ranges + 2 * i) as usize;
        let glyph = if offset == 0 { code + be16(font, deltas + 2 * i) } else { be16(font, ranges + 2 * i + offset + 2 * (code - start) as usize) };
        glyph & 0xFFFF != 0
    })
}

fn characters(text: &str) -> Vec<char> {
    let mut found: Vec<char> = text.chars().filter(|c| !c.is_ascii()).collect();
    let mut from = 0;
    while let Some(at) = text[from..].find("\\u{") {
        let start = from + at + 3;
        let end = text[start..].find('}').map_or(start, |e| start + e);
        found.extend(u32::from_str_radix(&text[start..end], 16).ok().and_then(char::from_u32));
        from = end;
    }
    found
}

#[test]
fn every_character_in_the_interface_has_a_glyph_in_the_bundled_font() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    sources(&root, &mut files);
    let inter = &super::text::FONTS[..3];
    assert!(covers(inter[0], 'Ω') && !covers(inter[0], '\u{25be}'), "the cmap reader finds a present glyph and misses an absent one");
    let mut faults = Vec::new();
    for file in files {
        let text = std::fs::read_to_string(&file).expect("a source file reads");
        for ch in characters(&text) {
            if !ch.is_control() && !inter.iter().all(|font| covers(font, ch)) {
                faults.push(format!("{}: U+{:04X} {ch} has no glyph in Inter", file.strip_prefix(&root).unwrap_or(&file).display(), ch as u32));
            }
        }
    }
    faults.dedup();
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

#[test]
fn a_length_shows_kicad_decimals_for_its_unit() {
    use crate::shell::model::{Units, field_length, length_text};
    assert_eq!(length_text(110_490_000, Units::Mm), "110.4900 mm");
    assert_eq!(length_text(254_000, Units::Mil), "10.00 mil");
    assert_eq!(length_text(25_400_000, Units::Inch), "1.0000 in");
    assert_eq!([field_length(203_200, Units::Mm), field_length(203_200, Units::Mil), field_length(203_200, Units::Inch)], ["0.203", "8.0", "0.0080"], "a prefilled edit field gives a command the same value as before");
}
