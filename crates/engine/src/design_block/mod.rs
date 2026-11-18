// Port of KiCad 10.0.8 common/design_block.h, common/design_block.cpp and common/design_block_io.cpp.

pub mod library;
#[cfg(test)]
mod tests;

use std::fmt;
use std::path::{Path, PathBuf};

use serde::de::{Deserializer, MapAccess, Visitor};
use serde::Deserialize;

use crate::project::json::dump_string;
use crate::sch::common::LibId;

pub const BLOCK_EXTENSION: &str = "kicad_block";
pub const LIBRARY_EXTENSION: &str = "kicad_blocks";

/// A block of a library: its name, the files in its folder, and the metadata of its `.json` file.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DesignBlock {
    pub lib_id: LibId,
    pub schematic_file: Option<PathBuf>,
    pub board_file: Option<PathBuf>,
    pub lib_description: String,
    pub keywords: String,
    pub fields: Vec<(String, String)>,
}

/// One weighted term of `LIB_TREE_ITEM::GetSearchTerms`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchTerm {
    pub name: String,
    pub score: i32,
    pub normalized: bool,
}

impl DesignBlock {
    pub fn name(&self) -> &str {
        &self.lib_id.item_name
    }

    pub fn field(&self, name: &str) -> Option<&str> {
        self.fields.iter().find(|(key, _)| key == name).map(|(_, value)| value.as_str())
    }

    /// `ordered_map::operator[]` followed by an assignment: a new name goes last, a known name keeps its place.
    pub fn set_field(&mut self, name: &str, value: &str) {
        match self.fields.iter_mut().find(|(key, _)| key == name) {
            Some((_, slot)) => *slot = value.to_string(),
            None => self.fields.push((name.to_string(), value.to_string())),
        }
    }

    pub fn get_search_terms(&self) -> Vec<SearchTerm> {
        let term = |name: &str, score: i32, normalized: bool| SearchTerm { name: name.to_string(), score, normalized };
        let mut terms = vec![
            term(&self.lib_id.lib_nickname, 4, false),
            term(&self.lib_id.item_name, 8, true),
            term(&self.lib_id.format(), 16, true),
        ];
        terms.extend(self.keywords.split(' ').filter(|token| !token.is_empty()).map(|token| term(token, 4, false)));
        terms.push(term(&self.keywords, 1, false));
        terms.push(term(&self.lib_description, 1, false));
        terms
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DesignBlockError(pub String);

impl fmt::Display for DesignBlockError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for DesignBlockError {}

fn error(message: String) -> DesignBlockError {
    DesignBlockError(message)
}

/// A change of the files of a library, staged by a command and written when its transaction applies.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileOp {
    CreateLibrary(PathBuf),
    CreateDir(PathBuf),
    Write { path: PathBuf, text: String },
    RemoveDir(PathBuf),
}

/// The folder of a block: `<library>/<name>.kicad_block`.
pub fn block_dir(library: &Path, name: &str) -> PathBuf {
    library.join(format!("{name}.{BLOCK_EXTENSION}"))
}

fn block_file(library: &Path, name: &str, extension: &str) -> PathBuf {
    block_dir(library, name).join(format!("{name}.{extension}"))
}

/// `DESIGN_BLOCK_IO::DesignBlockEnumerate`: the names of the `*.kicad_block` folders, each cut at its first dot. The
/// names are sorted, where KiCad takes the order of the file system.
pub fn enumerate(library: &Path) -> Result<Vec<String>, DesignBlockError> {
    let entries = std::fs::read_dir(library).map_err(|_| error(format!("Design block '{}' does not exist.", library.display())))?;
    let suffix = format!(".{BLOCK_EXTENSION}");
    let mut names: Vec<String> = entries
        .filter_map(Result::ok)
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
        .filter_map(|entry| entry.file_name().to_str().map(str::to_string))
        .filter(|name| name.len() > suffix.len() && name.to_ascii_lowercase().ends_with(&suffix))
        .map(|name| name.split('.').next().unwrap_or_default().to_string())
        .collect();
    names.sort();
    Ok(names)
}

pub fn exists(library: &Path, name: &str) -> bool {
    block_dir(library, name).is_dir()
}

/// `DESIGN_BLOCK_IO::DesignBlockLoad`. The nickname of the returned block is empty; the library adapter sets it.
pub fn load(library: &Path, name: &str) -> Result<DesignBlock, DesignBlockError> {
    let dir = block_dir(library, name);
    if !dir.is_dir() {
        return Err(error(format!("Design block '{}' does not exist.", with_separator(&dir))));
    }
    let mut block = DesignBlock { lib_id: LibId { lib_nickname: String::new(), item_name: name.to_string() }, ..DesignBlock::default() };
    let schematic = block_file(library, name, "kicad_sch");
    let board = block_file(library, name, "kicad_pcb");
    let metadata = block_file(library, name, "json");
    block.schematic_file = schematic.is_file().then_some(schematic);
    block.board_file = board.is_file().then_some(board);
    if metadata.is_file() {
        let unreadable = || error(format!("Design block metadata file '{}' could not be read.", metadata.display()));
        let text = std::fs::read_to_string(&metadata).map_err(|_| unreadable())?;
        let parsed: Metadata = serde_json::from_str(&text).map_err(|_| unreadable())?;
        block.lib_description = parsed.description.unwrap_or_default();
        block.keywords = parsed.keywords.unwrap_or_default();
        if let Some(Fields(fields)) = parsed.fields {
            for (key, value) in fields {
                block.set_field(&key, &value);
            }
        }
    }
    Ok(block)
}

fn with_separator(dir: &Path) -> String {
    format!("{}{}", dir.display(), std::path::MAIN_SEPARATOR)
}

/// `DESIGN_BLOCK_IO::DesignBlockSave`: the folder, the schematic and the board under the block's name, and the metadata.
/// A file that the block names and that `schematic` or `board` does not replace is copied unless it is already the
/// destination, as KiCad copies its source files.
pub fn save(library: &Path, block: &DesignBlock, schematic: Option<String>, board: Option<String>) -> Result<Vec<FileOp>, DesignBlockError> {
    if !block.lib_id.is_valid() {
        return Err(error("Design block does not have a valid library ID.".to_string()));
    }
    if block.schematic_file.is_none() && schematic.is_none() && block.board_file.is_none() && board.is_none() {
        return Err(error("Design block does not have a schematic or board file.".to_string()));
    }
    let name = block.name();
    let mut ops = vec![FileOp::CreateDir(block_dir(library, name))];
    let sources = [(schematic, &block.schematic_file, "kicad_sch", "Schematic"), (board, &block.board_file, "kicad_pcb", "Board")];
    for (text, source, extension, kind) in sources {
        let destination = block_file(library, name, extension);
        let text = match (text, source) {
            (Some(text), _) => Some(text),
            (None, Some(source)) if !source.is_file() => {
                return Err(error(format!("{kind} source file '{}' does not exist.", source.display())));
            }
            (None, Some(source)) if *source == destination => None,
            (None, Some(source)) => Some(std::fs::read_to_string(source).map_err(|_| {
                error(format!("{kind} file '{}' could not be saved as design block at '{}'.", source.display(), destination.display()))
            })?),
            (None, None) => None,
        };
        if let Some(text) = text {
            ops.push(FileOp::Write { path: destination, text });
        }
    }
    ops.push(FileOp::Write { path: block_file(library, name, "json"), text: metadata_json(block) });
    Ok(ops)
}

/// `DESIGN_BLOCK_IO::DesignBlockDelete`.
pub fn delete(library: &Path, name: &str) -> Result<FileOp, DesignBlockError> {
    let dir = block_dir(library, name);
    if !dir.is_dir() {
        return Err(error(format!("Design block '{name}.{BLOCK_EXTENSION}' does not exist.")));
    }
    Ok(FileOp::RemoveDir(dir))
}

/// `DESIGN_BLOCK_IO::IsLibraryWritable`.
pub fn is_library_writable(library: &Path) -> bool {
    std::fs::metadata(library).is_ok_and(|meta| meta.is_dir() && !meta.permissions().readonly())
}

/// What `nlohmann::ordered_json::dump( 0 )` writes for the metadata object of `DesignBlockSave`.
pub fn metadata_json(block: &DesignBlock) -> String {
    let mut out = String::from("{\n\"description\": ");
    dump_string(&block.lib_description, &mut out);
    out.push_str(",\n\"keywords\": ");
    dump_string(&block.keywords, &mut out);
    out.push_str(",\n\"fields\": ");
    if block.fields.is_empty() {
        out.push_str("{}");
    } else {
        out.push_str("{\n");
        for (index, (key, value)) in block.fields.iter().enumerate() {
            dump_string(key, &mut out);
            out.push_str(": ");
            dump_string(value, &mut out);
            out.push_str(if index + 1 < block.fields.len() { ",\n" } else { "\n" });
        }
        out.push('}');
    }
    out.push_str("\n}");
    out
}

/// Writes staged library changes in order. Each write goes to a file beside its target first, as
/// `KIPLATFORM::IO::AtomicWriteFile` does.
pub fn apply(ops: &[FileOp]) -> Result<(), DesignBlockError> {
    for op in ops {
        match op {
            FileOp::CreateLibrary(dir) => {
                if dir.is_dir() {
                    return Err(error(format!("Cannot overwrite library path '{}'.", dir.display())));
                }
                std::fs::create_dir_all(dir).map_err(|_| {
                    error(format!(
                        "Library path '{}' could not be created.\n\nMake sure you have write permissions and try again.",
                        dir.display()
                    ))
                })?;
            }
            FileOp::CreateDir(dir) => {
                if !dir.is_dir() {
                    std::fs::create_dir(dir)
                        .map_err(|_| error(format!("Design block folder '{}' could not be created.", with_separator(dir))))?;
                }
            }
            FileOp::Write { path, text } => {
                let mut temporary = path.as_os_str().to_owned();
                temporary.push(".kelvin-save");
                let temporary = PathBuf::from(temporary);
                std::fs::write(&temporary, text)
                    .and_then(|()| std::fs::rename(&temporary, path))
                    .map_err(|write| error(format!("{}: {write}", path.display())))?;
            }
            FileOp::RemoveDir(dir) => {
                std::fs::remove_dir_all(dir).map_err(|_| error(format!("Design block folder '{}' could not be deleted.", dir.display())))?;
            }
        }
    }
    Ok(())
}

/// `LIB_ID::FindIllegalLibraryNameChar`, with the `/` that `DIALOG_DESIGN_BLOCK_PROPERTIES` also refuses.
pub fn check_name(name: &str) -> Result<(), DesignBlockError> {
    let illegal = name.chars().find(|&c| c < ' ' || c == '\\' || c == ':').or_else(|| name.contains('/').then_some('/'));
    match illegal {
        Some(c) => Err(error(format!("Illegal character '{c}' in name '{name}'."))),
        None => Ok(()),
    }
}

/// `DIALOG_DESIGN_BLOCK_PROPERTIES::TransferDataFromGrid`: names lose trailing white space and new lines, double
/// spaces become single, and a name may appear once.
pub fn fields_from_grid(rows: &[(String, String)]) -> Result<Vec<(String, String)>, DesignBlockError> {
    let mut fields: Vec<(String, String)> = Vec::new();
    for (name, value) in rows {
        let name = name.trim_end_matches([' ', '\t', '\n', '\r']).replace('\n', "").replace("  ", " ");
        if fields.iter().any(|(key, _)| *key == name) {
            return Err(error("Duplicate fields are not allowed.".to_string()));
        }
        fields.push((name, value.clone()));
    }
    Ok(fields)
}

#[derive(Deserialize)]
struct Metadata {
    description: Option<String>,
    keywords: Option<String>,
    fields: Option<Fields>,
}

/// The `fields` object in file order.
struct Fields(Vec<(String, String)>);

impl<'de> Deserialize<'de> for Fields {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Fields, D::Error> {
        struct FieldsVisitor;
        impl<'de> Visitor<'de> for FieldsVisitor {
            type Value = Fields;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("an object of strings")
            }
            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Fields, A::Error> {
                let mut fields = Vec::new();
                while let Some(entry) = map.next_entry::<String, String>()? {
                    fields.push(entry);
                }
                Ok(Fields(fields))
            }
        }
        deserializer.deserialize_map(FieldsVisitor)
    }
}
