// Port of KiCad 10.0.8 3d-viewer/3d_cache/3d_cache.cpp (S3D_CACHE::load and S3D_CACHE::GetModel) and
// 3d-viewer/3d_canvas/board_adapter.cpp (BOARD_ADAPTER::GetFootprintLibraryPath).

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use crate::pcb::footprint::Footprint;
use crate::project::env_vars::Environment;
use crate::project::Project;

use super::PluginManager;
use super::resolver::FilenameResolver;
use super::s3d_model::S3dModel;

struct CacheEntry {
    mod_time: Option<SystemTime>,
    model: Option<S3dModel>,
}

pub struct ModelCache {
    resolver: FilenameResolver,
    plugins: PluginManager,
    footprint_libraries: Vec<(String, PathBuf)>,
    entries: HashMap<PathBuf, CacheEntry>,
}

fn modified(path: &Path) -> Option<SystemTime> {
    fs::metadata(path).and_then(|m| m.modified()).ok()
}

fn load_model(plugins: &mut PluginManager, full: &Path) -> Option<S3dModel> {
    plugins.load_3d_model(full).and_then(|mut scene| {
        scene.swap_parents_as_cached();
        scene.get_model()
    })
}

fn loads_without_plugin_state(full: &Path) -> bool {
    full.extension().is_some_and(|ext| !["idf", "emn"].contains(&ext.to_string_lossy().to_lowercase().as_str()))
}

impl ModelCache {
    pub fn new(project: Option<&Project>, board_dir: &Path) -> ModelCache {
        let environment = project.map_or_else(Environment::from_process, |project| project.environment.clone());
        let footprint_libraries = project
            .map(|project| project.footprint_libraries().into_iter().map(|library| (library.nickname, library.path)).collect())
            .unwrap_or_default();
        ModelCache { resolver: FilenameResolver::new(environment, Some(board_dir)), plugins: PluginManager::default(), footprint_libraries, entries: HashMap::new() }
    }

    pub fn substituting_missing_wrl(mut self) -> ModelCache {
        self.resolver.substitute_missing_wrl = true;
        self
    }

    pub fn footprint_library_path(&self, footprint: &Footprint) -> String {
        self.footprint_libraries
            .iter()
            .find(|(nickname, _)| *nickname == footprint.fpid.library)
            .map(|(_, path)| path.to_string_lossy().into_owned())
            .unwrap_or_default()
    }

    pub fn resolve(&self, file_name: &str, base_path: &str) -> Option<PathBuf> {
        self.resolver.resolve_path(file_name, base_path)
    }

    pub fn get_model(&mut self, file_name: &str, base_path: &str) -> Option<&S3dModel> {
        let full = self.resolver.resolve_for_load(file_name, base_path)?;
        let mod_time = modified(&full);
        let stale = self.entries.get(&full).is_none_or(|entry| entry.mod_time != mod_time);
        if stale {
            let model = load_model(&mut self.plugins, &full);
            self.entries.insert(full.clone(), CacheEntry { mod_time, model });
        }
        self.entries[&full].model.as_ref()
    }

    pub fn prefetch(&mut self, file_names: &[String]) {
        use rayon::prelude::*;
        let mut wanted: Vec<PathBuf> = file_names
            .iter()
            .filter_map(|file_name| self.resolver.resolve_for_load(file_name, ""))
            .filter(|full| !self.entries.contains_key(full) && loads_without_plugin_state(full))
            .collect();
        wanted.sort();
        wanted.dedup();
        let loaded: Vec<(PathBuf, CacheEntry)> = wanted
            .into_par_iter()
            .map(|full| {
                let mod_time = modified(&full);
                let model = load_model(&mut PluginManager::default(), &full);
                (full, CacheEntry { mod_time, model })
            })
            .collect();
        self.entries.extend(loaded);
    }
}
