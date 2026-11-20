// Port of KiCad 10.0.8 thirdparty/nanosvg/nanosvg.cpp (nsvg__isspace, nsvg__isdigit, nsvg__isnum, nsvg__atof,
// nsvg__parseNumber, nsvg__getNextPathItem, nsvg__getNextDashItem, nsvg__parseColor and its helpers, nsvg__parseOpacity,
// nsvg__parseMiterLimit, nsvg__parseUnits, nsvg__parseCoordinateRaw) and the sscanf calls of that file.

use super::colors::NAMED_COLORS;

pub(super) fn byte(s: &[u8], index: usize) -> u8 {
    s.get(index).copied().unwrap_or(0)
}

pub(super) fn is_space(c: u8) -> bool {
    matches!(c, b' ' | b'\t' | b'\n' | 0x0b | 0x0c | b'\r')
}

pub(super) fn is_digit(c: u8) -> bool {
    c.is_ascii_digit()
}

pub(super) fn is_num(c: u8) -> bool {
    matches!(c, b'0'..=b'9' | b'+' | b'-' | b'.' | b'e' | b'E')
}

fn digits(s: &[u8]) -> usize {
    s.iter().take_while(|c| is_digit(**c)).count()
}

fn strtoll(s: &[u8]) -> (i64, usize) {
    let n = digits(s);
    let mut value: i64 = 0;
    for &c in &s[..n] {
        value = value.saturating_mul(10).saturating_add(i64::from(c - b'0'));
    }
    (value, n)
}

fn strtol(s: &[u8]) -> (i64, usize) {
    let sign_len = usize::from(matches!(byte(s, 0), b'+' | b'-'));
    let (value, n) = strtoll(&s[sign_len..]);
    if n == 0 {
        return (0, 0);
    }
    (if byte(s, 0) == b'-' { -value } else { value }, sign_len + n)
}

pub(super) fn atof(s: &[u8]) -> f64 {
    let mut cur = 0;
    let mut sign = 1.0;
    match byte(s, 0) {
        b'+' => cur += 1,
        b'-' => {
            sign = -1.0;
            cur += 1;
        }
        _ => {}
    }
    let mut res = 0.0;
    let (mut has_int, mut has_frac) = (false, false);
    if is_digit(byte(s, cur)) {
        let (value, n) = strtoll(&s[cur..]);
        if n > 0 {
            res = value as f64;
            has_int = true;
            cur += n;
        }
    }
    if byte(s, cur) == b'.' {
        cur += 1;
        if is_digit(byte(s, cur)) {
            let (value, n) = strtoll(&s[cur..]);
            if n > 0 {
                res += value as f64 / 10f64.powf(n as f64);
                has_frac = true;
                cur += n;
            }
        }
    }
    if !has_int && !has_frac {
        return 0.0;
    }
    if matches!(byte(s, cur), b'e' | b'E') {
        cur += 1;
        let (exponent, n) = strtol(&s[cur.min(s.len())..]);
        if n > 0 {
            res *= 10f64.powf(exponent as f64);
        }
    }
    res * sign
}

pub(super) fn parse_number(s: &[u8], size: usize) -> (Vec<u8>, &[u8]) {
    let last = size - 1;
    let mut item = Vec::new();
    let push = |item: &mut Vec<u8>, c: u8| {
        if item.len() < last {
            item.push(c);
        }
    };
    let mut i = 0;
    if matches!(byte(s, i), b'-' | b'+') {
        push(&mut item, s[i]);
        i += 1;
    }
    while i < s.len() && is_digit(s[i]) {
        push(&mut item, s[i]);
        i += 1;
    }
    if byte(s, i) == b'.' {
        push(&mut item, b'.');
        i += 1;
        while i < s.len() && is_digit(s[i]) {
            push(&mut item, s[i]);
            i += 1;
        }
    }
    if matches!(byte(s, i), b'e' | b'E') {
        push(&mut item, s[i]);
        i += 1;
        if matches!(byte(s, i), b'-' | b'+') {
            push(&mut item, s[i]);
            i += 1;
        }
        while i < s.len() && is_digit(s[i]) {
            push(&mut item, s[i]);
            i += 1;
        }
    }
    (item, &s[i..])
}

pub(super) fn next_path_item(s: &[u8]) -> (Vec<u8>, &[u8]) {
    let skip = s.iter().take_while(|c| is_space(**c) || **c == b',').count();
    let s = &s[skip..];
    let Some(&first) = s.first() else { return (Vec::new(), s) };
    if matches!(first, b'-' | b'+' | b'.') || is_digit(first) {
        parse_number(s, 64)
    } else {
        (vec![first], &s[1..])
    }
}

pub(super) fn next_dash_item(s: &[u8]) -> (Vec<u8>, &[u8]) {
    let skip = s.iter().take_while(|c| is_space(**c) || **c == b',').count();
    let s = &s[skip..];
    let length = s.iter().take_while(|c| !is_space(**c) && **c != b',').count();
    (s[..length.min(63)].to_vec(), &s[length..])
}

fn skip_space(s: &[u8]) -> &[u8] {
    &s[s.iter().take_while(|c| is_space(**c)).count()..]
}

pub(super) fn scan_float(s: &[u8]) -> Option<(f32, &[u8])> {
    let s = skip_space(s);
    let mut i = usize::from(matches!(byte(s, 0), b'+' | b'-'));
    let int_digits = digits(&s[i..]);
    i += int_digits;
    let mut frac_digits = 0;
    if byte(s, i) == b'.' {
        frac_digits = digits(&s[i + 1..]);
        if int_digits > 0 || frac_digits > 0 {
            i += 1 + frac_digits;
        }
    }
    if int_digits == 0 && frac_digits == 0 {
        return None;
    }
    if matches!(byte(s, i), b'e' | b'E') {
        let exponent_sign = usize::from(matches!(byte(s, i + 1), b'+' | b'-'));
        let exponent_digits = digits(&s[(i + 1 + exponent_sign).min(s.len())..]);
        if exponent_digits > 0 {
            i += 1 + exponent_sign + exponent_digits;
        }
    }
    let text = std::str::from_utf8(&s[..i]).ok()?;
    Some((text.parse::<f32>().ok()?, &s[i..]))
}

fn scan_set(s: &[u8]) -> (usize, &[u8]) {
    let n = s.iter().take_while(|c| matches!(**c, b'%' | b',' | b' ' | b'\t')).count();
    (n, &s[n..])
}

pub(super) fn scan_view_box(s: &[u8]) -> Vec<f32> {
    let mut values = Vec::new();
    let mut rest = s;
    for index in 0..4 {
        if index > 0 {
            let (n, after) = scan_set(rest);
            if n == 0 {
                break;
            }
            rest = after;
        }
        let Some((value, after)) = scan_float(rest) else { break };
        values.push(value);
        rest = after;
    }
    values
}

fn scan_int(s: &[u8]) -> Option<(i32, &[u8])> {
    let s = skip_space(s);
    let sign_len = usize::from(matches!(byte(s, 0), b'+' | b'-'));
    let n = digits(&s[sign_len..]);
    if n == 0 {
        return None;
    }
    let (value, _) = strtoll(&s[sign_len..]);
    let value = if byte(s, 0) == b'-' { -value } else { value };
    Some((value as i32, &s[sign_len + n..]))
}

fn rgb(r: i32, g: i32, b: i32) -> u32 {
    (r as u32) | ((g as u32) << 8) | ((b as u32) << 16)
}

fn parse_color_hex(s: &[u8]) -> u32 {
    let s = &s[1..];
    let n = s.iter().take_while(|c| !is_space(**c)).count();
    let hex = |s: &[u8]| {
        let s = skip_space(s);
        let s = if s.len() > 1 && s[0] == b'0' && matches!(s[1], b'x' | b'X') { &s[2..] } else { s };
        let mut value: u32 = 0;
        for &c in s.iter().take_while(|c| c.is_ascii_hexdigit()) {
            value = value.wrapping_mul(16).wrapping_add((c as char).to_digit(16).unwrap_or(0));
        }
        value
    };
    let mut c = 0u32;
    if n == 6 {
        c = hex(s);
    } else if n == 3 {
        c = hex(s);
        c = (c & 0xf) | ((c & 0xf0) << 4) | ((c & 0xf00) << 8);
        c |= c << 4;
    }
    rgb(((c >> 16) & 0xff) as i32, ((c >> 8) & 0xff) as i32, (c & 0xff) as i32)
}

fn parse_color_rgb(s: &[u8]) -> u32 {
    let (mut r, mut g, mut b) = (-1, -1, -1);
    let mut percent = false;
    let mut rest = &s[4..];
    'scan: {
        let Some((value, after)) = scan_int(rest) else { break 'scan };
        r = value;
        rest = after;
        let (n, after) = scan_set(rest);
        if n == 0 {
            break 'scan;
        }
        percent = rest[..n].contains(&b'%');
        rest = after;
        let Some((value, after)) = scan_int(rest) else { break 'scan };
        g = value;
        rest = after;
        let (n, after) = scan_set(rest);
        if n == 0 {
            break 'scan;
        }
        rest = after;
        let Some((value, _)) = scan_int(rest) else { break 'scan };
        b = value;
    }
    if percent {
        rgb(r.wrapping_mul(255) / 100, g.wrapping_mul(255) / 100, b.wrapping_mul(255) / 100)
    } else {
        rgb(r, g, b)
    }
}

pub(super) fn parse_color(s: &[u8]) -> u32 {
    let s = &s[s.iter().take_while(|c| **c == b' ').count()..];
    if !s.is_empty() && s[0] == b'#' {
        return parse_color_hex(s);
    }
    if s.len() >= 4 && s.starts_with(b"rgb(") {
        return parse_color_rgb(s);
    }
    NAMED_COLORS.iter().find(|(name, _)| name.as_bytes() == s).map_or_else(|| rgb(128, 128, 128), |(_, color)| *color)
}

pub(super) fn parse_opacity(s: &[u8]) -> f32 {
    scan_float(s).map_or(0.0, |(value, _)| value).clamp(0.0, 1.0)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Units {
    User,
    Px,
    Pt,
    Pc,
    Mm,
    Cm,
    In,
    Percent,
    Em,
    Ex,
}

pub(super) fn parse_units(units: &[u8]) -> Units {
    match (byte(units, 0), byte(units, 1)) {
        (b'p', b'x') => Units::Px,
        (b'p', b't') => Units::Pt,
        (b'p', b'c') => Units::Pc,
        (b'm', b'm') => Units::Mm,
        (b'c', b'm') => Units::Cm,
        (b'i', b'n') => Units::In,
        (b'%', _) => Units::Percent,
        (b'e', b'm') => Units::Em,
        (b'e', b'x') => Units::Ex,
        _ => Units::User,
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Coordinate {
    pub value: f32,
    pub units: Units,
}

pub(super) fn parse_coordinate_raw(s: &[u8]) -> Coordinate {
    let Some((value, rest)) = scan_float(s) else { return Coordinate { value: 0.0, units: Units::User } };
    let rest = skip_space(rest);
    let length = rest.iter().take_while(|c| !is_space(**c)).count().min(31);
    Coordinate { value, units: parse_units(&rest[..length]) }
}
