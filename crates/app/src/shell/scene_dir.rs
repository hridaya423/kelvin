use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

static COUNT: AtomicUsize = AtomicUsize::new(0);

pub struct SceneDir(PathBuf);

impl SceneDir {
    pub fn new(tag: &str) -> SceneDir {
        let dir = std::env::temp_dir().join(format!("kelvin-{tag}-scene-{}-{}", std::process::id(), COUNT.fetch_add(1, Ordering::Relaxed)));
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::create_dir_all(&dir);
        SceneDir(dir)
    }

    pub fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for SceneDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_scene_folder_goes_when_its_guard_drops() {
        let guard = SceneDir::new("guard");
        let path = guard.path().to_path_buf();
        assert!(path.is_dir());
        drop(guard);
        assert!(!path.exists());
    }
}
