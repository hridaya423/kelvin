// Port of KiCad 10.0.8 3d-viewer/3d_cache/3d_cache.cpp (S3D_CACHE::load and S3D_CACHE::GetModel) and
// 3d-viewer/3d_canvas/board_adapter.cpp (BOARD_ADAPTER::GetFootprintLibraryPath).

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use rayon::prelude::*;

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
        if self.is_stale(&full, mod_time) {
            let model = load(&mut self.plugins, &full);
            self.entries.insert(full.clone(), CacheEntry { mod_time, model });
        }
        self.entries[&full].model.as_ref()
    }

    fn is_stale(&self, full: &Path, mod_time: Option<SystemTime>) -> bool {
        self.entries.get(full).is_none_or(|entry| entry.mod_time != mod_time)
    }

    pub fn preload(&mut self, requests: &[(&str, &str)]) {
        let mut pending: Vec<(PathBuf, Option<SystemTime>)> = Vec::new();
        for (file_name, base_path) in requests {
            let Some(full) = self.resolver.resolve_for_load(file_name, base_path) else { continue };
            let mod_time = modified(&full);
            if loads_alone(&full) && self.is_stale(&full, mod_time) && !pending.iter().any(|(path, _)| *path == full) {
                pending.push((full, mod_time));
            }
        }
        let loaded: Vec<Option<S3dModel>> = pending.par_iter().map(|(full, _)| load(&mut PluginManager::default(), full)).collect();
        for ((full, mod_time), model) in pending.into_iter().zip(loaded) {
            self.entries.insert(full, CacheEntry { mod_time, model });
        }
    }
}

fn load(plugins: &mut PluginManager, full: &Path) -> Option<S3dModel> {
    plugins.load_3d_model(full).and_then(|mut scene| {
        scene.swap_parents_as_cached();
        scene.get_model()
    })
}

fn loads_alone(full: &Path) -> bool {
    let ext = full.extension().map(|ext| ext.to_string_lossy().to_lowercase()).unwrap_or_default();
    !matches!(ext.as_str(), "idf" | "emn")
}
