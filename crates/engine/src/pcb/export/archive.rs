// Port of the archives that KiCad 10.0.8 writes: zip with wxZipOutputStream (deflated files and stored directories, no data
// descriptors, no extra fields) and gzipped tar with wxTarOutputStream.

use std::io::{Read, Write};

use flate2::read::{DeflateDecoder, GzDecoder};
use flate2::write::{DeflateEncoder, GzEncoder};
use flate2::{Compression, Crc};

use super::DateTime;

const LOCAL_HEADER: u32 = 0x0403_4b50;
const CENTRAL_HEADER: u32 = 0x0201_4b50;
const END_OF_CENTRAL_DIRECTORY: u32 = 0x0605_4b50;

fn dos_time(time: &DateTime) -> (u16, u16) {
    let date = (((time.year - 1980).clamp(0, 127) as u16) << 9) | ((time.month as u16) << 5) | time.day as u16;
    let clock = ((time.hour as u16) << 11) | ((time.minute as u16) << 5) | (time.second as u16 / 2);
    (clock, date)
}

/// A zip archive of the named entries, in order. A name that ends with `/` is a directory.
pub fn zip(entries: &[(&str, &[u8])], time: &DateTime) -> Vec<u8> {
    let (clock, date) = dos_time(time);
    let mut out = Vec::new();
    let mut central = Vec::new();
    for (name, data) in entries {
        let directory = name.ends_with('/');
        let compressed = if directory {
            Vec::new()
        } else {
            let mut encoder = DeflateEncoder::new(Vec::new(), Compression::default());
            encoder.write_all(data).expect("writing to a vector cannot fail");
            encoder.finish().expect("writing to a vector cannot fail")
        };
        let mut crc = Crc::new();
        crc.update(data);
        let offset = out.len() as u32;
        let common = |buffer: &mut Vec<u8>| {
            buffer.extend_from_slice(&20u16.to_le_bytes());
            buffer.extend_from_slice(&0u16.to_le_bytes());
            buffer.extend_from_slice(&(if directory { 0u16 } else { 8 }).to_le_bytes());
            buffer.extend_from_slice(&clock.to_le_bytes());
            buffer.extend_from_slice(&date.to_le_bytes());
            buffer.extend_from_slice(&crc.sum().to_le_bytes());
            buffer.extend_from_slice(&(compressed.len() as u32).to_le_bytes());
            buffer.extend_from_slice(&(data.len() as u32).to_le_bytes());
            buffer.extend_from_slice(&(name.len() as u16).to_le_bytes());
            buffer.extend_from_slice(&0u16.to_le_bytes());
        };
        out.extend_from_slice(&LOCAL_HEADER.to_le_bytes());
        common(&mut out);
        out.extend_from_slice(name.as_bytes());
        out.extend_from_slice(&compressed);
        central.extend_from_slice(&CENTRAL_HEADER.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes());
        common(&mut central);
        central.extend_from_slice(&[0; 6]);
        central.extend_from_slice(&(if directory { 0x10u32 } else { 0 }).to_le_bytes());
        central.extend_from_slice(&offset.to_le_bytes());
        central.extend_from_slice(name.as_bytes());
    }
    let central_offset = out.len() as u32;
    out.extend_from_slice(&central);
    out.extend_from_slice(&END_OF_CENTRAL_DIRECTORY.to_le_bytes());
    out.extend_from_slice(&[0; 4]);
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    out.extend_from_slice(&(central.len() as u32).to_le_bytes());
    out.extend_from_slice(&central_offset.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out
}

fn u16_at(bytes: &[u8], at: usize) -> Option<usize> {
    Some(u16::from_le_bytes(bytes.get(at..at + 2)?.try_into().ok()?) as usize)
}

fn u32_at(bytes: &[u8], at: usize) -> Option<usize> {
    Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?) as usize)
}

/// The entries of a zip archive, by its central directory. `None` for an archive that this reader does not read.
pub fn unzip(bytes: &[u8]) -> Option<Vec<(String, Vec<u8>)>> {
    let end = (0..bytes.len().saturating_sub(21)).rev().find(|&i| u32_at(bytes, i) == Some(END_OF_CENTRAL_DIRECTORY as usize))?;
    let count = u16_at(bytes, end + 10)?;
    let mut at = u32_at(bytes, end + 16)?;
    let mut entries = Vec::new();
    for _ in 0..count {
        if u32_at(bytes, at)? != CENTRAL_HEADER as usize {
            return None;
        }
        let method = u16_at(bytes, at + 10)?;
        let compressed_size = u32_at(bytes, at + 20)?;
        let (name_len, extra_len, comment_len) = (u16_at(bytes, at + 28)?, u16_at(bytes, at + 30)?, u16_at(bytes, at + 32)?);
        let local = u32_at(bytes, at + 42)?;
        let name = String::from_utf8_lossy(bytes.get(at + 46..at + 46 + name_len)?).into_owned();
        let data_start = local + 30 + u16_at(bytes, local + 26)? + u16_at(bytes, local + 28)?;
        let raw = bytes.get(data_start..data_start + compressed_size)?;
        let data = match method {
            0 => raw.to_vec(),
            8 => {
                let mut data = Vec::new();
                DeflateDecoder::new(raw).read_to_end(&mut data).ok()?;
                data
            }
            _ => return None,
        };
        entries.push((name, data));
        at += 46 + name_len + extra_len + comment_len;
    }
    Some(entries)
}

fn tar_header(name: &str, size: usize, directory: bool, mtime: i64) -> [u8; 512] {
    let mut header = [0u8; 512];
    let put = |header: &mut [u8; 512], at: usize, text: &[u8]| header[at..at + text.len()].copy_from_slice(text);
    put(&mut header, 0, name.as_bytes());
    put(&mut header, 100, if directory { b"0000755\0" } else { b"0000644\0" });
    put(&mut header, 108, b"0000000\0");
    put(&mut header, 116, b"0000000\0");
    put(&mut header, 124, format!("{size:011o}\0").as_bytes());
    put(&mut header, 136, format!("{mtime:011o}\0").as_bytes());
    put(&mut header, 148, b"        ");
    header[156] = if directory { b'5' } else { b'0' };
    put(&mut header, 257, b"ustar\0");
    put(&mut header, 263, b"00");
    let sum: u32 = header.iter().map(|&b| b as u32).sum();
    put(&mut header, 148, format!("{sum:06o}\0 ").as_bytes());
    header
}

/// A gzipped tar archive of the named entries, in order. A name that ends with `/` is a directory, which tar
/// names without the slash.
pub fn tgz(entries: &[(&str, &[u8])], mtime: i64) -> Vec<u8> {
    let mut tar = Vec::new();
    for (name, data) in entries {
        let directory = name.ends_with('/');
        tar.extend_from_slice(&tar_header(name.trim_end_matches('/'), data.len(), directory, mtime));
        tar.extend_from_slice(data);
        tar.resize(tar.len().div_ceil(512) * 512, 0);
    }
    tar.resize(tar.len() + 1024, 0);
    let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
    encoder.write_all(&tar).expect("writing to a vector cannot fail");
    encoder.finish().expect("writing to a vector cannot fail")
}

fn octal(field: &[u8]) -> Option<usize> {
    let text = std::str::from_utf8(field).ok()?.trim_matches(|c: char| c == '\0' || c == ' ');
    if text.is_empty() {
        return Some(0);
    }
    usize::from_str_radix(text, 8).ok()
}

/// The entries of a gzipped tar archive, directories with a trailing `/`. `None` for an archive that this reader
/// does not read.
pub fn untgz(bytes: &[u8]) -> Option<Vec<(String, Vec<u8>)>> {
    let mut tar = Vec::new();
    GzDecoder::new(bytes).read_to_end(&mut tar).ok()?;
    let mut entries = Vec::new();
    let mut at = 0;
    let mut long_name: Option<String> = None;
    while at + 512 <= tar.len() {
        let header = &tar[at..at + 512];
        if header.iter().all(|&b| b == 0) {
            break;
        }
        let field = |from: usize, to: usize| {
            let raw = &header[from..to];
            String::from_utf8_lossy(&raw[..raw.iter().position(|&b| b == 0).unwrap_or(raw.len())]).into_owned()
        };
        let mut name = field(0, 100);
        let prefix = field(345, 500);
        if !prefix.is_empty() && &header[257..262] == b"ustar" {
            name = format!("{prefix}/{name}");
        }
        let size = octal(&header[124..136])?;
        let kind = header[156];
        let data = tar.get(at + 512..at + 512 + size)?.to_vec();
        at += 512 + size.div_ceil(512) * 512;
        match kind {
            b'L' => long_name = Some(String::from_utf8_lossy(&data).trim_end_matches('\0').to_string()),
            b'x' | b'g' => {}
            _ => {
                let name = long_name.take().unwrap_or(name);
                if kind == b'5' {
                    entries.push((format!("{}/", name.trim_end_matches('/')), Vec::new()));
                } else {
                    entries.push((name, data));
                }
            }
        }
    }
    Some(entries)
}
