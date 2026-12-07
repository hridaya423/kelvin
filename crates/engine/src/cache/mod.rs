pub mod ktri;
mod sweep;
#[cfg(test)]
mod tests;

use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::SystemTime;

pub use ktri::{counters, finish_writes, hold_writes, release_writes};
pub use sweep::BOUND_BYTES;

const MAGIC: &[u8; 8] = b"KLVNCCH1";
const HEADER_BYTES: usize = 64;
const TRAILER_BYTES: usize = 32;
const MAX_FILE_BYTES: u64 = 256 << 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    ZoneTriangulation,
}

impl Kind {
    const ALL: [Kind; 1] = [Kind::ZoneTriangulation];

    fn code(self) -> u32 {
        match self {
            Kind::ZoneTriangulation => 1,
        }
    }

    fn format(self) -> u32 {
        match self {
            Kind::ZoneTriangulation => 1,
        }
    }

    fn extension(self) -> &'static str {
        match self {
            Kind::ZoneTriangulation => "ktri",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Key(pub [u8; 32]);

impl Key {
    pub fn builder(kind: Kind) -> KeyBuilder {
        let mut hasher = blake3::Hasher::new();
        hasher.update(b"kelvin cache key");
        hasher.update(&kind.code().to_le_bytes());
        hasher.update(&kind.format().to_le_bytes());
        hasher.update(&build_id());
        hasher.update(&(std::mem::size_of::<usize>() as u32).to_le_bytes());
        KeyBuilder { hasher }
    }

    fn hex(&self) -> String {
        self.0.iter().map(|byte| format!("{byte:02x}")).collect()
    }
}

pub struct KeyBuilder {
    hasher: blake3::Hasher,
}

impl KeyBuilder {
    pub fn bytes(mut self, bytes: &[u8]) -> KeyBuilder {
        self.hasher.update(&(bytes.len() as u64).to_le_bytes());
        self.hasher.update(bytes);
        self
    }

    pub fn number(mut self, number: u64) -> KeyBuilder {
        self.hasher.update(&number.to_le_bytes());
        self
    }

    pub fn finish(self) -> Key {
        Key(*self.hasher.finalize().as_bytes())
    }
}

pub fn build_id() -> [u8; 32] {
    static ID: OnceLock<[u8; 32]> = OnceLock::new();
    *ID.get_or_init(|| {
        let mut hasher = blake3::Hasher::new();
        hasher.update(env!("CARGO_PKG_VERSION").as_bytes());
        hasher.update(env!("KELVIN_ENGINE_SOURCE_HASH").as_bytes());
        if let Some(meta) = std::env::current_exe().ok().and_then(|exe| std::fs::metadata(exe).ok()) {
            let modified = meta.modified().ok().and_then(|time| time.duration_since(SystemTime::UNIX_EPOCH).ok()).map_or(0, |since| since.as_nanos() as u64);
            hasher.update(&meta.len().to_le_bytes());
            hasher.update(&modified.to_le_bytes());
        }
        *hasher.finalize().as_bytes()
    })
}

#[derive(Debug, PartialEq, Eq)]
pub enum CacheError {
    Absent,
    Unreadable,
    Damaged(&'static str),
}

pub struct Entry {
    bytes: Vec<u8>,
}

impl Entry {
    pub fn payload(&self) -> &[u8] {
        &self.bytes[HEADER_BYTES..self.bytes.len() - TRAILER_BYTES]
    }
}

#[derive(Clone, Debug)]
pub struct Cache {
    dir: PathBuf,
}

impl Cache {
    pub fn open() -> Option<Cache> {
        if std::env::var_os("KELVIN_NO_CACHE").is_some_and(|value| !value.is_empty() && value != "0") {
            return None;
        }
        if let Some(dir) = std::env::var_os("KELVIN_CACHE_DIR").filter(|value| !value.is_empty()) {
            return Some(Cache { dir: PathBuf::from(dir) });
        }
        if crate::offline::network_is_forbidden() {
            return None;
        }
        Some(Cache { dir: crate::project::pcm::user_cache_base()?.join("kelvin").join("state").join("v1") })
    }

    pub fn at(dir: impl Into<PathBuf>) -> Cache {
        Cache { dir: dir.into() }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    fn path(&self, kind: Kind, key: &Key) -> PathBuf {
        let hex = key.hex();
        self.dir.join(kind.extension()).join(&hex[..2]).join(format!("{hex}.{}", kind.extension()))
    }

    pub fn get(&self, kind: Kind, key: &Key) -> Result<Entry, CacheError> {
        let path = self.path(kind, key);
        let missing = |error: std::io::Error| if error.kind() == std::io::ErrorKind::NotFound { CacheError::Absent } else { CacheError::Unreadable };
        if !std::fs::symlink_metadata(&path).map_err(missing)?.is_file() {
            return Err(CacheError::Unreadable);
        }
        let file = File::open(&path).map_err(missing)?;
        let length = file.metadata().map_err(|_| CacheError::Unreadable)?.len();
        if length > MAX_FILE_BYTES {
            return Err(CacheError::Damaged("larger than any entry"));
        }
        let mut bytes = Vec::with_capacity(length as usize);
        std::io::Read::read_to_end(&mut std::io::Read::take(&file, MAX_FILE_BYTES), &mut bytes).map_err(|_| CacheError::Unreadable)?;
        let entry = Self::check(bytes, kind, key).inspect_err(|_| {
            let _ = std::fs::remove_file(&path);
        })?;
        drop(file);
        if let Ok(touched) = OpenOptions::new().write(true).open(&path) {
            let _ = touched.set_modified(SystemTime::now());
        }
        Ok(entry)
    }

    fn check(bytes: Vec<u8>, kind: Kind, key: &Key) -> Result<Entry, CacheError> {
        if bytes.len() < HEADER_BYTES + TRAILER_BYTES {
            return Err(CacheError::Damaged("shorter than header and trailer"));
        }
        let header = &bytes[..HEADER_BYTES];
        let number = |at: usize| u32::from_le_bytes(header[at..at + 4].try_into().expect("four bytes"));
        if &header[..8] != MAGIC {
            return Err(CacheError::Damaged("magic"));
        }
        if number(8) != kind.code() || number(12) != kind.format() {
            return Err(CacheError::Damaged("kind or format"));
        }
        if header[16..48] != key.0 {
            return Err(CacheError::Damaged("key of another input"));
        }
        let claimed = u64::from_le_bytes(header[48..56].try_into().expect("eight bytes"));
        if claimed != (bytes.len() - HEADER_BYTES - TRAILER_BYTES) as u64 || header[56..].iter().any(|byte| *byte != 0) {
            return Err(CacheError::Damaged("length or reserved bytes"));
        }
        let body = bytes.len() - TRAILER_BYTES;
        let mut hasher = blake3::Hasher::new();
        hasher.update_rayon(&bytes[..body]);
        if hasher.finalize().as_bytes() != &bytes[body..] {
            return Err(CacheError::Damaged("checksum"));
        }
        Ok(Entry { bytes })
    }

    pub fn remove(&self, kind: Kind, key: &Key) {
        let _ = std::fs::remove_file(self.path(kind, key));
    }

    pub fn put(&self, kind: Kind, key: &Key, payload: &[u8]) {
        let _ = self.try_put(kind, key, payload);
    }

    fn try_put(&self, kind: Kind, key: &Key, payload: &[u8]) -> std::io::Result<()> {
        let path = self.path(kind, key);
        let total = (HEADER_BYTES + payload.len() + TRAILER_BYTES) as u64;
        if std::fs::metadata(&path).is_ok_and(|meta| meta.len() == total) {
            return Ok(());
        }
        let folder = path.parent().expect("an entry has a folder");
        create_private_folder(folder)?;
        let mut header = [0u8; HEADER_BYTES];
        header[..8].copy_from_slice(MAGIC);
        header[8..12].copy_from_slice(&kind.code().to_le_bytes());
        header[12..16].copy_from_slice(&kind.format().to_le_bytes());
        header[16..48].copy_from_slice(&key.0);
        header[48..56].copy_from_slice(&(payload.len() as u64).to_le_bytes());
        let mut hasher = blake3::Hasher::new();
        hasher.update(&header);
        hasher.update(payload);
        let trailer = *hasher.finalize().as_bytes();
        let mut random = [0u8; 8];
        getrandom::fill(&mut random).map_err(|_| std::io::Error::other("no random bytes"))?;
        let temporary = folder.join(format!("{}{:016x}", sweep::TEMPORARY_PREFIX, u64::from_le_bytes(random)));
        let written = create_private_file(&temporary).and_then(|mut file| {
            file.write_all(&header)?;
            file.write_all(payload)?;
            file.write_all(&trailer)
        });
        let renamed = written.and_then(|()| std::fs::rename(&temporary, &path));
        if renamed.is_err() {
            let _ = std::fs::remove_file(&temporary);
        }
        renamed
    }
}

#[cfg(unix)]
fn create_private_folder(folder: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::DirBuilderExt;
    std::fs::DirBuilder::new().recursive(true).mode(0o700).create(folder)
}

#[cfg(not(unix))]
fn create_private_folder(folder: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(folder)
}

#[cfg(unix)]
fn create_private_file(path: &Path) -> std::io::Result<File> {
    use std::os::unix::fs::OpenOptionsExt;
    OpenOptions::new().write(true).create_new(true).mode(0o600).open(path)
}

#[cfg(not(unix))]
fn create_private_file(path: &Path) -> std::io::Result<File> {
    OpenOptions::new().write(true).create_new(true).open(path)
}
