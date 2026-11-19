// Port of KiCad 10.0.8 include/lockfile.h.

use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};

use serde_json::Value;

use super::platform::{host_name, user_id};

pub const LOCK_FILE_PREFIX: &str = "~";
pub const LOCK_FILE_EXTENSION: &str = "lck";

/// `~<name>.<ext>.lck` beside the file.
pub fn lock_path(file: &Path) -> PathBuf {
    let name = file.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    file.with_file_name(format!("{LOCK_FILE_PREFIX}{name}.{LOCK_FILE_EXTENSION}"))
}

/// The lock file's text: nlohmann's `dump()` of an object, whose keys sort.
pub fn lock_info(username: &str, hostname: &str) -> String {
    let quote = |s: &str| serde_json::to_string(s).expect("a string serializes");
    format!("{{\"hostname\":{},\"username\":{}}}", quote(hostname), quote(username))
}

fn read_owner(path: &Path) -> Option<(String, String)> {
    let text = std::fs::read_to_string(path).ok()?;
    let json: Value = serde_json::from_str(&text).ok()?;
    Some((json.get("username")?.as_str()?.to_string(), json.get("hostname")?.as_str()?.to_string()))
}

fn dir_writable(path: &Path) -> bool {
    let dir = path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    std::fs::metadata(dir).is_ok_and(|m| m.is_dir() && !m.permissions().readonly())
}

/// A lock on one file. Dropping it removes the lock file if this process created it and still owns it.
#[derive(Debug)]
pub struct Lockfile {
    pub original_file: PathBuf,
    pub lock_filename: PathBuf,
    pub username: String,
    pub hostname: String,
    file_created: bool,
    status: bool,
    remove_on_release: bool,
    pub error_msg: String,
}

impl Lockfile {
    pub fn new(filename: &Path) -> Lockfile {
        let mut lock = Lockfile {
            original_file: filename.to_path_buf(),
            lock_filename: PathBuf::new(),
            username: String::new(),
            hostname: String::new(),
            file_created: false,
            status: false,
            remove_on_release: true,
            error_msg: String::new(),
        };
        if filename.as_os_str().is_empty() {
            return lock;
        }
        let path = lock_path(filename);
        if !dir_writable(&path) {
            lock.status = true;
            lock.remove_on_release = false;
            return lock;
        }
        lock.lock_filename = path;
        match OpenOptions::new().write(true).create_new(true).open(&lock.lock_filename) {
            Ok(mut file) => {
                lock.file_created = true;
                lock.status = true;
                lock.username = user_id();
                lock.hostname = host_name();
                if file.write_all(lock_info(&lock.username, &lock.hostname).as_bytes()).is_err() {
                    let _ = std::fs::remove_file(&lock.lock_filename);
                    lock.file_created = false;
                    lock.status = false;
                    lock.error_msg = "Failed to access lock file".into();
                }
            }
            Err(_) if lock.lock_filename.is_file() => {
                let (username, hostname) = read_owner(&lock.lock_filename).unwrap_or_default();
                lock.username = username;
                lock.hostname = hostname;
                lock.error_msg = "Lock file already exists".into();
            }
            Err(_) => lock.error_msg = "Failed to access lock file".into(),
        }
        lock
    }

    /// Takes the lock over, writing this user and host into the file.
    pub fn override_lock(&mut self, remove_on_release: bool) -> bool {
        if self.file_created {
            self.remove_on_release = remove_on_release;
            return true;
        }
        let user = user_id();
        let host = host_name();
        if std::fs::write(&self.lock_filename, lock_info(&user, &host)).is_err() {
            return false;
        }
        self.username = user;
        self.hostname = host;
        self.file_created = true;
        self.status = true;
        self.remove_on_release = remove_on_release;
        self.error_msg.clear();
        true
    }

    /// An unreadable lock file has no owner, so it counts as this user's.
    pub fn is_locked_by_me(&self) -> bool {
        if self.username.is_empty() && self.hostname.is_empty() {
            return true;
        }
        self.username == user_id() && self.hostname == host_name()
    }

    pub fn locked(&self) -> bool {
        self.file_created
    }

    pub fn valid(&self) -> bool {
        self.status
    }

    fn check_user_and_host(&self) -> bool {
        read_owner(&self.lock_filename).is_some_and(|(user, host)| user == self.username && host == self.hostname)
    }

    pub fn unlock_file(&mut self) {
        if self.file_created && self.check_user_and_host() {
            if self.remove_on_release {
                let _ = std::fs::remove_file(&self.lock_filename);
            }
            self.file_created = false;
            self.status = false;
            self.error_msg.clear();
        }
    }
}

impl Drop for Lockfile {
    fn drop(&mut self) {
        self.unlock_file();
    }
}
