// Port of KiCad 10.0.8 3d-viewer/3d_cache/model_substitution_helpers.cpp and CollectFilesLoopSafe of common/gestfich.cpp.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

const STEP_EXTENSIONS: [&str; 7] = ["step", "stp", "stpz", "step.gz", "stp.gz", "iges", "igs"];
const STRIPPED_EXTENSIONS: [&str; 9] = [".step.gz", ".stp.gz", ".wrl", ".wrz", ".step", ".stp", ".stpz", ".iges", ".igs"];

fn has_step_extension(path: &str) -> bool {
    let lower = path.to_lowercase();
    STEP_EXTENSIONS.iter().any(|extension| {
        let dotted = format!(".{extension}");
        lower.len() > dotted.len() && lower.ends_with(&dotted)
    })
}

fn normalize_stem(name: &str) -> String {
    let lower = name.to_lowercase();
    let stem = STRIPPED_EXTENSIONS
        .iter()
        .find(|extension| lower.len() > extension.len() && lower.ends_with(**extension))
        .map_or(lower.as_str(), |extension| &lower[..lower.len() - extension.len()]);
    stem.replace(['-', ' '], "_")
}

fn parent_dir_name(path: &str) -> String {
    Path::new(path).parent().and_then(Path::file_name).map(|name| name.to_string_lossy().into_owned()).unwrap_or_default()
}

fn file_name(path: &str) -> String {
    Path::new(path).file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default()
}

pub fn is_wrl_extension(file_name: &str) -> bool {
    let extension = file_name.rsplit('.').next().unwrap_or("").to_lowercase();
    extension == "wrl" || extension == "wrz"
}

fn sorted_entries(directory: &Path) -> (Vec<PathBuf>, Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(directory) else { return (Vec::new(), Vec::new()) };
    let (mut files, mut directories) = (Vec::new(), Vec::new());
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            directories.push(path);
        } else {
            files.push(path);
        }
    }
    let key = |path: &PathBuf| path.file_name().map(|name| name.to_string_lossy().to_lowercase()).unwrap_or_default();
    files.sort_by_key(key);
    directories.sort_by_key(key);
    (files, directories)
}

fn collect_files_loop_safe(root: &Path, files: &mut Vec<PathBuf>) {
    let canonical = |path: &Path| fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let mut visited: HashSet<PathBuf> = HashSet::new();
    visited.insert(canonical(root));
    let mut pending = vec![root.to_path_buf()];
    while let Some(directory) = pending.pop() {
        let (found, subdirectories) = sorted_entries(&directory);
        files.extend(found);
        for subdirectory in subdirectories.into_iter().rev() {
            let is_link = fs::symlink_metadata(&subdirectory).is_ok_and(|meta| meta.file_type().is_symlink());
            let key = if is_link { canonical(&subdirectory) } else { subdirectory.clone() };
            if is_link && canonical(root).starts_with(&key) {
                continue;
            }
            if visited.insert(key) {
                pending.push(subdirectory);
            }
        }
    }
}

pub fn gather_scan_dirs(project_path: &str, search_paths: &[String], extra_dirs: &[PathBuf]) -> Vec<PathBuf> {
    let mut result: Vec<PathBuf> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    let mut add = |directory: &Path| {
        if directory.as_os_str().is_empty() {
            return;
        }
        let absolute = std::path::absolute(directory).unwrap_or_else(|_| directory.to_path_buf());
        let key = absolute.to_string_lossy().to_lowercase();
        if seen.insert(key) && absolute.is_dir() {
            result.push(absolute);
        }
    };
    for path in search_paths {
        add(Path::new(path));
    }
    if !project_path.is_empty() {
        add(&Path::new(project_path).join("3dshapes"));
    }
    for directory in extra_dirs {
        add(directory);
    }
    result
}

#[derive(Debug, Default)]
pub struct StepCatalog {
    by_stem: HashMap<String, Vec<String>>,
}

impl StepCatalog {
    pub fn build(directories: &[PathBuf]) -> StepCatalog {
        let mut by_stem: HashMap<String, Vec<String>> = HashMap::new();
        for directory in directories {
            let mut files = Vec::new();
            collect_files_loop_safe(directory, &mut files);
            for file in files {
                let file = file.to_string_lossy().into_owned();
                if !has_step_extension(&file) {
                    continue;
                }
                let stem = normalize_stem(&file_name(&file));
                if !stem.is_empty() {
                    by_stem.entry(stem).or_default().push(file);
                }
            }
        }
        StepCatalog { by_stem }
    }

    pub fn find_match_for(&self, missing_wrl: &str) -> Option<PathBuf> {
        if !is_wrl_extension(missing_wrl) {
            return None;
        }
        let stem = normalize_stem(&file_name(missing_wrl));
        let candidates = self.by_stem.get(&stem).filter(|candidates| !candidates.is_empty())?;
        let wrl_parent = parent_dir_name(missing_wrl);
        if !wrl_parent.is_empty() {
            if let Some(candidate) = candidates.iter().find(|candidate| parent_dir_name(candidate).to_lowercase() == wrl_parent.to_lowercase()) {
                return Some(PathBuf::from(candidate));
            }
        }
        candidates.first().map(PathBuf::from)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn touch(root: &Path, relative: &str) {
        let path = root.join(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, b"").unwrap();
    }

    #[test]
    fn a_missing_wrl_is_replaced_by_the_step_of_the_same_normalized_stem_preferring_the_same_parent_folder() {
        let root = std::env::temp_dir().join("kelvin-views-model-substitution");
        let _ = fs::remove_dir_all(&root);
        touch(&root, "a/Package_SO.3dshapes/SOIC-8 Wide.step");
        touch(&root, "b/Other.3dshapes/SOIC_8_wide.stp");
        touch(&root, "b/Other.3dshapes/Part.wrl");
        touch(&root, "b/Other.3dshapes/readme.txt");
        let catalog = StepCatalog::build(&[root.clone()]);

        let preferred = catalog.find_match_for("${KICAD10_3DMODEL_DIR}/Other.3dshapes/SOIC_8_Wide.wrl").unwrap();
        assert_eq!(preferred.file_name().unwrap(), "SOIC_8_wide.stp");
        let first = catalog.find_match_for("${KICAD10_3DMODEL_DIR}/Elsewhere.3dshapes/soic-8-wide.WRZ").unwrap();
        assert_eq!(first.file_name().unwrap(), "SOIC-8 Wide.step");
        assert_eq!(catalog.find_match_for("x/Part.wrl"), None);
        assert_eq!(catalog.find_match_for("x/SOIC_8_Wide.step"), None);

        let _ = fs::remove_dir_all(&root);
    }
}
