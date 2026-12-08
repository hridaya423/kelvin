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
    std::str::from_utf8(bytes).map_or_else(|_| String::from_utf8_lossy(bytes), Cow::Borrowed)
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
    fn utf8_text_borrows_valid_bytes_and_replaces_invalid_ones_as_the_lossy_conversion_does() {
        let valid = "(kicad_pcb \u{b5} \u{3a9} \u{1f600})".as_bytes();
        assert!(matches!(super::utf8_text(valid), std::borrow::Cow::Borrowed(text) if text.as_ptr() == valid.as_ptr()));
        let mut state = 0x9e37_79b9u32;
        for length in 0..4000usize {
            let bytes: Vec<u8> = (0..length % 97)
                .map(|_| {
                    state ^= state << 13;
                    state ^= state >> 17;
                    state ^= state << 5;
                    [b'a', 0x80, 0xc2, 0xe2, 0x82, 0xac, 0xf0, 0x9f, 0xed, 0xa0, 0xff, 0x00][state as usize % 12]
                })
                .collect();
            assert_eq!(super::utf8_text(&bytes), String::from_utf8_lossy(&bytes), "{bytes:?}");
        }
    }
}
