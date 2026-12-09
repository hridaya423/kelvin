use std::path::{Path, PathBuf};

pub fn reference(relative: &str) -> PathBuf {
    let root = std::env::var_os("KELVIN_REF").expect("KELVIN_REF names the KiCad reference directory");
    let path = PathBuf::from(root).join(relative);
    assert!(path.exists(), "the reference {} is missing", path.display());
    path
}

pub fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let name = entry.file_name();
        let text = name.to_string_lossy();
        if text.starts_with('~') || text.ends_with(".lck") {
            continue;
        }
        if entry.file_type().unwrap().is_dir() {
            copy_dir(&entry.path(), &to.join(&name));
        } else {
            std::fs::copy(entry.path(), to.join(&name)).unwrap();
        }
    }
}
