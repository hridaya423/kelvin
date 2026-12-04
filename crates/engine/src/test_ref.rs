use std::path::PathBuf;

pub fn reference(relative: &str) -> PathBuf {
    let root = std::env::var_os("KELVIN_REF").expect("KELVIN_REF names the KiCad reference directory");
    let path = PathBuf::from(root).join(relative);
    assert!(path.exists(), "the reference {} is missing", path.display());
    path
}
