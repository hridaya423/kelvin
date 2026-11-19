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

/// `S3D_CACHE` of one project: the resolver of model file names, the footprint libraries of the project, and one
/// entry per resolved model file.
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
    /// The cache of a board in `board_dir`: the environment and footprint library table of its project, or the
    /// process environment without a project.
    pub fn new(project: Option<&Project>, board_dir: &Path) -> ModelCache {
        let environment = project.map_or_else(Environment::from_process, |project| project.environment.clone());
        let footprint_libraries = project
            .map(|project| project.footprint_libraries().into_iter().map(|library| (library.nickname, library.path)).collect())
            .unwrap_or_default();
        ModelCache { resolver: FilenameResolver::new(environment, Some(board_dir)), plugins: PluginManager::default(), footprint_libraries, entries: HashMap::new() }
    }

    /// `BOARD_ADAPTER::GetFootprintLibraryPath`: the path of the footprint's library, or empty.
    pub fn footprint_library_path(&self, footprint: &Footprint) -> String {
        self.footprint_libraries
            .iter()
            .find(|(nickname, _)| *nickname == footprint.fpid.library)
            .map(|(_, path)| path.to_string_lossy().into_owned())
            .unwrap_or_default()
    }

    /// `S3D_CACHE::GetModel` in the GUI: a model file that the resolver does not find gives no model (KiCad
    /// substitutes a STEP model only without a GUI). A file whose modification time changed is loaded again.
    pub fn get_model(&mut self, file_name: &str, base_path: &str) -> Option<&S3dModel> {
        let full = self.resolver.resolve_path(file_name, base_path)?;
        let mod_time = modified(&full);
        let stale = self.entries.get(&full).is_none_or(|entry| entry.mod_time != mod_time);
        if stale {
            let model = self.plugins.load_3d_model(&full).and_then(|mut scene| {
                scene.swap_parents_as_cached();
                scene.get_model()
            });
            self.entries.insert(full.clone(), CacheEntry { mod_time, model });
        }
        self.entries[&full].model.as_ref()
    }
}
