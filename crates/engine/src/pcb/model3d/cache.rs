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
use super::substitution::{gather_scan_dirs, is_wrl_extension, StepCatalog};

struct CacheEntry {
    mod_time: Option<SystemTime>,
    model: Option<S3dModel>,
}

struct Substitution {
    extra_dirs: Vec<PathBuf>,
    catalog: Option<StepCatalog>,
}

pub struct ModelCache {
    resolver: FilenameResolver,
    plugins: PluginManager,
    footprint_libraries: Vec<(String, PathBuf)>,
    entries: HashMap<PathBuf, CacheEntry>,
    substitution: Option<Substitution>,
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
        ModelCache { resolver: FilenameResolver::new(environment, Some(board_dir)), plugins: PluginManager::default(), footprint_libraries, entries: HashMap::new(), substitution: None }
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

    pub fn substitute_missing_wrl(mut self, extra_dirs: Vec<PathBuf>) -> ModelCache {
        self.substitution = Some(Substitution { extra_dirs, catalog: None });
        self
    }

    fn resolve_or_substitute(&mut self, file_name: &str, base_path: &str) -> Option<PathBuf> {
        if let Some(full) = self.resolver.resolve_path(file_name, base_path) {
            return Some(full);
        }
        let substitution = self.substitution.as_mut()?;
        if !is_wrl_extension(file_name) {
            return None;
        }
        let resolver = &self.resolver;
        let catalog = substitution.catalog.get_or_insert_with(|| {
            StepCatalog::build(&gather_scan_dirs(resolver.project_path(), &resolver.search_paths(), &substitution.extra_dirs))
        });
        catalog.find_match_for(file_name)
    }

    pub fn get_model(&mut self, file_name: &str, base_path: &str) -> Option<&S3dModel> {
        let full = self.resolve_or_substitute(file_name, base_path)?;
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
