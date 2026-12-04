use std::path::PathBuf;

pub fn reference(relative: &str) -> PathBuf {
    PathBuf::from(std::env::var_os("KELVIN_REF").expect("KELVIN_REF names the KiCad reference directory")).join(relative)
}
