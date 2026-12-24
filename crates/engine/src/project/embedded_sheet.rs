// Port of KiCad 10.0.8 common/embedded_files.cpp (EMBEDDED_FILES::GetTemporaryFileName) and common/filename_resolver.cpp (the kicad-embed:// link of FILENAME_RESOLVER::ResolvePath).

use std::path::PathBuf;

use crate::import::common::embedded_files::decompress_and_decode;

use super::EMBED_PREFIX;

fn materialize(name: &str, data_hash: &str, compressed_encoded_data: &str) -> Option<PathBuf> {
    let file_name = std::path::Path::new(name).file_name()?;
    if !data_hash.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    let directory = std::env::temp_dir().join("kelvin-embed").join(data_hash);
    let path = directory.join(file_name);
    if !path.is_file() {
        let (data, _) = decompress_and_decode(compressed_encoded_data, "", true)?;
        std::fs::create_dir_all(&directory).ok()?;
        let _ = crate::atomic_file::write(&path, &data);
        path.is_file().then_some(())?;
    }
    Some(path)
}

pub fn embedded_sheet_path(link: &str, find: impl FnOnce(&str) -> Option<(String, String)>) -> Option<(String, PathBuf)> {
    let name = link.strip_prefix(EMBED_PREFIX)?;
    let (data_hash, data) = find(name)?;
    Some((name.to_owned(), materialize(name, &data_hash, &data)?))
}
