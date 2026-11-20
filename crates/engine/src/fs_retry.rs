use std::io;
use std::path::Path;

const PAUSES_MS: [u64; 9] = [0, 25, 50, 100, 200, 400, 800, 1600, 3200];

fn transient(error: &io::Error) -> bool {
    cfg!(windows) && (error.kind() == io::ErrorKind::PermissionDenied || matches!(error.raw_os_error(), Some(5 | 32 | 33 | 123 | 145)))
}

fn retrying(gone: impl Fn() -> bool, operation: impl Fn() -> io::Result<()>) -> io::Result<()> {
    let mut last = Ok(());
    for pause in PAUSES_MS {
        if pause > 0 {
            std::thread::sleep(std::time::Duration::from_millis(pause));
        }
        last = operation();
        match &last {
            Ok(()) => return Ok(()),
            Err(error) if error.kind() == io::ErrorKind::NotFound && gone() => return Ok(()),
            Err(error) if !transient(error) && !gone() => return last,
            Err(_) => {}
        }
        if gone() {
            return Ok(());
        }
    }
    last
}

pub fn remove_dir_all(path: &Path) -> io::Result<()> {
    retrying(|| !path.exists(), || std::fs::remove_dir_all(path))
}

pub fn remove_file(path: &Path) -> io::Result<()> {
    retrying(|| !path.exists(), || std::fs::remove_file(path))
}

pub fn rename(from: &Path, to: &Path) -> io::Result<()> {
    retrying(|| false, || std::fs::rename(from, to))
}
