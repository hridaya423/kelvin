use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex, PoisonError};

static COPIES: LazyLock<Mutex<HashMap<String, PathBuf>>> = LazyLock::new(Mutex::default);

pub fn reference(relative: &str) -> PathBuf {
    let root = std::env::var_os("KELVIN_REF").expect("KELVIN_REF names the KiCad reference directory");
    present(PathBuf::from(root).join(relative))
}

pub fn demo(file: &str) -> &'static str {
    demo_for("shared", file)
}

pub fn demo_for(owner: &str, file: &str) -> &'static str {
    let (project, rest) = file.split_once('/').unwrap_or((file, ""));
    let copy = private(&format!("{owner}/{project}"), |to| copy_all(&reference(&format!("kicad/demos/{project}")), to));
    text(present(if rest.is_empty() { copy } else { copy.join(rest) }))
}

pub fn corpus(relative: &str) -> &'static str {
    let source = reference(relative);
    let design = source.extension().is_some_and(|extension| ["kicad_pro", "kicad_pcb", "kicad_sch"].iter().any(|known| extension == *known));
    if !design {
        return text(source);
    }
    let (parent, stem, name) = (source.parent().expect("a file has a folder"), source.file_stem().expect("a file has a name"), source.file_name().expect("a file has a name"));
    let copy = private(&format!("corpus/{}", relative.replace(['/', '.'], "-")), |to| {
        std::fs::create_dir_all(to).expect("the copy folder is made");
        for entry in std::fs::read_dir(parent).expect("the reference folder is read").flatten() {
            if entry.path().file_stem() == Some(stem) {
                std::fs::copy(entry.path(), to.join(entry.file_name())).expect("the reference file is copied");
            }
        }
    });
    text(copy.join(name))
}

#[cfg(test)]
pub fn bom_generators() {
    let script = kelvin_engine::sch::bom_plugins::stock_plugins_path().map(|folder| folder.join("bom_csv_grouped_by_value.py"));
    assert!(script.as_ref().is_some_and(|script| script.is_file()), "the stock data lacks KiCad's BOM generator scripts: {script:?}");
}

fn private(key: &str, fill: impl FnOnce(&Path)) -> PathBuf {
    COPIES
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .entry(key.to_owned())
        .or_insert_with(|| {
            let to = std::env::temp_dir().join(format!("kelvin-reference-{}", std::process::id())).join(key);
            let _ = std::fs::remove_dir_all(&to);
            fill(&to);
            to
        })
        .clone()
}

fn copy_all(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).expect("the copy folder is made");
    for entry in std::fs::read_dir(from).expect("the reference folder is read").flatten() {
        let target = to.join(entry.file_name());
        if entry.path().is_dir() {
            copy_all(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), target).expect("the reference file is copied");
        }
    }
}

fn present(path: PathBuf) -> PathBuf {
    assert!(path.exists(), "the reference {} is missing", path.display());
    path
}

fn text(path: PathBuf) -> &'static str {
    path.into_os_string().into_string().expect("a reference path is UTF-8").leak()
}
