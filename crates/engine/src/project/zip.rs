// Port of the zip container that wxZipOutputStream and wxZipInputStream read and write for KiCad 10.0.8
// common/project/project_archiver.cpp: deflate at the default level, MS-DOS local times, UTF-8 names.

use std::fmt;

use super::platform::LocalTime;

const LOCAL_HEADER: u32 = 0x0403_4b50;
const CENTRAL_HEADER: u32 = 0x0201_4b50;
const END_OF_DIRECTORY: u32 = 0x0605_4b50;
const VERSION: u16 = 20;
const UTF8_NAMES: u16 = 1 << 11;
const STORED: u16 = 0;
const DEFLATED: u16 = 8;
const DEFAULT_LEVEL: u8 = 6;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ZipEntry {
    pub name: String,
    pub time: LocalTime,
    pub crc: u32,
    pub size: u64,
    method: u16,
    compressed: u64,
    offset: u64,
}

impl ZipEntry {
    pub fn is_dir(&self) -> bool {
        self.name.ends_with('/')
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ZipError {
    NotAZip,
    Truncated,
    UnknownMethod(u16),
    Corrupt(String),
}

impl fmt::Display for ZipError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ZipError::NotAZip => f.write_str("the file is not a zip archive"),
            ZipError::Truncated => f.write_str("the zip archive is truncated"),
            ZipError::UnknownMethod(method) => write!(f, "the zip archive uses compression method {method}, which is not deflate"),
            ZipError::Corrupt(name) => write!(f, "the zip entry {name:?} does not decompress to its recorded size and checksum"),
        }
    }
}

impl std::error::Error for ZipError {}

pub fn crc32(data: &[u8]) -> u32 {
    static TABLE: std::sync::OnceLock<[u32; 256]> = std::sync::OnceLock::new();
    let table = TABLE.get_or_init(|| {
        let mut table = [0u32; 256];
        for (i, slot) in table.iter_mut().enumerate() {
            let mut c = i as u32;
            for _ in 0..8 {
                c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
            }
            *slot = c;
        }
        table
    });
    !data.iter().fold(!0u32, |c, &b| table[((c ^ u32::from(b)) & 0xff) as usize] ^ (c >> 8))
}

/// A zip archive written in memory, entry by entry, as `wxZipOutputStream::PutNextEntry` adds them.
#[derive(Default)]
pub struct ZipWriter {
    bytes: Vec<u8>,
    central: Vec<u8>,
    count: u16,
}

fn put16(out: &mut Vec<u8>, v: u16) {
    out.extend_from_slice(&v.to_le_bytes());
}

fn put32(out: &mut Vec<u8>, v: u32) {
    out.extend_from_slice(&v.to_le_bytes());
}

impl ZipWriter {
    pub fn new() -> ZipWriter {
        ZipWriter::default()
    }

    /// Adds one file. `name` uses `/` between folders.
    pub fn add(&mut self, name: &str, time: LocalTime, data: &[u8]) {
        let deflated = miniz_oxide::deflate::compress_to_vec(data, DEFAULT_LEVEL);
        let (method, payload) = if deflated.len() < data.len() { (DEFLATED, deflated) } else { (STORED, data.to_vec()) };
        let crc = crc32(data);
        let (date, clock) = time.as_dos();
        let flags = if name.is_ascii() { 0 } else { UTF8_NAMES };
        let offset = self.bytes.len() as u32;
        let header = |out: &mut Vec<u8>| {
            put16(out, flags);
            put16(out, method);
            put16(out, clock);
            put16(out, date);
            put32(out, crc);
            put32(out, payload.len() as u32);
            put32(out, data.len() as u32);
            put16(out, name.len() as u16);
            put16(out, 0);
        };
        put32(&mut self.bytes, LOCAL_HEADER);
        put16(&mut self.bytes, VERSION);
        header(&mut self.bytes);
        self.bytes.extend_from_slice(name.as_bytes());
        self.bytes.extend_from_slice(&payload);

        put32(&mut self.central, CENTRAL_HEADER);
        put16(&mut self.central, VERSION);
        put16(&mut self.central, VERSION);
        header(&mut self.central);
        put16(&mut self.central, 0);
        put16(&mut self.central, 0);
        put16(&mut self.central, 0);
        put32(&mut self.central, 0);
        put32(&mut self.central, offset);
        self.central.extend_from_slice(name.as_bytes());
        self.count += 1;
    }

    pub fn finish(mut self) -> Vec<u8> {
        let start = self.bytes.len() as u32;
        self.bytes.extend_from_slice(&self.central);
        put32(&mut self.bytes, END_OF_DIRECTORY);
        put16(&mut self.bytes, 0);
        put16(&mut self.bytes, 0);
        put16(&mut self.bytes, self.count);
        put16(&mut self.bytes, self.count);
        put32(&mut self.bytes, self.central.len() as u32);
        put32(&mut self.bytes, start);
        put16(&mut self.bytes, 0);
        self.bytes
    }
}

fn get16(b: &[u8], at: usize) -> Result<u16, ZipError> {
    b.get(at..at + 2).map(|s| u16::from_le_bytes([s[0], s[1]])).ok_or(ZipError::Truncated)
}

fn get32(b: &[u8], at: usize) -> Result<u32, ZipError> {
    b.get(at..at + 4).map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]])).ok_or(ZipError::Truncated)
}

/// The entries of a zip archive in central-directory order, which is the order the archiver wrote them.
pub fn entries(bytes: &[u8]) -> Result<Vec<ZipEntry>, ZipError> {
    let search_from = bytes.len().saturating_sub(22 + usize::from(u16::MAX));
    let end = (search_from..=bytes.len().saturating_sub(22)).rev().find(|&at| get32(bytes, at) == Ok(END_OF_DIRECTORY)).ok_or(ZipError::NotAZip)?;
    let count = get16(bytes, end + 10)?;
    let mut at = get32(bytes, end + 16)? as usize;
    let mut list = Vec::with_capacity(usize::from(count));
    for _ in 0..count {
        if get32(bytes, at)? != CENTRAL_HEADER {
            return Err(ZipError::NotAZip);
        }
        let name_len = usize::from(get16(bytes, at + 28)?);
        let extra_len = usize::from(get16(bytes, at + 30)?);
        let comment_len = usize::from(get16(bytes, at + 32)?);
        let name = bytes.get(at + 46..at + 46 + name_len).ok_or(ZipError::Truncated)?;
        list.push(ZipEntry {
            name: String::from_utf8_lossy(name).replace('\\', "/"),
            time: LocalTime::from_dos(get16(bytes, at + 14)?, get16(bytes, at + 12)?),
            method: get16(bytes, at + 10)?,
            crc: get32(bytes, at + 16)?,
            compressed: u64::from(get32(bytes, at + 20)?),
            size: u64::from(get32(bytes, at + 24)?),
            offset: u64::from(get32(bytes, at + 42)?),
        });
        at += 46 + name_len + extra_len + comment_len;
    }
    Ok(list)
}

/// The uncompressed bytes of one entry, checked against its size and CRC.
pub fn read(bytes: &[u8], entry: &ZipEntry) -> Result<Vec<u8>, ZipError> {
    let at = entry.offset as usize;
    if get32(bytes, at)? != LOCAL_HEADER {
        return Err(ZipError::NotAZip);
    }
    let start = at + 30 + usize::from(get16(bytes, at + 26)?) + usize::from(get16(bytes, at + 28)?);
    let payload = bytes.get(start..start + entry.compressed as usize).ok_or(ZipError::Truncated)?;
    let data = match entry.method {
        STORED => payload.to_vec(),
        DEFLATED => miniz_oxide::inflate::decompress_to_vec(payload).map_err(|_| ZipError::Corrupt(entry.name.clone()))?,
        other => return Err(ZipError::UnknownMethod(other)),
    };
    if data.len() as u64 != entry.size || crc32(&data) != entry.crc {
        return Err(ZipError::Corrupt(entry.name.clone()));
    }
    Ok(data)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn written_archives_read_back() {
        let time = LocalTime { year: 2026, month: 11, day: 17, hour: 10, minute: 20, second: 30 };
        let mut zip = ZipWriter::new();
        zip.add("demo.kicad_pro", time, b"{\n  \"meta\": {}\n}\n");
        zip.add("lib/\u{e9}t\u{e9}.kicad_sym", time, &vec![b'x'; 4096]);
        let bytes = zip.finish();
        let list = entries(&bytes).unwrap();
        assert_eq!(list.iter().map(|e| e.name.as_str()).collect::<Vec<_>>(), ["demo.kicad_pro", "lib/\u{e9}t\u{e9}.kicad_sym"]);
        assert_eq!(read(&bytes, &list[1]).unwrap(), vec![b'x'; 4096]);
        assert_eq!(list[0].time, time);
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
    }
}
