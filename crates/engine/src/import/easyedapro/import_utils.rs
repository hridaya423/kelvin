// Port of KiCad 10.0.8 common/io/easyedapro/easyedapro_import_utils.cpp.

use std::collections::BTreeMap;
use std::path::Path;

use serde_json::Value;

use crate::font::strings::{escape_string, EscapeContext};
use crate::import::easyeda::pcb::strip_bom;
use crate::import::easyeda::zip::{self, ZipEntry};
use crate::import::easyeda::IoError;
use crate::pcb::footprint::LibId;
use crate::pcb::units::format_g;

/// `LIB_ID::FixIllegalChars( aName, true )`.
pub fn fix_illegal_library_chars(name: &str) -> String {
    name.chars().map(|c| if c < ' ' || c == '\\' || c == ':' { '_' } else { c }).collect()
}

/// `EASYEDAPRO::ShortenLibName`.
pub fn shorten_lib_name(project_name: &str) -> String {
    let shortened = project_name.replace("ProProject_", "").replace("ProDocument_", "");
    let shortened: String = shortened.chars().take(10).collect();
    fix_illegal_library_chars(&format!("{shortened}-easyedapro"))
}

/// `EASYEDAPRO::ToKiCadLibID`.
pub fn to_kicad_lib_id(lib_name: &str, lib_reference: &str) -> LibId {
    let lib_name = fix_illegal_library_chars(lib_name);
    let lib_reference = escape_string(lib_reference, EscapeContext::LibId);
    let key = if lib_name.is_empty() { lib_reference } else { format!("{lib_name}:{lib_reference}") };
    LibId::parse(&key)
}

/// The entries of a ZIP archive, in the order of `wxZipInputStream::GetNextEntry`.
pub fn zip_entries(file_name: &Path) -> Result<Vec<ZipEntry>, IoError> {
    let shown = file_name.to_string_lossy();
    let bytes = std::fs::read(file_name).map_err(|_| IoError(format!("Cannot read ZIP archive '{shown}'")))?;
    zip::read_entries(&bytes).map_err(|_| IoError(format!("Cannot read ZIP archive '{shown}'")))
}

fn parse_json(bytes: &[u8]) -> Result<Value, String> {
    serde_json::from_slice(strip_bom(bytes)).map_err(|error| error.to_string())
}

/// `EASYEDAPRO::FindJsonFile`.
pub fn find_json_file(zip_file_name: &Path, file_names: &[&str]) -> Result<Value, IoError> {
    for entry in zip_entries(zip_file_name).unwrap_or_default() {
        if file_names.contains(&entry.name.as_str()) {
            return parse_json(&entry.data).map_err(|error| IoError(format!("JSON error reading '{}': {error}", entry.name)));
        }
    }
    Ok(Value::Null)
}

/// `EASYEDAPRO::ReadProjectOrDeviceFile`.
pub fn read_project_or_device_file(zip_file_name: &Path) -> Result<Value, IoError> {
    let json = find_json_file(zip_file_name, &["project.json", "device.json", "footprint.json", "symbol.json"])?;
    if !json.is_null() {
        return Ok(json);
    }
    Err(IoError(format!(
        "'{}' does not appear to be a valid EasyEDA (JLCEDA) Pro project or library file. Cannot find project.json or device.json.",
        zip_file_name.to_string_lossy()
    )))
}

/// The name of a ZIP entry without its folders and extensions, as `IterateZipFiles` gives it.
pub fn base_name(name: &str) -> &str {
    let file = name.rsplit(['\\', '/']).next().unwrap_or(name);
    file.split('.').next().unwrap_or(file)
}

/// The lines of `wxTextInputStream::ReadLine` while the stream `CanRead`: text that ends with a line break gives a
/// last empty line.
fn read_lines(bytes: &[u8]) -> Vec<String> {
    let text = String::from_utf8_lossy(bytes).replace("\r\n", "\n").replace('\r', "\n");
    text.split('\n').map(str::to_string).collect()
}

/// `wxLogWarning` of a line that is not JSON.
fn line_warning(line: usize, source: &str, error: &str) -> String {
    format!("Warning: Cannot parse JSON line {line} in '{source}': {error}")
}

/// `EASYEDAPRO::ParseJsonLines`.
pub fn parse_json_lines(bytes: &[u8], source: &str, log: &mut Vec<String>) -> Vec<Value> {
    let mut lines = Vec::new();
    for (index, line) in read_lines(bytes).iter().enumerate() {
        if line.is_empty() {
            lines.push(Value::Null);
            continue;
        }
        match parse_json(line.as_bytes()) {
            Ok(json) => lines.push(json),
            Err(error) => log.push(line_warning(index + 1, source, &error)),
        }
    }
    lines
}

/// `EASYEDAPRO::ParseJsonLinesWithSeparation`.
pub fn parse_json_lines_with_separation(bytes: &[u8], source: &str, log: &mut Vec<String>) -> Vec<Vec<Value>> {
    let mut blocks = vec![Vec::new()];
    for (index, line) in read_lines(bytes).iter().enumerate() {
        if line.is_empty() {
            blocks.push(Vec::new());
            continue;
        }
        match parse_json(line.as_bytes()) {
            Ok(json) => blocks.last_mut().expect("there is always a block").push(json),
            Err(error) => log.push(line_warning(index + 1, source, &error)),
        }
    }
    blocks
}

/// `EASYEDAPRO::AnyMapToStringMap`: a number becomes `wxString::FromCDouble`, the shortest of six digits.
pub fn any_map_to_string_map(input: &serde_json::Map<String, Value>) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    for (key, value) in input {
        match value {
            Value::String(text) => {
                map.insert(key.clone(), text.clone());
            }
            Value::Number(number) => {
                map.insert(key.clone(), format_g(number.as_f64().unwrap_or(0.0), 6));
            }
            _ => {}
        }
    }
    map
}
