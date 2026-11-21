use std::io;
use std::path::Path;

const PAUSES_MS: [u64; 9] = [0, 25, 50, 100, 200, 400, 800, 1600, 3200];

fn transient(error: &io::Error) -> bool {
    cfg!(windows) && (error.kind() == io::ErrorKind::PermissionDenied || matches!(error.raw_os_error(), Some(5 | 32 | 33 | 123 | 145)))
}

fn retrying(gone: impl Fn() -> bool, operation: impl Fn() -> io::Result<()>, retry_every_error: bool) -> io::Result<()> {
    let mut last = Ok(());
    for pause in PAUSES_MS {
        if pause > 0 {
            std::thread::sleep(std::time::Duration::from_millis(pause));
        }
        last = operation();
        match &last {
            Ok(()) => return Ok(()),
            Err(error) if error.kind() == io::ErrorKind::NotFound && gone() => return Ok(()),
            Err(error) if !retry_every_error && !transient(error) && !gone() => return last,
            Err(_) => {}
        }
        if gone() {
            return Ok(());
        }
    }
    last
}

pub fn remove_dir_all(path: &Path) -> io::Result<()> {
    retrying(|| !path.exists(), || std::fs::remove_dir_all(path), true)
}

pub fn remove_file(path: &Path) -> io::Result<()> {
    retrying(|| !path.exists(), || std::fs::remove_file(path), true)
}

pub fn rename(from: &Path, to: &Path) -> io::Result<()> {
    retrying(|| false, || std::fs::rename(from, to), false)
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;

    fn failing_then_done(failures: u32, kind: io::ErrorKind, retry_every_error: bool) -> (io::Result<()>, u32) {
        let calls = Cell::new(0);
        let result = retrying(
            || calls.get() > failures,
            || {
                calls.set(calls.get() + 1);
                if calls.get() > failures { Ok(()) } else { Err(io::Error::from(kind)) }
            },
            retry_every_error,
        );
        (result, calls.get())
    }

    #[test]
    fn a_removal_retries_an_error_of_any_kind_while_the_path_is_there() {
        for kind in [io::ErrorKind::NotFound, io::ErrorKind::Other, io::ErrorKind::InvalidInput] {
            let (result, calls) = failing_then_done(2, kind, true);
            assert!(result.is_ok(), "{kind:?}");
            assert_eq!(calls, 3);
        }
    }

    #[test]
    fn a_rename_stops_at_an_error_that_is_not_transient() {
        let (result, calls) = failing_then_done(2, io::ErrorKind::InvalidInput, false);
        assert_eq!(result.unwrap_err().kind(), io::ErrorKind::InvalidInput);
        assert_eq!(calls, 1);
    }
}
