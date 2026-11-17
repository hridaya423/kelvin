// The zip archives that KiCad writes with wxZipOutputStream: deflated entries, no data descriptors, no extra fields.

use std::io::{Read, Write};

use flate2::read::DeflateDecoder;
use flate2::write::DeflateEncoder;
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

/// A zip archive of the named entries, in order.
pub fn zip(entries: &[(&str, &[u8])], time: &DateTime) -> Vec<u8> {
    let (clock, date) = dos_time(time);
    let mut out = Vec::new();
    let mut central = Vec::new();
    for (name, data) in entries {
        let mut encoder = DeflateEncoder::new(Vec::new(), Compression::default());
        encoder.write_all(data).expect("writing to a vector cannot fail");
        let compressed = encoder.finish().expect("writing to a vector cannot fail");
        let mut crc = Crc::new();
        crc.update(data);
        let offset = out.len() as u32;
        let common = |buffer: &mut Vec<u8>| {
            buffer.extend_from_slice(&20u16.to_le_bytes());
            buffer.extend_from_slice(&0u16.to_le_bytes());
            buffer.extend_from_slice(&8u16.to_le_bytes());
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
        central.extend_from_slice(&[0; 10]);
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
