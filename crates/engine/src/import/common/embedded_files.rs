// Port of KiCad 10.0.8 common/embedded_files.cpp (EMBEDDED_FILES::CompressAndEncode).

use crate::geom::mmh3_hash::Mmh3Hash;

const EMBEDDED_FILES_SEED: u32 = 0xABBA2345;
const ZSTD_LEVEL: i32 = 15;
const BASE64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// `EMBEDDED_FILES::CompressAndEncode`: the zstd data in base64, and the checksum of the plain data.
pub fn compress_and_encode(data: &[u8]) -> (String, String) {
    let mut compressed = vec![0u8; zstd_safe::compress_bound(data.len())];
    let size = zstd_safe::compress(&mut compressed[..], data, ZSTD_LEVEL).expect("the buffer holds the compress bound");
    compressed.truncate(size);
    let mut hash = Mmh3Hash::new(EMBEDDED_FILES_SEED);
    hash.add_data(data);
    (base64_encode(&compressed), hash.digest().to_string_hex())
}

/// `wxBase64Encode`: the standard alphabet with padding.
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
