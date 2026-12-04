use std::path::{Path, PathBuf};

use super::archiver::{self, Report};
use super::backup::{self, AutoBackup};
use super::platform::LocalTime;

const MARK: &str = "-before-kelvin-";

#[derive(Debug)]
pub struct BackupFailed {
    pub folder: PathBuf,
    pub cause: String,
}

pub fn backup_before_first_save(project_file: &Path, settings: &AutoBackup, now: LocalTime) -> Result<Option<PathBuf>, BackupFailed> {
    if !settings.enabled || !project_file.is_file() {
        return Ok(None);
    }
    let (Some(folder), Some(directory), Some(stem)) = (backup::backup_root(project_file, settings.location), project_file.parent(), project_file.file_stem()) else {
        return Ok(None);
    };
    let prefix = format!("{}{MARK}", stem.to_string_lossy());
    let taken = std::fs::read_dir(&folder).into_iter().flatten().flatten().any(|entry| {
        let name = entry.file_name().to_string_lossy().into_owned();
        name.starts_with(&prefix) && name.ends_with(".zip")
    });
    if taken {
        return Ok(None);
    }
    let failed = |cause: String| BackupFailed { folder: folder.clone(), cause };
    std::fs::create_dir_all(&folder).map_err(|error| failed(error.kind().to_string()))?;
    let target = folder.join(format!("{prefix}{}.zip", now.backup_stamp()));
    let reports = archiver::archive(directory, &target, false, false).map_err(|error| failed(error.to_string()))?;
    let dangling = archiver::files_to_archive(directory, false).iter().filter(|(_, path)| !path.exists()).count();
    let mut unread = reports.into_iter().filter_map(|report| if let Report::Error(cause) = report { Some(cause) } else { None });
    if let Some(cause) = unread.nth(dangling) {
        let _ = std::fs::remove_file(&target);
        return Err(failed(cause));
    }
    Ok(Some(target))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::backup::{BackupFormat, BackupLocation};

    fn settings(enabled: bool) -> AutoBackup {
        AutoBackup { enabled, format: BackupFormat::Incremental, location: BackupLocation::ProjectDir, limit_total_files: 0, limit_daily_files: 0, min_interval: 0, limit_total_size: 0 }
    }

    fn at(second: u32) -> LocalTime {
        LocalTime { year: 2026, month: 12, day: 4, hour: 1, minute: 2, second }
    }

    #[test]
    fn the_files_as_they_were_are_zipped_once_and_the_setting_of_kicad_turns_it_off() {
        let directory = std::env::temp_dir().join(format!("kelvin-first-save-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&directory);
        std::fs::create_dir_all(&directory).unwrap();
        let project = directory.join("amp.kicad_pro");
        std::fs::write(&project, "{}").unwrap();
        std::fs::write(directory.join("amp.kicad_pcb"), "(kicad_pcb as the user left it)").unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(directory.join("on-a-drive-that-is-gone"), directory.join("shared.kicad_sym")).unwrap();

        assert_eq!(backup_before_first_save(&project, &settings(false), at(1)).unwrap(), None);
        let written = backup_before_first_save(&project, &settings(true), at(2)).unwrap().expect("the first save backs up");
        assert_eq!(written, directory.join("amp-backups").join("amp-before-kelvin-2026-12-04_010202.zip"));
        std::fs::write(directory.join("amp.kicad_pcb"), "(kicad_pcb changed)").unwrap();
        assert_eq!(backup_before_first_save(&project, &settings(true), at(3)).unwrap(), None, "one backup for each project");

        let out = directory.join("out");
        crate::project::archiver::unarchive(&written, &out).unwrap();
        assert_eq!(std::fs::read_to_string(out.join("amp.kicad_pcb")).unwrap(), "(kicad_pcb as the user left it)");
        let _ = std::fs::remove_dir_all(&directory);
    }
}
