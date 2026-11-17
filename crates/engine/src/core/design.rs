use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use crate::geom::V2;
use crate::kiid::Kiid;
use crate::sch::screen::{SchItem, Screen};
use crate::sch::sheet::Sheet;
use crate::sch::{LibSymbol, Schematic};

use super::{CommandError, sch_item};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DocId {
    Screen(usize),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Item {
    Sch(SchItem),
}

impl Item {
    pub fn uuid(&self) -> Kiid {
        match self {
            Item::Sch(item) => item.uuid(),
        }
    }

    pub fn kind(&self) -> &'static str {
        match self {
            Item::Sch(item) => sch_item::kind(item),
        }
    }

    pub fn move_by(&mut self, delta: V2) {
        match self {
            Item::Sch(item) => sch_item::move_item(item, delta),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct SheetLink {
    parent: usize,
    uuid: Kiid,
    file_name: String,
}

/// The documents of one project. `sheet_links` gives the screen of each sheet that was ever in the design, so that undo
/// and redo find it again.
#[derive(Debug)]
pub struct Design {
    pub dir: PathBuf,
    pub schematic: Option<Schematic>,
    sheet_links: BTreeMap<SheetLink, usize>,
}

impl Design {
    pub fn new(dir: PathBuf, schematic: Option<Schematic>) -> Design {
        let mut sheet_links = BTreeMap::new();
        if let Some(schematic) = &schematic {
            for (parent, loaded) in schematic.screens.iter().enumerate() {
                for (sheet, &child) in loaded.screen.sheets().zip(&schematic.sheet_screens[parent]) {
                    sheet_links.insert(link(parent, sheet), child);
                }
            }
        }
        Design { dir, schematic, sheet_links }
    }

    pub fn documents(&self) -> Vec<DocId> {
        let screens = self.schematic.iter().flat_map(|schematic| schematic.screens.iter().enumerate());
        screens.filter(|(_, loaded)| !loaded.file.as_os_str().is_empty()).map(|(index, _)| DocId::Screen(index)).collect()
    }

    pub fn file(&self, doc: DocId) -> &Path {
        match doc {
            DocId::Screen(index) => &self.schematic().screens[index].file,
        }
    }

    /// The document's file relative to the project directory, with `/` between the parts.
    pub fn name(&self, doc: DocId) -> String {
        let file = self.file(doc);
        file.strip_prefix(&self.dir).unwrap_or(file).to_string_lossy().replace('\\', "/")
    }

    pub fn document(&self, name: &str) -> Result<DocId, CommandError> {
        self.documents().into_iter().find(|&doc| self.name(doc) == name).ok_or_else(|| CommandError::UnknownDocument(name.to_string()))
    }

    /// The text that a save writes for the document.
    pub fn render(&self, doc: DocId) -> String {
        match doc {
            DocId::Screen(index) => {
                let schematic = self.schematic();
                crate::sch::write_screen(&schematic.screens[index].screen, &schematic.save_context(index))
            }
        }
    }

    pub fn schematic(&self) -> &Schematic {
        self.schematic.as_ref().expect("a screen document belongs to a loaded schematic")
    }

    pub fn screen(&self, doc: DocId) -> &Screen {
        match doc {
            DocId::Screen(index) => &self.schematic().screens[index].screen,
        }
    }

    fn screen_mut(&mut self, doc: DocId) -> &mut Screen {
        match doc {
            DocId::Screen(index) => &mut self.schematic.as_mut().expect("a screen document belongs to a loaded schematic").screens[index].screen,
        }
    }

    /// Every place that holds an item with this identifier.
    pub fn find(&self, id: Kiid) -> Vec<(DocId, usize)> {
        let mut found = Vec::new();
        for doc in self.documents() {
            let items = &self.screen(doc).items;
            found.extend(items.iter().enumerate().filter(|(_, item)| item.uuid() == id).map(|(index, _)| (doc, index)));
        }
        found
    }

    /// The one place that holds the item. An identifier held twice does not name one item and is refused.
    pub fn find_one(&self, id: Kiid) -> Result<(DocId, usize), CommandError> {
        match self.find(id).as_slice() {
            [] => Err(CommandError::UnknownItem(id)),
            [found] => Ok(*found),
            _ => Err(CommandError::AmbiguousItem(id)),
        }
    }

    pub fn locate(&self, doc: DocId, id: Kiid) -> Option<usize> {
        self.screen(doc).items.iter().position(|item| item.uuid() == id)
    }

    pub fn get(&self, doc: DocId, index: usize) -> Item {
        Item::Sch(self.screen(doc).items[index].clone())
    }

    pub(super) fn insert(&mut self, doc: DocId, index: usize, item: Item) {
        let Item::Sch(item) = item;
        self.screen_mut(doc).items.insert(index, item);
    }

    pub(super) fn take(&mut self, doc: DocId, index: usize) -> Item {
        Item::Sch(self.screen_mut(doc).items.remove(index))
    }

    pub(super) fn swap(&mut self, doc: DocId, index: usize, item: Item) -> Item {
        let Item::Sch(item) = item;
        Item::Sch(std::mem::replace(&mut self.screen_mut(doc).items[index], item))
    }

    pub fn item_count(&self, doc: DocId) -> usize {
        self.screen(doc).items.len()
    }

    pub fn group_members(&self, doc: DocId, index: usize) -> Vec<Kiid> {
        match &self.screen(doc).items[index] {
            SchItem::Group(group) => group.members.clone(),
            _ => Vec::new(),
        }
    }

    /// The group that lists the item as a member.
    pub fn parent_group(&self, doc: DocId, id: Kiid) -> Option<Kiid> {
        self.screen(doc).items.iter().find_map(|item| match item {
            SchItem::Group(group) if group.members.contains(&id) => Some(group.uuid),
            _ => None,
        })
    }

    /// An offset in nanometres in the document's internal units.
    pub fn offset(&self, doc: DocId, dx: i64, dy: i64) -> Result<V2, CommandError> {
        let unit = match doc {
            DocId::Screen(_) => 100,
        };
        let convert = |value: i64, name: &str| {
            if value % unit != 0 {
                return Err(CommandError::argument(name, format!("a schematic offset is a multiple of {unit} nm")));
            }
            i32::try_from(value / unit).map_err(|_| CommandError::argument(name, "the offset is too large".to_string()))
        };
        Ok(V2::new(convert(dx, "dx")?, convert(dy, "dy")?))
    }

    /// The identifiers that a new item may not reuse: every identifier in the document that the reader keeps unique.
    pub fn reader_ids(&self, doc: DocId) -> BTreeSet<Kiid> {
        self.screen(doc).items.iter().flat_map(sch_item::reader_ids).collect()
    }

    pub fn lib_symbol(&self, doc: DocId, name: &str) -> Option<&LibSymbol> {
        self.screen(doc).lib_symbols.get(name)
    }

    pub(super) fn swap_lib_symbol(&mut self, doc: DocId, name: &str, symbol: Option<LibSymbol>) -> Option<LibSymbol> {
        let cache = &mut self.screen_mut(doc).lib_symbols;
        let old = cache.remove(name);
        if let Some(symbol) = symbol {
            cache.insert(name.to_string(), symbol);
        }
        old
    }

    pub(super) fn update_pins(&mut self, doc: DocId, index: usize) {
        let screen = self.screen_mut(doc);
        if let SchItem::Symbol(symbol) = &mut screen.items[index] {
            symbol.update_pins(screen.lib_symbols.get(&symbol.sch_symbol_library_name()));
        }
    }

    /// Records the screen of a sheet that `doc` holds, as `loadHierarchy` finds it, and refuses a sheet whose file is not
    /// loaded or would make the hierarchy recursive (`CheckSheetForRecursion`).
    pub(super) fn link_sheet(&mut self, doc: DocId, sheet: &Sheet) -> Result<(), CommandError> {
        let DocId::Screen(parent) = doc;
        let key = link(parent, sheet);
        if self.sheet_links.contains_key(&key) {
            return Ok(());
        }
        let schematic = self.schematic();
        let file = schematic.sheet_file(parent, sheet);
        let Some(child) = schematic.screens.iter().position(|loaded| loaded.file == file) else {
            return Err(CommandError::Refused(format!(
                "sheet file {} is not loaded; a sheet may only use a file of this schematic",
                file.display()
            )));
        };
        if child == parent || self.reachable(child, parent) {
            return Err(CommandError::Refused(format!("sheet file {} would make the hierarchy recursive", file.display())));
        }
        self.sheet_links.insert(key, child);
        Ok(())
    }

    fn reachable(&self, from: usize, to: usize) -> bool {
        let schematic = self.schematic();
        let mut pending = vec![from];
        let mut seen = BTreeSet::new();
        while let Some(screen) = pending.pop() {
            if screen == to {
                return true;
            }
            if seen.insert(screen) {
                pending.extend(schematic.sheet_screens[screen].iter().copied());
            }
        }
        false
    }

    /// `SCHEMATIC::RefreshHierarchy` after a change to a sheet: every sheet takes its screen from its link.
    pub(super) fn relink_sheets(&mut self) {
        let Some(schematic) = &mut self.schematic else { return };
        for (parent, loaded) in schematic.screens.iter().enumerate() {
            schematic.sheet_screens[parent] = loaded
                .screen
                .sheets()
                .map(|sheet| *self.sheet_links.get(&link(parent, sheet)).expect("every sheet in the design has a link"))
                .collect();
        }
        schematic.refresh_hierarchy();
    }
}

fn link(parent: usize, sheet: &Sheet) -> SheetLink {
    SheetLink { parent, uuid: sheet.uuid, file_name: sheet.file_name().to_string() }
}
