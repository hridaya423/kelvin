use std::path::{Path, PathBuf};

use super::{LIBRARY_NICKNAME, PartError};
use crate::project::library_table::{LibraryTable, LibraryTableRow, LibraryTableType};
use crate::pcb::footprint::{Footprint, LibId};
use crate::pcb::{parse_footprint, write_footprint};
use crate::sch::field::FieldId;
use crate::sch::lib_symbol::{LibSymbol, SymbolLib};
use crate::sch::{GENERATOR_VERSION, SEXPR_SYMBOL_LIB_FILE_VERSION, parse_symbol_lib, write_symbol_lib};
use crate::settings::json_settings::atomic_write;

const TABLE_DESCRIPTION: &str = "Parts imported or created in Kelvin";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PartLibrary {
    pub project_dir: PathBuf,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Written {
    Added,
    Replaced,
    Kept,
}

fn failed(path: &Path, message: impl ToString) -> PartError {
    PartError::Library { path: path.to_path_buf(), message: message.to_string() }
}

fn write(path: &Path, bytes: &[u8]) -> Result<(), PartError> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|error| failed(parent, error))?;
    }
    atomic_write(path, bytes).map_err(|error| failed(path, error))
}

pub fn identity(symbol: &LibSymbol) -> &str {
    ["LCSC", "MPN"].iter().find_map(|name| symbol.field_by_name(name).map(|field| field.text.text.as_str()).filter(|text| !text.is_empty())).unwrap_or("")
}

fn land_pattern(footprint: &Footprint) -> Vec<(String, i32, i32, i32, i32, i32, i32)> {
    let mut pads: Vec<(String, i32, i32, i32, i32, i32, i32)> = footprint
        .pads
        .iter()
        .map(|pad| {
            let size = pad.size(crate::pcb::layer::F_CU);
            let drill = pad.padstack.drill.size;
            (pad.number.clone(), pad.pos.x, pad.pos.y, size.x, size.y, drill.x, drill.y)
        })
        .collect();
    pads.sort();
    pads
}

impl PartLibrary {
    pub fn open(path: &Path) -> Result<PartLibrary, PartError> {
        let dir = if path.is_dir() { path } else { path.parent().filter(|parent| !parent.as_os_str().is_empty()).unwrap_or(Path::new(".")) };
        let has_project = std::fs::read_dir(dir)
            .map_err(|_| PartError::NoProject(dir.to_path_buf()))?
            .filter_map(Result::ok)
            .any(|entry| entry.path().extension().is_some_and(|extension| extension == "kicad_pro"));
        if !has_project {
            return Err(PartError::NoProject(dir.to_path_buf()));
        }
        let dir = std::path::absolute(dir).map_err(|error| failed(dir, error))?;
        Ok(PartLibrary { project_dir: dir })
    }

    pub fn symbol_file(&self) -> PathBuf {
        self.project_dir.join("libs").join(format!("{LIBRARY_NICKNAME}.kicad_sym"))
    }

    pub fn footprint_dir(&self) -> PathBuf {
        self.project_dir.join("libs").join(format!("{LIBRARY_NICKNAME}.pretty"))
    }

    pub fn model_dir(&self) -> PathBuf {
        self.project_dir.join("libs").join(format!("{LIBRARY_NICKNAME}.3dshapes"))
    }

    pub fn model_uri(file: &str) -> String {
        format!("${{KIPRJMOD}}/libs/{LIBRARY_NICKNAME}.3dshapes/{file}")
    }

    pub fn symbols(&self) -> Result<SymbolLib, PartError> {
        let path = self.symbol_file();
        if !path.is_file() {
            return Ok(SymbolLib { version: SEXPR_SYMBOL_LIB_FILE_VERSION, generator_version: GENERATOR_VERSION.to_string(), symbols: Vec::new() });
        }
        let text = std::fs::read_to_string(&path).map_err(|error| failed(&path, error))?;
        parse_symbol_lib(&text).map_err(|error| failed(&path, error))
    }

    pub fn symbol_for(&self, identity_text: &str) -> Result<Option<LibSymbol>, PartError> {
        Ok(self.symbols()?.symbols.into_iter().find(|symbol| !identity_text.is_empty() && identity(symbol) == identity_text))
    }

    pub fn footprint(&self, name: &str) -> Option<Footprint> {
        let text = std::fs::read_to_string(self.footprint_dir().join(format!("{name}.kicad_mod"))).ok()?;
        parse_footprint(&text).ok()
    }

    fn used_by_another(&self, footprint_name: &str, owner: &str) -> bool {
        let wanted = format!("{LIBRARY_NICKNAME}:{footprint_name}");
        self.symbols().is_ok_and(|library| {
            library.symbols.iter().any(|symbol| identity(symbol) != owner && symbol.field(FieldId::Footprint).is_some_and(|field| field.text.text == wanted))
        })
    }

    pub fn free_footprint_name(&self, footprint: &Footprint, suffix: &str, owner: &str, replace: bool) -> (String, Written) {
        let wanted = footprint.fpid.item.clone();
        let candidates = std::iter::once(wanted.clone())
            .chain(std::iter::once(format!("{wanted}_{suffix}")))
            .chain((2..100).map(|index| format!("{wanted}_{suffix}_{index}")));
        for name in candidates {
            if !self.footprint_dir().join(format!("{name}.kicad_mod")).exists() {
                return (name, Written::Added);
            }
            if replace && !self.used_by_another(&name, owner) {
                return (name, Written::Replaced);
            }
            if self.footprint(&name).is_some_and(|existing| land_pattern(&existing) == land_pattern(footprint)) {
                return (name, if replace { Written::Replaced } else { Written::Kept });
            }
        }
        (format!("{wanted}_{suffix}_new"), Written::Added)
    }

    pub fn save_footprint(&self, footprint: &Footprint, name: &str) -> Result<PathBuf, PartError> {
        let path = self.footprint_dir().join(format!("{name}.kicad_mod"));
        let mut named = footprint.clone();
        named.fpid = LibId { library: String::new(), item: name.to_string() };
        write(&path, write_footprint(&named).as_bytes())?;
        Ok(path)
    }

    pub fn free_symbol_name(&self, symbol: &LibSymbol) -> Result<(String, Option<LibSymbol>), PartError> {
        let library = self.symbols()?;
        let mine = identity(symbol);
        if let Some(existing) = library.symbols.iter().find(|existing| !mine.is_empty() && identity(existing) == mine) {
            return Ok((existing.name.clone(), Some(existing.clone())));
        }
        let wanted = symbol.name.clone();
        let candidates = std::iter::once(wanted.clone())
            .chain(std::iter::once(format!("{wanted}_{mine}")))
            .chain((2..1000).map(|index| format!("{wanted}_{index}")));
        for name in candidates {
            match library.symbol(&name) {
                None => return Ok((name, None)),
                Some(existing) if identity(existing) == mine => return Ok((name, Some(existing.clone()))),
                Some(_) => {}
            }
        }
        Err(failed(&self.symbol_file(), format!("no free name for the symbol {wanted}")))
    }

    pub fn save_symbol(&self, symbol: LibSymbol) -> Result<PathBuf, PartError> {
        let path = self.symbol_file();
        let mut library = self.symbols()?;
        match library.symbols.iter_mut().find(|existing| existing.name == symbol.name) {
            Some(existing) => *existing = symbol,
            None => library.symbols.push(symbol),
        }
        write(&path, write_symbol_lib(&library).as_bytes())?;
        Ok(path)
    }

    pub fn save_model(&self, source: &Path, file: &str) -> Result<PathBuf, PartError> {
        let target = self.model_dir().join(file);
        let bytes = std::fs::read(source).map_err(|error| failed(source, error))?;
        if std::fs::read(&target).is_ok_and(|existing| existing == bytes) {
            return Ok(target);
        }
        write(&target, &bytes)?;
        Ok(target)
    }

    pub fn register(&self) -> Result<Vec<PathBuf>, PartError> {
        let rows = [
            ("sym-lib-table", LibraryTableType::Symbol, format!("${{KIPRJMOD}}/libs/{LIBRARY_NICKNAME}.kicad_sym")),
            ("fp-lib-table", LibraryTableType::Footprint, format!("${{KIPRJMOD}}/libs/{LIBRARY_NICKNAME}.pretty")),
        ];
        let mut written = Vec::new();
        for (file, kind, uri) in rows {
            let path = self.project_dir.join(file);
            let mut table = if path.is_file() {
                LibraryTable::read(&path, kind).map_err(|error| failed(&path, error))?
            } else {
                LibraryTable { table_type: kind, version: None, rows: Vec::new() }
            };
            match table.row(LIBRARY_NICKNAME) {
                Some(row) if row.uri == uri => continue,
                Some(row) => {
                    return Err(failed(&path, format!("the library name {LIBRARY_NICKNAME} already points to {}; rename that row", row.uri)));
                }
                None => {}
            }
            table.rows.push(LibraryTableRow {
                nickname: LIBRARY_NICKNAME.to_string(),
                library_type: "KiCad".to_string(),
                uri,
                description: TABLE_DESCRIPTION.to_string(),
                ..LibraryTableRow::default()
            });
            write(&path, table.write().as_bytes())?;
            written.push(path);
        }
        Ok(written)
    }

    pub fn check_tables(&self) -> Result<(), PartError> {
        for (file, kind, tail) in [("sym-lib-table", LibraryTableType::Symbol, "kicad_sym"), ("fp-lib-table", LibraryTableType::Footprint, "pretty")] {
            let path = self.project_dir.join(file);
            if !path.is_file() {
                continue;
            }
            let table = LibraryTable::read(&path, kind).map_err(|error| failed(&path, error))?;
            let uri = format!("${{KIPRJMOD}}/libs/{LIBRARY_NICKNAME}.{tail}");
            if let Some(row) = table.row(LIBRARY_NICKNAME).filter(|row| row.uri != uri) {
                return Err(failed(&path, format!("the library name {LIBRARY_NICKNAME} already points to {}; rename that row", row.uri)));
            }
        }
        Ok(())
    }
}
