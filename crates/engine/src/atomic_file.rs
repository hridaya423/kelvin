// Port of KiCad 10.0.8 libs/kiplatform/os/common/io.cpp (MakeSiblingTempPath, OpenUniqueSiblingTempFile, ResolveSymlinkTarget, FlushDirectory, AtomicRename, CommitTempFile, AtomicWriteFile), libs/kiplatform/os/unix/io.cpp (DuplicatePermissions, FlushToDisk) and libs/kiplatform/os/apple/io.mm (FlushToDisk).

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

const TEMP_MARK: &str = ".kicad-save-";

fn sibling_temp_path(target: &Path) -> PathBuf {
    static COUNTER: AtomicU32 = AtomicU32::new(0);
    let counter = COUNTER.fetch_add(1, Ordering::Relaxed);
    let mut name = target.as_os_str().to_os_string();
    name.push(format!("{TEMP_MARK}{}-{counter}", std::process::id()));
    PathBuf::from(name)
}

fn open_unique_sibling_temp(target: &Path) -> io::Result<(File, PathBuf)> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(if target.is_file() { 0o600 } else { 0o666 });
    }
    for _ in 0..32 {
        let candidate = sibling_temp_path(target);
        match options.open(&candidate) {
            Ok(file) => return Ok((file, candidate)),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
            Err(error) => return Err(error),
        }
    }
    Err(io::Error::new(io::ErrorKind::AlreadyExists, "Exhausted temp-file retry budget"))
}

fn resolve_symlink_target(path: &Path) -> PathBuf {
    if fs::symlink_metadata(path).is_ok_and(|meta| meta.file_type().is_symlink())
        && let Ok(resolved) = fs::canonicalize(path)
    {
        return resolved;
    }
    path.to_path_buf()
}

fn flush_to_disk(file: &File) -> io::Result<()> {
    let flushed = file.sync_all();
    // Forced by macOS: F_FULLFSYNC, which sync_all uses, is refused by remote volumes and some FUSE mounts.
    #[cfg(target_os = "macos")]
    if flushed.is_err() {
        return fsync(file);
    }
    flushed
}

#[cfg(unix)]
fn fsync(file: &File) -> io::Result<()> {
    use std::os::fd::AsRawFd;
    if unsafe { libc::fsync(file.as_raw_fd()) } == 0 { Ok(()) } else { Err(io::Error::last_os_error()) }
}

#[cfg(unix)]
fn flush_directory(directory: &Path) -> io::Result<()> {
    // Forced by NFS and some FUSE mounts: they refuse to open or to fsync a directory.
    let tolerated = |error: &io::Error| matches!(error.raw_os_error(), Some(libc::EINVAL | libc::ENOTSUP));
    File::open(directory).and_then(|handle| fsync(&handle)).or_else(|error| if tolerated(&error) { Ok(()) } else { Err(error) })
}

#[cfg(not(unix))]
fn flush_directory(_: &Path) -> io::Result<()> {
    Ok(())
}

fn commit_temp(temp: &Path, target: &Path) -> io::Result<()> {
    let existing = fs::metadata(target).ok().filter(|meta| meta.is_file()).map(|meta| meta.permissions());
    if let Some(permissions) = &existing {
        // Forced by cloud drives and FAT volumes: they refuse a change of permissions.
        #[cfg(unix)]
        let _ = fs::set_permissions(temp, permissions.clone());
        #[cfg(windows)]
        if permissions.readonly() {
            let mut writable = permissions.clone();
            writable.set_readonly(false);
            fs::set_permissions(target, writable)?;
        }
    }
    let renamed = fs::rename(temp, target);
    #[cfg(windows)]
    if let Some(permissions) = existing.filter(|permissions| permissions.readonly()) {
        let _ = fs::set_permissions(target, permissions);
    }
    renamed?;
    let directory = target.parent().filter(|parent| !parent.as_os_str().is_empty()).unwrap_or(Path::new("."));
    flush_directory(directory)
}

pub fn write(path: &Path, contents: &[u8]) -> io::Result<()> {
    let target = resolve_symlink_target(path);
    let (mut file, temp) = open_unique_sibling_temp(&target)?;
    let written = file.write_all(contents).and_then(|()| flush_to_disk(&file));
    drop(file);
    written.and_then(|()| commit_temp(&temp, &target)).inspect_err(|_| {
        let _ = fs::remove_file(&temp);
    })
}

pub fn copy(source: &Path, target: &Path) -> io::Result<()> {
    write(target, &fs::read(source)?)
}

pub fn refuse_read_only(path: &Path) -> io::Result<()> {
    if !path.is_file() {
        return Ok(());
    }
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        let name = std::ffi::CString::new(path.as_os_str().as_bytes()).map_err(|_| io::Error::from(io::ErrorKind::InvalidInput))?;
        if unsafe { libc::access(name.as_ptr(), libc::W_OK) } != 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }
    #[cfg(not(unix))]
    if fs::metadata(path)?.permissions().readonly() { Err(io::Error::from(io::ErrorKind::PermissionDenied)) } else { Ok(()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let directory = std::env::temp_dir().join(format!("kelvin-atomic-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&directory);
        fs::create_dir_all(&directory).unwrap();
        directory
    }

    fn names(directory: &Path) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(directory).unwrap().map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned()).collect();
        names.sort();
        names
    }

    #[cfg(unix)]
    #[test]
    fn a_write_through_a_symlink_reaches_the_referent_keeps_its_mode_and_leaves_no_temp_file() {
        use std::os::unix::fs::PermissionsExt;
        let directory = scratch("link");
        let shared = directory.join("shared.kicad_pcb");
        fs::write(&shared, "old").unwrap();
        fs::set_permissions(&shared, fs::Permissions::from_mode(0o640)).unwrap();
        let link = directory.join("board.kicad_pcb");
        std::os::unix::fs::symlink(&shared, &link).unwrap();
        fs::write(directory.join("board.kicad_pcb.tmp"), "the user's own file").unwrap();
        write(&link, b"new").unwrap();
        assert!(fs::symlink_metadata(&link).unwrap().file_type().is_symlink(), "the link stays a link");
        assert_eq!(fs::read_to_string(&shared).unwrap(), "new");
        assert_eq!(fs::metadata(&shared).unwrap().permissions().mode() & 0o777, 0o640);
        assert_eq!(fs::read_to_string(directory.join("board.kicad_pcb.tmp")).unwrap(), "the user's own file");
        assert_eq!(names(&directory), ["board.kicad_pcb", "board.kicad_pcb.tmp", "shared.kicad_pcb"]);
        let _ = fs::remove_dir_all(&directory);
    }

    #[test]
    fn a_write_that_fails_leaves_the_old_file_and_no_temp_file() {
        let directory = scratch("fail");
        let target = directory.join("is-a-directory");
        fs::create_dir_all(target.join("child")).unwrap();
        assert!(write(&target, b"new").is_err());
        assert_eq!(names(&directory), ["is-a-directory"]);
        let _ = fs::remove_dir_all(&directory);
    }

    #[cfg(unix)]
    #[test]
    fn a_read_only_file_is_refused_with_the_error_of_the_system() {
        use std::os::unix::fs::PermissionsExt;
        let directory = scratch("readonly");
        let file = directory.join("a.kicad_sch");
        fs::write(&file, "x").unwrap();
        assert!(refuse_read_only(&file).is_ok());
        fs::set_permissions(&file, fs::Permissions::from_mode(0o444)).unwrap();
        assert_eq!(refuse_read_only(&file).unwrap_err().kind(), io::ErrorKind::PermissionDenied);
        assert!(refuse_read_only(&directory.join("absent")).is_ok());
        let _ = fs::remove_dir_all(&directory);
    }
}
