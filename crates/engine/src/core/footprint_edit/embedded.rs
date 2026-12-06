// Port of KiCad 10.0.8 common/tool/embed_tool.cpp (EMBED_TOOL::AddFile, RemoveFile, ExtractFile) and common/embedded_files.cpp for the embedded files of a library footprint.

use crate::core::FileArg;
use std::path::Path;

use crate::import::common::embedded_files::{compress_and_encode, decompress_and_decode};
use crate::pcb::embedded::{EmbeddedFile, add_file};

use super::super::args::{ArgDef, ArgKind, Args};
use super::super::commands::CommandDef;
use super::super::commit::Commit;
use super::super::pcb_embedded::type_of_extension;
use super::super::{CommandError, Engine};
use super::{footprint_document, modify_footprint};

pub(in super::super) const ADD_EMBEDDED_FILE: CommandDef = CommandDef {
    name: "footprint.add_embedded_file",
    effects: &[],
    title: "Embed a file in the footprint",
    description: "Reads a file, compresses it and adds it to the embedded files of a library footprint under its file name. The type comes \
                  from the extension as for board.add_embedded_file. A file with the same name stays as it is.",
    args: &[
        ArgDef::new("document", ArgKind::Text, "The footprint document, as Nickname:Name.").required(),
        ArgDef::new("file", ArgKind::Text, "The file, absolute or relative to the project directory.").file(FileArg::Path).required(),
    ],
    kicad_actions: &[],
    run: add_embedded_file,
};

pub(in super::super) const REMOVE_EMBEDDED_FILE: CommandDef = CommandDef {
    name: "footprint.remove_embedded_file",
    effects: &[],
    title: "Remove an embedded file from the footprint",
    description: "Removes the embedded file of that name from a library footprint. A name that no file has changes nothing.",
    args: &[
        ArgDef::new("document", ArgKind::Text, "The footprint document, as Nickname:Name.").required(),
        ArgDef::new("name", ArgKind::Text, "The name of the embedded file.").required(),
    ],
    kicad_actions: &[],
    run: remove_embedded_file,
};

pub(in super::super) const SET_EMBEDDED_FONTS: CommandDef = CommandDef {
    name: "footprint.set_embedded_fonts",
    effects: &[],
    title: "Embed the fonts of the footprint",
    description: "Turns the embedding of fonts on or off for a library footprint, as the check box Embed fonts of the Embedded Files page does.",
    args: &[
        ArgDef::new("document", ArgKind::Text, "The footprint document, as Nickname:Name.").required(),
        ArgDef::new("embed", ArgKind::Bool, "Whether the fonts are embedded.").required(),
    ],
    kicad_actions: &[],
    run: set_embedded_fonts,
};

fn set_embedded_fonts(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let doc = footprint_document(commit.design(), args.text("document"))?;
    let embed = args.bool("embed");
    modify_footprint(commit, doc, |footprint| {
        footprint.embedded_fonts = embed;
        Ok(())
    })
}

fn add_embedded_file(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let doc = footprint_document(commit.design(), args.text("document"))?;
    let given = Path::new(args.text("file"));
    let path = if given.is_absolute() { given.to_path_buf() } else { commit.design().dir.join(given) };
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .ok_or_else(|| CommandError::argument("file", "the path has no file name".to_string()))?;
    let data = std::fs::read(&path).map_err(|error| CommandError::Refused(format!("{}: {error}", path.display())))?;
    let (compressed_encoded_data, data_hash) = compress_and_encode(&data);
    let file = EmbeddedFile { file_type: type_of_extension(&name), name, compressed_encoded_data, data_hash };
    modify_footprint(commit, doc, |footprint| {
        add_file(&mut footprint.embedded_files, file);
        Ok(())
    })
}

fn remove_embedded_file(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let doc = footprint_document(commit.design(), args.text("document"))?;
    let name = args.text("name").to_string();
    modify_footprint(commit, doc, |footprint| {
        footprint.embedded_files.remove(&name);
        Ok(())
    })
}

impl Engine {
    pub fn extract_footprint_embedded_file(&self, document: &str, name: &str, path: &Path) -> Result<(), String> {
        let doc = footprint_document(&self.design, document).map_err(|error| error.to_string())?;
        let file = self.design.footprint(doc).embedded_files.get(name).ok_or_else(|| format!("The footprint has no embedded file '{name}'."))?;
        let (data, _) = decompress_and_decode(&file.compressed_encoded_data, &file.data_hash, true)
            .ok_or_else(|| format!("The embedded file '{name}' does not decompress."))?;
        crate::atomic_file::write(path, &data).map_err(|error| format!("{}: {error}", path.display()))
    }
}
