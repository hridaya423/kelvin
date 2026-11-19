// Port of KiCad 10.0.8 utils/idftools/idf_parser.cpp (IDF3_BOARD::GetComponentOutline for one outline file),
// utils/idftools/idf_outlines.cpp (IDF3_COMP_OUTLINE::readData and readProperties, BOARD_OUTLINE::readOutlines for a
// component outline) and utils/idftools/idf_helpers.cpp (FetchIDFLine, GetIDFString).

use std::collections::BTreeSet;
use std::fmt;

use crate::pcb::export::idf_common::{compare_token, IdfOutline, IdfPoint, IdfSegment, IdfUnit, IDF_THOU_TO_MM, MIN_ANG};

/// The message of the `IDF_ERROR` that stops a read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IdfError(pub String);

impl fmt::Display for IdfError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for IdfError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CompType {
    Elec,
    Mech,
}

/// `IDF3_COMP_OUTLINE`: the height in mm and the loops, in mm.
#[derive(Debug, Clone, PartialEq)]
pub struct CompOutline {
    pub thickness: f64,
    pub outlines: Vec<IdfOutline>,
}

struct Fetched {
    text: String,
    comment: bool,
    pos: usize,
}

struct Lines<'a> {
    lines: Vec<&'a str>,
    next: usize,
}

fn is_space(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t' | b'\n' | 0x0b | 0x0c | b'\r')
}

impl<'a> Lines<'a> {
    fn new(text: &'a str) -> Lines<'a> {
        Lines { lines: text.split('\n').collect(), next: 0 }
    }

    /// `FetchIDFLine` until it gives a line: a comment loses its `#`, and a blank line that is not a comment is
    /// skipped. `None` at the end of the file.
    fn fetch(&mut self) -> Option<Fetched> {
        while self.next < self.lines.len() {
            let pos = self.next;
            self.next += 1;
            let raw = self.lines[pos];
            let (comment, rest) = match raw.strip_prefix('#') {
                Some(rest) => (true, rest),
                None => (false, raw),
            };
            let text = rest.trim_matches(|c: char| c.is_ascii() && is_space(c as u8));
            if text.is_empty() && !comment {
                continue;
            }
            return Some(Fetched { text: text.to_owned(), comment, pos });
        }
        None
    }

    fn rewind(&mut self, pos: usize) {
        self.next = pos;
    }
}

/// `GetIDFString`: the next word of `line` from `index`, or the text between the next pair of quotes. On failure
/// `token` keeps its value, and an unterminated quote still sets `quoted`.
fn get_idf_string(line: &str, token: &mut String, quoted: &mut bool, index: &mut usize) -> bool {
    let bytes = line.as_bytes();
    let len = bytes.len();
    let mut idx = *index;
    if idx >= len {
        return false;
    }
    while idx < len && is_space(bytes[idx]) {
        idx += 1;
    }
    if idx == len {
        *index = idx;
        return false;
    }
    let start;
    if bytes[idx] == b'"' {
        *quoted = true;
        idx += 1;
        start = idx;
        while idx < len && bytes[idx] != b'"' {
            idx += 1;
        }
        if idx == len {
            *index = idx;
            return false;
        }
        *token = String::from_utf8_lossy(&bytes[start..idx]).into_owned();
        idx += 1;
    } else {
        *quoted = false;
        start = idx;
        while idx < len && !is_space(bytes[idx]) {
            idx += 1;
        }
        *token = String::from_utf8_lossy(&bytes[start..idx]).into_owned();
    }
    *index = idx;
    true
}

/// The end of the number at the start of `bytes` that `std::istream >> double` reads, or `None` without one.
fn number_end(bytes: &[u8], fraction: bool) -> Option<usize> {
    let digits = |from: usize| bytes[from..].iter().take_while(|b| b.is_ascii_digit()).count();
    let mut end = usize::from(matches!(bytes.first(), Some(b'+' | b'-')));
    let whole = digits(end);
    end += whole;
    let mut mantissa = whole;
    if fraction && bytes.get(end) == Some(&b'.') {
        let decimals = digits(end + 1);
        mantissa += decimals;
        end += 1 + decimals;
    }
    if mantissa == 0 {
        return None;
    }
    if fraction && matches!(bytes.get(end), Some(b'e' | b'E')) {
        let sign = usize::from(matches!(bytes.get(end + 1), Some(b'+' | b'-')));
        let exponent = digits(end + 1 + sign);
        if exponent > 0 {
            end += 1 + sign + exponent;
        }
    }
    Some(end)
}

fn stream_double(token: &str) -> Option<f64> {
    let text = token.trim_start_matches(|c: char| c.is_ascii() && is_space(c as u8));
    text[..number_end(text.as_bytes(), true)?].parse().ok()
}

fn stream_int(token: &str) -> Option<i32> {
    let text = token.trim_start_matches(|c: char| c.is_ascii() && is_space(c as u8));
    text[..number_end(text.as_bytes(), false)?].parse().ok()
}

fn ends_section(token: &str) -> bool {
    token.get(..5).is_some_and(|start| compare_token(".END_", start))
}

fn invalid(violation: &str, line: &str) -> IdfError {
    IdfError(format!("\n* invalid outline: COMPONENT OUTLINE\n* violation: {violation}\n* line: '{line}'"))
}

fn field(line: &str, index: &mut usize, token: &mut String, quoted: &mut bool, number: usize, what: &str) -> Result<f64, IdfError> {
    let record = |problem: &str| IdfError(format!("\n* invalid outline: RECORD 3, FIELD {number} of COMPONENT OUTLINE {problem}\n* line: '{line}'"));
    if !get_idf_string(line, token, quoted, index) {
        return Err(record("does not exist"));
    }
    if *quoted {
        return Err(record("must not be in quotes"));
    }
    stream_double(token).ok_or_else(|| record(what))
}

/// `BOARD_OUTLINE::readOutlines` for a component outline, which holds a single loop with the index 0 or 1. The read
/// stops before the `PROP` or `.END_` line that follows the loop.
fn read_outlines(lines: &mut Lines, unit: IdfUnit) -> Result<Vec<IdfOutline>, IdfError> {
    let d_loc = 1e-5;
    let (mut closed, mut loop_idx, mut npts) = (false, -1, 0);
    let (mut entry, mut quoted) = (String::new(), false);
    let mut pre_pt = IdfPoint::default();
    let mut outlines: Vec<IdfOutline> = Vec::new();
    while let Some(line) = lines.fetch() {
        let iline = line.text.as_str();
        let mut idx = 0;
        get_idf_string(iline, &mut entry, &mut quoted, &mut idx);
        if quoted {
            return Err(invalid("RECORD 3, FIELD 1 is quoted", iline));
        }
        if ends_section(&entry) {
            lines.rewind(line.pos);
            if !outlines.is_empty() && npts > 0 && !closed {
                return Err(IdfError("invalid outline (not closed)".to_owned()));
            }
            return Ok(outlines);
        }
        let Some(tmp) = stream_int(&entry) else {
            if compare_token("PROP", &entry) {
                lines.rewind(line.pos);
                return Ok(outlines);
            }
            return Err(invalid("RECORD 3, FIELD 1 is not numeric", iline));
        };
        if tmp != loop_idx {
            if npts > 0 && !closed {
                return Err(IdfError(format!("invalid outline ( outline # {loop_idx} not closed)")));
            }
            if tmp < 0 {
                return Err(invalid("RECORD 3, FIELD 1 is invalid", iline));
            }
            if loop_idx != -1 {
                return Err(invalid("section may only have one outline", iline));
            }
            if tmp != 0 && tmp != 1 {
                return Err(invalid("RECORD 3, FIELD 1 is invalid (must be 0 or 1)", iline));
            }
            outlines.push(IdfOutline::default());
            loop_idx = tmp;
            npts = 0;
            closed = false;
        }
        let mut x = field(iline, &mut idx, &mut entry, &mut quoted, 2, "is an invalid X value")?;
        let mut y = field(iline, &mut idx, &mut entry, &mut quoted, 3, "is an invalid Y value")?;
        let ang = field(iline, &mut idx, &mut entry, &mut quoted, 4, "is not a valid angle")?;
        if unit == IdfUnit::Thou {
            x *= IDF_THOU_TO_MM;
            y *= IDF_THOU_TO_MM;
        }
        npts += 1;
        if npts == 1 {
            pre_pt = IdfPoint::new(x, y);
            if !(-MIN_ANG..=MIN_ANG).contains(&ang) {
                return Err(invalid("first point of an outline has a non-zero angle", iline));
            }
            continue;
        }
        if closed {
            return Err(invalid("adding a segment to a closed outline", iline));
        }
        let cur_pt = IdfPoint::new(x, y);
        let sp = if ang > -MIN_ANG && ang < MIN_ANG { IdfSegment::line(pre_pt, cur_pt) } else { IdfSegment::arc(pre_pt, cur_pt, ang, false) };
        let op = outlines.last_mut().expect("a loop was started");
        if sp.is_circle() {
            if !op.outline.is_empty() {
                return Err(invalid("adding a circle to a non-empty outline", iline));
            }
            closed = true;
        } else if op.outline.first().is_some_and(|first| cur_pt.matches(&first.start_point, d_loc)) {
            closed = true;
        }
        op.push(sp);
        pre_pt = cur_pt;
    }
    Err(IdfError("problems reading file (premature end of outline)".to_owned()))
}

/// `IDF3_COMP_OUTLINE::readProperties`: `PROP` lines with unique names, up to the `.END_` line.
fn read_properties(lines: &mut Lines) -> Result<(), IdfError> {
    let mut names = BTreeSet::new();
    let (mut token, mut quoted) = (String::new(), false);
    while let Some(line) = lines.fetch() {
        let iline = line.text.as_str();
        let mut idx = 0;
        if line.comment {
            return Err(invalid("comment within section", iline));
        }
        if !get_idf_string(iline, &mut token, &mut quoted, &mut idx) {
            return Err(invalid("bad property section (no PROP)", iline));
        }
        if quoted {
            return Err(invalid("PROP or .END must not be quoted", iline));
        }
        if ends_section(&token) {
            lines.rewind(line.pos);
            return Ok(());
        }
        if !compare_token("PROP", &token) {
            return Err(invalid("expecting PROP or .END_ELECTRICAL", iline));
        }
        if !get_idf_string(iline, &mut token, &mut quoted, &mut idx) {
            return Err(invalid("no PROP name", iline));
        }
        let name = token.clone();
        if !get_idf_string(iline, &mut token, &mut quoted, &mut idx) {
            return Err(invalid("no PROP value", iline));
        }
        if !names.insert(name.clone()) {
            return Err(invalid(&format!("duplicate property name \"{name}\""), iline));
        }
    }
    Ok(())
}

/// `IDF3_COMP_OUTLINE::readData` from the header line on, for IDF version 3.
fn read_data(lines: &mut Lines, header: &str) -> Result<CompOutline, IdfError> {
    let (mut token, mut quoted, mut idx) = (String::new(), false, 0);
    if !get_idf_string(header, &mut token, &mut quoted, &mut idx) {
        return Err(IdfError("\n* BUG: invalid invocation: blank header line".to_owned()));
    }
    if quoted {
        return Err(invalid("section name must not be in quotes", header));
    }
    let comp_type = if compare_token(".ELECTRICAL", &token) {
        CompType::Elec
    } else if compare_token(".MECHANICAL", &token) {
        CompType::Mech
    } else {
        return Err(invalid("expecting .ELECTRICAL or .MECHANICAL header", header));
    };
    let Some(line) = lines.fetch() else { return Err(IdfError("\n* invalid outline: COMPONENT OUTLINE\n* violation: premature end".to_owned())) };
    let iline = line.text.as_str();
    idx = 0;
    if line.comment {
        return Err(invalid("comment within section", iline));
    }
    if !get_idf_string(iline, &mut token, &mut quoted, &mut idx) {
        return Err(invalid("no GEOMETRY NAME", iline));
    }
    let geometry_empty = token.is_empty();
    if !get_idf_string(iline, &mut token, &mut quoted, &mut idx) {
        return Err(invalid("no PART NAME", iline));
    }
    if token.is_empty() && geometry_empty {
        return Err(invalid("both GEOMETRY and PART names are empty", iline));
    }
    if !get_idf_string(iline, &mut token, &mut quoted, &mut idx) {
        return Err(invalid("no UNIT type", iline));
    }
    let unit = if compare_token("MM", &token) {
        IdfUnit::Mm
    } else if compare_token("THOU", &token) {
        IdfUnit::Thou
    } else {
        return Err(invalid(&format!("invalid UNIT '{token}': must be one of MM or THOU"), iline));
    };
    if !get_idf_string(iline, &mut token, &mut quoted, &mut idx) {
        return Err(invalid("no height specified", iline));
    }
    let Some(mut thickness) = stream_double(&token) else { return Err(invalid(&format!("invalid height '{token}'"), iline)) };
    if unit == IdfUnit::Thou {
        thickness *= IDF_THOU_TO_MM;
    }
    let outlines = read_outlines(lines, unit)?;
    if comp_type == CompType::Elec {
        read_properties(lines)?;
    }
    let Some(line) = lines.fetch() else { return Err(IdfError("\n* invalid outline: COMPONENT OUTLINE\n* violation: premature end".to_owned())) };
    if line.comment {
        return Err(invalid("comment within section", &line.text));
    }
    match comp_type {
        CompType::Elec if !compare_token(".END_ELECTRICAL", &line.text) => Err(invalid("no .END_ELECTRICAL found", &line.text)),
        CompType::Mech if !compare_token(".END_MECHANICAL", &line.text) => Err(invalid("no .END_MECHANICAL found", &line.text)),
        _ => Ok(CompOutline { thickness, outlines }),
    }
}

/// `IDF3_BOARD::GetComponentOutline( aFullFileName )` on a new board: comment lines, then one `.ELECTRICAL` or
/// `.MECHANICAL` section.
pub fn read_component_outline(text: &str) -> Result<CompOutline, IdfError> {
    let mut lines = Lines::new(text);
    loop {
        let Some(line) = lines.fetch() else { return Err(IdfError("\n* problems reading file".to_owned())) };
        if line.comment {
            continue;
        }
        if compare_token(".ELECTRICAL", &line.text) || compare_token(".MECHANICAL", &line.text) {
            return read_data(&mut lines, &line.text);
        }
        return Err(IdfError(format!("faulty IDF component definition\n* Expecting .ELECTRICAL or .MECHANICAL, got '{}'\n", line.text)));
    }
}
