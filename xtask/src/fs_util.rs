use std::path::{Path, PathBuf};
use std::{env, fs};

pub(crate) fn ref_dir() -> PathBuf {
    PathBuf::from(env::var("KELVIN_REF").expect("KELVIN_REF is set in .cargo/config.toml"))
}

pub(crate) fn kicad_ref() -> PathBuf {
    ref_dir().join("kicad")
}

pub(crate) fn oracle_root() -> PathBuf {
    PathBuf::from(env::var("KELVIN_ORACLE").expect("KELVIN_ORACLE is set in .cargo/config.toml"))
}

pub(crate) fn oracle_dir(name: &str) -> PathBuf {
    oracle_root().join(name)
}

pub(crate) fn copy_tree(from: &Path, to: &Path) -> std::io::Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)?.flatten() {
        let target = to.join(entry.file_name());
        if entry.path().is_dir() {
            copy_tree(&entry.path(), &target)?;
        } else {
            fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}
