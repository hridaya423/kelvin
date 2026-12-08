// Port of KiCad 10.0.8 common/richio.cpp (FILE_OUTPUTFORMATTER and PRETTIFIED_FILE_OUTPUTFORMATTER, which open their
// file in the default mode "wt").
// Forced by the C runtime of Windows: a file opened in text mode gets "\r\n" for each "\n" written.

use std::borrow::Cow;
use std::io::{self, Write};
use std::path::Path;

const CHUNK: usize = 1 << 24;

pub fn write_text_mode(out: &mut impl Write, contents: &[u8]) -> io::Result<()> {
    if !cfg!(windows) {
        return out.write_all(contents);
    }
    let mut chunk = Vec::with_capacity(CHUNK.min(contents.len() + contents.len() / 8) + 2);
    let mut rest = contents;
    while !rest.is_empty() {
        let take = rest.len().min(CHUNK - chunk.len());
        let (piece, after) = rest.split_at(take);
        let mut start = 0;
        for (at, _) in piece.iter().enumerate().filter(|(_, byte)| **byte == b'\n') {
            chunk.extend_from_slice(&piece[start..at]);
            chunk.extend_from_slice(b"\r\n");
            start = at + 1;
        }
        chunk.extend_from_slice(&piece[start..]);
        rest = after;
        if chunk.len() >= CHUNK || rest.is_empty() {
            out.write_all(&chunk)?;
            chunk.clear();
        }
    }
    Ok(())
}

pub fn utf8_text(bytes: &[u8]) -> Cow<'_, str> {
    std::str::from_utf8(bytes).map_or_else(|_| Cow::Owned(latin1_where_not_utf8(bytes)), Cow::Borrowed)
}

pub fn read_utf8_text(path: &Path) -> io::Result<String> {
    Ok(String::from_utf8(std::fs::read(path)?).unwrap_or_else(|error| latin1_where_not_utf8(error.as_bytes())))
}

fn latin1_where_not_utf8(bytes: &[u8]) -> String {
    bytes.utf8_chunks().flat_map(|chunk| chunk.valid().chars().chain(chunk.invalid().iter().map(|&byte| char::from(byte)))).collect()
}

pub fn text_mode(text: &str) -> Cow<'_, str> {
    if cfg!(windows) && text.contains('\n') { Cow::Owned(text.replace('\n', "\r\n")) } else { Cow::Borrowed(text) }
}

pub fn write_text(path: &Path, contents: &[u8]) -> io::Result<()> {
    write_text_mode(&mut std::fs::File::create(path)?, contents)
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_streamed_line_ends_equal_the_converted_text_across_chunk_ends() {
        let text = format!("{}\n\nend\n{}", "a\n".repeat(super::CHUNK / 2 + 3), "b".repeat(super::CHUNK + 5));
        let mut written = Vec::new();
        super::write_text_mode(&mut written, text.as_bytes()).unwrap();
        assert_eq!(written, super::text_mode(&text).as_bytes());
    }

    #[test]
    fn utf8_text_borrows_valid_bytes_and_reads_the_others_as_latin1() {
        let valid = "(kicad_pcb \u{b5} \u{3a9} \u{1f600})".as_bytes();
        assert!(matches!(super::utf8_text(valid), std::borrow::Cow::Borrowed(text) if text.as_ptr() == valid.as_ptr()));
        assert_eq!(super::utf8_text(b"h\xe9llo \xc3\xa9 \xe2\x82 \xff"), "h\u{e9}llo \u{e9} \u{e2}\u{82} \u{ff}");
    }
}
