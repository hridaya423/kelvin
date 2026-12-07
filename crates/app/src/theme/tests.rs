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
    for (call, kind) in [(".press_scale(", "press scale"), (".radius(", "radius"), ("oklch(", "colour"), ("oklcha(", "colour"), ("Color::rgb(", "colour"), ("Color::rgba(", "colour"), ("Color::from_rgb(", "colour")] {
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

fn outside_tests(text: &str) -> impl Iterator<Item = (usize, &str)> {
    let mut lines = text.lines().enumerate().peekable();
    std::iter::from_fn(move || loop {
        let (no, line) = lines.next()?;
        let opens = line.trim_start().starts_with("#[cfg(test)]") && lines.peek().is_some_and(|(_, next)| next.trim_end().ends_with('{'));
        if !opens {
            return Some((no, line));
        }
        let close = format!("{}}}", &line[..line.len() - line.trim_start().len()]);
        lines.find(|(_, line)| *line == close);
    })
}

fn faults(check: fn(&str) -> Vec<&'static str>, fix: &str) -> Vec<String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    sources(&root, &mut files);
    let mut faults = Vec::new();
    for file in files {
        let text = std::fs::read_to_string(&file).expect("a source file reads");
        for (no, line) in outside_tests(&text) {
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
fn code_after_a_test_module_is_still_checked() {
    let source = "a\n#[cfg(test)]\nmod tests {\n    b\n}\nc\nmod m {\n    #[cfg(test)]\n    fn t() {\n        d\n    }\n    e\n}";
    let seen: Vec<&str> = outside_tests(source).map(|(_, line)| line.trim()).collect();
    assert_eq!(seen, ["a", "c", "mod m {", "e", "}"]);
}

fn hand_built_colours(line: &str) -> Vec<&'static str> {
    line.match_indices("Color { r").map(|_| "hand-built colour").collect()
}

fn pure_colours(line: &str) -> Vec<&'static str> {
    ["Color::WHITE", "Color::BLACK"].iter().flat_map(|name| line.match_indices(name)).map(|_| "pure white or black").collect()
}

fn spacing_literals(line: &str) -> Vec<&'static str> {
    [".px(", ".py(", ".pt(", ".pb(", ".pl(", ".pr(", ".gap(", ".m(", ".mx(", ".my(", ".mt(", ".mb(", ".ml(", ".mr(", ".padding("]
        .iter()
        .flat_map(|call| line.match_indices(call).filter(|(at, call)| starts_number(&line[at + call.len()..])))
        .map(|_| "spacing literal")
        .collect()
}

#[test]
fn raw_colours_and_spacing_literals_do_not_grow() {
    for (check, most, fix) in [
        (hand_built_colours as fn(&str) -> Vec<&'static str>, 21, "use a token of crate::theme, or crate::theme::srgb for a design's own colour"),
        (pure_colours, 2, "use a token of crate::theme"),
        (spacing_literals, 2349, "use a token of crate::theme::space"),
    ] {
        let found = faults(check, fix);
        assert!(found.len() <= most, "{} now, {most} allowed; the last ones:\n{}", found.len(), found.iter().rev().take(5).cloned().collect::<Vec<_>>().join("\n"));
    }
}

#[test]
fn buttons_take_one_of_the_three_weights_at_full_size() {
    let faults = faults(button_faults, "use shell::chrome::Weight");
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

fn ellipsis_faults(line: &str) -> Vec<&'static str> {
    let mut found = Vec::new();
    for call in ["Button::new(\"", "Button { label: \"", "button(\""] {
        if let Some(at) = line.find(call) {
            let rest = &line[at + call.len()..];
            if rest.split('"').next().is_some_and(|label| label.contains("...")) {
                found.push("three dots in a button label");
            }
        }
    }
    found
}

#[test]
fn button_labels_use_the_single_ellipsis_character() {
    let faults = faults(ellipsis_faults, "write the ellipsis character");
    assert!(faults.is_empty(), "{}", faults.join("
"));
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
    assert_eq!([field_length(203_200, Units::Mm), field_length(203_200, Units::Mil), field_length(203_200, Units::Inch)], ["0.2032", "8", "0.008"], "a prefilled edit field shows KiCad's full precision");
}

fn motion_faults(line: &str) -> Vec<&'static str> {
    ["Spring::new(", "Spring::smooth(", "Spring::snappy(", "Curve::tween(", "Easing::"].iter().filter(|call| line.contains(**call)).map(|_| "motion literal").collect()
}

#[test]
fn motion_durations_and_curves_come_from_the_theme() {
    let faults = faults(motion_faults, "use a token of crate::theme::motion");
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

#[test]
fn every_motion_token_settles_inside_200_ms_without_overshoot() {
    use super::motion::{FAST, MODERATE, SLOW};
    for (name, spring) in [("FAST", FAST), ("MODERATE", MODERATE), ("SLOW", SLOW)] {
        let settled = spring.settling_duration(0.02);
        assert!(settled <= 0.2, "{name} settles in {settled} s");
        assert!(spring.bounce <= 0.0, "{name} overshoots");
    }
    assert!(super::motion::FAST_EXIT < 0.2 && super::motion::MODERATE_EXIT < 0.2);
}

#[test]
fn the_default_fade_of_every_mounted_element_and_dialog_runs_on_the_motion_tokens() {
    use super::motion::{MODERATE, MODERATE_EXIT};
    let springs = rune::default_transition().springs;
    assert_eq!(springs.enter, MODERATE);
    assert_eq!(springs.exit.duration, MODERATE_EXIT);
    assert!(springs.exit.bounce <= 0.0);
    assert!(springs.exit.settling_duration(0.02) <= 0.2);
}

fn chain_around(text: &str, at: usize) -> &str {
    let bytes = text.as_bytes();
    let mut depth = 0i32;
    let mut start = at;
    while start > 0 {
        match bytes[start - 1] {
            b')' | b']' | b'}' => depth += 1,
            b'(' | b'[' | b'{' => {
                depth -= 1;
                if depth < 0 {
                    break;
                }
            }
            b';' | b',' if depth == 0 => break,
            _ => {}
        }
        start -= 1;
    }
    depth = 0;
    let mut end = at;
    while end < bytes.len() {
        match bytes[end] {
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' => {
                depth -= 1;
                if depth < 0 {
                    break;
                }
            }
            b';' | b',' if depth == 0 => break,
            _ => {}
        }
        end += 1;
    }
    &text[start..end]
}

fn presses_at_top_level(chain: &str) -> bool {
    let mut depth = 0i32;
    for (i, ch) in chain.char_indices() {
        match ch {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth -= 1,
            '.' if depth == 0 && chain[i..].starts_with(".press(") => return true,
            _ => {}
        }
    }
    false
}

#[test]
fn every_hover_overlay_comes_with_a_press_overlay() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    sources(&root, &mut files);
    let mut faults = Vec::new();
    for file in files {
        let text = std::fs::read_to_string(&file).expect("a source file reads");
        let code = text.split("#[cfg(test)]").next().unwrap_or(&text);
        for (at, _) in code.match_indices(".hover(") {
            if !presses_at_top_level(chain_around(code, at)) {
                faults.push(format!("{}:{}: a hover overlay with no press overlay; add .press(c.pressed)", file.strip_prefix(&root).unwrap_or(&file).display(), code[..at].matches('\n').count() + 1));
            }
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

#[test]
fn every_text_input_names_its_ink() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    sources(&root, &mut files);
    let mut faults = Vec::new();
    for file in files {
        let text = std::fs::read_to_string(&file).expect("a source file reads");
        let code = text.split("#[cfg(test)]").next().unwrap_or(&text);
        for (at, _) in code.match_indices("text_input(&") {
            let statement = &code[at..code[at..].find(';').map_or(code.len(), |end| at + end)];
            if !statement.contains(".color(") {
                faults.push(format!("{}:{}: a text input with no ink, which draws white; add .color(c.ink)", file.strip_prefix(&root).unwrap_or(&file).display(), code[..at].matches('\n').count() + 1));
            }
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

#[test]
fn every_tab_switches_its_page_at_once() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    sources(&root, &mut files);
    let mut faults = Vec::new();
    for file in files {
        let text = std::fs::read_to_string(&file).expect("a source file reads");
        let code = text.split("#[cfg(test)]").next().unwrap_or(&text);
        for (at, _) in code.match_indices(".role(\"tab\")") {
            if !chain_around(code, at).contains("tx.instant()") {
                faults.push(format!("{}:{}: a tab whose page fades over the page before it; press with on_press_tx and tx.instant()", file.strip_prefix(&root).unwrap_or(&file).display(), code[..at].matches('\n').count() + 1));
            }
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

#[test]
fn pull_request_strips_draw_sheets_in_the_app_colours() {
    for appearance in super::Appearance::ALL {
        let app: std::collections::HashMap<_, _> = super::schematic::sheet_colors(super::LayerPalette::Kelvin, &appearance.colors(), None).into_iter().collect();
        let strip = kelvin_render::sch::kelvin_sheet_theme(appearance == super::Appearance::Cold);
        assert_eq!(strip.len(), app.len());
        for (layer, color) in strip {
            let own = &app[&layer];
            let apart = [own.r - color.r, own.g - color.g, own.b - color.b, own.a - color.a].into_iter().fold(0.0_f64, |most, gap| most.max(gap.abs()));
            assert!(apart < 0.01, "layer {layer} in {appearance:?}: {own:?} and {color:?}");
        }
    }
}

#[test]
fn guides_and_their_labels_read_against_their_ground_in_both_themes() {
    let luminance = |c: rune::Color| 0.2126 * c.r + 0.7152 * c.g + 0.0722 * c.b;
    let contrast = |a: rune::Color, b: rune::Color| {
        let (x, y) = (luminance(a), luminance(b));
        (x.max(y) + 0.05) / (x.min(y) + 0.05)
    };
    for appearance in super::Appearance::ALL {
        let c = appearance.colors();
        assert!(contrast(c.guide, c.ground) >= 4.5, "{}: the guide on its casing", appearance.name());
        assert!(contrast(c.guide_ink, c.guide) >= 4.5, "{}: the spacing label", appearance.name());
        assert_ne!(c.guide, c.accent, "{}: KiCad's snap lines use the accent", appearance.name());
    }
}

fn off_grid_spacing(line: &str) -> Vec<&'static str> {
    [".px(", ".py(", ".pt(", ".pb(", ".pl(", ".pr(", ".gap(", ".m(", ".mx(", ".my(", ".mt(", ".mb(", ".ml(", ".mr(", ".padding("]
        .iter()
        .flat_map(|call| {
            line.match_indices(call).filter_map(move |(at, call)| {
                let number: String = line[at + call.len()..].trim_start().chars().take_while(|c| c.is_ascii_digit() || *c == '.').collect();
                number.parse::<f32>().ok().filter(|value| value % 4.0 != 0.0).map(|_| "spacing literal off the 4 px grid")
            })
        })
        .collect()
}

const GRID_BUDGET: &str = include_str!("grid_budget.txt");

#[test]
fn spacing_literals_off_the_four_pixel_grid_only_go_down_in_each_file() {
    let mut counted = std::collections::BTreeMap::<String, usize>::new();
    for fault in faults(off_grid_spacing, "use a step of crate::theme::step") {
        let file = fault.split(':').next().unwrap_or_default().replace('\\', "/");
        *counted.entry(file).or_default() += 1;
    }
    let budget: std::collections::BTreeMap<&str, usize> = GRID_BUDGET.lines().filter_map(|line| line.split_once('\t')).map(|(file, count)| (file, count.parse().expect("a count"))).collect();
    let table: String = counted.iter().map(|(file, count)| format!("{file}\t{count}\n")).collect();
    let mut faults = Vec::new();
    for (file, count) in &counted {
        match budget.get(file.as_str()) {
            Some(allowed) if count == allowed => {}
            Some(allowed) if count < allowed => faults.push(format!("{file}: {count} off the grid, {allowed} in the budget: lower it")),
            Some(allowed) => faults.push(format!("{file}: {count} off the grid, only {allowed} allowed")),
            None => faults.push(format!("{file}: {count} off the grid, none allowed")),
        }
    }
    for (file, allowed) in &budget {
        if !counted.contains_key(*file) {
            faults.push(format!("{file}: none off the grid, {allowed} in the budget: remove its line"));
        }
    }
    assert!(faults.is_empty(), "{}\nthe budget as it stands now (theme/grid_budget.txt):\n{table}", faults.join("\n"));
}

#[test]
#[ignore = "fails until the cold `pressed` alpha of 0.115 (branch t3/pf-ux-contrast) replaces 0.1"]
fn the_cold_theme_tells_a_pressed_control_from_an_active_one() {
    for appearance in super::Appearance::ALL {
        let c = appearance.colors();
        assert_ne!(c.active, c.pressed, "{}: a pressed control looks like an active one", appearance.name());
    }
}

fn frame_touches(line: &str) -> Vec<&'static str> {
    const KINDS: [(&str, &[&str]); 5] = [
        ("file", &["std::fs::", "File::open(", "File::create(", "atomic_file::"]),
        ("process", &["Command::new("]),
        ("wait", &[".join()", ".recv()", ".lock()"]),
        ("settings", &["HistoryConfig::load(", "AutoBackup::load(", "load_from_file("]),
        ("whole design", &["engine_apply(", "engine_apply_all(", ".apply_batch(", ".query("]),
    ];
    KINDS.iter().flat_map(|(kind, patterns)| patterns.iter().flat_map(move |pattern| line.match_indices(pattern).map(move |_| *kind))).collect()
}

const FRAME_TOUCH_BUDGET: &str = include_str!("frame_touch_budget.txt");

#[test]
fn places_that_read_or_write_a_file_start_a_process_wait_or_walk_the_design_only_go_down_in_each_file() {
    let mut counted = std::collections::BTreeMap::<(String, &str), usize>::new();
    for fault in faults(frame_touches, "") {
        let (place, rest) = fault.split_once(": ").unwrap_or_default();
        let kind = rest.trim_end_matches("; ");
        let kind = ["file", "process", "wait", "settings", "whole design"].into_iter().find(|known| *known == kind).expect("a known kind");
        *counted.entry((place.split(':').next().unwrap_or_default().replace('\\', "/"), kind)).or_default() += 1;
    }
    let budget: std::collections::BTreeMap<(&str, &str), usize> = FRAME_TOUCH_BUDGET
        .lines()
        .filter_map(|line| {
            let mut parts = line.split('\t');
            Some(((parts.next()?, parts.next()?), parts.next()?.parse().expect("a count")))
        })
        .collect();
    let table: String = counted.iter().map(|((file, kind), count)| format!("{file}\t{kind}\t{count}\n")).collect();
    let mut faults = Vec::new();
    for ((file, kind), count) in &counted {
        match budget.get(&(file.as_str(), *kind)) {
            Some(allowed) if count == allowed => {}
            Some(allowed) if count < allowed => faults.push(format!("{file}: {count} places of kind '{kind}', {allowed} in the budget: lower it")),
            Some(allowed) => faults.push(format!("{file}: {count} places of kind '{kind}', only {allowed} allowed: a new one must run off the frame thread; if it does, raise the budget")),
            None => faults.push(format!("{file}: {count} places of kind '{kind}', none allowed: run it off the frame thread; if it already does, add it to the budget")),
        }
    }
    for (file, kind) in budget.keys() {
        if !counted.contains_key(&(file.to_string(), *kind)) {
            faults.push(format!("{file}: no place of kind '{kind}' left: remove its line from the budget"));
        }
    }
    assert!(faults.is_empty(), "{}\nthe budget as it stands now (theme/frame_touch_budget.txt):\n{table}", faults.join("\n"));
}
