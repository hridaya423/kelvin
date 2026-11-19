use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::drawing_sheet::{PageInfo, TitleBlock};
use crate::geom::V2;
use crate::kiid::Kiid;
use crate::library::{LibraryKind, LibraryManager, SymbolLibrary};
use crate::pcb::board::{Board, BoardVariant, LayerDescr};
use crate::pcb::footprint::Footprint;
use crate::pcb::board_connected_item::ItemRef;
use crate::pcb::layer::Lset;
use crate::pcb::plot::PlotParams;
use crate::pcb::setup::DesignSettings;
use crate::pcb::connectivity::{ConnectivityData, build_connectivity};
use crate::sch::annotate::AnnotationSettings;
use crate::sch::bounding_box::DrawingSettings;
use crate::sch::refdes_tracker::RefDesTracker;
use crate::project::drawing_sheet::DrawingSheet;
use crate::sch::screen::{SchItem, Screen};
use crate::sch::sheet::Sheet;
use crate::sch::variants::SchematicVariants;
use crate::sch::lib_symbol::LibItem;
use crate::sch::{LibSymbol, Schematic, SymbolLib};

use super::pcb_item::{self, BoardItem, BoardRef};
use super::{CommandError, pcb_commit, sch_item};

/// What Board Setup changes in the board file: the layer table, the enabled layers, and the `setup` section with its
/// plot parameters.
#[derive(Debug, Clone, PartialEq)]
pub struct BoardSettings {
    pub layers: Vec<LayerDescr>,
    pub enabled_layers: Lset,
    pub copper_layer_count: i32,
    pub design: DesignSettings,
    pub plot: PlotParams,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DocId {
    Screen(usize),
    Board,
    DrawingSheet,
    /// A footprint of a library, open in the footprint editor: `Design::library_footprints[index]`.
    Footprint(usize),
    /// A symbol library that the symbol editor edits, by its index in `Design::libraries`.
    SymbolLib(usize),
}

/// What the drawing sheet editor holds besides the file: the page and the title block that the preview shows
/// (`PL_EDITOR_FRAME::GetPageSettings`, `GetTitleBlock`). A change of the state is one undo step.
#[derive(Debug, Clone, PartialEq)]
pub struct DsState {
    pub sheet: DrawingSheet,
    pub page: PageInfo,
    pub title_block: TitleBlock,
}

#[derive(Debug)]
pub struct DsDocument {
    pub path: PathBuf,
    pub state: DsState,
}

/// A library footprint open for editing. The footprint is the document's one item, as KiCad's footprint editor holds
/// one footprint on its board and stages the whole footprint for every change of a child. Without a footprint the
/// document is closed and out of `documents`.
#[derive(Debug, Clone)]
pub struct LibraryFootprint {
    pub target: LibraryTarget,
    pub footprint: Option<Footprint>,
    /// The file that holds the footprint on disk and the footprint as it was read or last saved. A save writes the
    /// footprint when it differs, and removes the file when the footprint left the library or was renamed.
    pub on_disk: Option<(PathBuf, Footprint)>,
}

impl LibraryFootprint {
    pub fn file(&self) -> PathBuf {
        self.target.dir.join(format!("{}.kicad_mod", self.target.name))
    }

    pub fn lib_id(&self) -> String {
        format!("{}:{}", self.target.nickname, self.target.name)
    }
}

/// Where a library footprint document saves: the library nickname, the footprint name, the library directory, and
/// whether the footprint stays in the library (false after a delete from the library).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibraryTarget {
    pub nickname: String,
    pub name: String,
    pub dir: PathBuf,
    pub in_library: bool,
}

/// The edit buffer of one symbol library (KiCad's `LIB_BUFFER`): the whole library in memory, written on save. A
/// library that a commit created has an empty file name while it is not in the design.
#[derive(Debug, Clone)]
pub struct LibraryDoc {
    pub nickname: String,
    pub file: PathBuf,
    pub lib: SymbolLib,
    /// The library table file that gets a row for this library at its first save.
    pub table_row: Option<PathBuf>,
}

/// The list of a document that holds an item. A screen has one list; a board has one per item family.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum List {
    Screen,
    Footprints,
    Drawings,
    Tracks,
    Zones,
    Points,
    Groups,
    Generators,
}

/// Where an item sits in its document.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Slot {
    pub list: List,
    pub index: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Item {
    Sch(SchItem),
    Board(BoardItem),
}

impl Item {
    pub fn uuid(&self) -> Kiid {
        match self {
            Item::Sch(item) => item.uuid(),
            Item::Board(item) => item.as_ref().uuid(),
        }
    }

    pub fn kind(&self) -> &'static str {
        match self {
            Item::Sch(item) => sch_item::kind(item),
            Item::Board(item) => item.as_ref().kind(),
        }
    }

    pub fn list(&self) -> List {
        match self {
            Item::Sch(_) => List::Screen,
            Item::Board(BoardItem::Footprint(_)) => List::Footprints,
            Item::Board(BoardItem::Drawing(_)) => List::Drawings,
            Item::Board(BoardItem::Track(_)) => List::Tracks,
            Item::Board(BoardItem::Zone(_)) => List::Zones,
            Item::Board(BoardItem::Point(_)) => List::Points,
            Item::Board(BoardItem::Group(_)) => List::Groups,
            Item::Board(BoardItem::Generator(_)) => List::Generators,
        }
    }

    pub fn move_by(&mut self, delta: V2) {
        match self {
            Item::Sch(item) => sch_item::move_item(item, delta),
            Item::Board(item) => pcb_item::move_item(item, delta),
        }
    }

    /// The item's own identifier, then those of the items inside it.
    pub fn ids(&self) -> Vec<Kiid> {
        match self {
            Item::Sch(item) => sch_item::reader_ids(item),
            Item::Board(item) => pcb_item::ids(item.as_ref()),
        }
    }

    /// The members of a group, or of a generator, which KiCad makes a kind of group.
    pub fn members(&self) -> Option<&Vec<Kiid>> {
        match self {
            Item::Sch(SchItem::Group(group)) => Some(&group.members),
            Item::Sch(_) => None,
            Item::Board(item) => item.members(),
        }
    }

    pub fn members_mut(&mut self) -> Option<&mut Vec<Kiid>> {
        match self {
            Item::Sch(SchItem::Group(group)) => Some(&mut group.members),
            Item::Sch(_) => None,
            Item::Board(item) => item.members_mut(),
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
    pub board: Option<(PathBuf, Board)>,
    pub drawing_sheet_doc: Option<DsDocument>,
    sheet_links: BTreeMap<SheetLink, usize>,
    /// The net classes and their assignments from the project file, when the design has a project.
    pub net_settings: Option<crate::project::project_file::NetSettings>,
    connectivity: Option<ConnectivityData>,
    /// The library footprints that were opened for editing. An entry stays when its footprint goes, so that undo
    /// finds it again.
    pub library_footprints: Vec<LibraryFootprint>,
    /// The footprint editor's settings and master pad. Undo leaves them, as KiCad's undo leaves the frame's.
    pub footprint_editor: crate::pcb::footprint_editor::EditorState,
    /// The library tables of the project and of the user, and the libraries read so far. Undo leaves them.
    pub library_manager: LibraryManager,
    /// The project's annotation settings.
    pub annotation: AnnotationSettings,
    /// The designators that annotation handed out. KiCad does not undo it, so it is not part of the design either.
    pub refdes_tracker: RefDesTracker,
    /// The project's `schematic.drawing` settings that geometry and field placement read.
    pub drawing: DrawingSettings,
    /// The project's text variables, which shown texts resolve.
    pub text_vars: BTreeMap<String, String>,
    /// The text of the board's custom rules file; None while the file does not exist.
    pub drc_rules: Option<String>,
    /// The project's bus aliases, which the connection graph reads with the screens' own.
    pub bus_aliases: BTreeMap<String, Vec<String>>,
    /// The schematic's drawing sheet, whose margins bound the manual field placement.
    pub drawing_sheet: DrawingSheet,
    /// The symbol libraries that the symbol editor has opened, in the order it opened them.
    pub libraries: Vec<LibraryDoc>,
}

impl Design {
    /// The board's connectivity is built here, as `BOARD::BuildConnectivity` after a load, and net propagation may
    /// change the nets of its tracks and vias.
    pub fn new(dir: PathBuf, schematic: Option<Schematic>, mut board: Option<(PathBuf, Board)>, library_manager: LibraryManager) -> Design {
        let mut sheet_links = BTreeMap::new();
        if let Some(schematic) = &schematic {
            for (parent, loaded) in schematic.screens.iter().enumerate() {
                for (sheet, &child) in loaded.screen.sheets().zip(&schematic.sheet_screens[parent]) {
                    sheet_links.insert(link(parent, sheet), child);
                }
            }
        }
        let connectivity = board.as_mut().map(|(_, board)| {
            let mut data = build_connectivity(board);
            data.algo.net_changes.clear();
            data
        });
        Design {
            dir,
            schematic,
            board,
            drawing_sheet_doc: None,
            sheet_links,
            connectivity,
            library_footprints: Vec::new(),
            footprint_editor: Default::default(),
            library_manager,
            annotation: AnnotationSettings::default(),
            refdes_tracker: RefDesTracker::default(),
            drawing: DrawingSettings::default(),
            text_vars: BTreeMap::new(),
            net_settings: None,
            drc_rules: None,
            bus_aliases: BTreeMap::new(),
            drawing_sheet: DrawingSheet::default_sheet(),
            libraries: Vec::new(),
        }
    }

    /// `PCB_EDIT_FRAME::GetDesignRulesPath`: the board file name with the rules extension, in the board's folder.
    pub fn drc_rules_file(&self) -> Option<PathBuf> {
        self.board.as_ref().map(|(path, _)| path.with_extension("kicad_dru"))
    }

    /// The symbol library of a nickname, read on first use and again when its file changed.
    pub(super) fn symbol_library(&self, nickname: &str) -> Result<Arc<SymbolLibrary>, CommandError> {
        self.library_manager.symbol_library(nickname).map_err(|error| CommandError::Refused(error.to_string()))
    }

    fn symbol_library_file(&self, nickname: &str) -> Result<PathBuf, CommandError> {
        let row = self.library_manager.row(LibraryKind::Symbol, nickname).map_err(|error| CommandError::Refused(error.to_string()))?;
        Ok(row.path.clone())
    }

    /// The edit buffer of a library by nickname: one that is open, or the library of the project's tables, read now.
    /// Reading a library changes nothing that undo restores.
    pub(super) fn open_library(&mut self, nickname: &str) -> Result<DocId, CommandError> {
        if let Some(doc) = self.library(nickname) {
            return Ok(doc);
        }
        let path = self.symbol_library_file(nickname)?;
        let lib = read_library(&path)?;
        self.libraries.push(LibraryDoc { nickname: nickname.to_string(), file: path, lib, table_row: None });
        Ok(DocId::SymbolLib(self.libraries.len() - 1))
    }

    /// The open edit buffer of a library by nickname.
    pub fn library(&self, nickname: &str) -> Option<DocId> {
        let open = self.libraries.iter().position(|doc| doc.nickname == nickname && !doc.file.as_os_str().is_empty());
        open.map(DocId::SymbolLib)
    }

    /// The library of a nickname as the symbol editor sees it: its edit buffer, or the file of the tables, read now.
    pub fn library_view(&self, nickname: &str) -> Result<std::borrow::Cow<'_, SymbolLib>, CommandError> {
        if let Some(doc) = self.library(nickname) {
            return Ok(std::borrow::Cow::Borrowed(self.lib(doc)));
        }
        read_library(&self.symbol_library_file(nickname)?).map(std::borrow::Cow::Owned)
    }

    pub fn lib(&self, doc: DocId) -> &SymbolLib {
        match doc {
            DocId::SymbolLib(index) => &self.libraries[index].lib,
            _ => panic!("the document is not a symbol library"),
        }
    }

    /// Adds the edit buffer of a library that does not exist yet, without a file name, which keeps it out of the
    /// design until `swap_library_file` gives it one.
    pub(super) fn push_library(&mut self, nickname: &str, lib: SymbolLib, table_row: Option<PathBuf>) -> usize {
        self.libraries.push(LibraryDoc { nickname: nickname.to_string(), file: PathBuf::new(), lib, table_row });
        self.libraries.len() - 1
    }

    pub(super) fn swap_library_file(&mut self, index: usize, file: PathBuf) -> PathBuf {
        std::mem::replace(&mut self.libraries[index].file, file)
    }

    /// Puts a symbol in the library under its name, or takes the symbol of that name out, and returns what was there.
    fn swap_library_symbol(&mut self, index: usize, name: &str, symbol: Option<LibSymbol>) -> Option<LibSymbol> {
        let symbols = &mut self.libraries[index].lib.symbols;
        let at = symbols.iter().position(|existing| existing.name == name);
        match (at, symbol) {
            (Some(at), Some(symbol)) => Some(std::mem::replace(&mut symbols[at], symbol)),
            (Some(at), None) => Some(symbols.remove(at)),
            (None, Some(symbol)) => {
                symbols.push(symbol);
                None
            }
            (None, None) => None,
        }
    }

    pub fn documents(&self) -> Vec<DocId> {
        let screens = self.schematic.iter().flat_map(|schematic| schematic.screens.iter().enumerate());
        let mut documents: Vec<DocId> =
            screens.filter(|(_, loaded)| !loaded.file.as_os_str().is_empty()).map(|(index, _)| DocId::Screen(index)).collect();
        if self.board.is_some() {
            documents.push(DocId::Board);
        }
        if self.drawing_sheet_doc.is_some() {
            documents.push(DocId::DrawingSheet);
        }
        let open = self.library_footprints.iter().enumerate().filter(|(_, entry)| entry.footprint.is_some());
        documents.extend(open.map(|(index, _)| DocId::Footprint(index)));
        documents
    }

    pub fn file(&self, doc: DocId) -> &Path {
        match doc {
            DocId::Screen(index) => &self.schematic().screens[index].file,
            DocId::Board => &self.board.as_ref().expect("the board document belongs to a loaded board").0,
            DocId::DrawingSheet => &self.drawing_sheet_doc().path,
            DocId::Footprint(_) => panic!("a library footprint names its file through LibraryFootprint::file"),
            DocId::SymbolLib(index) => &self.libraries[index].file,
        }
    }

    /// The document's file relative to the project directory, with `/` between the parts; a library footprint by its
    /// library identifier, `Nickname:Name`.
    pub fn name(&self, doc: DocId) -> String {
        if let DocId::Footprint(index) = doc {
            return self.library_footprints[index].lib_id();
        }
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
            DocId::Board => crate::pcb::write_board(self.pcb()),
            DocId::DrawingSheet => self.drawing_sheet_doc().state.sheet.write(),
            DocId::Footprint(_) => crate::pcb::write_footprint(self.footprint(doc)),
            DocId::SymbolLib(index) => crate::sch::write_symbol_lib(&self.libraries[index].lib),
        }
    }

    pub fn library_footprint(&self, doc: DocId) -> &LibraryFootprint {
        match doc {
            DocId::Footprint(index) => &self.library_footprints[index],
            _ => panic!("{doc:?} is not a library footprint"),
        }
    }

    /// The footprint of a library footprint document.
    pub fn footprint(&self, doc: DocId) -> &Footprint {
        self.library_footprint(doc).footprint.as_ref().expect("an open library footprint document holds its footprint")
    }

    /// Adds an entry for a library footprint without its footprint, which keeps it out of `documents` until a commit
    /// adds the footprint.
    pub(super) fn push_library_footprint(&mut self, entry: LibraryFootprint) -> usize {
        self.library_footprints.push(entry);
        self.library_footprints.len() - 1
    }

    /// Gives a library footprint document another target, and returns the one it had.
    pub(super) fn swap_library_target(&mut self, index: usize, target: LibraryTarget) -> LibraryTarget {
        std::mem::replace(&mut self.library_footprints[index].target, target)
    }

    /// The save of a library footprint document: `FP_CACHE::Save` of its file when the footprint differs from the
    /// file on disk, and the removal of the file that it was read from when it was renamed or left the library.
    /// Returns the files written.
    pub(super) fn save_library_footprint(&mut self, index: usize) -> std::io::Result<Vec<PathBuf>> {
        let entry = &self.library_footprints[index];
        let target = entry.file();
        let in_library = entry.target.in_library;
        let mut written = Vec::new();
        if let Some(footprint) = entry.footprint.as_ref().filter(|_| in_library)
            && entry.on_disk.as_ref().is_none_or(|(file, saved)| *file != target || saved != footprint)
        {
            super::write_replacing(&target, &crate::pcb::write_footprint(footprint))?;
            written.push(target.clone());
        }
        let same_file = |file: &Path| file == target || (cfg!(windows) && file.to_string_lossy().to_lowercase() == target.to_string_lossy().to_lowercase());
        let keep = in_library && (entry.footprint.is_none() || entry.on_disk.as_ref().is_none_or(|(file, _)| same_file(file)));
        let same = |a: &Path, b: &Path| a == b || (cfg!(windows) && a.to_string_lossy().to_lowercase() == b.to_string_lossy().to_lowercase());
        let claimed = |file: &Path| {
            self.library_footprints.iter().enumerate().any(|(other, entry)| {
                other != index && entry.footprint.is_some() && entry.target.in_library && same(&entry.file(), file)
            })
        };
        if let Some((file, _)) = entry.on_disk.as_ref().filter(|_| !keep)
            && file.is_file()
            && !claimed(file)
        {
            std::fs::remove_file(file)?;
        }
        let entry = &mut self.library_footprints[index];
        if !in_library {
            entry.on_disk = None;
        } else if let Some(footprint) = &entry.footprint {
            entry.on_disk = Some((target, footprint.clone()));
        }
        Ok(written)
    }

    pub fn schematic(&self) -> &Schematic {
        self.schematic.as_ref().expect("a screen document belongs to a loaded schematic")
    }

    pub fn pcb(&self) -> &Board {
        &self.board.as_ref().expect("the board document belongs to a loaded board").1
    }

    pub fn drawing_sheet_doc(&self) -> &DsDocument {
        self.drawing_sheet_doc.as_ref().expect("the drawing sheet document belongs to a loaded drawing sheet")
    }

    pub(super) fn swap_drawing_sheet(&mut self, state: DsState) -> DsState {
        let document = self.drawing_sheet_doc.as_mut().expect("the drawing sheet document belongs to a loaded drawing sheet");
        std::mem::replace(&mut document.state, state)
    }

    pub(super) fn pcb_mut(&mut self) -> &mut Board {
        &mut self.board.as_mut().expect("the board document belongs to a loaded board").1
    }

    pub fn screen(&self, doc: DocId) -> &Screen {
        match doc {
            DocId::Screen(index) => &self.schematic().screens[index].screen,
            DocId::Board | DocId::DrawingSheet | DocId::Footprint(_) | DocId::SymbolLib(_) => panic!("{doc:?} is not a screen"),
        }
    }

    fn screen_mut(&mut self, doc: DocId) -> &mut Screen {
        match doc {
            DocId::Screen(index) => &mut self.schematic.as_mut().expect("a screen document belongs to a loaded schematic").screens[index].screen,
            DocId::Board | DocId::DrawingSheet | DocId::Footprint(_) | DocId::SymbolLib(_) => panic!("{doc:?} is not a screen"),
        }
    }

    /// The board's items, list by list in file order.
    pub fn board_items(&self) -> impl Iterator<Item = (Slot, BoardRef<'_>)> {
        let board = self.pcb();
        let slots = |list, len| (0..len).map(move |index| Slot { list, index });
        let footprints = slots(List::Footprints, board.footprints.len()).zip(board.footprints.iter().map(BoardRef::Footprint));
        let drawings = slots(List::Drawings, board.drawings.len()).zip(board.drawings.iter().map(BoardRef::Drawing));
        let tracks = slots(List::Tracks, board.tracks.len()).zip(board.tracks.iter().map(BoardRef::Track));
        let zones = slots(List::Zones, board.zones.len()).zip(board.zones.iter().map(BoardRef::Zone));
        let points = slots(List::Points, board.points.len()).zip(board.points.iter().map(BoardRef::Point));
        let groups = slots(List::Groups, board.groups.len()).zip(board.groups.iter().map(BoardRef::Group));
        let generators = slots(List::Generators, board.generators.len()).zip(board.generators.iter().map(BoardRef::Generator));
        footprints.chain(drawings).chain(tracks).chain(zones).chain(points).chain(groups).chain(generators)
    }

    /// The identifier, the kind, and the slot of each item of the document, in file order.
    pub fn entries(&self, doc: DocId) -> Vec<(Slot, Kiid, &'static str)> {
        match doc {
            DocId::Screen(_) => self
                .screen(doc)
                .items
                .iter()
                .enumerate()
                .map(|(index, item)| (Slot { list: List::Screen, index }, item.uuid(), sch_item::kind(item)))
                .collect(),
            DocId::Board => self.board_items().map(|(slot, item)| (slot, item.uuid(), item.kind())).collect(),
            DocId::DrawingSheet => Vec::new(),
            DocId::Footprint(_) => vec![(FOOTPRINT_SLOT, self.footprint(doc).uuid, "footprint")],
            DocId::SymbolLib(_) => Vec::new(),
        }
    }

    /// Every place that holds an item with this identifier. Like KiCad's item cache it covers the whole design; it scans
    /// the lists, because a change moves the items after it.
    pub fn find(&self, id: Kiid) -> Vec<(DocId, Slot)> {
        let mut found = Vec::new();
        for doc in self.documents() {
            found.extend(self.uuids(doc).filter(|(_, uuid)| *uuid == id).map(|(slot, _)| (doc, slot)));
        }
        found
    }

    /// The slot and identifier of each item of the document, in file order.
    fn uuids(&self, doc: DocId) -> Box<dyn Iterator<Item = (Slot, Kiid)> + '_> {
        match doc {
            DocId::Screen(_) => {
                Box::new(self.screen(doc).items.iter().enumerate().map(|(index, item)| (Slot { list: List::Screen, index }, item.uuid())))
            }
            DocId::Board => Box::new(self.board_items().map(|(slot, item)| (slot, item.uuid()))),
            DocId::DrawingSheet => Box::new(std::iter::empty()),
            DocId::Footprint(_) => Box::new(std::iter::once((FOOTPRINT_SLOT, self.footprint(doc).uuid))),
            DocId::SymbolLib(_) => Box::new(std::iter::empty()),
        }
    }

    /// The one place that holds the item. An identifier held twice does not name one item, and an identifier inside
    /// an item names no item that a command takes.
    pub fn find_one(&self, id: Kiid) -> Result<(DocId, Slot), CommandError> {
        match self.find(id).as_slice() {
            [] => Err(match self.container(id) {
                Some(parent) => CommandError::InsideItem { id, parent },
                None => CommandError::UnknownItem(id),
            }),
            [found] => Ok(*found),
            _ => Err(CommandError::AmbiguousItem(id)),
        }
    }

    /// The item that holds `id` inside it: the symbol or sheet of a pin, the footprint of a pad, field, or graphic.
    pub(super) fn container(&self, id: Kiid) -> Option<Kiid> {
        let holder = |ids: Vec<Kiid>| ids[1..].contains(&id).then_some(ids[0]);
        self.documents().into_iter().find_map(|doc| match doc {
            DocId::Screen(_) => self.screen(doc).items.iter().find_map(|item| holder(sch_item::reader_ids(item))),
            DocId::Board => self.board_items().find_map(|(_, item)| holder(pcb_item::ids(item))),
            DocId::DrawingSheet => None,
            DocId::Footprint(_) => holder(pcb_item::ids(BoardRef::Footprint(self.footprint(doc)))),
            DocId::SymbolLib(_) => None,
        })
    }

    pub fn locate(&self, doc: DocId, id: Kiid) -> Option<Slot> {
        self.uuids(doc).find(|(_, uuid)| *uuid == id).map(|(slot, _)| slot)
    }

    pub fn get(&self, doc: DocId, slot: Slot) -> Item {
        match doc {
            DocId::Screen(_) => Item::Sch(self.screen(doc).items[slot.index].clone()),
            DocId::DrawingSheet => panic!("a drawing sheet has no item slots"),
            DocId::Board => {
                let board = self.pcb();
                let index = slot.index;
                Item::Board(match slot.list {
                    List::Footprints => BoardItem::Footprint(board.footprints[index].clone()),
                    List::Drawings => BoardItem::Drawing(board.drawings[index].clone()),
                    List::Tracks => BoardItem::Track(board.tracks[index].clone()),
                    List::Zones => BoardItem::Zone(board.zones[index].clone()),
                    List::Points => BoardItem::Point(board.points[index].clone()),
                    List::Groups => BoardItem::Group(board.groups[index].clone()),
                    List::Generators => BoardItem::Generator(board.generators[index].clone()),
                    List::Screen => panic!("a board has no screen list"),
                })
            }
            DocId::Footprint(_) => Item::Board(BoardItem::Footprint(self.footprint(doc).clone())),
            DocId::SymbolLib(_) => panic!("{}", NO_DESIGN_ITEMS),
        }
    }

    /// The end of the list that would hold the item.
    pub fn end_slot(&self, doc: DocId, list: List) -> Slot {
        let index = match (doc, list) {
            (DocId::Screen(_), List::Screen) => self.screen(doc).items.len(),
            (DocId::Board, list) => {
                let board = self.pcb();
                match list {
                    List::Footprints => board.footprints.len(),
                    List::Drawings => board.drawings.len(),
                    List::Tracks => board.tracks.len(),
                    List::Zones => board.zones.len(),
                    List::Points => board.points.len(),
                    List::Groups => board.groups.len(),
                    List::Generators => board.generators.len(),
                    List::Screen => panic!("a board has no screen list"),
                }
            }
            (DocId::Screen(_), _) => panic!("a screen holds only schematic items"),
            (DocId::DrawingSheet, _) => panic!("a drawing sheet has no item slots"),
            (DocId::Footprint(index), List::Footprints) => usize::from(self.library_footprints[index].footprint.is_some()),
            (DocId::Footprint(_), _) => panic!("a library footprint document holds only its footprint"),
            (DocId::SymbolLib(_), _) => panic!("{}", NO_DESIGN_ITEMS),
        };
        Slot { list, index }
    }

    /// The board's connectivity with the board, for the updates that follow each change of a board list.
    fn live(&mut self) -> Option<(&mut ConnectivityData, &Board)> {
        self.connectivity.as_mut().zip(self.board.as_ref().map(|(_, board)| board))
    }

    pub fn connectivity(&self) -> Option<&ConnectivityData> {
        self.connectivity.as_ref()
    }

    /// `RecalculateRatsnest` with net propagation, and each connected item whose net it changed with its net before.
    pub(super) fn recalculate_board(&mut self) -> Option<Vec<(ItemRef, i32)>> {
        let (data, board) = self.connectivity.as_mut().zip(self.board.as_mut().map(|(_, board)| board))?;
        data.recalculate_ratsnest(board);
        Some(std::mem::take(&mut data.algo.net_changes))
    }

    /// `RecalculateRatsnest` after an undo, a redo, or a revert. They give back nets that the board held before, so
    /// no net changes: neither propagation nor the net that a via takes from a zone.
    pub(super) fn refresh_board(&mut self) {
        if let Some((data, board)) = self.connectivity.as_mut().zip(self.board.as_mut().map(|(_, board)| board)) {
            data.algo.keep_nets = true;
            data.recalculate_ratsnest(board);
            data.algo.keep_nets = false;
        }
    }

    pub(super) fn insert(&mut self, doc: DocId, index: usize, item: Item) {
        let list = item.list();
        match (doc, item) {
            (DocId::Screen(_), Item::Sch(item)) => self.screen_mut(doc).items.insert(index, item),
            (DocId::Board, Item::Board(item)) => {
                let board = self.pcb_mut();
                match item {
                    BoardItem::Footprint(item) => board.footprints.insert(index, item),
                    BoardItem::Drawing(item) => board.drawings.insert(index, item),
                    BoardItem::Track(item) => board.tracks.insert(index, item),
                    BoardItem::Zone(item) => board.zones.insert(index, item),
                    BoardItem::Point(item) => board.points.insert(index, item),
                    BoardItem::Group(item) => board.groups.insert(index, item),
                    BoardItem::Generator(item) => board.generators.insert(index, item),
                }
                let len = self.end_slot(doc, list).index;
                if let Some((data, board)) = self.live() {
                    pcb_commit::inserted(data, board, Slot { list, index }, len);
                }
            }
            (DocId::Footprint(index), Item::Board(BoardItem::Footprint(footprint))) => {
                let entry = &mut self.library_footprints[index];
                assert!(entry.footprint.is_none(), "a library footprint document holds one footprint");
                entry.footprint = Some(footprint);
            }
            _ => panic!("an item goes into a document of its own format"),
        }
    }

    pub(super) fn take(&mut self, doc: DocId, slot: Slot) -> Item {
        let index = slot.index;
        match doc {
            DocId::Screen(_) => Item::Sch(self.screen_mut(doc).items.remove(index)),
            DocId::DrawingSheet => panic!("a drawing sheet has no item slots"),
            DocId::Board => {
                let len = self.end_slot(doc, slot.list).index;
                if let Some((data, board)) = self.live() {
                    pcb_commit::removing(data, board, slot, len);
                }
                let board = self.pcb_mut();
                Item::Board(match slot.list {
                    List::Footprints => BoardItem::Footprint(board.footprints.remove(index)),
                    List::Drawings => BoardItem::Drawing(board.drawings.remove(index)),
                    List::Tracks => BoardItem::Track(board.tracks.remove(index)),
                    List::Zones => BoardItem::Zone(board.zones.remove(index)),
                    List::Points => BoardItem::Point(board.points.remove(index)),
                    List::Groups => BoardItem::Group(board.groups.remove(index)),
                    List::Generators => BoardItem::Generator(board.generators.remove(index)),
                    List::Screen => panic!("a board has no screen list"),
                })
            }
            DocId::Footprint(index) => Item::Board(BoardItem::Footprint(
                self.library_footprints[index].footprint.take().expect("a library footprint document holds its footprint"),
            )),
            DocId::SymbolLib(_) => panic!("{}", NO_DESIGN_ITEMS),
        }
    }

    /// Puts the item in the slot, which holds an item of the same list, and returns the item that was there.
    pub(super) fn swap(&mut self, doc: DocId, slot: Slot, item: Item) -> Item {
        let index = slot.index;
        match (doc, item) {
            (DocId::Screen(_), Item::Sch(item)) => Item::Sch(std::mem::replace(&mut self.screen_mut(doc).items[index], item)),
            (DocId::Board, Item::Board(item)) => {
                if let Some((data, board)) = self.live() {
                    pcb_commit::changing(data, board, slot);
                }
                let board = self.pcb_mut();
                let old = Item::Board(match item {
                    BoardItem::Footprint(item) => BoardItem::Footprint(std::mem::replace(&mut board.footprints[index], item)),
                    BoardItem::Drawing(item) => BoardItem::Drawing(std::mem::replace(&mut board.drawings[index], item)),
                    BoardItem::Track(item) => BoardItem::Track(std::mem::replace(&mut board.tracks[index], item)),
                    BoardItem::Zone(item) => BoardItem::Zone(std::mem::replace(&mut board.zones[index], item)),
                    BoardItem::Point(item) => BoardItem::Point(std::mem::replace(&mut board.points[index], item)),
                    BoardItem::Group(item) => BoardItem::Group(std::mem::replace(&mut board.groups[index], item)),
                    BoardItem::Generator(item) => BoardItem::Generator(std::mem::replace(&mut board.generators[index], item)),
                });
                if let Some((data, board)) = self.live() {
                    pcb_commit::changed(data, board, slot);
                }
                old
            }
            (DocId::Footprint(index), Item::Board(BoardItem::Footprint(footprint))) => {
                let held = self.library_footprints[index].footprint.as_mut().expect("a library footprint document holds its footprint");
                Item::Board(BoardItem::Footprint(std::mem::replace(held, footprint)))
            }
            _ => panic!("an item goes into a document of its own format"),
        }
    }

    pub fn item_count(&self, doc: DocId) -> usize {
        match doc {
            DocId::Screen(_) => self.screen(doc).items.len(),
            DocId::Board => self.board_items().count(),
            DocId::DrawingSheet => self.drawing_sheet_doc().state.sheet.items.len(),
            DocId::Footprint(_) => 1,
            DocId::SymbolLib(_) => 0,
        }
    }

    pub fn group_members(&self, doc: DocId, slot: Slot) -> Vec<Kiid> {
        self.get(doc, slot).members().cloned().unwrap_or_default()
    }

    /// The group, or the generator, that lists the item as a member.
    pub fn parent_group(&self, doc: DocId, id: Kiid) -> Option<Kiid> {
        match doc {
            DocId::Screen(_) => self.screen(doc).items.iter().find_map(|item| match item {
                SchItem::Group(group) if group.members.contains(&id) => Some(group.uuid),
                _ => None,
            }),
            DocId::DrawingSheet => None,
            DocId::Board => {
                let board = self.pcb();
                let groups = board.groups.iter().map(|group| (group.uuid, &group.members));
                let generators = board.generators.iter().map(|generator| (generator.uuid, &generator.members));
                groups.chain(generators).find(|(_, members)| members.contains(&id)).map(|(uuid, _)| uuid)
            }
            DocId::Footprint(_) | DocId::SymbolLib(_) => None,
        }
    }

    /// An offset in nanometres in the document's internal units: 100 nm in a schematic, 1 nm on a board.
    pub fn offset(&self, doc: DocId, dx: i64, dy: i64) -> Result<V2, CommandError> {
        let unit = match doc {
            DocId::Screen(_) | DocId::SymbolLib(_) => 100,
            DocId::Board | DocId::Footprint(_) => 1,
            DocId::DrawingSheet => panic!("a drawing sheet offset is in millimetres"),
        };
        let convert = |value: i64, name: &str| {
            if value % unit != 0 {
                return Err(CommandError::argument(name, format!("a schematic offset is a multiple of {unit} nm")));
            }
            i32::try_from(value / unit).map_err(|_| CommandError::argument(name, "the offset is too large".to_string()))
        };
        Ok(V2::new(convert(dx, "dx")?, convert(dy, "dy")?))
    }

    /// Every identifier in the document, inside items too. A new item may reuse none: the schematic reader would change
    /// a repeated one (`parseKIID`), and the board's item cache would hold two items under it.
    pub fn reader_ids(&self, doc: DocId) -> BTreeSet<Kiid> {
        match doc {
            DocId::Screen(_) => self.screen(doc).items.iter().flat_map(sch_item::reader_ids).collect(),
            DocId::Board => self.board_items().flat_map(|(_, item)| pcb_item::ids(item)).collect(),
            DocId::DrawingSheet => BTreeSet::new(),
            DocId::Footprint(index) => {
                self.library_footprints[index].footprint.iter().flat_map(|footprint| pcb_item::ids(BoardRef::Footprint(footprint))).collect()
            }
            DocId::SymbolLib(_) => self.lib(doc).symbols.iter().flat_map(|symbol| symbol.items.iter().map(LibItem::uuid)).collect(),
        }
    }

    /// The effective net class name of each net of the board, indexed by net code; empty without a project.
    pub fn net_class_names(&self) -> Vec<String> {
        match (&self.net_settings, &self.board) {
            (Some(settings), Some((_, board))) => crate::properties::net_class_names(&board.nets, settings),
            _ => Vec::new(),
        }
    }

    /// Appends a screen without a file name, which keeps it out of `documents`.
    pub(super) fn push_screen(&mut self, screen: Screen) -> usize {
        let schematic = self.schematic.as_mut().expect("a new screen belongs to a loaded schematic");
        schematic.screens.push(crate::sch::hierarchy::LoadedScreen { file: PathBuf::new(), screen });
        schematic.sheet_screens.push(Vec::new());
        schematic.screens.len() - 1
    }

    pub(super) fn swap_screen_file(&mut self, index: usize, file: PathBuf) -> PathBuf {
        let schematic = self.schematic.as_mut().expect("a screen belongs to a loaded schematic");
        std::mem::replace(&mut schematic.screens[index].file, file)
    }

    pub fn nets(&self) -> &[String] {
        &self.pcb().nets
    }

    pub(super) fn swap_nets(&mut self, nets: Vec<String>) -> Vec<String> {
        std::mem::replace(&mut self.pcb_mut().nets, nets)
    }

    pub fn board_settings(&self) -> BoardSettings {
        let board = self.pcb();
        BoardSettings {
            layers: board.layers.clone(),
            enabled_layers: board.enabled_layers,
            copper_layer_count: board.copper_layer_count,
            design: board.design.clone(),
            plot: board.plot_params.clone(),
        }
    }

    pub(super) fn swap_board_settings(&mut self, settings: BoardSettings) -> BoardSettings {
        let board = self.pcb_mut();
        BoardSettings {
            layers: std::mem::replace(&mut board.layers, settings.layers),
            enabled_layers: std::mem::replace(&mut board.enabled_layers, settings.enabled_layers),
            copper_layer_count: std::mem::replace(&mut board.copper_layer_count, settings.copper_layer_count),
            design: std::mem::replace(&mut board.design, settings.design),
            plot: std::mem::replace(&mut board.plot_params, settings.plot),
        }
    }

    pub(super) fn swap_sch_variants(&mut self, variants: SchematicVariants) -> SchematicVariants {
        let schematic = self.schematic.as_mut().expect("schematic variants belong to a loaded schematic");
        std::mem::replace(&mut schematic.variants, variants)
    }

    pub(super) fn swap_board_variants(&mut self, (variants, current): (Vec<BoardVariant>, String)) -> (Vec<BoardVariant>, String) {
        let board = self.pcb_mut();
        (std::mem::replace(&mut board.variants, variants), std::mem::replace(&mut board.current_variant, current))
    }

    pub fn lib_symbol(&self, doc: DocId, name: &str) -> Option<&LibSymbol> {
        self.screen(doc).lib_symbols.get(name)
    }

    pub(super) fn swap_lib_symbol(&mut self, doc: DocId, name: &str, symbol: Option<LibSymbol>) -> Option<LibSymbol> {
        if let DocId::SymbolLib(index) = doc {
            return self.swap_library_symbol(index, name, symbol);
        }
        let cache = &mut self.screen_mut(doc).lib_symbols;
        let old = cache.remove(name);
        if let Some(symbol) = symbol {
            cache.insert(name.to_string(), symbol);
        }
        old
    }

    pub(super) fn update_pins(&mut self, doc: DocId, index: usize) {
        if !matches!(doc, DocId::Screen(_)) {
            return;
        }
        let screen = self.screen_mut(doc);
        if let SchItem::Symbol(symbol) = &mut screen.items[index] {
            symbol.update_pins(screen.lib_symbols.get(&symbol.sch_symbol_library_name()));
        }
    }

    /// Records the screen of a sheet that `doc` holds, as `loadHierarchy` finds it, and refuses a sheet whose file is not
    /// loaded or would make the hierarchy recursive (`CheckSheetForRecursion`).
    pub(super) fn link_sheet(&mut self, doc: DocId, sheet: &Sheet) -> Result<(), CommandError> {
        let DocId::Screen(parent) = doc else { panic!("a sheet belongs to a screen") };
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

/// The slot of a library footprint document's one item.
const FOOTPRINT_SLOT: Slot = Slot { list: List::Footprints, index: 0 };

fn link(parent: usize, sheet: &Sheet) -> SheetLink {
    SheetLink { parent, uuid: sheet.uuid, file_name: sheet.file_name().to_string() }
}

const NO_DESIGN_ITEMS: &str = "a symbol library holds library symbols, which commit through their own pickers";

/// Reads a `.kicad_sym` file for editing and gives each draw item an identifier. The file stores none, and KiCad makes
/// random ones; these come from the symbol name and the item's place, so that two reads of one file agree.
pub(super) fn read_library(path: &Path) -> Result<SymbolLib, CommandError> {
    let refused = |message: String| CommandError::Refused(format!("symbol library {}: {message}", path.display()));
    if path.extension().and_then(|extension| extension.to_str()) != Some("kicad_sym") {
        return Err(refused("only a .kicad_sym library can be edited; save a legacy library as a new one".to_string()));
    }
    let source = std::fs::read_to_string(path).map_err(|error| refused(error.to_string()))?;
    let mut lib = crate::sch::parse_symbol_lib(&source).map_err(|error| refused(error.to_string()))?;
    for symbol in &mut lib.symbols {
        for (index, item) in symbol.items.iter_mut().enumerate() {
            item.set_uuid(stable_id(&symbol.name, index));
        }
    }
    Ok(lib)
}

fn stable_id(name: &str, index: usize) -> Kiid {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let half = |salt: u8| {
        let mut hasher = DefaultHasher::new();
        (name, index, salt).hash(&mut hasher);
        hasher.finish().to_be_bytes()
    };
    let mut bytes = [0u8; 16];
    bytes[..8].copy_from_slice(&half(0));
    bytes[8..].copy_from_slice(&half(1));
    bytes[6] = (bytes[6] & 0x0f) | 0x40;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    Kiid(bytes)
}
