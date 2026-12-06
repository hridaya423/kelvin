// Port of KiCad 10.0.8 common/tool/embed_tool.cpp (EMBED_TOOL::AddFile, RemoveFile, ExtractFile) and common/embedded_files.cpp for the embedded files of a library symbol.

use crate::core::FileArg;
use std::path::Path;

use crate::import::common::embedded_files::{compress_and_encode, decompress_and_decode};
use crate::sch::embedded::EmbeddedFile;

use super::super::args::{ArgDef, ArgKind, Args};
use super::super::commands::CommandDef;
use super::super::commit::Commit;
use super::super::sch_embedded::file_type;
use super::super::{CommandError, Engine};
use super::{Edit, LIBRARY, SYMBOL, symbol_in};

pub(in crate::core) const LIB_SYMBOL_ADD_EMBEDDED_FILE: CommandDef = CommandDef {
    name: "lib_symbol.add_embedded_file",
    effects: &[],
    title: "Embed a file in the symbol",
    description: "Reads a file, compresses it and adds it to the embedded files of a library symbol under its file name. The type comes \
                  from the extension as for board.add_embedded_file. A file with the same name stays as it is.",
    args: &[LIBRARY, SYMBOL, ArgDef::new("file", ArgKind::Text, "The file, absolute or relative to the project directory.").file(FileArg::Path).required()],
    kicad_actions: &[],
    run: add_embedded_file,
};

pub(in crate::core) const LIB_SYMBOL_REMOVE_EMBEDDED_FILE: CommandDef = CommandDef {
    name: "lib_symbol.remove_embedded_file",
    effects: &[],
    title: "Remove an embedded file from the symbol",
    description: "Removes the embedded file of that name from a library symbol. A name that no file has changes nothing.",
    args: &[LIBRARY, SYMBOL, ArgDef::new("name", ArgKind::Text, "The name of the embedded file.").required()],
    kicad_actions: &[],
    run: remove_embedded_file,
};

fn add_embedded_file(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let mut edit = Edit::open(commit, args)?;
    let given = Path::new(args.text("file"));
    let path = if given.is_absolute() { given.to_path_buf() } else { commit.design().dir.join(given) };
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .ok_or_else(|| CommandError::argument("file", "the path has no file name".to_string()))?;
    let data = std::fs::read(&path).map_err(|error| CommandError::Refused(format!("{}: {error}", path.display())))?;
    let (compressed_encoded_data, data_hash) = compress_and_encode(&data);
    let file = EmbeddedFile { kind: file_type(&name), name: name.clone(), compressed_encoded_data, data_hash };
    edit.symbol.embedded_files.0.entry(name).or_insert(file);
    commit.set_library_symbol(edit.doc, &edit.name, Some(edit.symbol));
    Ok(())
}

fn remove_embedded_file(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let mut edit = Edit::open(commit, args)?;
    edit.symbol.embedded_files.0.remove(args.text("name"));
    commit.set_library_symbol(edit.doc, &edit.name, Some(edit.symbol));
    Ok(())
}

impl Engine {
    pub fn extract_symbol_embedded_file(&self, library: &str, symbol: &str, name: &str, path: &Path) -> Result<(), String> {
        let doc = self.design.library(library).ok_or_else(|| format!("The library '{library}' is not open."))?;
        let held = symbol_in(self.design.lib(doc), symbol).map_err(|error| error.to_string())?;
        let file = held.embedded_files.0.get(name).ok_or_else(|| format!("The symbol has no embedded file '{name}'."))?;
        let (data, _) = decompress_and_decode(&file.compressed_encoded_data, &file.data_hash, true)
            .ok_or_else(|| format!("The embedded file '{name}' does not decompress."))?;
        crate::atomic_file::write(path, &data).map_err(|error| format!("{}: {error}", path.display()))
    }
}
