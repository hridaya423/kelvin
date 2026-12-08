use std::path::{Path, PathBuf};

pub const TOKEN_VAR: &str = "KELVIN_ATTACH_TOKEN";
pub const MAX_LINE_BYTES: usize = 4 * 1024 * 1024;
pub const DEFAULT_PORT: u16 = 47913;

pub fn token_file(folder: &Path, port: u16) -> PathBuf {
    folder.join(format!("attach-{port}.token"))
}

pub fn tool_name(name: &str) -> String {
    name.replace('.', "_")
}
