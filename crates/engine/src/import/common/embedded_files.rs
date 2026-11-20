// Port of KiCad 10.0.8 common/embedded_files.cpp (EMBEDDED_FILES::CompressAndEncode, EMBEDDED_FILES::DecompressAndDecode, EMBEDDED_FILE::Validate).

use crate::geom::mmh3_hash::Mmh3Hash;
use crate::pcb::embedded::EmbeddedFile;
use crate::project::backup::sha256_hex;

const EMBEDDED_FILES_SEED: u32 = 0xABBA2345;
const ZSTD_LEVEL: i32 = 15;
const MAX_DECOMPRESSED_SIZE: u64 = 1_000_000_000;
const BASE64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

fn mmh3_hex(data: &[u8]) -> String {
    let mut hash = Mmh3Hash::new(EMBEDDED_FILES_SEED);
    hash.add_data(data);
    hash.digest().to_string_hex()
}

pub fn compress_and_encode(data: &[u8]) -> (String, String) {
    let mut compressed = vec![0u8; zstd_safe::compress_bound(data.len())];
    let size = zstd_safe::compress(&mut compressed[..], data, ZSTD_LEVEL).expect("the buffer holds the compress bound");
    compressed.truncate(size);
    (base64_encode(&compressed), mmh3_hex(data))
}

pub fn decompress_and_decode(file: &EmbeddedFile, allow_empty_hash: bool) -> Option<EmbeddedFile> {
    let compressed = base64_decode(&file.compressed_encoded_data).filter(|bytes| !bytes.is_empty())?;
    let size = zstd_safe::get_frame_content_size(&compressed).ok().flatten().filter(|size| *size <= MAX_DECOMPRESSED_SIZE)?;
    let mut data = vec![0u8; usize::try_from(size).ok()?];
    let written = zstd_safe::decompress(&mut data[..], &compressed).ok()?;
    data.truncate(written);
    let new_hash = mmh3_hex(&data);
    let test_hash = if allow_empty_hash && file.data_hash.is_empty() {
        String::new()
    } else if file.data_hash.len() == 64 {
        sha256_hex(&data)
    } else {
        new_hash.clone()
    };
    (test_hash == file.data_hash).then(|| EmbeddedFile { data_hash: new_hash, ..file.clone() })
}

fn base64_encode(data: &[u8]) -> String {
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let b = [chunk[0], *chunk.get(1).unwrap_or(&0), *chunk.get(2).unwrap_or(&0)];
        let n = (b[0] as u32) << 16 | (b[1] as u32) << 8 | b[2] as u32;
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(BASE64[(n >> (18 - 6 * i) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

fn base64_decode(text: &str) -> Option<Vec<u8>> {
    let body = text.trim_end_matches('=');
    if text.len() - body.len() > 2 || body.len() % 4 == 1 {
        return None;
    }
    let mut out = Vec::with_capacity(body.len() * 3 / 4);
    for chunk in body.as_bytes().chunks(4) {
        let mut n = 0u32;
        for &byte in chunk {
            n = n << 6 | BASE64.iter().position(|&c| c == byte)? as u32;
        }
        n <<= 6 * (4 - chunk.len());
        let bytes = n.to_be_bytes();
        out.extend_from_slice(&bytes[1..chunk.len()]);
    }
    Some(out)
}
