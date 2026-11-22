// Port of KiCad 10.0.8 pcbnew/dialogs/dialog_migrate_3d_models.cpp (collectMissingModels, buildCatalog, scanDirectory, rankCandidatesFor, levenshtein).

use std::collections::{BTreeSet, HashSet};

use crate::pcb::board::Board;

use super::resolver::FilenameResolver;
use super::substitution::{collect_files, full_name, has_step_extension, is_wrl_extension, normalize_stem, parent_dir_name, scan_directories};

const MAX_CANDIDATES: usize = 15;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    pub path: String,
    pub display: String,
    pub score: i32,
}

pub struct CatalogEntry {
    path: String,
    stem: String,
    parent: String,
}

pub fn missing_models(board: &Board, resolver: &FilenameResolver, project_path: &str) -> Vec<String> {
    let mut missing = BTreeSet::new();
    for footprint in &board.footprints {
        for model in &footprint.models {
            let name = &model.filename;
            if name.is_empty() || !is_wrl_extension(name) || missing.contains(name) {
                continue;
            }
            if resolver.resolve_path(name, project_path).is_none() {
                missing.insert(name.clone());
            }
        }
    }
    missing.into_iter().collect()
}

pub fn build_catalog(resolver: &FilenameResolver, project_path: &str, added_directories: &[String]) -> Vec<CatalogEntry> {
    let directories: Vec<String> = resolver.search_directories().into_iter().chain(added_directories.iter().cloned()).collect();
    let mut seen = HashSet::new();
    let mut catalog = Vec::new();
    for directory in scan_directories(project_path, &directories) {
        let mut files = Vec::new();
        collect_files(&directory, &mut HashSet::new(), &mut files);
        for file in files {
            let path = file.to_string_lossy().into_owned();
            if !has_step_extension(&path) || !seen.insert(path.to_lowercase()) {
                continue;
            }
            catalog.push(CatalogEntry { stem: normalize_stem(full_name(&path)), parent: parent_dir_name(&path).to_owned(), path });
        }
    }
    catalog
}

fn levenshtein(a: &str, b: &str) -> usize {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    if a.is_empty() {
        return b.len();
    }
    if b.is_empty() {
        return a.len();
    }
    let mut previous: Vec<usize> = (0..=b.len()).collect();
    let mut current = vec![0; b.len() + 1];
    for i in 1..=a.len() {
        current[0] = i;
        for j in 1..=b.len() {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            current[j] = (current[j - 1] + 1).min(previous[j] + 1).min(previous[j - 1] + cost);
        }
        std::mem::swap(&mut previous, &mut current);
    }
    previous[b.len()]
}

pub fn rank_candidates(catalog: &[CatalogEntry], wrl_filename: &str) -> Vec<Candidate> {
    let wrl_stem = normalize_stem(full_name(wrl_filename));
    let wrl_parent = parent_dir_name(wrl_filename);
    let mut ranked = Vec::new();
    for entry in catalog {
        let mut score = 0;
        if entry.stem == wrl_stem {
            score = if !wrl_parent.is_empty() && entry.parent.to_lowercase() == wrl_parent.to_lowercase() { 1000 } else { 800 };
        } else {
            let distance = levenshtein(&entry.stem, &wrl_stem);
            let limit = (wrl_stem.chars().count() / 4).max(2);
            if distance <= limit {
                score = 500 - i32::try_from(distance).unwrap_or(i32::MAX / 20) * 10;
            }
        }
        if score > 0 {
            ranked.push(Candidate { display: format!("{}   \u{2014}   {}", full_name(&entry.path), entry.parent), path: entry.path.clone(), score });
        }
    }
    ranked.sort_by(|a, b| b.score.cmp(&a.score).then_with(|| a.display.to_lowercase().cmp(&b.display.to_lowercase())));
    ranked.truncate(MAX_CANDIDATES);
    ranked
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_distance_counts_single_edits() {
        assert_eq!((levenshtein("", "abc"), levenshtein("kitten", "sitting"), levenshtein("r_0603", "r_0603")), (3, 3, 0));
    }

    #[test]
    fn candidates_rank_by_parent_folder_then_stem_then_edit_distance_and_stop_at_fifteen() {
        let catalog = |path: &str| CatalogEntry { stem: normalize_stem(full_name(path)), parent: parent_dir_name(path).to_owned(), path: path.to_owned() };
        let entries = [
            catalog("C:/m/Other.3dshapes/R_0603.step"),
            catalog("C:/m/Resistor_SMD.3dshapes/R_0603.step"),
            catalog("C:/m/Resistor_SMD.3dshapes/R_0604.step"),
            catalog("C:/m/Resistor_SMD.3dshapes/Completely_different.step"),
        ];
        let ranked = rank_candidates(&entries, "${KICAD10_3DMODEL_DIR}/Resistor_SMD.3dshapes/R-0603.wrl");
        let scores: Vec<i32> = ranked.iter().map(|candidate| candidate.score).collect();
        assert_eq!(scores, [1000, 800, 490], "same folder 1000, other folder 800, one edit 490, no match dropped");
        assert_eq!(ranked[0].display, "R_0603.step   \u{2014}   Resistor_SMD.3dshapes");
        let many: Vec<CatalogEntry> = (0..40).map(|index| catalog(&format!("C:/m/Folder{index:02}/R_0603.step"))).collect();
        assert_eq!(rank_candidates(&many, "R_0603.wrl").len(), MAX_CANDIDATES);
    }
}
