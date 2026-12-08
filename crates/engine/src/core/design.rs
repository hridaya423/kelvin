use std::collections::{BTreeMap, BTreeSet};
use std::panic::AssertUnwindSafe;
use std::path::{Path, PathBuf};
use std::sync::{Arc, PoisonError};

use crate::drawing_sheet::{PageInfo, TitleBlock};
use crate::geom::V2;
use crate::kiid::Kiid;
use crate::library::{LibraryKind, LibraryManager, SymbolLibrary};
use crate::pcb::board::{Board, BoardVariant, LayerDescr};
use crate::pcb::embedded::EmbeddedFiles;
use crate::pcb::footprint::Footprint;
use crate::pcb::board_connected_item::ItemRef;
use crate::pcb::layer::Lset;
use crate::pcb::plot::PlotParams;
use crate::pcb::setup::DesignSettings;
use crate::pcb::shared::Shared;
use crate::pcb::connectivity::ConnectivityData;
use crate::sch::annotate::AnnotationSettings;
use crate::sch::autoplace_fields::AutoplaceOptions;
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

#[derive(Debug, Clone, PartialEq)]
pub struct BoardSettings {
    pub layers: Vec<LayerDescr>,
    pub enabled_layers: Lset,
    pub copper_layer_count: i32,
    pub design: DesignSettings,
    pub plot: PlotParams,
    pub title_block: crate::pcb::page::TitleBlock,
    pub page: crate::pcb::page::PageInfo,
    pub properties: std::collections::BTreeMap<String, String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DocId {
    Screen(usize),
    Board,
    DrawingSheet,
    Footprint(usize),
    SymbolLib(usize),
}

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

#[derive(Debug, Clone)]
pub struct LibraryFootprint {
    pub target: LibraryTarget,
    pub footprint: Option<Footprint>,
    pub on_disk: Option<(PathBuf, Footprint)>,
    pub board_origin: Option<BoardOrigin>,
}

#[derive(Debug, Clone)]
pub struct BoardOrigin {
    pub footprint: Kiid,
    pub uuids: Vec<(Kiid, Kiid)>,
}

impl LibraryFootprint {
    pub fn file(&self) -> PathBuf {
        self.target.dir.join(format!("{}.kicad_mod", self.target.name))
    }

    pub fn lib_id(&self) -> String {
        format!("{}:{}", self.target.nickname, self.target.name)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibraryTarget {
    pub nickname: String,
    pub name: String,
    pub dir: PathBuf,
    pub in_library: bool,
}

#[derive(Debug, Clone)]
pub struct LibraryDoc {
    pub nickname: String,
    pub file: PathBuf,
    pub lib: SymbolLib,
    pub table_row: Option<PathBuf>,
    pub schematic_symbol: Option<Kiid>,
}

pub const SCHEMATIC_COPY: &str = "Schematic Copy";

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

    pub fn ids(&self) -> Vec<Kiid> {
        match self {
            Item::Sch(item) => sch_item::reader_ids(item),
            Item::Board(item) => pcb_item::ids(item.as_ref()),
        }
    }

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

#[derive(Debug)]
pub enum Held {
    Item(Item),
    Footprint(Shared<Footprint>),
}

impl Held {
    pub fn uuid(&self) -> Kiid {
        match self {
            Held::Item(item) => item.uuid(),
            Held::Footprint(footprint) => footprint.uuid,
        }
    }

    pub fn kind(&self) -> &'static str {
        match self {
            Held::Item(item) => item.kind(),
            Held::Footprint(footprint) => BoardRef::Footprint(footprint).kind(),
        }
    }

    pub fn board_ref(&self) -> Option<BoardRef<'_>> {
        match self {
            Held::Item(Item::Board(item)) => Some(item.as_ref()),
            Held::Item(Item::Sch(_)) => None,
            Held::Footprint(footprint) => Some(BoardRef::Footprint(footprint)),
        }
    }

    pub fn into_item(self) -> Item {
        match self {
            Held::Item(item) => item,
            Held::Footprint(footprint) => Item::Board(BoardItem::Footprint(footprint.into_inner())),
        }
    }

    fn into_board(self) -> BoardItem {
        match self.into_item() {
            Item::Board(item) => item,
            Item::Sch(_) => panic!("an item goes into a document of its own format"),
        }
    }

    fn into_footprint(self) -> Shared<Footprint> {
        match self {
            Held::Footprint(footprint) => footprint,
            Held::Item(Item::Board(BoardItem::Footprint(footprint))) => footprint.into(),
            Held::Item(_) => panic!("a footprint slot holds a footprint"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct SheetLink {
    parent: usize,
    uuid: Kiid,
    file_name: String,
}

#[derive(Debug)]
struct LiveConnectivity {
    ready: std::sync::OnceLock<ConnectivityData>,
    computing: std::sync::Mutex<Option<std::thread::JoinHandle<ConnectivityData>>>,
}

impl LiveConnectivity {
    fn new(data: ConnectivityData) -> LiveConnectivity {
        LiveConnectivity { ready: std::sync::OnceLock::from(data), computing: std::sync::Mutex::new(None) }
    }

    fn get(&self) -> &ConnectivityData {
        self.ready.get_or_init(|| {
            let computing = self.computing.lock().unwrap_or_else(PoisonError::into_inner).take();
            computing.expect("connectivity is ready or computing").join().expect("a connectivity builds from its board")
        })
    }

    fn within(&self, budget: std::time::Duration) -> Option<&ConnectivityData> {
        let until = std::time::Instant::now() + budget;
        let finished = || self.computing.lock().unwrap_or_else(PoisonError::into_inner).as_ref().is_some_and(std::thread::JoinHandle::is_finished);
        while self.ready.get().is_none() && !finished() {
            if std::time::Instant::now() >= until {
                return None;
            }
            std::thread::sleep(std::time::Duration::from_micros(200));
        }
        Some(self.get())
    }

    fn get_mut(&mut self) -> &mut ConnectivityData {
        self.get();
        self.ready.get_mut().expect("connectivity is ready")
    }

    fn rebuild_ratsnest_later(&mut self, board: Arc<Board>, stale: crate::pcb::connectivity::StaleNetRefs) {
        self.compute_later(board, move |mut data, board| {
            let mut shared = crate::pcb::connectivity::algo::ReadOnly { board, wrote: false };
            data.rebuild_ratsnest_after(stale, &mut shared);
            assert!(!shared.wrote, "the ratsnest rebuild after the net propagation writes no net");
            data
        });
    }

    fn compute_later(&mut self, board: Arc<Board>, rebuild: impl FnOnce(ConnectivityData, &Board) -> ConnectivityData + Send + 'static) {
        self.get();
        let data = self.ready.take().expect("connectivity is ready");
        let source = board.clone();
        let computing = std::thread::Builder::new().name("kelvin-ratsnest".into()).spawn(move || {
            crate::trace::mark("ratsnest thread: start");
            let done = ratsnest_pool().install(|| {
                std::panic::catch_unwind(AssertUnwindSafe(|| rebuild(data, &source))).unwrap_or_else(|_| {
                    eprintln!("kelvin: the ratsnest rebuild panicked; building the connectivity again from the board");
                    connectivity_from_board(&source)
                })
            });
            crate::trace::mark("ratsnest thread: done");
            done
        });
        match computing {
            Ok(computing) => *self.computing.get_mut().unwrap_or_else(PoisonError::into_inner) = Some(computing),
            Err(error) => {
                eprintln!("kelvin: the ratsnest thread did not start ({error}); building the connectivity now");
                self.ready = std::sync::OnceLock::from(ratsnest_pool().install(|| connectivity_from_board(&board)));
            }
        }
    }
}

fn connectivity_from_board(board: &Board) -> ConnectivityData {
    let mut shared = crate::pcb::connectivity::algo::ReadOnly { board, wrote: false };
    let (mut data, stale) = ConnectivityData::build_before_ratsnest(&mut shared);
    data.rebuild_ratsnest_after(stale, &mut shared);
    data.algo.net_changes.clear();
    data
}

fn ratsnest_pool() -> &'static rayon::ThreadPool {
    static POOL: std::sync::OnceLock<rayon::ThreadPool> = std::sync::OnceLock::new();
    POOL.get_or_init(|| rayon::ThreadPoolBuilder::new().thread_name(|index| format!("kelvin-ratsnest-{index}")).build().expect("the ratsnest thread pool starts"))
}

pub(super) fn board_connectivity(board: &mut Arc<Board>) -> (ConnectivityData, crate::pcb::connectivity::StaleNetRefs) {
    if let Some(board) = Arc::get_mut(board) {
        return ConnectivityData::build_before_ratsnest(board);
    }
    let mut shared = crate::pcb::connectivity::algo::ReadOnly { board: &**board, wrote: false };
    let built = ConnectivityData::build_before_ratsnest(&mut shared);
    crate::trace::mark("board_connectivity: built read-only");
    match shared.wrote {
        false => built,
        true => ConnectivityData::build_before_ratsnest(Arc::make_mut(board)),
    }
}

type UuidSlots = std::collections::HashMap<Kiid, Vec<Slot>>;

pub(super) fn board_child_counts(board: &Board) -> rustc_hash::FxHashMap<Kiid, u32> {
    let mut children = rustc_hash::FxHashMap::default();
    let parents = board.footprints.iter().map(|footprint| BoardRef::Footprint(footprint)).chain(board.drawings.iter().map(BoardRef::Drawing));
    for parent in parents {
        pcb_item::each_child_id(parent, |child| *children.entry(child).or_default() += 1);
    }
    children
}

fn forget_child(children: &mut rustc_hash::FxHashMap<Kiid, u32>, child: Kiid) {
    let count = children.get_mut(&child).expect("an indexed child id is counted");
    *count -= 1;
    if *count == 0 {
        children.remove(&child);
    }
}

#[derive(Debug, Default)]
struct UuidIndex {
    board: Option<BoardSlots>,
    board_children: Option<rustc_hash::FxHashMap<Kiid, u32>>,
    screens: std::collections::HashMap<usize, UuidSlots>,
}

impl UuidIndex {
    fn drop_board(&mut self) {
        self.board = None;
        self.board_children = None;
    }
}

const SHIFTS_KEPT: usize = 32;

#[derive(Debug, Default)]
struct BoardSlots {
    slots: std::collections::HashMap<Kiid, Vec<(Slot, usize)>>,
    shifts: Vec<(List, usize, bool)>,
}

impl BoardSlots {
    fn resolved(&self, (mut slot, since): (Slot, usize)) -> Slot {
        for &(list, from, grows) in &self.shifts[since..] {
            if slot.list == list && slot.index >= from {
                slot.index = if grows { slot.index + 1 } else { slot.index - 1 };
            }
        }
        slot
    }

    fn get(&self, id: Kiid) -> Vec<Slot> {
        self.slots.get(&id).map_or_else(Vec::new, |held| held.iter().map(|&entry| self.resolved(entry)).collect())
    }

    fn add(&mut self, id: Kiid, slot: Slot) {
        let now = self.shifts.len();
        let resolved: Vec<Slot> = self.get(id);
        let at = resolved.partition_point(|held| scan_rank(held) < scan_rank(&slot));
        let entry = self.slots.entry(id).or_default();
        *entry = resolved.into_iter().map(|held| (held, now)).collect();
        entry.insert(at, (slot, now));
    }

    fn drop(&mut self, id: Kiid, slot: Slot) {
        let now = self.shifts.len();
        let kept: Vec<(Slot, usize)> = self.get(id).into_iter().filter(|held| *held != slot).map(|held| (held, now)).collect();
        assert!(self.slots.contains_key(&id), "an indexed item has its slot in the index");
        if kept.is_empty() {
            self.slots.remove(&id);
        } else {
            self.slots.insert(id, kept);
        }
    }

    fn shift(&mut self, list: List, from: usize, grows: bool) {
        self.shifts.push((list, from, grows));
        if self.shifts.len() < SHIFTS_KEPT {
            return;
        }
        let shifts = std::mem::take(&mut self.shifts);
        let resolve = |(mut slot, since): (Slot, usize)| {
            for &(list, from, grows) in &shifts[since..] {
                if slot.list == list && slot.index >= from {
                    slot.index = if grows { slot.index + 1 } else { slot.index - 1 };
                }
            }
            (slot, 0)
        };
        for held in self.slots.values_mut() {
            for entry in held.iter_mut() {
                *entry = resolve(*entry);
            }
        }
    }
}

fn scan_rank(slot: &Slot) -> (u8, usize) {
    let list = match slot.list {
        List::Screen => 0,
        List::Footprints => 1,
        List::Drawings => 2,
        List::Tracks => 3,
        List::Zones => 4,
        List::Points => 5,
        List::Groups => 6,
        List::Generators => 7,
    };
    (list, slot.index)
}


#[derive(Debug)]
pub struct Design {
    pub dir: PathBuf,
    pub schematic: Option<Schematic>,
    pub board: Option<(PathBuf, std::sync::Arc<Board>)>,
    pub drawing_sheet_doc: Option<DsDocument>,
    sheet_links: BTreeMap<SheetLink, usize>,
    pub net_settings: Option<crate::project::project_file::NetSettings>,
    connectivity: Option<LiveConnectivity>,
    pub library_footprints: Vec<LibraryFootprint>,
    pub footprint_editor: crate::pcb::footprint_editor::EditorState,
    pub(super) group_widths: BTreeMap<Kiid, (f64, i32)>,
    pub library_manager: LibraryManager,
    pub annotation: AnnotationSettings,
    pub refdes_tracker: RefDesTracker,
    pub repeat_items: Vec<(SchItem, Option<LibSymbol>)>,
    pub drawing: DrawingSettings,
    pub autoplace_options: AutoplaceOptions,
    pub text_vars: BTreeMap<String, String>,
    pub drc_rules: Option<String>,
    pub drawing_sheet: DrawingSheet,
    pub libraries: Vec<LibraryDoc>,
    pub keep_nets_on_commit: bool,
    pub ratsnest_later: bool,
    uuid_index: std::sync::Mutex<UuidIndex>,
    pad_boxes: std::sync::Mutex<Vec<PadBoxes>>,
}

type PadBoxes = (std::sync::Weak<Footprint>, i32, Arc<Vec<crate::geom::box2::Box2I>>);

const PAD_BOXES_KEPT: usize = 8;

impl Design {
    pub fn snapshot(&self) -> Design {
        Design {
            dir: self.dir.clone(),
            schematic: self.schematic.clone(),
            board: self.board.clone(),
            drawing_sheet_doc: None,
            sheet_links: self.sheet_links.clone(),
            net_settings: self.net_settings.clone(),
            connectivity: None,
            library_footprints: Vec::new(),
            footprint_editor: Default::default(),
            group_widths: self.group_widths.clone(),
            library_manager: self.library_manager.share(),
            annotation: self.annotation.clone(),
            refdes_tracker: self.refdes_tracker.clone(),
            repeat_items: Vec::new(),
            drawing: self.drawing.clone(),
            autoplace_options: self.autoplace_options.clone(),
            text_vars: self.text_vars.clone(),
            drc_rules: self.drc_rules.clone(),
            drawing_sheet: self.drawing_sheet.clone(),
            libraries: Vec::new(),
            keep_nets_on_commit: self.keep_nets_on_commit,
            ratsnest_later: self.ratsnest_later,
            uuid_index: Default::default(),
            pad_boxes: Default::default(),
        }
    }

    pub fn board_only(&self) -> Design {
        let mut snapshot = Design::new(self.dir.clone(), None, None, self.library_manager.share());
        snapshot.board = self.board.clone();
        snapshot
    }

    pub fn new(dir: PathBuf, schematic: Option<Schematic>, board: Option<(PathBuf, Arc<Board>, ConnectivityData)>, library_manager: LibraryManager) -> Design {
        let mut sheet_links = BTreeMap::new();
        if let Some(schematic) = &schematic {
            for (parent, loaded) in schematic.screens.iter().enumerate() {
                for (sheet, &child) in loaded.screen.sheets().zip(&schematic.sheet_screens[parent]) {
                    sheet_links.insert(link(parent, sheet), child);
                }
            }
        }
        let (board, connectivity) = match board {
            Some((file, board, mut data)) => {
                data.algo.net_changes.clear();
                (Some((file, board)), Some(LiveConnectivity::new(data)))
            }
            None => (None, None),
        };
        Design {
            dir,
            schematic,
            board,
            drawing_sheet_doc: None,
            sheet_links,
            connectivity,
            library_footprints: Vec::new(),
            footprint_editor: Default::default(),
            group_widths: BTreeMap::new(),
            library_manager,
            annotation: AnnotationSettings::default(),
            refdes_tracker: RefDesTracker::default(),
            repeat_items: Vec::new(),
            drawing: DrawingSettings::default(),
            autoplace_options: AutoplaceOptions::default(),
            text_vars: BTreeMap::new(),
            net_settings: None,
            drc_rules: None,
            drawing_sheet: DrawingSheet::default_sheet(),
            libraries: Vec::new(),
            keep_nets_on_commit: false,
            ratsnest_later: false,
            uuid_index: Default::default(),
            pad_boxes: Default::default(),
        }
    }

    pub(super) fn rebuild_ratsnest_after_open(&mut self, stale: crate::pcb::connectivity::StaleNetRefs) {
        if let (Some(live), Some((_, board))) = (self.connectivity.as_mut(), self.board.as_ref()) {
            live.rebuild_ratsnest_later(board.clone(), stale);
        }
    }

    pub fn drc_rules_file(&self) -> Option<PathBuf> {
        self.board.as_ref().map(|(path, _)| path.with_extension("kicad_dru"))
    }

    pub(super) fn symbol_library(&self, nickname: &str) -> Result<Arc<SymbolLibrary>, CommandError> {
        self.library_manager.symbol_library(nickname).map_err(|error| CommandError::Refused(error.to_string()))
    }

    fn symbol_library_file(&self, nickname: &str) -> Result<PathBuf, CommandError> {
        let row = self.library_manager.row(LibraryKind::Symbol, nickname).map_err(|error| CommandError::Refused(error.to_string()))?;
        Ok(row.path.clone())
    }

    pub(super) fn open_library(&mut self, nickname: &str) -> Result<DocId, CommandError> {
        if let Some(doc) = self.library(nickname) {
            return Ok(doc);
        }
        let path = self.symbol_library_file(nickname)?;
        let lib = read_library(&path)?;
        self.libraries.push(LibraryDoc { nickname: nickname.to_string(), file: path, lib, table_row: None, schematic_symbol: None });
        Ok(DocId::SymbolLib(self.libraries.len() - 1))
    }

    pub fn library(&self, nickname: &str) -> Option<DocId> {
        let open = self.libraries.iter().position(|doc| doc.nickname == nickname && (!doc.file.as_os_str().is_empty() || doc.schematic_symbol.is_some()));
        open.map(DocId::SymbolLib)
    }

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

    pub(super) fn push_library(&mut self, nickname: &str, lib: SymbolLib, table_row: Option<PathBuf>) -> usize {
        self.libraries.push(LibraryDoc { nickname: nickname.to_string(), file: PathBuf::new(), lib, table_row, schematic_symbol: None });
        self.libraries.len() - 1
    }

    pub(super) fn set_schematic_copy(&mut self, symbol: Kiid, lib: SymbolLib) -> usize {
        match self.libraries.iter().position(|doc| doc.schematic_symbol.is_some()) {
            Some(index) => {
                self.libraries[index].lib = lib;
                self.libraries[index].schematic_symbol = Some(symbol);
                index
            }
            None => {
                self.libraries.push(LibraryDoc { nickname: SCHEMATIC_COPY.to_string(), file: PathBuf::new(), lib, table_row: None, schematic_symbol: Some(symbol) });
                self.libraries.len() - 1
            }
        }
    }

    pub(super) fn swap_library_file(&mut self, index: usize, file: PathBuf) -> PathBuf {
        std::mem::replace(&mut self.libraries[index].file, file)
    }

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

    pub fn footprint(&self, doc: DocId) -> &Footprint {
        self.library_footprint(doc).footprint.as_ref().expect("an open library footprint document holds its footprint")
    }

    pub(super) fn push_library_footprint(&mut self, entry: LibraryFootprint) -> usize {
        self.library_footprints.push(entry);
        self.library_footprints.len() - 1
    }

    pub(super) fn swap_library_target(&mut self, index: usize, target: LibraryTarget) -> LibraryTarget {
        std::mem::replace(&mut self.library_footprints[index].target, target)
    }

    pub(super) fn save_library_footprint(&mut self, index: usize) -> std::io::Result<Vec<PathBuf>> {
        let entry = &self.library_footprints[index];
        let target = entry.file();
        let in_library = entry.target.in_library;
        let mut written = Vec::new();
        if let Some(footprint) = entry.footprint.as_ref().filter(|_| in_library)
            && entry.on_disk.as_ref().is_none_or(|(file, saved)| *file != target || saved != footprint)
        {
            crate::atomic_file::write_text(&target, &crate::pcb::write_footprint(footprint))?;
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
        self.uuid_index_mut().drop_board();
        if let Some(live) = self.connectivity.as_mut() {
            live.get_mut().algo.unsettle();
        }
        self.pcb_items_mut()
    }

    fn pcb_items_mut(&mut self) -> &mut Board {
        std::sync::Arc::make_mut(&mut self.board.as_mut().expect("the board document belongs to a loaded board").1)
    }

    fn uuid_index_mut(&mut self) -> &mut UuidIndex {
        self.uuid_index.get_mut().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn schematic_mut(&mut self) -> &mut Schematic {
        self.uuid_index_mut().screens.clear();
        self.schematic.as_mut().expect("the document belongs to a loaded schematic")
    }

    fn indexed_slots(&self, doc: DocId, id: Kiid) -> Vec<Slot> {
        let mut index = self.uuid_index.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let slots = match doc {
            DocId::Board => {
                let board = index.board.get_or_insert_with(|| {
                    let mut slots = BoardSlots::default();
                    for (slot, item) in self.board_items() {
                        slots.slots.entry(item.uuid()).or_default().push((slot, 0));
                    }
                    slots
                });
                return board.get(id);
            }
            DocId::Screen(screen) => index.screens.entry(screen).or_insert_with(|| {
                let mut slots = UuidSlots::new();
                for (index, item) in self.screen(doc).items.iter().enumerate() {
                    slots.entry(item.uuid()).or_default().push(Slot { list: List::Screen, index });
                }
                slots
            }),
            _ => unreachable!("only boards and screens are indexed"),
        };
        slots.get(&id).cloned().unwrap_or_default()
    }

    fn board_inserted(&mut self, list: List, index: usize) {
        let ids = self.uuid_index_mut().board_children.is_some().then(|| pcb_item::ids(self.board_ref(Slot { list, index })));
        let id = self.board_ref(Slot { list, index }).uuid();
        let uuid_index = self.uuid_index_mut();
        if let (Some(children), Some(ids)) = (uuid_index.board_children.as_mut(), ids) {
            for child in &ids[1..] {
                *children.entry(*child).or_default() += 1;
            }
        }
        if let Some(slots) = uuid_index.board.as_mut() {
            slots.shift(list, index, true);
            slots.add(id, Slot { list, index });
        }
    }

    fn board_taken(&mut self, list: List, index: usize, taken: &Held) {
        let ids = self.uuid_index_mut().board_children.is_some().then(|| pcb_item::ids(taken.board_ref().expect("a board slot holds a board item")));
        let uuid_index = self.uuid_index_mut();
        if let (Some(children), Some(ids)) = (uuid_index.board_children.as_mut(), ids) {
            for child in &ids[1..] {
                forget_child(children, *child);
            }
        }
        if let Some(slots) = uuid_index.board.as_mut() {
            slots.drop(taken.uuid(), Slot { list, index });
            slots.shift(list, index + 1, false);
        }
    }

    fn board_swapped(&mut self, slot: Slot, old: &Held) {
        let new = self.board_ref(slot).uuid();
        if self.uuid_index_mut().board_children.is_some() {
            let (before, after) = (pcb_item::ids(old.board_ref().expect("a board slot holds a board item")), pcb_item::ids(self.board_ref(slot)));
            if before[1..] != after[1..] {
                let children = self.uuid_index_mut().board_children.as_mut().expect("the child index was just checked");
                for child in &before[1..] {
                    forget_child(children, *child);
                }
                for child in &after[1..] {
                    *children.entry(*child).or_default() += 1;
                }
            }
        }
        let Some(slots) = self.uuid_index_mut().board.as_mut() else { return };
        if new != old.uuid() {
            slots.drop(old.uuid(), slot);
            slots.add(new, slot);
        }
    }

    #[cfg(test)]
    pub(super) fn uuid_index_is_current(&self) -> bool {
        let index = self.uuid_index.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let scanned = |doc: DocId| {
            let mut slots = UuidSlots::new();
            for (slot, id) in self.uuids(doc) {
                slots.entry(id).or_default().push(slot);
            }
            slots
        };
        let resolved = |board: &BoardSlots| board.slots.keys().map(|&id| (id, board.get(id))).collect::<UuidSlots>();
        let children_current = index.board_children.as_ref().is_none_or(|children| {
            let mut scanned = rustc_hash::FxHashMap::default();
            for (_, item) in self.board_items() {
                pcb_item::each_child_id(item, |child| *scanned.entry(child).or_insert(0u32) += 1);
            }
            *children == scanned
        });
        children_current && index.board.as_ref().is_none_or(|slots| resolved(slots) == scanned(DocId::Board)) && index.screens.iter().all(|(&screen, slots)| *slots == scanned(DocId::Screen(screen)))
    }

    pub(super) fn knows_board_children(&self) -> bool {
        self.uuid_index.lock().unwrap_or_else(std::sync::PoisonError::into_inner).board_children.is_some()
    }

    pub(super) fn adopt_board_children(&mut self, children: rustc_hash::FxHashMap<Kiid, u32>) {
        self.uuid_index_mut().board_children.get_or_insert(children);
    }

    pub fn board_snapshot(&self) -> Option<std::sync::Arc<Board>> {
        self.board.as_ref().map(|(_, board)| board.clone())
    }

    pub fn screen(&self, doc: DocId) -> &Screen {
        match doc {
            DocId::Screen(index) => &self.schematic().screens[index].screen,
            DocId::Board | DocId::DrawingSheet | DocId::Footprint(_) | DocId::SymbolLib(_) => panic!("{doc:?} is not a screen"),
        }
    }

    pub(super) fn screen_mut(&mut self, doc: DocId) -> &mut Screen {
        if let DocId::Screen(index) = doc {
            self.uuid_index_mut().screens.remove(&index);
        }
        match doc {
            DocId::Screen(index) => &mut self.schematic.as_mut().expect("a screen document belongs to a loaded schematic").screens[index].screen,
            DocId::Board | DocId::DrawingSheet | DocId::Footprint(_) | DocId::SymbolLib(_) => panic!("{doc:?} is not a screen"),
        }
    }

    pub fn board_items(&self) -> impl Iterator<Item = (Slot, BoardRef<'_>)> {
        let board = self.pcb();
        let slots = |list, len| (0..len).map(move |index| Slot { list, index });
        let footprints = slots(List::Footprints, board.footprints.len()).zip(board.footprints.iter().map(|footprint| BoardRef::Footprint(footprint)));
        let drawings = slots(List::Drawings, board.drawings.len()).zip(board.drawings.iter().map(BoardRef::Drawing));
        let tracks = slots(List::Tracks, board.tracks.len()).zip(board.tracks.iter().map(BoardRef::Track));
        let zones = slots(List::Zones, board.zones.len()).zip(board.zones.iter().map(BoardRef::Zone));
        let points = slots(List::Points, board.points.len()).zip(board.points.iter().map(BoardRef::Point));
        let groups = slots(List::Groups, board.groups.len()).zip(board.groups.iter().map(BoardRef::Group));
        let generators = slots(List::Generators, board.generators.len()).zip(board.generators.iter().map(BoardRef::Generator));
        footprints.chain(drawings).chain(tracks).chain(zones).chain(points).chain(groups).chain(generators)
    }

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

    pub fn find(&self, id: Kiid) -> Vec<(DocId, Slot)> {
        let mut found = Vec::new();
        for doc in self.documents() {
            found.extend(self.slots_of(doc, id).into_iter().map(|slot| (doc, slot)));
        }
        found
    }

    fn slots_of(&self, doc: DocId, id: Kiid) -> Vec<Slot> {
        match doc {
            DocId::Screen(_) | DocId::Board => self.indexed_slots(doc, id),
            _ => self.uuids(doc).filter(|(_, uuid)| *uuid == id).map(|(slot, _)| slot).collect(),
        }
    }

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
        if matches!(doc, DocId::Board | DocId::Screen(_)) {
            return self.indexed_slots(doc, id).first().copied();
        }
        self.uuids(doc).find(|(_, uuid)| *uuid == id).map(|(slot, _)| slot)
    }

    pub fn locate_near(&self, doc: DocId, id: Kiid, slot: Slot) -> Option<Slot> {
        let found = self.slots_of(doc, id);
        found.iter().find(|candidate| **candidate == slot).or_else(|| found.iter().find(|candidate| candidate.list == slot.list)).or_else(|| found.first()).copied()
    }

    pub fn get(&self, doc: DocId, slot: Slot) -> Item {
        match doc {
            DocId::Screen(_) => Item::Sch(self.screen(doc).items[slot.index].clone()),
            DocId::DrawingSheet => panic!("a drawing sheet has no item slots"),
            DocId::Board => {
                let board = self.pcb();
                let index = slot.index;
                Item::Board(match slot.list {
                    List::Footprints => BoardItem::Footprint(Footprint::clone(&board.footprints[index])),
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

    pub(super) fn seen(&self, doc: DocId, slot: Slot) -> super::commit::Seen<'_> {
        match doc {
            DocId::Screen(_) => super::commit::Seen::Sch(&self.screen(doc).items[slot.index]),
            DocId::Board => super::commit::Seen::Board(self.board_ref(slot)),
            DocId::Footprint(_) => super::commit::Seen::Board(BoardRef::Footprint(self.footprint(doc))),
            DocId::DrawingSheet | DocId::SymbolLib(_) => panic!("{doc:?} has no item slots"),
        }
    }

    pub(super) fn pad_boxes(&self, footprint: &Footprint, max_error: i32) -> Arc<Vec<crate::geom::box2::Box2I>> {
        let on_board = || self.board.as_ref().and_then(|(_, board)| board.footprints.iter().find(|shared| std::ptr::eq(&***shared, footprint)));
        self.pad_boxes_with(footprint, max_error, on_board)
    }

    pub(super) fn held_pad_boxes(&self, footprint: &Shared<Footprint>, max_error: i32) -> Arc<Vec<crate::geom::box2::Box2I>> {
        self.pad_boxes_with(footprint, max_error, || Some(footprint))
    }

    fn pad_boxes_with<'a>(&self, footprint: &Footprint, max_error: i32, shared: impl FnOnce() -> Option<&'a Shared<Footprint>>) -> Arc<Vec<crate::geom::box2::Box2I>> {
        let held = |boxes: &&PadBoxes| std::ptr::eq(boxes.0.as_ptr(), footprint) && boxes.1 == max_error;
        if let Some((_, _, boxes)) = self.pad_boxes.lock().unwrap_or_else(std::sync::PoisonError::into_inner).iter().find(held) {
            return boxes.clone();
        }
        let boxes = Arc::new(footprint.pads.iter().map(|pad| crate::pcb::item_bbox::pad_bbox(pad, max_error)).collect::<Vec<_>>());
        if let Some(shared) = shared() {
            self.keep_pad_boxes(shared, max_error, boxes.clone());
        }
        boxes
    }

    fn keep_pad_boxes(&self, footprint: &Shared<Footprint>, max_error: i32, boxes: Arc<Vec<crate::geom::box2::Box2I>>) {
        let footprint = Shared::downgrade(footprint);
        let mut kept = self.pad_boxes.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        kept.retain(|(held, error, _)| held.strong_count() > 0 && !(held.ptr_eq(&footprint) && *error == max_error));
        if kept.len() >= PAD_BOXES_KEPT {
            kept.remove(0);
        }
        kept.push((footprint, max_error, boxes));
    }

    fn keep_built_pad_boxes(&self, slot: Slot, built: Option<Vec<Option<crate::geom::box2::Box2I>>>) {
        let Some(built) = built else { return };
        let board = self.pcb();
        let footprint = &board.footprints[slot.index];
        let max_error = board.design.max_error;
        let boxes = footprint.pads.iter().zip(built).map(|(pad, bbox)| bbox.unwrap_or_else(|| crate::pcb::item_bbox::pad_bbox(pad, max_error))).collect();
        self.keep_pad_boxes(footprint, max_error, Arc::new(boxes));
    }

    pub(super) fn board_ref(&self, slot: Slot) -> BoardRef<'_> {
        let board = self.pcb();
        let index = slot.index;
        match slot.list {
            List::Footprints => BoardRef::Footprint(&board.footprints[index]),
            List::Drawings => BoardRef::Drawing(&board.drawings[index]),
            List::Tracks => BoardRef::Track(&board.tracks[index]),
            List::Zones => BoardRef::Zone(&board.zones[index]),
            List::Points => BoardRef::Point(&board.points[index]),
            List::Groups => BoardRef::Group(&board.groups[index]),
            List::Generators => BoardRef::Generator(&board.generators[index]),
            List::Screen => panic!("a board has no screen list"),
        }
    }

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

    pub(super) fn live(&mut self) -> Option<(&mut ConnectivityData, &Board)> {
        self.connectivity.as_mut().map(LiveConnectivity::get_mut).zip(self.board.as_ref().map(|(_, board)| &**board))
    }

    pub fn connectivity(&self) -> Option<&ConnectivityData> {
        self.connectivity.as_ref().map(LiveConnectivity::get)
    }

    pub fn connectivity_within(&self, budget: std::time::Duration) -> Option<&ConnectivityData> {
        self.connectivity.as_ref().and_then(|connectivity| connectivity.within(budget))
    }

    pub(super) fn board_and_connectivity_mut(&mut self) -> Option<(&mut Board, &mut ConnectivityData)> {
        self.uuid_index_mut().drop_board();
        let connectivity = self.connectivity.as_mut().map(LiveConnectivity::get_mut);
        if let Some(data) = connectivity {
            data.algo.unsettle();
        }
        self.board.as_mut().map(|(_, board)| std::sync::Arc::make_mut(board)).zip(self.connectivity.as_mut().map(LiveConnectivity::get_mut))
    }

    pub(super) fn recalculate_board(&mut self) -> Option<Vec<(ItemRef, i32)>> {
        self.recalculate_ratsnest(self.keep_nets_on_commit)
    }

    pub(super) fn refresh_board(&mut self) {
        self.recalculate_ratsnest(true);
    }

    fn recalculate_ratsnest(&mut self, keep_nets: bool) -> Option<Vec<(ItemRef, i32)>> {
        let later = self.ratsnest_later;
        let (live, (_, board)) = self.connectivity.as_mut().zip(self.board.as_mut())?;
        let data = live.get_mut();
        data.algo.keep_nets = keep_nets;
        let stale = if later {
            Some(data.propagate_nets_before_ratsnest(Arc::make_mut(board)))
        } else {
            data.recalculate_ratsnest(Arc::make_mut(board));
            None
        };
        data.algo.keep_nets = false;
        let changes = std::mem::take(&mut data.algo.net_changes);
        if let Some(stale) = stale {
            live.rebuild_ratsnest_later(board.clone(), stale);
        }
        Some(changes)
    }

    pub(super) fn insert(&mut self, doc: DocId, index: usize, item: Held) {
        match (doc, item) {
            (DocId::Board, Held::Footprint(footprint)) => {
                self.pcb_items_mut().footprints.insert(index, footprint);
                self.board_listed(Slot { list: List::Footprints, index });
            }
            (doc, held) => self.insert_item(doc, index, held.into_item()),
        }
    }

    fn insert_item(&mut self, doc: DocId, index: usize, item: Item) {
        let list = item.list();
        match (doc, item) {
            (DocId::Screen(_), Item::Sch(item)) => self.screen_mut(doc).items.insert(index, item),
            (DocId::Board, Item::Board(item)) => {
                let board = self.pcb_items_mut();
                match item {
                    BoardItem::Footprint(item) => board.footprints.insert(index, item.into()),
                    BoardItem::Drawing(item) => board.drawings.insert(index, item),
                    BoardItem::Track(item) => board.tracks.insert(index, item),
                    BoardItem::Zone(item) => board.zones.insert(index, item),
                    BoardItem::Point(item) => board.points.insert(index, item),
                    BoardItem::Group(item) => board.groups.insert(index, item),
                    BoardItem::Generator(item) => board.generators.insert(index, item),
                }
                self.board_listed(Slot { list, index });
            }
            (DocId::Footprint(index), Item::Board(BoardItem::Footprint(footprint))) => {
                let entry = &mut self.library_footprints[index];
                assert!(entry.footprint.is_none(), "a library footprint document holds one footprint");
                entry.footprint = Some(footprint);
            }
            _ => panic!("an item goes into a document of its own format"),
        }
    }

    fn board_listed(&mut self, slot: Slot) {
        self.board_inserted(slot.list, slot.index);
        let len = self.end_slot(DocId::Board, slot.list).index;
        let built = self.live().and_then(|(data, board)| pcb_commit::inserted(data, board, slot, len));
        self.keep_built_pad_boxes(slot, built);
    }

    pub(super) fn take(&mut self, doc: DocId, slot: Slot) -> Held {
        let index = slot.index;
        match doc {
            DocId::Screen(_) => Held::Item(Item::Sch(self.screen_mut(doc).items.remove(index))),
            DocId::DrawingSheet => panic!("a drawing sheet has no item slots"),
            DocId::Board => {
                let len = self.end_slot(doc, slot.list).index;
                if let Some((data, board)) = self.live() {
                    pcb_commit::removing(data, board, slot, len);
                }
                let board = self.pcb_items_mut();
                let taken = match slot.list {
                    List::Footprints => Held::Footprint(board.footprints.remove(index)),
                    List::Drawings => Held::Item(Item::Board(BoardItem::Drawing(board.drawings.remove(index)))),
                    List::Tracks => Held::Item(Item::Board(BoardItem::Track(board.tracks.remove(index)))),
                    List::Zones => Held::Item(Item::Board(BoardItem::Zone(board.zones.remove(index)))),
                    List::Points => Held::Item(Item::Board(BoardItem::Point(board.points.remove(index)))),
                    List::Groups => Held::Item(Item::Board(BoardItem::Group(board.groups.remove(index)))),
                    List::Generators => Held::Item(Item::Board(BoardItem::Generator(board.generators.remove(index)))),
                    List::Screen => panic!("a board has no screen list"),
                };
                self.board_taken(slot.list, index, &taken);
                taken
            }
            DocId::Footprint(index) => Held::Item(Item::Board(BoardItem::Footprint(
                self.library_footprints[index].footprint.take().expect("a library footprint document holds its footprint"),
            ))),
            DocId::SymbolLib(_) => panic!("{}", NO_DESIGN_ITEMS),
        }
    }

    pub(super) fn swap(&mut self, doc: DocId, slot: Slot, item: Held) -> Held {
        let index = slot.index;
        match (doc, item) {
            (DocId::Screen(_), Held::Item(Item::Sch(item))) => Held::Item(Item::Sch(std::mem::replace(&mut self.screen_mut(doc).items[index], item))),
            (DocId::Board, item) => {
                if let Some((data, board)) = self.live() {
                    pcb_commit::changing(data, board, slot);
                }
                let board = self.pcb_items_mut();
                let old = match slot.list {
                    List::Footprints => Held::Footprint(std::mem::replace(&mut board.footprints[index], item.into_footprint())),
                    _ => Held::Item(Item::Board(match item.into_board() {
                        BoardItem::Footprint(_) => panic!("a footprint goes into the footprint list"),
                        BoardItem::Drawing(item) => BoardItem::Drawing(std::mem::replace(&mut board.drawings[index], item)),
                        BoardItem::Track(item) => BoardItem::Track(std::mem::replace(&mut board.tracks[index], item)),
                        BoardItem::Zone(item) => BoardItem::Zone(std::mem::replace(&mut board.zones[index], item)),
                        BoardItem::Point(item) => BoardItem::Point(std::mem::replace(&mut board.points[index], item)),
                        BoardItem::Group(item) => BoardItem::Group(std::mem::replace(&mut board.groups[index], item)),
                        BoardItem::Generator(item) => BoardItem::Generator(std::mem::replace(&mut board.generators[index], item)),
                    })),
                };
                self.board_swapped(slot, &old);
                let built = self.live().and_then(|(data, board)| pcb_commit::changed(data, board, slot));
                self.keep_built_pad_boxes(slot, built);
                old
            }
            (DocId::Footprint(index), Held::Item(Item::Board(BoardItem::Footprint(footprint)))) => {
                let held = self.library_footprints[index].footprint.as_mut().expect("a library footprint document holds its footprint");
                Held::Item(Item::Board(BoardItem::Footprint(std::mem::replace(held, footprint))))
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

    pub fn reader_ids(&self, doc: DocId) -> BTreeSet<Kiid> {
        self.reader_ids_where(doc, |_| true)
    }

    pub(super) fn reader_ids_among(&self, doc: DocId, wanted: &[Kiid]) -> BTreeSet<Kiid> {
        if doc == DocId::Board {
            let top: Vec<bool> = wanted.iter().map(|&id| !self.indexed_slots(doc, id).is_empty()).collect();
            let mut index = self.uuid_index.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            let children = index.board_children.get_or_insert_with(|| board_child_counts(self.pcb()));
            return wanted.iter().zip(top).filter(|(id, top)| *top || children.contains_key(id)).map(|(id, _)| *id).collect();
        }
        let wanted: std::collections::HashSet<Kiid> = wanted.iter().copied().collect();
        self.reader_ids_where(doc, |id| wanted.contains(id))
    }

    fn reader_ids_where(&self, doc: DocId, keep: impl Fn(&Kiid) -> bool) -> BTreeSet<Kiid> {
        match doc {
            DocId::Screen(_) => self.screen(doc).items.iter().flat_map(sch_item::reader_ids).filter(keep).collect(),
            DocId::Board => self.board_items().flat_map(|(_, item)| pcb_item::ids(item)).filter(keep).collect(),
            DocId::DrawingSheet => BTreeSet::new(),
            DocId::Footprint(index) => {
                self.library_footprints[index].footprint.iter().flat_map(|footprint| pcb_item::ids(BoardRef::Footprint(footprint))).filter(keep).collect()
            }
            DocId::SymbolLib(_) => self.lib(doc).symbols.iter().flat_map(|symbol| symbol.items.iter().map(LibItem::uuid)).filter(keep).collect(),
        }
    }

    pub fn net_class_names(&self) -> Vec<String> {
        match (&self.net_settings, &self.board) {
            (Some(settings), Some((_, board))) => crate::properties::net_class_names(&board.nets, settings),
            _ => Vec::new(),
        }
    }

    pub(super) fn push_screen(&mut self, screen: Screen) -> usize {
        let schematic = self.schematic_mut();
        schematic.screens.push(crate::sch::hierarchy::LoadedScreen { file: PathBuf::new(), screen: screen.into() });
        schematic.sheet_screens.push(Vec::new());
        schematic.screens.len() - 1
    }

    pub fn screen_settings(&self, index: usize) -> ScreenSettings {
        let screen = &self.schematic().screens[index].screen;
        ScreenSettings { page: screen.page.clone(), title_block: screen.title_block.clone(), root_page: screen.root_page.clone() }
    }

    pub(super) fn swap_screen_settings(&mut self, index: usize, settings: ScreenSettings) -> ScreenSettings {
        let schematic = self.schematic_mut();
        let screen = &mut schematic.screens[index].screen;
        let old = ScreenSettings {
            page: std::mem::replace(&mut screen.page, settings.page),
            title_block: std::mem::replace(&mut screen.title_block, settings.title_block),
            root_page: std::mem::replace(&mut screen.root_page, settings.root_page),
        };
        schematic.refresh_hierarchy();
        old
    }

    pub(super) fn swap_screen_file(&mut self, index: usize, file: PathBuf) -> PathBuf {
        let schematic = self.schematic_mut();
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
            title_block: board.title_block.clone(),
            page: board.page.clone(),
            properties: board.properties.clone(),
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
            title_block: std::mem::replace(&mut board.title_block, settings.title_block),
            page: std::mem::replace(&mut board.page, settings.page),
            properties: std::mem::replace(&mut board.properties, settings.properties),
        }
    }

    pub(super) fn swap_bus_aliases(&mut self, aliases: Vec<crate::sch::items::BusAlias>) -> Vec<crate::sch::items::BusAlias> {
        std::mem::replace(&mut self.schematic_mut().bus_aliases, aliases)
    }

    pub(super) fn swap_sch_variants(&mut self, variants: SchematicVariants) -> SchematicVariants {
        let schematic = self.schematic_mut();
        std::mem::replace(&mut schematic.variants, variants)
    }

    pub(super) fn swap_board_variants(&mut self, (variants, current): (Vec<BoardVariant>, String)) -> (Vec<BoardVariant>, String) {
        let board = self.pcb_mut();
        (std::mem::replace(&mut board.variants, variants), std::mem::replace(&mut board.current_variant, current))
    }

    pub(super) fn swap_repeat_items(&mut self, items: Vec<(SchItem, Option<LibSymbol>)>) -> Vec<(SchItem, Option<LibSymbol>)> {
        std::mem::replace(&mut self.repeat_items, items)
    }

    pub(super) fn swap_board_markers(&mut self, markers: Vec<crate::pcb::marker::PcbMarker>) -> Vec<crate::pcb::marker::PcbMarker> {
        std::mem::replace(&mut self.pcb_mut().markers, markers)
    }

    pub(super) fn swap_board_embedded_files(&mut self, (files, embedded_fonts): (EmbeddedFiles, bool)) -> (EmbeddedFiles, bool) {
        let board = self.pcb_mut();
        (std::mem::replace(&mut board.embedded_files, files), std::mem::replace(&mut board.embedded_fonts, embedded_fonts))
    }

    pub(super) fn swap_schematic_embedded_files(
        &mut self,
        (files, embedded_fonts): (crate::sch::embedded::EmbeddedFiles, bool),
    ) -> (crate::sch::embedded::EmbeddedFiles, bool) {
        let schematic = self.schematic_mut();
        (std::mem::replace(&mut schematic.embedded_files, files), std::mem::replace(&mut schematic.embedded_fonts, embedded_fonts))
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

    pub(super) fn relink_sheets(&mut self) {
        if self.schematic.is_none() {
            return;
        }
        self.uuid_index_mut().screens.clear();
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

#[derive(Debug, Clone, PartialEq)]
pub struct ScreenSettings {
    pub page: crate::sch::screen::PageInfo,
    pub title_block: crate::sch::screen::TitleBlock,
    pub root_page: Option<String>,
}

const FOOTPRINT_SLOT: Slot = Slot { list: List::Footprints, index: 0 };

fn link(parent: usize, sheet: &Sheet) -> SheetLink {
    SheetLink { parent, uuid: sheet.uuid, file_name: sheet.file_name().to_string() }
}

const NO_DESIGN_ITEMS: &str = "a symbol library holds library symbols, which commit through their own pickers";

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

#[cfg(test)]
#[path = "design_tests.rs"]
mod tests;
