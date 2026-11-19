// Port of KiCad 10.0.8 eeschema/symbol_editor/symbol_editor.cpp (SYMBOL_EDIT_FRAME::saveLibrary with a new file,
// ExportSymbol), eeschema/symbol_editor/symbol_editor_import_export.cpp (ImportSymbol) with
// eeschema/symbol_import_manager.cpp (SetSymbolSelected, GetSymbolsToImport), SYMBOL_EDIT_FRAME::backupFile and
// SYMBOL_EDIT_FRAME::addLibTableEntry (eeschema/symbol_editor/symbol_edit_frame.cpp), and
// SYMBOL_LIBRARY_MANAGER::SaveLibrary (eeschema/symbol_library_manager.cpp).

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use crate::design_block::FileOp;
use crate::font::strings::{EscapeContext, escape_string};
use crate::library::LibraryKind;
use crate::project::library_table::{LibraryTable, LibraryTableRow, LibraryTableType};
use crate::sch::common::LibId;
use crate::sch::legacy_lib::LegacyLibCache;
use crate::sch::lib_symbol::{LibSymbol, SymbolLib};
use crate::sch::symbol_editor::renew_ids;
use crate::sch::{GENERATOR_VERSION, SEXPR_SYMBOL_LIB_FILE_VERSION, parse_symbol_lib, write_symbol_lib};

use super::super::args::{ArgDef, ArgKind, Args};
use super::super::commands::CommandDef;
use super::super::commit::Commit;
use super::super::CommandError;
use super::{LIBRARY, SYMBOL, normalize_path, symbol_in};

pub(in crate::core) const SYMBOL_LIBRARY_SAVE_AS: CommandDef = CommandDef {
    name: "symbol_library.save_as",
    title: "Save library as",
    description: "Writes a symbol library, with its changes that are not saved yet, to another .kicad_sym file at once, \
                  as KiCad's Save Library As does. An existing file is copied to <name>.bak first and keeps its other \
                  symbols. With table \"project\", the file gets a row in the project's symbol library table, named \
                  by the file name (with a number added when the name is taken). The library itself stays modified and \
                  keeps its file. Undo leaves the written files.",
    args: &[
        LIBRARY,
        ArgDef::new("path", ArgKind::Text, "The .kicad_sym file, absolute or relative to the project directory.").required(),
        ArgDef::new("table", ArgKind::Text, "Whether a library table gets the new file.").default("\"none\"").values(&["none", "project"]),
    ],
    kicad_actions: &["eeschema.SymbolLibraryControl.saveLibraryAs"],
    run: symbol_library_save_as,
};

pub(in crate::core) const LIB_SYMBOL_EXPORT: CommandDef = CommandDef {
    name: "lib_symbol.export",
    title: "Export symbol",
    description: "Writes a symbol, with its inheritance flattened, into a .kicad_sym file, as KiCad's Export Symbol \
                  does: a new file holds only that symbol; an existing file keeps its other symbols and a symbol of the \
                  same name is replaced. A file that a library of the project's tables reads gets the symbol in that \
                  library instead, unsaved like any edit. The file is written at once and undo leaves it.",
    args: &[
        LIBRARY,
        SYMBOL,
        ArgDef::new("path", ArgKind::Text, "The .kicad_sym file, absolute or relative to the project directory.").required(),
    ],
    kicad_actions: &["eeschema.SymbolLibraryControl.exportSymbol"],
    run: lib_symbol_export,
};

pub(in crate::core) const LIB_SYMBOL_IMPORT: CommandDef = CommandDef {
    name: "lib_symbol.import",
    title: "Import symbols",
    description: "Copies symbols of a .kicad_sym or legacy .lib file into a library, as KiCad's Import Symbol does: \
                  the parents of each chosen derived symbol come along, and every symbol is imported in name order. A \
                  symbol whose name the library holds already is overwritten, or skipped with conflicts \"skip\".",
    args: &[
        LIBRARY,
        ArgDef::new("path", ArgKind::Text, "The file to import from, absolute or relative to the project directory.").required(),
        ArgDef::new("symbols", ArgKind::Texts, "The symbols to import; without it, every symbol of the file."),
        ArgDef::new("conflicts", ArgKind::Text, "What a symbol whose name is in use does.")
            .default("\"overwrite\"")
            .values(&["overwrite", "skip"]),
    ],
    kicad_actions: &["eeschema.SymbolLibraryControl.importSymbol"],
    run: lib_symbol_import,
};

fn given_path(commit: &Commit, args: &Args) -> PathBuf {
    let given = Path::new(args.text("path"));
    if given.is_absolute() { given.to_path_buf() } else { commit.design().dir.join(given) }
}

fn kicad_sym(path: &Path) -> Result<(), CommandError> {
    if path.extension().and_then(|extension| extension.to_str()) != Some("kicad_sym") {
        return Err(CommandError::argument("path", "a symbol library file ends in .kicad_sym".to_string()));
    }
    Ok(())
}

fn read_file(path: &Path) -> Result<String, CommandError> {
    std::fs::read_to_string(path).map_err(|error| CommandError::Refused(format!("{}: {error}", path.display())))
}

fn empty_library() -> SymbolLib {
    SymbolLib { version: SEXPR_SYMBOL_LIB_FILE_VERSION, generator_version: GENERATOR_VERSION.to_string(), symbols: Vec::new() }
}

/// The library in `path` with `symbols` saved into it, as the plugin's `SaveSymbol` does into its cache of the file.
fn merged_file(path: &Path, symbols: Vec<LibSymbol>) -> Result<String, CommandError> {
    let mut lib = if path.is_file() {
        parse_symbol_lib(&read_file(path)?).map_err(|error| CommandError::Refused(format!("{}: {error}", path.display())))?
    } else {
        empty_library()
    };
    for symbol in symbols {
        match lib.symbols.iter_mut().find(|existing| existing.name == symbol.name) {
            Some(existing) => *existing = symbol,
            None => lib.symbols.push(symbol),
        }
    }
    Ok(write_symbol_lib(&lib))
}

/// `backupFile( fn, "bak" )`: a copy of an existing file with the extension `bak`.
fn backup(path: &Path) -> Result<Option<FileOp>, CommandError> {
    if !path.is_file() {
        return Ok(None);
    }
    Ok(Some(FileOp::Write { path: path.with_extension("bak"), text: read_file(path)? }))
}

/// `SYMBOL_EDIT_FRAME::addLibTableEntry` for the project table: the nickname is the file name, or the first free
/// name with a number after it.
fn project_table_entry(commit: &Commit, file: &Path) -> Result<FileOp, CommandError> {
    let Some(project) = commit.project() else {
        return Err(CommandError::argument("table", "the project table needs an open project".to_string()));
    };
    let design = commit.design();
    let stem = file.file_stem().and_then(|stem| stem.to_str()).unwrap_or_default().to_string();
    let taken = |name: &str| design.library_manager.row(LibraryKind::Symbol, name).is_ok() || design.library(name).is_some();
    let mut nickname = stem.clone();
    let mut suffix = 1;
    while taken(&nickname) {
        nickname = format!("{stem}{suffix}");
        suffix += 1;
    }
    let table_path = project.path.with_file_name("sym-lib-table");
    let mut table = if table_path.is_file() {
        LibraryTable::read(&table_path, LibraryTableType::Symbol).map_err(|error| CommandError::Refused(error.to_string()))?
    } else {
        LibraryTable { table_type: LibraryTableType::Symbol, version: None, rows: Vec::new() }
    };
    let project_dir = table_path.parent().unwrap_or(Path::new("")).to_path_buf();
    table.rows.push(LibraryTableRow {
        nickname,
        library_type: "KiCad".to_string(),
        uri: normalize_path(file, &project_dir),
        options: String::new(),
        description: String::new(),
        disabled: false,
        hidden: false,
    });
    Ok(FileOp::Write { path: table_path, text: table.write() })
}

fn symbol_library_save_as(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let doc = commit.open_library(args.text("library"))?;
    let file = given_path(commit, args);
    kicad_sym(&file)?;
    let symbols = commit.design().lib(doc).symbols.clone();
    let mut ops: Vec<FileOp> = backup(&file)?.into_iter().collect();
    ops.push(FileOp::Write { path: file.clone(), text: merged_file(&file, symbols)? });
    if args.text("table") == "project" {
        ops.push(project_table_entry(commit, &file)?);
    }
    commit.stage_files(ops);
    Ok(())
}

fn lib_symbol_export(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let file = given_path(commit, args);
    let design = commit.design();
    let source = design.library_view(args.text("library"))?;
    let flattened = source.flatten(symbol_in(&source, args.text("symbol"))?);
    let table_library = design
        .library_manager
        .rows(LibraryKind::Symbol)
        .into_iter()
        .filter(|row| row.path == file)
        .map(|row| row.nickname.clone())
        .last();
    if let Some(nickname) = table_library {
        let doc = commit.open_library(&nickname)?;
        let mut symbol = flattened;
        symbol.lib_id = LibId { lib_nickname: nickname, item_name: symbol.name.clone() };
        renew_ids(&mut symbol);
        commit.set_library_symbol(doc, &symbol.name.clone(), Some(symbol));
        return Ok(());
    }
    kicad_sym(&file)?;
    let text = merged_file(&file, vec![flattened])?;
    commit.stage_files(vec![FileOp::Write { path: file, text }]);
    Ok(())
}

/// The symbols of a library file that `GuessPluginTypeFromLibPath` finds a reader for.
fn import_source(path: &Path) -> Result<SymbolLib, CommandError> {
    let unreadable = || CommandError::Refused(format!("Unable to find a reader for '{}'.", path.display()));
    match path.extension().and_then(|extension| extension.to_str()) {
        Some("kicad_sym") => parse_symbol_lib(&read_file(path)?).map_err(|error| CommandError::Refused(format!("{}: {error}", path.display()))),
        Some("lib") => LegacyLibCache::load(path).map(|cache| cache.symbol_lib()).map_err(|error| CommandError::Refused(error.to_string())),
        _ => Err(unreadable()),
    }
}

fn lib_symbol_import(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let doc = commit.open_library(args.text("library"))?;
    let source = import_source(&given_path(commit, args))?;
    let in_file: BTreeMap<&str, &LibSymbol> = source.symbols.iter().map(|symbol| (symbol.name.as_str(), symbol)).collect();
    let chosen: Vec<String> = match args.opt_texts("symbols") {
        Some(names) => names.to_vec(),
        None => in_file.keys().map(|name| name.to_string()).collect(),
    };
    let mut to_import: BTreeSet<String> = BTreeSet::new();
    for name in chosen {
        if !in_file.contains_key(name.as_str()) {
            return Err(CommandError::argument("symbols", format!("the file has no symbol {name:?}")));
        }
        let mut current = name.clone();
        to_import.insert(name);
        while let Some(parent) = in_file.get(current.as_str()).filter(|symbol| symbol.is_derived).map(|symbol| symbol.parent_name.clone()) {
            if !in_file.contains_key(parent.as_str()) || !to_import.insert(parent.clone()) {
                break;
            }
            current = parent;
        }
    }
    let skip_conflicts = args.text("conflicts") == "skip";
    for name in to_import {
        if skip_conflicts && commit.design().lib(doc).symbol(&name).is_some() {
            continue;
        }
        let mut symbol = in_file[name.as_str()].clone();
        symbol.name = escape_string(&symbol.name, EscapeContext::LibId);
        symbol.lib_id = LibId { lib_nickname: args.text("library").to_string(), item_name: symbol.name.clone() };
        renew_ids(&mut symbol);
        commit.set_library_symbol(doc, &symbol.name.clone(), Some(symbol));
    }
    Ok(())
}
