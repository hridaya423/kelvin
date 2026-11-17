use std::collections::BTreeMap;

use crate::kiid::Kiid;
use crate::sch::LibSymbol;
use crate::sch::screen::SchItem;

use super::design::{Design, DocId, Item};
use super::sch_item::reader_ids;
use super::{CommandError, Diff, ItemChange};

/// One change of a commit or an undo entry: KiCad's `ITEM_PICKER` with its status. `New` and `Deleted` turn into each
/// other on undo; `Changed` and `LibSymbol` hold the other state of what they name.
#[derive(Debug)]
pub(super) enum Picker {
    New { doc: DocId, index: usize, id: Kiid, kind: &'static str },
    Deleted { doc: DocId, index: usize, item: Item },
    Changed { doc: DocId, index: usize, item: Item },
    LibSymbol { doc: DocId, name: String, other: Option<LibSymbol> },
}

impl Picker {
    pub(super) fn doc(&self) -> DocId {
        match self {
            Picker::New { doc, .. } | Picker::Deleted { doc, .. } | Picker::Changed { doc, .. } | Picker::LibSymbol { doc, .. } => *doc,
        }
    }

    fn target(&self) -> Option<(DocId, Kiid)> {
        match self {
            Picker::New { doc, id, .. } => Some((*doc, *id)),
            Picker::Deleted { doc, item, .. } | Picker::Changed { doc, item, .. } => Some((*doc, item.uuid())),
            Picker::LibSymbol { .. } => None,
        }
    }

    fn kind(&self) -> Option<&'static str> {
        match self {
            Picker::New { kind, .. } => Some(kind),
            Picker::Deleted { item, .. } | Picker::Changed { item, .. } => Some(item.kind()),
            Picker::LibSymbol { .. } => None,
        }
    }

    fn invert(self, design: &mut Design) -> Picker {
        match self {
            Picker::New { doc, index, .. } => Picker::Deleted { doc, index, item: design.take(doc, index) },
            Picker::Deleted { doc, index, item } => {
                let (id, kind) = (item.uuid(), item.kind());
                design.insert(doc, index, item);
                Picker::New { doc, index, id, kind }
            }
            Picker::Changed { doc, index, item } => Picker::Changed { doc, index, item: design.swap(doc, index, item) },
            Picker::LibSymbol { doc, name, other } => {
                let other = design.swap_lib_symbol(doc, &name, other);
                Picker::LibSymbol { doc, name, other }
            }
        }
    }
}

/// The changes of one transaction. Each method changes the design at once and records how to undo it, as KiCad's
/// `COMMIT` does for changes staged with `CHT_DONE`.
pub struct Commit<'a> {
    design: &'a mut Design,
    pickers: Vec<Picker>,
}

impl<'a> Commit<'a> {
    pub(super) fn new(design: &'a mut Design) -> Commit<'a> {
        Commit { design, pickers: Vec::new() }
    }

    pub fn design(&self) -> &Design {
        self.design
    }

    /// The document that holds the item. An identifier held twice does not name one item and is refused.
    pub fn find(&self, id: Kiid) -> Result<DocId, CommandError> {
        self.design.find_one(id).map(|(doc, _)| doc)
    }

    /// The items and every member below each group among them, each once, members after their group.
    pub fn expand_groups(&self, ids: &[Kiid]) -> Result<Vec<(DocId, Kiid)>, CommandError> {
        let mut out: Vec<(DocId, Kiid)> = Vec::new();
        let mut pending: Vec<(Option<DocId>, Kiid)> = ids.iter().rev().map(|&id| (None, id)).collect();
        while let Some((doc, id)) = pending.pop() {
            let doc = match doc {
                Some(doc) => doc,
                None => self.find(id)?,
            };
            if out.contains(&(doc, id)) {
                continue;
            }
            out.push((doc, id));
            if let Some(index) = self.design.locate(doc, id) {
                pending.extend(self.design.group_members(doc, index).into_iter().rev().map(|member| (Some(doc), member)));
            }
        }
        Ok(out)
    }

    /// Appends an item. Its identifiers must be new to the document, because the reader would change a repeated one on
    /// the next load (`parseKIID`), and its own identifier must be new to the design.
    pub fn add(&mut self, doc: DocId, item: Item) -> Result<(), CommandError> {
        let id = item.uuid();
        let Item::Sch(sch_item) = &item;
        let new_ids = reader_ids(sch_item);
        let taken = self.design.reader_ids(doc);
        for (at, new_id) in new_ids.iter().enumerate() {
            if taken.contains(new_id) || new_ids[..at].contains(new_id) {
                return Err(CommandError::DuplicateItem(*new_id));
            }
        }
        if !self.design.find(id).is_empty() {
            return Err(CommandError::DuplicateItem(id));
        }
        self.check_links(doc, &item)?;
        let index = self.design.item_count(doc);
        let kind = item.kind();
        self.design.insert(doc, index, item);
        self.design.update_pins(doc, index);
        self.pickers.push(Picker::New { doc, index, id, kind });
        if kind == "sheet" {
            self.design.relink_sheets();
        }
        Ok(())
    }

    /// Removes an item. Its group loses it first, as in `SCH_COMMIT::pushSchEdit`, and a cached library symbol that no
    /// symbol uses any more goes, as in `SCH_SCREEN::Remove`.
    pub fn remove(&mut self, doc: DocId, id: Kiid) -> Result<(), CommandError> {
        if let Some(group) = self.design.parent_group(doc, id) {
            self.modify(doc, group, |item| {
                if let Item::Sch(SchItem::Group(group)) = item {
                    group.members.retain(|member| *member != id);
                }
            })?;
        }
        let index = self.design.locate(doc, id).ok_or(CommandError::UnknownItem(id))?;
        let item = self.design.take(doc, index);
        let old_lib = lib_name(&item);
        let kind = item.kind();
        self.pickers.push(Picker::Deleted { doc, index, item });
        if let Some(name) = old_lib {
            self.drop_unused_lib_symbol(doc, &name);
        }
        if kind == "sheet" {
            self.design.relink_sheets();
        }
        Ok(())
    }

    /// Changes an item in place. The first change of an item in a commit keeps a copy of it; an item that this commit
    /// added needs none. The change keeps the item's identifier and kind.
    pub fn modify(&mut self, doc: DocId, id: Kiid, change: impl FnOnce(&mut Item)) -> Result<(), CommandError> {
        let index = self.design.locate(doc, id).ok_or(CommandError::UnknownItem(id))?;
        let mut item = self.design.get(doc, index);
        let (kind, old_lib, old_ids) = (item.kind(), lib_name(&item), item_ids(&item));
        change(&mut item);
        if item.uuid() != id || item.kind() != kind {
            return Err(CommandError::Refused(format!("a change keeps the identifier and the kind of {kind} {id}")));
        }
        let taken = self.design.reader_ids(doc);
        if let Some(duplicate) = item_ids(&item).into_iter().find(|new_id| !old_ids.contains(new_id) && taken.contains(new_id)) {
            return Err(CommandError::DuplicateItem(duplicate));
        }
        let new_lib = lib_name(&item);
        if new_lib != old_lib || kind == "sheet" {
            self.check_links(doc, &item)?;
        }
        let old = self.design.swap(doc, index, item);
        self.design.update_pins(doc, index);
        let captured = self.pickers.iter().rev().find(|picker| picker.target() == Some((doc, id)));
        if !matches!(captured, Some(Picker::New { .. } | Picker::Changed { .. })) {
            self.pickers.push(Picker::Changed { doc, index, item: old });
        }
        if let Some(old_lib) = old_lib
            && new_lib.as_ref() != Some(&old_lib)
        {
            self.drop_unused_lib_symbol(doc, &old_lib);
        }
        if kind == "sheet" {
            self.design.relink_sheets();
        }
        Ok(())
    }

    /// Adds a library symbol to the screen's cache. An equal entry stays. A different entry of the same name is
    /// refused: KiCad would rename the new one (`SCH_SCREEN::Append`), which is not ported.
    pub fn insert_lib_symbol(&mut self, doc: DocId, name: &str, symbol: LibSymbol) -> Result<(), CommandError> {
        match self.design.lib_symbol(doc, name) {
            Some(existing) if *existing == symbol => Ok(()),
            Some(_) => Err(CommandError::Refused(format!("the document already has a different library symbol {name}"))),
            None => {
                self.design.swap_lib_symbol(doc, name, Some(symbol));
                self.pickers.push(Picker::LibSymbol { doc, name: name.to_string(), other: None });
                Ok(())
            }
        }
    }

    /// A symbol needs its library symbol in the cache; a sheet needs a loaded file that keeps the hierarchy a tree.
    fn check_links(&mut self, doc: DocId, item: &Item) -> Result<(), CommandError> {
        match item {
            Item::Sch(SchItem::Symbol(symbol)) => {
                let name = symbol.sch_symbol_library_name();
                if self.design.lib_symbol(doc, &name).is_none() {
                    return Err(CommandError::Refused(format!(
                        "the document has no library symbol {name}; add it in a (lib_symbols (symbol \"{name}\" ...)) list in the same text"
                    )));
                }
                Ok(())
            }
            Item::Sch(SchItem::Sheet(sheet)) => self.design.link_sheet(doc, sheet),
            Item::Sch(_) => Ok(()),
        }
    }

    fn drop_unused_lib_symbol(&mut self, doc: DocId, name: &str) {
        let used = self.design.screen(doc).items.iter().any(|item| match item {
            SchItem::Symbol(symbol) => symbol.sch_symbol_library_name() == name,
            _ => false,
        });
        if !used && self.design.lib_symbol(doc, name).is_some() {
            let other = self.design.swap_lib_symbol(doc, name, None);
            self.pickers.push(Picker::LibSymbol { doc, name: name.to_string(), other });
        }
    }

    pub(super) fn finish(self) -> Vec<Picker> {
        self.pickers
    }

    pub(super) fn revert(self) {
        put_data_in_previous_state(self.design, self.pickers);
    }
}

fn lib_name(item: &Item) -> Option<String> {
    match item {
        Item::Sch(SchItem::Symbol(symbol)) => Some(symbol.sch_symbol_library_name()),
        Item::Sch(_) => None,
    }
}

fn item_ids(item: &Item) -> Vec<Kiid> {
    match item {
        Item::Sch(item) => reader_ids(item),
    }
}

/// `SCH_EDIT_FRAME::PutDataInPreviousState` followed by `ReversePickersListOrder`: the pickers are undone from the last
/// to the first and each turns into its inverse, so the returned list undoes this call in the same way.
pub(super) fn put_data_in_previous_state(design: &mut Design, pickers: Vec<Picker>) -> Vec<Picker> {
    let inverted: Vec<Picker> = pickers.into_iter().rev().map(|picker| picker.invert(design)).collect();
    if inverted.iter().any(|picker| picker.kind() == Some("sheet")) {
        design.relink_sheets();
    }
    inverted
}

/// The net effect of pickers in the order they ran. An item present before and after is modified; an item that the
/// pickers added and removed again does not appear.
pub(super) fn diff(design: &Design, pickers: &[Picker]) -> Diff {
    let mut states: BTreeMap<(String, Kiid), (bool, bool, &'static str)> = BTreeMap::new();
    for picker in pickers {
        let (Some((doc, id)), Some(kind)) = (picker.target(), picker.kind()) else { continue };
        let (before, after) = match picker {
            Picker::New { .. } => (false, true),
            Picker::Deleted { .. } => (true, false),
            _ => (true, true),
        };
        states
            .entry((design.name(doc), id))
            .and_modify(|state| {
                state.1 = after;
                state.2 = kind;
            })
            .or_insert((before, after, kind));
    }
    let mut diff = Diff::default();
    for ((document, id), (before, after, kind)) in states {
        let change = ItemChange { document, id: id.to_string(), kind };
        match (before, after) {
            (true, true) => diff.modified.push(change),
            (false, true) => diff.added.push(change),
            (true, false) => diff.removed.push(change),
            (false, false) => {}
        }
    }
    diff
}
