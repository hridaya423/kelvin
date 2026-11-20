// Port of KiCad 10.0.8 pcbnew/api/api_handler_pcb.cpp (handleAddEmbeddedFiles, handleSetEmbeddedFiles) and
// pcbnew/api/api_pcb_utils.cpp (UnpackEmbeddedFiles).

use serde_json::Value;

use crate::import::common::embedded_files::decompress_and_decode;
use crate::pcb::embedded::{add_file, EmbeddedFile, EmbeddedFileType, EmbeddedFiles};

use super::args::{ArgDef, ArgKind, Args};
use super::commands::CommandDef;
use super::commit::Commit;
use super::CommandError;

pub const SET_EMBEDDED_FILES: CommandDef = CommandDef {
    name: "board.set_embedded_files",
    title: "Set the embedded files of the board",
    description: "Checks each file as the IPC API does (the data must decode and decompress, and the hash must match; an empty hash is \
                  filled in) and then adds the files to the embedded files of the board, or with replace makes them the embedded \
                  files of the board. A file that does not pass leaves the board as it was. Replacing clears the flag that embeds fonts.",
    args: &[
        ArgDef::new("files", ArgKind::Json, "The files: objects with name, type (datasheet, font, model, worksheet, other), data (base64 of zstd) and data_hash.")
            .required(),
        ArgDef::new("replace", ArgKind::Bool, "Make the files the embedded files of the board instead of adding them."),
    ],
    kicad_actions: &[],
    run: set_embedded_files,
};

fn file_type(name: &str) -> EmbeddedFileType {
    match name {
        "datasheet" => EmbeddedFileType::Datasheet,
        "font" => EmbeddedFileType::Font,
        "model" => EmbeddedFileType::Model,
        "worksheet" => EmbeddedFileType::Worksheet,
        _ => EmbeddedFileType::Other,
    }
}

fn set_embedded_files(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let given: Vec<Value> = serde_json::from_value(args.json("files").clone()).map_err(|error| CommandError::argument("files", error.to_string()))?;
    let text = |entry: &Value, key: &str| entry.get(key).and_then(Value::as_str).unwrap_or_default().to_string();
    let mut unpacked = EmbeddedFiles::new();
    for entry in &given {
        let file = EmbeddedFile {
            name: text(entry, "name"),
            file_type: file_type(&text(entry, "type")),
            compressed_encoded_data: text(entry, "data"),
            data_hash: text(entry, "data_hash"),
        };
        let (_, hash) = decompress_and_decode(&file.compressed_encoded_data, &file.data_hash, true)
            .ok_or_else(|| CommandError::Refused("embedded file validation failed".to_string()))?;
        add_file(&mut unpacked, EmbeddedFile { data_hash: hash, ..file });
    }
    let replace = args.opt_bool("replace").unwrap_or(false);
    commit.edit_board_embedded_files(|files, embedded_fonts| {
        if replace {
            *files = unpacked;
            *embedded_fonts = false;
        } else {
            for file in unpacked.into_values() {
                add_file(files, file);
            }
        }
    });
    Ok(())
}
