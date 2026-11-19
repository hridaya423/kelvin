// Port of KiCad 10.0.8 eeschema/sch_io/cadstar/cadstar_sch_archive_loader.cpp.

use std::path::Path;

use crate::import::common::wx_log::WxLog;
use crate::sch::lib_symbol::LibSymbol;

use super::archive::{wx_log_lines, IoError, Result};
use super::archive_parser::generate_lib_name;
use super::parts_lib_model::CadstarPartEntry;
use super::parts_lib_parser::{check_file_header, read_file};
use super::sch_parser::{CadstarSchArchive, LibraryScm};

/// `LoadPartsLib`: parses the archive at `archive_path`, then loads each part of the parts library at `filename` with
/// the symbol definitions of the archive.
pub fn load_parts_lib(archive_path: &Path, filename: &Path, log: &mut WxLog) -> Result<Vec<LibSymbol>> {
    let bytes = std::fs::read(archive_path).map_err(|_| IoError(format!("Unable to open file '{}'", archive_path.display())))?;
    let archive = CadstarSchArchive::parse(&bytes)?;
    wx_log_lines(&archive.context.log, log);
    if !check_file_header(filename) {
        return Err(IoError("File does not appear to be a CADSTAR parts Library file".to_string()));
    }
    let (cs_lib, parse_error) = read_file(filename);
    if let Some(report) = parse_error {
        log.lines.push(report);
    }
    let mut ret_val = Vec::new();
    for part in &cs_lib.part_entries {
        if let Some(loaded_part) = load_lib_part(&archive, part, log)? {
            ret_val.push(loaded_part);
        }
    }
    Ok(ret_val)
}

/// `loadLibPart`. `None` when the archive has no definition for a symbol of the part. A part whose symbols are all
/// defined needs `loadSymdef`, which is not ported yet: the load stops with an error.
fn load_lib_part(archive: &CadstarSchArchive, part: &CadstarPartEntry, log: &mut WxLog) -> Result<Option<LibSymbol>> {
    for sym in &part.symbols {
        let alternate_name = sym.symbol_alternate_name.clone().unwrap_or_default();
        let symbol_id = get_sym_def_from_name(&archive.library, &sym.symbol_name, &alternate_name);
        if !archive.library.symbol_definitions.contains_key(&symbol_id) {
            log.error(&format!(
                "Unable to find symbol {}, referenced by part {}. The part was not loaded.",
                generate_lib_name(&sym.symbol_name, &alternate_name),
                part.name
            ));
            return Ok(None);
        }
        return Err(IoError(format!(
            "Kelvin does not port loadSymdef yet: symbol {} of part {}",
            generate_lib_name(&sym.symbol_name, &alternate_name),
            part.name
        )));
    }
    Ok(None)
}

/// `getSymDefFromName`: the definition whose name and alternate match without case, else the first definition of the
/// name, replaced by a later one that has no alternate. Empty when no definition has the name.
pub fn get_sym_def_from_name(library: &LibraryScm, symdef_name: &str, symdef_alternate: &str) -> String {
    let ref_key_to_find = symdef_name.to_lowercase();
    let alt_key_to_find = symdef_alternate.to_lowercase();
    let mut matching = None;
    let mut default = None;
    for (id, symdef) in &library.symbol_definitions {
        if symdef.base.reference_name.to_lowercase() != ref_key_to_find {
            continue;
        }
        let alt_key = symdef.base.alternate.to_lowercase();
        if alt_key == alt_key_to_find {
            matching = Some(id);
        }
        if default.is_none() || alt_key.is_empty() {
            default = Some(id);
        }
    }
    matching.or(default).cloned().unwrap_or_default()
}
