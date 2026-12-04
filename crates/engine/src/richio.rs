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
}
