// Port of the zip backups of KiCad 10.0.8 common/settings/settings_manager.cpp: GetBackupRootForProject,
// projectKeySuffix, BackupProject and TriggerBackupIfNeeded.

use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::settings::common_settings::new_common_settings;

use super::archiver::{self, ArchiveError};
use super::open::user_settings_dir;
use super::platform::LocalTime;

pub const PROJECT_BACKUPS_DIR_SUFFIX: &str = "-backups";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum BackupFormat {
    Incremental,
    Zip,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum BackupLocation {
    ProjectDir,
    UserDir,
}

/// `COMMON_SETTINGS::AUTO_BACKUP`. KiCad 10.0.8 registers no setting for `min_interval`, `limit_total_files` and
/// `limit_daily_files` and value-initializes the struct, so all three are 0: no interval and no count limits.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AutoBackup {
    pub enabled: bool,
    pub format: BackupFormat,
    pub location: BackupLocation,
    pub limit_total_files: usize,
    pub limit_daily_files: usize,
    pub min_interval: i64,
    pub limit_total_size: u64,
}

impl AutoBackup {
    /// The `auto_backup` settings of `kicad_common.json` in the user settings folder.
    pub fn load() -> AutoBackup {
        let mut common = new_common_settings();
        let _ = common.load_from_file(user_settings_dir().as_deref());
        let v = &common.values;
        AutoBackup {
            enabled: v.auto_backup_enabled,
            format: if v.auto_backup_format == 1 { BackupFormat::Zip } else { BackupFormat::Incremental },
            location: if v.auto_backup_location == 1 { BackupLocation::UserDir } else { BackupLocation::ProjectDir },
            limit_total_files: 0,
            limit_daily_files: 0,
            min_interval: 0,
            limit_total_size: v.auto_backup_limit_total_size,
        }
    }
}

pub fn sha256_hex(data: &[u8]) -> String {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3,
        0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
        0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13,
        0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
        0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3, 0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208,
        0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
    ];
    let mut h: [u32; 8] = [0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19];
    let mut message = data.to_vec();
    message.push(0x80);
    while message.len() % 64 != 56 {
        message.push(0);
    }
    message.extend_from_slice(&((data.len() as u64) * 8).to_be_bytes());
    for block in message.chunks(64) {
        let mut w = [0u32; 64];
        for (i, word) in block.chunks(4).enumerate() {
            w[i] = u32::from_be_bytes([word[0], word[1], word[2], word[3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ (!e & g);
            let t1 = hh.wrapping_add(s1).wrapping_add(ch).wrapping_add(K[i]).wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            (hh, g, f, e, d, c, b, a) = (g, f, e, d.wrapping_add(t1), c, b, a, t1.wrapping_add(t2));
        }
        for (slot, value) in h.iter_mut().zip([a, b, c, d, e, f, g, hh]) {
            *slot = slot.wrapping_add(value);
        }
    }
    h.iter().map(|v| format!("{v:08x}")).collect()
}

fn project_name(project_file: &Path) -> String {
    project_file.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

/// `SETTINGS_MANAGER::projectKeySuffix`: the project name and the first 12 hex digits of the SHA-256 of its full path.
pub fn project_key_suffix(project_file: &Path) -> String {
    let hash = sha256_hex(project_file.to_string_lossy().as_bytes());
    format!("{}-{}", project_name(project_file), &hash[..12])
}

/// `SETTINGS_MANAGER::GetBackupRootForProject`.
pub fn backup_root(project_file: &Path, location: BackupLocation) -> Option<PathBuf> {
    match location {
        BackupLocation::ProjectDir => {
            let dir = project_file.parent()?;
            Some(dir.join(format!("{}{PROJECT_BACKUPS_DIR_SUFFIX}", project_name(project_file))))
        }
        BackupLocation::UserDir => Some(user_settings_dir()?.join("backups").join(project_key_suffix(project_file))),
    }
}

/// `SETTINGS_MANAGER::BackupProject`: `<root>/<project>-<YYYY-MM-DD_HHMMSS>.zip`, archived without the extra files.
pub fn backup_project(project_file: &Path, root: &Path, now: LocalTime) -> Result<PathBuf, ArchiveError> {
    let target = root.join(format!("{}-{}.zip", project_name(project_file), now.backup_stamp()));
    std::fs::create_dir_all(root).map_err(|error| ArchiveError::Create { path: root.to_path_buf(), error })?;
    let dir = project_file.parent().unwrap_or(Path::new(""));
    archiver::archive(dir, &target, false, false)?;
    Ok(target)
}

/// What `TriggerBackupIfNeeded` did.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum BackupOutcome {
    Disabled,
    IncrementalFormat,
    TooSoon,
    Unchanged,
    Written { file: PathBuf, removed: Vec<PathBuf> },
}

/// `SETTINGS_MANAGER::TriggerBackupIfNeeded`: a new archive unless the newest one is too recent or holds the same
/// files, then the retention limits, newest first.
pub fn trigger_backup_if_needed(project_file: &Path, settings: &AutoBackup, now: LocalTime) -> Result<BackupOutcome, ArchiveError> {
    if !settings.enabled {
        return Ok(BackupOutcome::Disabled);
    }
    if settings.format != BackupFormat::Zip {
        return Ok(BackupOutcome::IncrementalFormat);
    }
    let Some(root) = backup_root(project_file, settings.location) else { return Ok(BackupOutcome::Disabled) };
    std::fs::create_dir_all(&root).map_err(|error| ArchiveError::Create { path: root.clone(), error })?;
    let prefix = format!("{}-", project_name(project_file));
    let mod_time = |file: &Path| -> Option<LocalTime> {
        let name = file.file_stem()?.to_string_lossy().replace(&prefix, "");
        LocalTime::parse_backup_stamp(&name)
    };
    let mut files: Vec<(PathBuf, LocalTime)> = Vec::new();
    let mut stack = vec![root.clone()];
    while let Some(dir) = stack.pop() {
        for entry in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if path.extension().is_some_and(|e| e == "zip")
                && let Some(time) = mod_time(&path)
            {
                files.push((path, time));
            }
        }
    }
    files.sort_by_key(|(_, time)| std::cmp::Reverse(time.ticks()));
    if let Some((_, last)) = files.first()
        && now.ticks() - last.ticks() < settings.min_interval
    {
        return Ok(BackupOutcome::TooSoon);
    }
    let target = backup_project(project_file, &root, now)?;
    files.insert(0, (target.clone(), now));
    if files.len() >= 2 && archiver::are_zip_archives_identical(&files[0].0, &files[1].0) {
        let _ = std::fs::remove_file(&files[0].0);
        return Ok(BackupOutcome::Unchanged);
    }
    let mut removed = Vec::new();
    if settings.limit_total_files > 0 {
        while files.len() > settings.limit_total_files {
            let (file, _) = files.pop().expect("the list is longer than the limit");
            let _ = std::fs::remove_file(&file);
            removed.push(file);
        }
    }
    if settings.limit_total_size > 0 {
        let size = |p: &Path| std::fs::metadata(p).map(|m| m.len()).unwrap_or(0);
        let mut total: u64 = files.iter().map(|(f, _)| size(f)).sum();
        while total > settings.limit_total_size {
            let Some((file, _)) = files.pop() else { break };
            total -= size(&file);
            let _ = std::fs::remove_file(&file);
            removed.push(file);
        }
    }
    if settings.limit_daily_files > 0 && files.len() > 1 {
        let mut day = files[0].1;
        let mut count = 1;
        for (file, time) in files.iter().skip(1) {
            if time.same_date(&day) {
                count += 1;
                if count > settings.limit_daily_files {
                    let _ = std::fs::remove_file(file);
                    removed.push(file.clone());
                }
            } else {
                day = *time;
                count = 1;
            }
        }
    }
    Ok(BackupOutcome::Written { file: target, removed })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha256_matches_the_standard_vectors() {
        assert_eq!(sha256_hex(b""), "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");
        assert_eq!(sha256_hex(b"abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        assert_eq!(sha256_hex(&[b'a'; 1000]), "41edece42d63e8d9bf515a9ba6932e1c20cbc9f5a5d134645adb5db1b9737ea3");
    }
}
