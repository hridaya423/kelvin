use rune::{Color, Span};

const KEYWORDS: [&str; 35] = [
    "False", "None", "True", "and", "as", "assert", "async", "await", "break", "class", "continue", "def", "del", "elif", "else", "except", "finally", "for", "from", "global", "if", "import", "in", "is", "lambda", "nonlocal", "not", "or", "pass", "raise", "return", "try", "while", "with", "yield",
];

pub struct Palette {
    pub keyword: Color,
    pub string: Color,
    pub number: Color,
    pub comment: Color,
}

fn span(start: usize, end: usize, color: Color) -> Span {
    Span { start: start as u32, end: end as u32, color: Some(color), ..Span::default() }
}

pub fn spans(line: &str, palette: &Palette, offset: usize) -> Vec<Span> {
    let bytes = line.as_bytes();
    let mut spans = Vec::new();
    let mut at = 0;
    while at < bytes.len() {
        let byte = bytes[at];
        let start = at;
        if byte == b'#' {
            spans.push(Span { italic: true, ..span(offset + start, offset + bytes.len(), palette.comment) });
            break;
        }
        if byte == b'"' || byte == b'\'' {
            at += 1;
            while at < bytes.len() && bytes[at] != byte {
                at += if bytes[at] == b'\\' { 2 } else { 1 };
            }
            at = (at + 1).min(bytes.len());
            spans.push(span(offset + start, offset + at, palette.string));
        } else if byte.is_ascii_digit() {
            while at < bytes.len() && (bytes[at].is_ascii_alphanumeric() || bytes[at] == b'.' || bytes[at] == b'_') {
                at += 1;
            }
            spans.push(span(offset + start, offset + at, palette.number));
        } else if byte.is_ascii_alphabetic() || byte == b'_' {
            while at < bytes.len() && (bytes[at].is_ascii_alphanumeric() || bytes[at] == b'_') {
                at += 1;
            }
            if KEYWORDS.contains(&&line[start..at]) {
                spans.push(span(offset + start, offset + at, palette.keyword));
            }
        } else {
            at += line[at..].chars().next().map_or(1, char::len_utf8);
        }
    }
    spans
}

