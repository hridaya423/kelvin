// Port of KiCad 10.0.8 eeschema/sch_io/kicad_legacy/sch_io_kicad_legacy_helpers.cpp.

use std::fmt;

/// `THROW_PARSE_ERROR`: the message, the 1-based line number, and the byte offset in the line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LegacyLibError {
    pub message: String,
    pub line_number: usize,
    pub offset: usize,
}

impl fmt::Display for LegacyLibError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} in line {}, offset {}", self.message, self.line_number, self.offset)
    }
}

pub type R<T> = Result<T, LegacyLibError>;

/// `FILE_LINE_READER`: the lines of a file, each with its line end.
pub struct LineReader<'a> {
    lines: Vec<&'a [u8]>,
    next: usize,
}

impl<'a> LineReader<'a> {
    pub fn new(source: &'a [u8]) -> LineReader<'a> {
        LineReader { lines: source.split_inclusive(|&b| b == b'\n').collect(), next: 0 }
    }

    /// `ReadLine`: the next line, or `None` at the end of the file.
    pub fn read_line(&mut self) -> Option<&'a [u8]> {
        let line = self.lines.get(self.next).copied()?;
        self.next += 1;
        Some(line)
    }

    /// `Line`: the line that `read_line` gave last.
    pub fn line(&self) -> &'a [u8] {
        self.next.checked_sub(1).map_or(&[], |index| self.lines[index])
    }

    /// `SCH_PARSE_ERROR( text, reader, pos )`, with `pos` the rest of the current line.
    pub fn error<T>(&self, message: &str, pos: &[u8]) -> R<T> {
        Err(self.error_at(message, self.line().len().saturating_sub(pos.len())))
    }

    /// `THROW_PARSE_ERROR( text, source, line, lineNumber, offset )`.
    pub fn error_at(&self, message: &str, offset: usize) -> LegacyLibError {
        LegacyLibError { message: message.to_string(), line_number: self.next, offset }
    }
}

/// `*aLine`: the character at a position, with 0 at the end of the line.
pub fn first(s: &[u8]) -> u8 {
    s.first().copied().unwrap_or(0)
}

/// `isspace` in the C locale.
pub fn is_space(c: u8) -> bool {
    matches!(c, b' ' | b'\t' | b'\n' | 0x0b | 0x0c | b'\r')
}

pub fn skip_space(s: &[u8]) -> &[u8] {
    let start = s.iter().position(|&c| !is_space(c)).unwrap_or(s.len());
    &s[start..]
}

pub fn is_eol(c: u8) -> bool {
    c == b'\n' || c == b'\r' || c == 0
}

/// `From_UTF8`: invalid UTF-8 falls back to an 8-bit reading, as `wxString::From8BitData` does.
pub fn from_utf8(bytes: &[u8]) -> String {
    match std::str::from_utf8(bytes) {
        Ok(text) => text.to_string(),
        Err(_) => bytes.iter().map(|&b| b as char).collect(),
    }
}

/// `strCompare`: the rest of the line after the token and its spaces, if the line starts with the token in any case
/// and the token ends there.
pub fn str_compare<'a>(token: &str, line: &'a [u8]) -> Option<&'a [u8]> {
    let len = token.len();
    let matches = line.len() >= len && line[..len].eq_ignore_ascii_case(token.as_bytes());
    let after = first(&line[len.min(line.len())..]);
    (matches && (is_space(after) || after == 0)).then(|| skip_space(&line[len..]))
}

/// `parseInt`: `strtol` on a 32-bit `long`, then the spaces after the number.
pub fn parse_int<'a>(reader: &LineReader, line: &'a [u8]) -> R<(i32, &'a [u8])> {
    if line.is_empty() {
        return reader.error("unexpected end of line", line);
    }
    let start = line.len() - skip_space(line).len();
    let mut end = start;
    let negative = matches!(line.get(end), Some(b'-'));
    if matches!(line.get(end), Some(b'-' | b'+')) {
        end += 1;
    }
    let digits_start = end;
    let mut value: i64 = 0;
    while let Some(&c) = line.get(end).filter(|c| c.is_ascii_digit()) {
        value = (value * 10 + i64::from(c - b'0')).min(i64::from(u32::MAX) + 1);
        end += 1;
    }
    if end == digits_start {
        return Ok((0, skip_space(line)));
    }
    let value = if negative { -value } else { value };
    if value > i64::from(i32::MAX) || value < i64::from(i32::MIN) {
        return reader.error("invalid integer value", line);
    }
    Ok((value as i32, skip_space(&line[end..])))
}

/// `parseChar`.
pub fn parse_char<'a>(reader: &LineReader, line: &'a [u8]) -> R<(u8, &'a [u8])> {
    let token = skip_space(line);
    if token.is_empty() {
        return reader.error("unexpected end of line", token);
    }
    if !is_space(first(&token[1..])) {
        return reader.error("expected single character token", token);
    }
    Ok((token[0], skip_space(&token[2..])))
}

/// `parseUnquotedString`. With `can_be_empty`, an empty rest gives an empty string and leaves the position.
pub fn parse_unquoted_string<'a>(reader: &LineReader, line: &'a [u8], can_be_empty: bool) -> R<(String, &'a [u8])> {
    let token = skip_space(line);
    if token.is_empty() {
        if can_be_empty {
            return Ok((String::new(), line));
        }
        return reader.error("unexpected end of line", line);
    }
    let end = token.iter().position(|&c| is_space(c)).unwrap_or(token.len());
    Ok((from_utf8(&token[..end]), skip_space(&token[end..])))
}

/// `parseQuotedString`: the text between the quotes, with `\"` and `\\` unescaped. Only spaces are skipped after it.
pub fn parse_quoted_string<'a>(reader: &LineReader, line: &'a [u8], can_be_empty: bool) -> R<(String, &'a [u8])> {
    let token = skip_space(line);
    if token.is_empty() {
        if can_be_empty {
            return Ok((String::new(), line));
        }
        return reader.error("unexpected end of line", line);
    }
    if token[0] != b'"' {
        return reader.error("expecting opening quote", line);
    }
    let mut utf8 = Vec::new();
    let mut i = 1;
    while i < token.len() {
        match token[i] {
            b'\\' => {
                i += 1;
                let Some(&escaped) = token.get(i) else { return reader.error("unexpected end of line", line) };
                if escaped != b'"' && escaped != b'\\' {
                    utf8.push(b'\\');
                }
                utf8.push(escaped);
            }
            b'"' => break,
            c => utf8.push(c),
        }
        i += 1;
    }
    let text = from_utf8(&utf8);
    if text.is_empty() && !can_be_empty {
        return reader.error("expected quoted string", line);
    }
    let rest = token.get(i + 1..).unwrap_or(&[]);
    let spaces = rest.iter().take_while(|&&c| c == b' ').count();
    Ok((text, &rest[spaces..]))
}
