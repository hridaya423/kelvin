// Port of KiCad 10.0.8 common/io/kicad/kicad_io_utils.cpp (Prettify) and common/richio.cpp (Quotes).

use std::borrow::Cow;
use std::fmt;
use std::ops::Range;

#[derive(Debug, Clone, PartialEq)]
pub enum Node<'a> {
    List(List<'a>),
    Atom(Atom<'a>),
}

#[derive(Debug, Clone, PartialEq)]
pub struct List<'a> {
    pub items: Vec<Node<'a>>,
    pub span: Range<usize>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Atom<'a> {
    /// The text as it stands in the file. A quoted atom keeps its escapes and drops its quotes.
    pub raw: &'a str,
    pub quoted: bool,
    pub start: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParseError {
    pub offset: usize,
    pub kind: ParseErrorKind,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ParseErrorKind {
    UnexpectedEnd,
    UnexpectedClose,
    UnterminatedString,
    NoRootList,
    TrailingContent,
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?} at byte {}", self.kind, self.offset)
    }
}

impl std::error::Error for ParseError {}

pub fn parse(src: &str) -> Result<List<'_>, ParseError> {
    let bytes = src.as_bytes();
    let mut pos = skip_whitespace(bytes, 0);
    if bytes.get(pos) != Some(&b'(') {
        return Err(ParseError { offset: pos, kind: ParseErrorKind::NoRootList });
    }
    let mut open: Vec<(usize, Vec<Node<'_>>)> = Vec::new();
    loop {
        pos = skip_whitespace(bytes, pos);
        let Some(&byte) = bytes.get(pos) else {
            return Err(ParseError { offset: pos, kind: ParseErrorKind::UnexpectedEnd });
        };
        match byte {
            b'(' => {
                open.push((pos, Vec::new()));
                pos += 1;
            }
            b')' => {
                let (start, items) = open.pop().ok_or(ParseError { offset: pos, kind: ParseErrorKind::UnexpectedClose })?;
                pos += 1;
                let list = List { items, span: start..pos };
                match open.last_mut() {
                    Some((_, parent)) => parent.push(Node::List(list)),
                    None => {
                        let rest = skip_whitespace(bytes, pos);
                        if rest != bytes.len() {
                            return Err(ParseError { offset: rest, kind: ParseErrorKind::TrailingContent });
                        }
                        return Ok(list);
                    }
                }
            }
            b'"' => {
                let end = string_end(bytes, pos + 1).ok_or(ParseError { offset: pos, kind: ParseErrorKind::UnterminatedString })?;
                let atom = Atom { raw: &src[pos + 1..end], quoted: true, start: pos };
                open.last_mut().expect("the root list is open").1.push(Node::Atom(atom));
                pos = end + 1;
            }
            _ => {
                let end = bytes[pos..].iter().position(|b| is_whitespace(*b) || *b == b'(' || *b == b')').map_or(bytes.len(), |n| pos + n);
                let atom = Atom { raw: &src[pos..end], quoted: false, start: pos };
                open.last_mut().expect("the root list is open").1.push(Node::Atom(atom));
                pos = end;
            }
        }
    }
}

fn is_whitespace(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t' | b'\n' | b'\r')
}

fn skip_whitespace(bytes: &[u8], mut pos: usize) -> usize {
    while bytes.get(pos).is_some_and(|b| is_whitespace(*b)) {
        pos += 1;
    }
    pos
}

fn string_end(bytes: &[u8], mut pos: usize) -> Option<usize> {
    loop {
        match *bytes.get(pos)? {
            b'"' => return Some(pos),
            b'\\' => pos += 2,
            _ => pos += 1,
        }
    }
}

impl<'a> Node<'a> {
    pub fn as_list(&self) -> Option<&List<'a>> {
        match self {
            Node::List(list) => Some(list),
            Node::Atom(_) => None,
        }
    }

    pub fn as_atom(&self) -> Option<&Atom<'a>> {
        match self {
            Node::Atom(atom) => Some(atom),
            Node::List(_) => None,
        }
    }

    pub fn span(&self) -> Range<usize> {
        match self {
            Node::List(list) => list.span.clone(),
            Node::Atom(atom) => atom.span(),
        }
    }
}

impl<'a> List<'a> {
    /// The first atom of the list: `segment` in `(segment ...)`.
    pub fn name(&self) -> &'a str {
        match self.items.first() {
            Some(Node::Atom(atom)) if !atom.quoted => atom.raw,
            _ => "",
        }
    }

    /// The items after the name.
    pub fn args(&self) -> &[Node<'a>] {
        self.items.get(1..).unwrap_or(&[])
    }

    pub fn children(&self) -> impl Iterator<Item = &List<'a>> {
        self.items.iter().filter_map(Node::as_list)
    }

    pub fn child(&self, name: &str) -> Option<&List<'a>> {
        self.children().find(|list| list.name() == name)
    }

    pub fn atom(&self, index: usize) -> Option<&Atom<'a>> {
        self.args().get(index).and_then(Node::as_atom)
    }
}

impl<'a> Atom<'a> {
    pub fn span(&self) -> Range<usize> {
        let quotes = if self.quoted { 2 } else { 0 };
        self.start..self.start + self.raw.len() + quotes
    }

    /// The value of the atom with string escapes resolved.
    pub fn text(&self) -> Cow<'a, str> {
        if !self.quoted || !self.raw.contains('\\') {
            return Cow::Borrowed(self.raw);
        }
        Cow::Owned(unescape(self.raw))
    }

    pub fn f64(&self) -> Option<f64> {
        self.raw.parse().ok()
    }

    pub fn i64(&self) -> Option<i64> {
        self.raw.parse().ok()
    }
}

fn unescape(raw: &str) -> String {
    let mut text = String::with_capacity(raw.len());
    let mut chars = raw.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '\\' {
            text.push(c);
            continue;
        }
        match chars.next() {
            Some('n') => text.push('\n'),
            Some('r') => text.push('\r'),
            Some('t') => text.push('\t'),
            Some('a') => text.push('\x07'),
            Some('b') => text.push('\x08'),
            Some('f') => text.push('\x0c'),
            Some('v') => text.push('\x0b'),
            Some('x') => {
                let mut code = 0u32;
                let mut digits = 0;
                while digits < 2 && let Some(digit) = chars.peek().and_then(|c| c.to_digit(16)) {
                    code = code * 16 + digit;
                    digits += 1;
                    chars.next();
                }
                text.push(char::from_u32(code).unwrap_or('\u{fffd}'));
            }
            Some(first @ '0'..='7') => {
                let mut code = first.to_digit(8).expect("an octal digit");
                let mut digits = 1;
                while digits < 3 && let Some(digit) = chars.peek().and_then(|c| c.to_digit(8)) {
                    code = code * 8 + digit;
                    digits += 1;
                    chars.next();
                }
                text.push(char::from_u32(code).unwrap_or('\u{fffd}'));
            }
            Some(other) => text.push(other),
            None => {}
        }
    }
    text
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FormatMode {
    Normal,
    CompactTextProperties,
    LibraryTable,
}

/// Builds the unformatted token stream that `prettify` turns into a KiCad file.
#[derive(Default)]
pub struct Writer {
    out: String,
}

impl Writer {
    pub fn new() -> Writer {
        Writer::default()
    }

    pub fn open(&mut self, name: &str) -> &mut Writer {
        self.separate();
        self.out.push('(');
        self.out.push_str(name);
        self
    }

    pub fn close(&mut self) -> &mut Writer {
        self.out.push(')');
        self
    }

    /// An unquoted token: a keyword or a number that the caller already formatted.
    pub fn sym(&mut self, token: &str) -> &mut Writer {
        self.separate();
        self.out.push_str(token);
        self
    }

    pub fn string(&mut self, value: &str) -> &mut Writer {
        self.separate();
        self.out.push('"');
        for c in value.chars() {
            match c {
                '\n' => self.out.push_str("\\n"),
                '\r' => self.out.push_str("\\r"),
                '\\' => self.out.push_str("\\\\"),
                '"' => self.out.push_str("\\\""),
                other => self.out.push(other),
            }
        }
        self.out.push('"');
        self
    }

    /// Source text of a node that the model did not change, copied through unchanged.
    pub fn raw(&mut self, source: &str) -> &mut Writer {
        self.separate();
        self.out.push_str(source);
        self
    }

    pub fn finish(self, mode: FormatMode) -> String {
        prettify(&self.out, mode)
    }

    fn separate(&mut self) {
        if !self.out.is_empty() {
            self.out.push(' ');
        }
    }
}

const XY_COLUMN_LIMIT: usize = 99;
const TOKEN_WRAP_COLUMN: usize = 72;

pub fn prettify(source: &str, mode: FormatMode) -> String {
    let src = source.as_bytes();
    let text_special_case = mode == FormatMode::CompactTextProperties;
    let lib_special_case = mode == FormatMode::LibraryTable;

    let mut out: Vec<u8> = Vec::with_capacity(src.len());
    let mut list_depth = 0usize;
    let mut lib_depth = 0usize;
    let mut last_non_whitespace = 0u8;
    let mut in_quote = false;
    let mut has_inserted_space = false;
    let mut in_multi_line_list = false;
    let mut in_xy = false;
    let mut in_short_form = false;
    let mut in_lib_row = false;
    let mut short_form_depth = 0usize;
    let mut column = 0usize;
    let mut backslash_count = 0usize;

    let is_xy = |at: usize| src[at + 1..].starts_with(b"xy ");
    let list_name = |at: usize| {
        let rest = &src[at + 1..];
        &rest[..rest.iter().position(|b| !b.is_ascii_alphabetic()).unwrap_or(rest.len())]
    };
    let is_short_form =
        |at: usize| matches!(list_name(at), b"font" | b"stroke" | b"fill" | b"teardrop" | b"offset" | b"rotate" | b"scale");
    let newline = |out: &mut Vec<u8>, depth: usize| {
        out.push(b'\n');
        out.resize(out.len() + depth, b'\t');
    };

    for (cursor, &byte) in src.iter().enumerate() {
        if is_whitespace(byte) && !in_quote {
            let next = src[cursor..].iter().copied().find(|b| !is_whitespace(*b)).unwrap_or(0);
            if !has_inserted_space && list_depth > 0 && last_non_whitespace != b'(' && next != b')' && next != b'(' {
                if in_xy || column < TOKEN_WRAP_COLUMN {
                    out.push(b' ');
                    column += 1;
                } else if in_short_form || in_lib_row {
                    out.push(b' ');
                } else {
                    newline(&mut out, list_depth);
                    column = list_depth;
                    in_multi_line_list = true;
                }
                has_inserted_space = true;
            }
            continue;
        }

        has_inserted_space = false;
        if byte == b'(' && !in_quote {
            let current_is_xy = is_xy(cursor);
            let current_is_short_form = text_special_case && is_short_form(cursor);
            let current_is_lib = lib_special_case && list_name(cursor) == b"lib";

            if out.is_empty() {
                out.push(b'(');
                column += 1;
            } else if (in_xy && current_is_xy && column < XY_COLUMN_LIMIT) || in_short_form || in_lib_row {
                out.extend_from_slice(b" (");
                column += 2;
            } else {
                newline(&mut out, list_depth);
                out.push(b'(');
                column = list_depth + 1;
            }

            in_xy = current_is_xy;
            if current_is_short_form {
                in_short_form = true;
                short_form_depth = list_depth;
            } else if current_is_lib {
                in_lib_row = true;
                lib_depth = list_depth;
            }
            list_depth += 1;
        } else if byte == b')' && !in_quote {
            list_depth = list_depth.saturating_sub(1);

            if in_short_form {
                out.push(b')');
                column += 1;
            } else if in_lib_row && list_depth == lib_depth {
                out.push(b')');
                in_lib_row = false;
            } else if last_non_whitespace == b')' || in_multi_line_list {
                newline(&mut out, list_depth);
                out.push(b')');
                column = list_depth + 1;
                in_multi_line_list = false;
            } else {
                out.push(b')');
                column += 1;
            }

            if short_form_depth == list_depth {
                in_short_form = false;
                short_form_depth = 0;
            }
        } else {
            if byte == b'\\' {
                backslash_count += 1;
            } else {
                if byte == b'"' && backslash_count & 1 == 0 {
                    in_quote = !in_quote;
                }
                backslash_count = 0;
            }
            out.push(byte);
            column += 1;
        }
        last_non_whitespace = byte;
    }

    out.push(b'\n');
    String::from_utf8(out).expect("prettify moves only ASCII whitespace and brackets")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_nested_lists_with_spans_and_escapes() {
        let src = "(kicad_pcb (version 20241229)\n\t(title \"a \\\"b\\\"\\n\") (xy 1.5 -2))";
        let root = parse(src).unwrap();
        assert_eq!(root.name(), "kicad_pcb");
        assert_eq!(root.child("version").unwrap().atom(0).unwrap().i64(), Some(20241229));
        let title = root.child("title").unwrap();
        assert_eq!(title.atom(0).unwrap().text(), "a \"b\"\n");
        assert_eq!(&src[title.span.clone()], "(title \"a \\\"b\\\"\\n\")");
        assert_eq!(root.child("xy").unwrap().atom(1).unwrap().f64(), Some(-2.0));
    }

    #[test]
    fn rejects_broken_input() {
        assert_eq!(parse("(a (b)").unwrap_err().kind, ParseErrorKind::UnexpectedEnd);
        assert_eq!(parse("(a \"b)").unwrap_err().kind, ParseErrorKind::UnterminatedString);
        assert_eq!(parse("(a) (b)").unwrap_err().kind, ParseErrorKind::TrailingContent);
        assert_eq!(parse("a").unwrap_err().kind, ParseErrorKind::NoRootList);
    }

    #[test]
    fn writer_output_formats_like_kicad() {
        let mut w = Writer::new();
        w.open("kicad_pcb");
        w.open("version").sym("20241229").close();
        w.open("generator").string("pcbnew").close();
        w.open("segment");
        w.open("start").sym("1").sym("2").close();
        w.open("net").string("a\"b").close();
        w.close();
        w.close();
        assert_eq!(
            w.finish(FormatMode::Normal),
            "(kicad_pcb\n\t(version 20241229)\n\t(generator \"pcbnew\")\n\t(segment\n\t\t(start 1 2)\n\t\t(net \"a\\\"b\")\n\t)\n)\n"
        );
    }

    #[test]
    fn xy_lists_share_a_line_up_to_the_column_limit() {
        let points = "(xy 100.123456 200.123456) ".repeat(6);
        let formatted = prettify(&format!("(pts {points})"), FormatMode::Normal);
        assert_eq!(
            formatted,
            "(pts\n\t(xy 100.123456 200.123456) (xy 100.123456 200.123456) (xy 100.123456 200.123456) (xy 100.123456 200.123456)\n\t(xy 100.123456 200.123456) (xy 100.123456 200.123456)\n)\n"
        );
    }
}
