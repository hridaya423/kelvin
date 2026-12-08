// Port of KiCad 10.0.8 pcbnew/tools/footprint_editor_control.cpp (NewFootprint, Save As, Revert, PasteFootprint,
// DuplicateFootprint, RenameFootprint, DeleteFootprint, ImportFootprint) with FOOTPRINT_EDIT_FRAME's
// LoadFootprintFromLibrary (pcbnew/footprint_editor_utils.cpp), SaveFootprint, SaveFootprintAs, DuplicateFootprint,
// DeleteFootprintFromLibrary, RevertFootprint and PCB_BASE_FRAME::CreateNewFootprint
// (pcbnew/footprint_libraries_utils.cpp). Writing files is the save's work: each command changes the documents, and
// a save writes each changed footprint file and removes the files of footprints that left their library.

use crate::core::FileArg;
use crate::core::ReadScope;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use crate::kiid::Kiid;
use crate::library::LibraryKind;
use crate::pcb::footprint::{FP_SMD, Footprint, LibId};
use crate::pcb::footprint_editor::create_new_footprint;
use crate::pcb::text::FieldId;

use super::super::args::{ArgDef, ArgKind, Args};
use super::super::commands::CommandDef;
use super::super::commit::Commit;
use super::super::design::{Design, DocId, LibraryTarget};
use super::super::queries::QueryDef;
use super::super::{CommandError, Engine};
use super::{footprint_document, modify_footprint};

pub(in super::super) const NEW: CommandDef = CommandDef {
    name: "footprint.new",
    effects: &[],
    title: "New footprint",
    description: "Creates a footprint in a library and opens it as a document named Nickname:Name, as KiCad's New \
                  Footprint does: a name that the library holds gets _1, _2 and so on; the attributes come from the \
                  library's last footprint (SMD in an empty library); the reference, value and default text items of \
                  the footprint editor's settings stand at the origin. A save writes the file.",
    args: &[
        ArgDef::new("library", ArgKind::Text, "The nickname of a footprint library of the library tables.").required(),
        ArgDef::new("name", ArgKind::Text, "The footprint name; empty gives Untitled.").default("\"\""),
    ],
    kicad_actions: &["pcbnew.ModuleEditor.newFootprint"],
    run: new_footprint,
};

pub(in super::super) const EDIT: CommandDef = CommandDef {
    name: "footprint.edit",
    effects: &[],
    title: "Edit footprint",
    description: "Opens a library footprint for editing as a document named Nickname:Name, as the footprint editor \
                  loads it: an empty reference becomes Ref** and an empty value Val**. Undo closes it again.",
    args: &[ArgDef::new("footprint", ArgKind::Text, "The library footprint, as Nickname:Name.").required()],
    kicad_actions: &["pcbnew.ModuleEditor.editFootprint"],
    run: edit_footprint,
};

pub(in super::super) const CLOSE: CommandDef = CommandDef {
    name: "footprint.close",
    effects: &[],
    title: "Close footprint",
    description: "Closes a library footprint document without saving its changes; the library file stays as it is.",
    args: &[ArgDef::new("document", ArgKind::Text, "The footprint document, as Nickname:Name.").required()],
    kicad_actions: &[],
    run: close_footprint,
};

pub(in super::super) const SAVE_AS: CommandDef = CommandDef {
    name: "footprint.save_as",
    effects: &[],
    title: "Save footprint as",
    description: "Saves a footprint document under another library or name, as KiCad's Save As does: the document now \
                  names the new footprint, its value follows the name when it was the old name, and the old library \
                  file stays as it is. A footprint that the target library holds is refused unless overwrite is set.",
    args: &[
        ArgDef::new("document", ArgKind::Text, "The footprint document, as Nickname:Name.").required(),
        ArgDef::new("library", ArgKind::Text, "The nickname of the target library.").required(),
        ArgDef::new("name", ArgKind::Text, "The new footprint name.").required(),
        ArgDef::new("overwrite", ArgKind::Bool, "Replace a footprint of that name in the target library.").default("false"),
    ],
    kicad_actions: &["common.Control.saveAs"],
    run: save_as,
};

pub(in super::super) const RENAME: CommandDef = CommandDef {
    name: "footprint.rename",
    effects: &[],
    title: "Rename footprint",
    description: "Renames a library footprint, as KiCad's Rename Footprint does: the value follows the name when it was \
                  the old name. The footprint is opened when it is not open. A save writes the new file and removes \
                  the old one. A name that the library holds is refused unless overwrite is set.",
    args: &[
        ArgDef::new("footprint", ArgKind::Text, "The library footprint, as Nickname:Name.").required(),
        ArgDef::new("name", ArgKind::Text, "The new name.").required(),
        ArgDef::new("overwrite", ArgKind::Bool, "Replace a footprint of that name in the library.").default("false"),
    ],
    kicad_actions: &["pcbnew.ModuleEditor.renameFootprint"],
    run: rename,
};

pub(in super::super) const DUPLICATE: CommandDef = CommandDef {
    name: "footprint.duplicate",
    effects: &[],
    title: "Duplicate footprint",
    description: "Copies a library footprint into the same library under the first free name of Name_1, Name_2 and so \
                  on, as KiCad's Duplicate Footprint does, and opens the copy. The copy keeps the uuids of its \
                  original, as KiCad's copy does, so a child uuid of both documents is ambiguous until one of them \
                  closes. The value follows the name when it was the old name. An open document stays open and is \
                  copied with its unsaved changes.",
    args: &[ArgDef::new("footprint", ArgKind::Text, "The library footprint, as Nickname:Name.").required()],
    kicad_actions: &["pcbnew.ModuleEditor.duplicateFootprint"],
    run: duplicate,
};

pub(in super::super) const DELETE: CommandDef = CommandDef {
    name: "footprint.delete",
    effects: &[],
    title: "Delete footprint",
    description: "Deletes a footprint from its library, as KiCad's Delete Footprint does, and closes its document. A \
                  save removes the file; undo before the save brings the footprint back.",
    args: &[ArgDef::new("footprint", ArgKind::Text, "The library footprint, as Nickname:Name.").required()],
    kicad_actions: &["pcbnew.ModuleEditor.deleteFootprint", "pcbnew.ModuleEditor.cutFootprint"],
    run: delete,
};

pub(in super::super) const COPY: QueryDef = QueryDef {
    name: "footprint.copy",
    effects: &[],
    scope: ReadScope::Board,
    title: "Copy footprint",
    description: "Returns a library footprint as KiCad footprint file text, as KiCad's Copy Footprint and Cut Footprint                   take it for the footprint clipboard: the open document's footprint with its unsaved edits, else the                   library file's. footprint.paste takes the text back.",
    args: &[ArgDef::new("footprint", ArgKind::Text, "The library footprint, as Nickname:Name.").required()],
    run: copy,
};

fn copy(engine: &Engine, args: &Args) -> Result<Value, CommandError> {
    let design = engine.design();
    let id = LibId::parse(args.text("footprint"));
    let footprint = match open_document(design, &id.library, &id.item) {
        Some(doc) => design.footprint(doc).clone(),
        None => super::super::pcb_create::load_footprint(design, &id)?,
    };
    Ok(json!({ "footprint": id.format(), "text": crate::pcb::write_footprint(&footprint) }))
}

pub(in super::super) const PASTE: CommandDef = CommandDef {
    name: "footprint.paste",
    effects: &[],
    title: "Paste footprint",
    description: "Adds a footprint written as a KiCad footprint file to a library and opens it, as KiCad's Paste \
                  Footprint does with a copied footprint: _copy is appended to the name until the library does not \
                  hold it.",
    args: &[
        ArgDef::new("library", ArgKind::Text, "The nickname of the target library.").required(),
        ArgDef::new("text", ArgKind::Text, "The footprint, as (footprint \"Name\" ...).").required(),
    ],
    kicad_actions: &["pcbnew.ModuleEditor.pasteFootprint", "pcbnew.ModuleEditor.copyFootprint"],
    run: paste,
};

pub(in super::super) const IMPORT: CommandDef = CommandDef {
    name: "footprint.import",
    effects: &[],
    title: "Import footprint",
    description: "Imports a KiCad footprint file (.kicad_mod) into a library, as KiCad's Import Footprint followed by a \
                  save does: the name is the file name, at the origin. Other footprint formats are not ported. A \
                  name that the library holds is refused unless overwrite is set.",
    args: &[
        ArgDef::new("library", ArgKind::Text, "The nickname of the target library.").required(),
        ArgDef::new("file", ArgKind::Text, "The path of the .kicad_mod file.").file(FileArg::Path).required(),
        ArgDef::new("overwrite", ArgKind::Bool, "Replace a footprint of that name in the library.").default("false"),
    ],
    kicad_actions: &["pcbnew.ModuleEditor.importFootprint"],
    run: import,
};

pub(in super::super) const REVERT: CommandDef = CommandDef {
    name: "footprint.revert",
    effects: &[],
    title: "Revert footprint",
    description: "Gives a footprint document back the footprint as it was loaded or last saved, as KiCad's Revert does. \
                  Unlike KiCad, undo keeps its history.",
    args: &[ArgDef::new("document", ArgKind::Text, "The footprint document, as Nickname:Name.").required()],
    kicad_actions: &["common.Control.revert"],
    run: revert,
};

pub(super) fn library_dir(design: &Design, nickname: &str) -> Result<PathBuf, CommandError> {
    let Some(row) = design.library_manager.rows(LibraryKind::Footprint).iter().find(|row| !row.disabled && row.nickname == nickname) else {
        return Err(CommandError::Refused(format!("no footprint library table names the library {nickname:?}")));
    };
    if row.library_type != "KiCad" {
        return Err(CommandError::Refused(format!("library {nickname:?} is of type {}; only KiCad .pretty libraries are ported", row.library_type)));
    }
    Ok(row.path.clone())
}

fn file_in(dir: &Path, name: &str) -> PathBuf {
    dir.join(format!("{name}.kicad_mod"))
}

fn open_document(design: &Design, nickname: &str, name: &str) -> Option<DocId> {
    design.documents().into_iter().find(|&doc| {
        let DocId::Footprint(index) = doc else { return false };
        let target = &design.library_footprints[index].target;
        target.in_library && target.nickname == nickname && target.name == name
    })
}

fn footprint_exists(design: &Design, nickname: &str, dir: &Path, name: &str) -> bool {
    if open_document(design, nickname, name).is_some() {
        return true;
    }
    let file = file_in(dir, name);
    let leaves = design.library_footprints.iter().any(|entry| {
        entry.on_disk.as_ref().is_some_and(|(on_disk, _)| *on_disk == file)
            && (!entry.target.in_library || (entry.footprint.is_some() && entry.file() != file))
    });
    file.is_file() && !leaves
}

pub(super) fn check_name(name: &str) -> Result<(), CommandError> {
    if name.is_empty() {
        return Err(CommandError::argument("name", "Footprint must have a name.".to_string()));
    }
    if name.contains(['/', '\\', ':']) {
        return Err(CommandError::argument("name", format!("{name:?} is not a valid footprint name")));
    }
    Ok(())
}

fn read_footprint(file: &Path, nickname: &str, name: &str) -> Result<Footprint, CommandError> {
    let source = std::fs::read(file).map_err(|error| CommandError::Refused(format!("footprint {}: {error}", file.display())))?;
    let mut footprint = crate::pcb::parse_footprint(&crate::richio::utf8_text(&source))
        .map_err(|error| CommandError::Refused(format!("footprint {}: {error}", file.display())))?;
    footprint.fpid = LibId { library: nickname.to_string(), item: name.to_string() };
    Ok(footprint)
}

pub(super) fn set_field_text(footprint: &mut Footprint, id: FieldId, text: &str) {
    if let Some(field) = footprint.fields.iter_mut().find(|field| field.id == id) {
        field.text.base.text = text.to_string();
    }
}

fn lib_id(design: &Design, text: &str) -> Result<(String, PathBuf, String), CommandError> {
    let id = LibId::parse(text);
    if id.library.is_empty() || id.item.is_empty() {
        return Err(CommandError::argument("footprint", format!("{text:?} is not Nickname:Name")));
    }
    Ok((id.library.clone(), library_dir(design, &id.library)?, id.item))
}

fn open_or_load(commit: &mut Commit, nickname: &str, dir: &Path, name: &str) -> Result<DocId, CommandError> {
    if let Some(doc) = open_document(commit.design(), nickname, name) {
        return Ok(doc);
    }
    let file = file_in(dir, name);
    if !footprint_exists(commit.design(), nickname, dir, name) {
        return Err(CommandError::argument("footprint", format!("library {nickname:?} holds no footprint {name:?}")));
    }
    let mut footprint = read_footprint(&file, nickname, name)?;
    let saved = footprint.clone();
    if footprint.reference().is_empty() {
        set_field_text(&mut footprint, FieldId::Reference, "Ref**");
    }
    if footprint.value().is_empty() {
        set_field_text(&mut footprint, FieldId::Value, "Val**");
    }
    let target = LibraryTarget { nickname: nickname.to_string(), name: name.to_string(), dir: dir.to_path_buf(), in_library: true };
    commit.open_library_footprint(target, footprint, Some((file, saved)), None)
}

pub(super) fn open_new(commit: &mut Commit, nickname: &str, dir: &Path, name: &str, mut footprint: Footprint) -> Result<DocId, CommandError> {
    footprint.fpid = LibId { library: nickname.to_string(), item: name.to_string() };
    let target = LibraryTarget { nickname: nickname.to_string(), name: name.to_string(), dir: dir.to_path_buf(), in_library: true };
    commit.open_library_footprint(target, footprint, None, None)
}

fn new_footprint(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let nickname = args.text("library");
    let dir = library_dir(commit.design(), nickname)?;
    let base = match args.text("name") {
        "" => "Untitled".to_string(),
        name => name.to_string(),
    };
    check_name(&base)?;
    let mut name = base.clone();
    let mut index = 1;
    while footprint_exists(commit.design(), nickname, &dir, &name) {
        name = format!("{base}_{index}");
        index += 1;
    }
    let mut attributes = FP_SMD;
    if let Some(last) = library_names(commit.design(), nickname, &dir).last()
        && let Ok(footprint) = read_footprint(&file_in(&dir, last), nickname, last)
    {
        attributes = footprint.attributes;
    }
    let footprint = create_new_footprint(&name, attributes, &commit.design().footprint_editor.settings);
    open_new(commit, nickname, &dir, &name, footprint)?;
    Ok(())
}

fn library_names(_design: &Design, _nickname: &str, dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .map(|entries| {
            entries
                .filter_map(|entry| entry.ok())
                .map(|entry| entry.path())
                .filter(|path| path.extension().is_some_and(|ext| ext == "kicad_mod"))
                .filter_map(|path| path.file_stem().map(|stem| stem.to_string_lossy().into_owned()))
                .collect()
        })
        .unwrap_or_default();
    names.sort();
    names
}

fn edit_footprint(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let (nickname, dir, name) = lib_id(commit.design(), args.text("footprint"))?;
    if let Some(doc) = open_document(commit.design(), &nickname, &name) {
        return Err(CommandError::Refused(format!("{} is open already", commit.design().name(doc))));
    }
    open_or_load(commit, &nickname, &dir, &name)?;
    Ok(())
}

fn close_footprint(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let doc = footprint_document(commit.design(), args.text("document"))?;
    let id = commit.design().footprint(doc).uuid;
    commit.remove(doc, id)
}

fn retarget(footprint: &mut Footprint, nickname: &str, old_name: &str, new_name: &str) {
    footprint.fpid = LibId { library: nickname.to_string(), item: new_name.to_string() };
    if footprint.value() == old_name {
        set_field_text(footprint, FieldId::Value, new_name);
    }
}

pub(super) fn make_room(commit: &mut Commit, nickname: &str, dir: &Path, name: &str, overwrite: bool, except: Option<DocId>) -> Result<(), CommandError> {
    if !footprint_exists(commit.design(), nickname, dir, name) {
        return Ok(());
    }
    if !overwrite {
        return Err(CommandError::Refused(format!("Footprint '{name}' already exists in library '{nickname}'.")));
    }
    let doc = open_or_load(commit, nickname, dir, name)?;
    if Some(doc) != except {
        leave_library(commit, doc)?;
    }
    Ok(())
}

fn leave_library(commit: &mut Commit, doc: DocId) -> Result<(), CommandError> {
    let id = commit.design().footprint(doc).uuid;
    commit.remove(doc, id)?;
    let mut target = commit.design().library_footprint(doc).target.clone();
    target.in_library = false;
    commit.set_library_target(doc, target);
    Ok(())
}

fn save_as(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let doc = footprint_document(commit.design(), args.text("document"))?;
    let (nickname, name) = (args.text("library"), args.text("name"));
    check_name(name)?;
    let dir = library_dir(commit.design(), nickname)?;
    let old = commit.design().library_footprint(doc).target.clone();
    if old.nickname == nickname && old.name == name {
        return Ok(());
    }
    let mut footprint = commit.design().footprint(doc).clone();
    let id = footprint.uuid;
    commit.remove(doc, id)?;
    make_room(commit, nickname, &dir, name, args.bool("overwrite"), None)?;
    retarget(&mut footprint, nickname, &old.name, name);
    open_new(commit, nickname, &dir, name, footprint)?;
    Ok(())
}

fn rename(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let (nickname, dir, old_name) = lib_id(commit.design(), args.text("footprint"))?;
    let name = args.text("name");
    check_name(name)?;
    if name == old_name {
        return Ok(());
    }
    let doc = open_or_load(commit, &nickname, &dir, &old_name)?;
    make_room(commit, &nickname, &dir, name, args.bool("overwrite"), Some(doc))?;
    modify_footprint(commit, doc, |footprint| {
        retarget(footprint, &nickname, &old_name, name);
        Ok(())
    })?;
    let mut target = commit.design().library_footprint(doc).target.clone();
    target.name = name.to_string();
    commit.set_library_target(doc, target);
    Ok(())
}

fn duplicate(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let (nickname, dir, name) = lib_id(commit.design(), args.text("footprint"))?;
    let source = open_document(commit.design(), &nickname, &name);
    let mut footprint = match source {
        Some(doc) => commit.design().footprint(doc).clone(),
        None => {
            if !footprint_exists(commit.design(), &nickname, &dir, &name) {
                return Err(CommandError::argument("footprint", format!("library {nickname:?} holds no footprint {name:?}")));
            }
            read_footprint(&file_in(&dir, &name), &nickname, &name)?
        }
    };
    let mut new_name = name.clone();
    let mut index = 1;
    while footprint_exists(commit.design(), &nickname, &dir, &new_name) {
        new_name = format!("{name}_{index}");
        index += 1;
    }
    retarget(&mut footprint, &nickname, &name, &new_name);
    footprint.uuid = Kiid::random();
    open_new(commit, &nickname, &dir, &new_name, footprint)?;
    Ok(())
}

fn delete(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let (nickname, dir, name) = lib_id(commit.design(), args.text("footprint"))?;
    let doc = open_or_load(commit, &nickname, &dir, &name)?;
    leave_library(commit, doc)
}

fn paste(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let nickname = args.text("library");
    let dir = library_dir(commit.design(), nickname)?;
    let footprint = super::parse_footprint_text(args.text("text"))?;
    let mut name = footprint.fpid.item.clone();
    check_name(&name)?;
    while footprint_exists(commit.design(), nickname, &dir, &name) {
        name.push_str("_copy");
    }
    open_new(commit, nickname, &dir, &name, footprint)?;
    Ok(())
}

fn import(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let nickname = args.text("library");
    let dir = library_dir(commit.design(), nickname)?;
    let file = PathBuf::from(args.text("file"));
    if !file.is_file() {
        return Err(CommandError::argument("file", format!("File '{}' not found.", file.display())));
    }
    if file.extension().is_none_or(|ext| ext != "kicad_mod") {
        return Err(CommandError::argument("file", "only KiCad footprint files (.kicad_mod) are ported".to_string()));
    }
    let name = file.file_stem().map(|stem| stem.to_string_lossy().into_owned()).unwrap_or_default();
    check_name(&name)?;
    let mut footprint = read_footprint(&file, nickname, &name)?;
    footprint.set_position(crate::geom::V2::default());
    make_room(commit, nickname, &dir, &name, args.bool("overwrite"), None)?;
    open_new(commit, nickname, &dir, &name, footprint)?;
    Ok(())
}

fn revert(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let doc = footprint_document(commit.design(), args.text("document"))?;
    let Some((_, saved)) = commit.design().library_footprint(doc).on_disk.clone() else {
        return Err(CommandError::Refused("the footprint was never saved; there is nothing to revert to".to_string()));
    };
    modify_footprint(commit, doc, |footprint| {
        *footprint = saved;
        Ok(())
    })
}
