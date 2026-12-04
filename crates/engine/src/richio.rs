// Port of KiCad 10.0.8 common/richio.cpp (FILE_OUTPUTFORMATTER and PRETTIFIED_FILE_OUTPUTFORMATTER, which open their
// file in the default mode "wt").
// Forced by the C runtime of Windows: a file opened in text mode gets "\r\n" for each "\n" written.

use std::path::Path;

pub fn text_mode(text: &str) -> String {
    if cfg!(windows) { text.replace('\n', "\r\n") } else { text.to_string() }
}

pub fn write_text_file(path: &Path, text: &str) -> std::io::Result<()> {
    crate::settings::json_settings::atomic_write(path, text_mode(text).as_bytes())
}
