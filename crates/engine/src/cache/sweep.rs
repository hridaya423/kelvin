use std::path::PathBuf;
use std::time::{Duration, SystemTime};

use super::Cache;

pub const BOUND_BYTES: u64 = 1 << 30;
pub(super) const TEMPORARY_PREFIX: &str = "tmp-";
const TEMPORARY_LIFE: Duration = Duration::from_secs(600);

impl Cache {
    pub fn sweep(&self, bound: u64) {
        let now = SystemTime::now();
        let mut entries: Vec<(SystemTime, u64, PathBuf)> = Vec::new();
        for kind in std::fs::read_dir(&self.dir).into_iter().flatten().flatten() {
            for shard in std::fs::read_dir(kind.path()).into_iter().flatten().flatten() {
                for file in std::fs::read_dir(shard.path()).into_iter().flatten().flatten() {
                    let Ok(meta) = file.metadata() else { continue };
                    let Ok(modified) = meta.modified() else { continue };
                    let is_temporary = file.file_name().to_string_lossy().starts_with(TEMPORARY_PREFIX);
                    if is_temporary {
                        if now.duration_since(modified).is_ok_and(|age| age > TEMPORARY_LIFE) {
                            let _ = std::fs::remove_file(file.path());
                        }
                    } else if meta.is_file() {
                        entries.push((modified, meta.len(), file.path()));
                    }
                }
            }
        }
        let mut total: u64 = entries.iter().map(|entry| entry.1).sum();
        if total <= bound {
            return;
        }
        entries.sort();
        for (_, length, path) in entries {
            if total <= bound / 10 * 8 {
                break;
            }
            if std::fs::remove_file(&path).is_ok() {
                total -= length;
            }
        }
    }
}
