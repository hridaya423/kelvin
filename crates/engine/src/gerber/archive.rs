// Port of KiCad 10.0.8 gerbview/files.cpp (unarchiveFiles: the entries that wxZipInputStream gives, in archive order).

use super::GerberError;

const CENTRAL_HEADER: u32 = 0x0201_4b50;
const END_OF_CENTRAL: u32 = 0x0605_4b50;
const LOCAL_HEADER: u32 = 0x0403_4b50;
const STORED: u16 = 0;
const DEFLATED: u16 = 8;

pub struct ZipEntry {
    pub name: String,
    pub data: Vec<u8>,
}

fn u16_at(bytes: &[u8], at: usize) -> Result<u16, GerberError> {
    bytes.get(at..at + 2).map(|b| u16::from_le_bytes([b[0], b[1]])).ok_or_else(truncated)
}

fn u32_at(bytes: &[u8], at: usize) -> Result<u32, GerberError> {
    bytes.get(at..at + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]])).ok_or_else(truncated)
}

fn truncated() -> GerberError {
    GerberError::Archive("the zip file is truncated".into())
}

/// The files of a zip archive in the order of its central directory, without the directory entries.
pub fn zip_entries(bytes: &[u8]) -> Result<Vec<ZipEntry>, GerberError> {
    let end = (0..bytes.len().saturating_sub(21)).rev().find(|&at| u32_at(bytes, at).is_ok_and(|sig| sig == END_OF_CENTRAL)).ok_or_else(|| GerberError::Archive("not a zip file".into()))?;
    let count = u16_at(bytes, end + 10)? as usize;
    let mut at = u32_at(bytes, end + 16)? as usize;
    let mut entries = Vec::with_capacity(count);
    for _ in 0..count {
        if u32_at(bytes, at)? != CENTRAL_HEADER {
            return Err(GerberError::Archive("the zip directory is damaged".into()));
        }
        let method = u16_at(bytes, at + 10)?;
        let compressed = u32_at(bytes, at + 20)? as usize;
        let name_len = u16_at(bytes, at + 28)? as usize;
        let extra_len = u16_at(bytes, at + 30)? as usize;
        let comment_len = u16_at(bytes, at + 32)? as usize;
        let local = u32_at(bytes, at + 42)? as usize;
        let name = String::from_utf8_lossy(bytes.get(at + 46..at + 46 + name_len).ok_or_else(truncated)?).into_owned();
        at += 46 + name_len + extra_len + comment_len;
        if name.ends_with('/') {
            continue;
        }
        if u32_at(bytes, local)? != LOCAL_HEADER {
            return Err(GerberError::Archive(format!("the zip entry {name} is damaged")));
        }
        let start = local + 30 + u16_at(bytes, local + 26)? as usize + u16_at(bytes, local + 28)? as usize;
        let raw = bytes.get(start..start + compressed).ok_or_else(truncated)?;
        let data = match method {
            STORED => raw.to_vec(),
            DEFLATED => miniz_oxide::inflate::decompress_to_vec(raw).map_err(|_| GerberError::Archive(format!("the zip entry {name} does not inflate")))?,
            other => return Err(GerberError::Archive(format!("the zip entry {name} uses compression method {other}"))),
        };
        entries.push(ZipEntry { name, data });
    }
    Ok(entries)
}
