use std::path::{Path, PathBuf};

pub const TOKEN_VAR: &str = "KELVIN_ATTACH_TOKEN";
pub const MAX_LINE_BYTES: usize = 4 * 1024 * 1024;

pub fn token_file(folder: &Path, port: u16) -> PathBuf {
    folder.join(format!("attach-{port}.token"))
}
