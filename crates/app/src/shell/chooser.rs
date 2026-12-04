// Port of KiCad 10.0.8 eeschema/dialogs/dialog_symbol_chooser.cpp over the engine's library search: the dialog that
// the Place Symbols and Place Power Symbols tools open first.

use kelvin_engine::geom::V2;
use kelvin_engine::kiid::Kiid;
use kelvin_engine::library::search::{SearchHit, chooser_search};
use kelvin_engine::library::{LibraryKind, LibraryManager};
use kelvin_engine::sch::lib_symbol::{PowerKind, str_num_cmp_ignore_case};
use kelvin_engine::sch::screen::SchItem;
use kelvin_render::library::{board_preview, footprint_preview, schematic_preview, symbol_preview};
use rune::{Cursor, El, Key, TextEdit, col, edit_access, el, icon, row, spacer, text, text_input};
use rune_kit::{Button, ButtonVariant, Checkbox, glyphs};
use serde_json::json;

use super::palette::form::sheet_of;
use super::{PREVIEW, PREVIEW_FOOTPRINT, State, View, tools};
use kelvin_app::canvas::CANVAS_MARK;
use crate::theme::schematic::sheet_colors;
use crate::theme::{kit, motion, radius, space, text as ty};

const FILTER: &str = "chooser-filter";
const LIMIT: usize = 40;
const SHOWN: usize = 9;
const FOOTPRINT_HISTORY: usize = 7;
const WIDTH: f32 = 560.0;
const WIDTH_WITH_PREVIEW: f32 = 820.0;
const PREVIEW_W: f32 = 250.0;
const PREVIEW_H: f32 = 200.0;
const FOOTPRINT_H: f32 = 140.0;
const BODY_MIN_H: f32 = 420.0;

pub struct Chooser {
    pub filter: TextEdit,
    pub hits: Vec<SearchHit>,
    pub total: usize,
    pub cursor: usize,
    pub power: bool,
    pub unfold: Option<Unfold>,
    pub blocks: Option<Blocks>,
    pub footprint: String,
    pub drawn: bool,
    pub footprints: bool,
    pub for_field: Option<&'static str>,
    pub tab3d: bool,
    pub expanded: Vec<String>,
    pub columns: Option<super::chooser_columns::ColumnsForm>,
    pub keep: bool,
    pub all_units: bool,
    pub symbol_status: String,
    pub footprint_status: &'static str,
    pub footprint_drawn: bool,
    pub units_open: Vec<String>,
    pub online: super::chooser_online::Online,
    previewed: Option<(String, i32, bool)>,
    preview_due: u8,
}

pub struct Blocks {
    pub sheet: bool,
    pub pool: Vec<SearchHit>,
}

pub struct Unfold {
    pub bus: Kiid,
    pub at: V2,
    pub members: Vec<SearchHit>,
}

impl Chooser {
    fn new(power: bool) -> Chooser {
        let start = if power { "power " } else { "" };
        Chooser { filter: TextEdit::new(start), hits: Vec::new(), total: 0, cursor: 0, power, unfold: None, blocks: None, footprint: String::new(), drawn: false, footprints: false, for_field: None, tab3d: false, expanded: Vec::new(), columns: None, keep: false, all_units: true, symbol_status: String::new(), footprint_status: "", footprint_drawn: false, units_open: Vec::new(), online: Default::default(), previewed: None, preview_due: 0 }
    }

    pub fn hit(&self) -> Option<&SearchHit> {
        self.hits.get(self.cursor)
    }

    fn symbols(&self) -> bool {
        !self.footprints && self.blocks.is_none() && self.unfold.is_none()
    }

    fn grouped(&self) -> bool {
        self.symbols() && self.filter.text.trim().is_empty()
    }

    fn browsing(&self) -> bool {
        self.footprints && self.blocks.is_none() && self.unfold.is_none() && self.filter.text.trim().is_empty()
    }

    fn tree(&self) -> bool {
        self.grouped() || self.browsing()
    }

    fn kind(&self) -> LibraryKind {
        if self.footprints { LibraryKind::Footprint } else { LibraryKind::Symbol }
    }
}

pub fn open(s: &mut State, power: bool) {
    if s.ui.view != View::Schematic || s.engine.is_none() {
        return;
    }
    tools::selection_tool(s);
    s.chooser = Some(Chooser::new(power));
    check_libraries(s, LibraryKind::Symbol);
    search_again(s);
}

pub fn open_footprints(s: &mut State) {
    if s.ui.view != View::Board || s.engine.is_none() {
        return;
    }
    let mut chooser = Chooser::new(false);
    chooser.footprints = true;
    s.chooser = Some(chooser);
    check_libraries(s, LibraryKind::Footprint);
    search_again(s);
}

pub fn open_for_field(s: &mut State, field: &'static str) {
    if s.engine.is_none() {
        return;
    }
    let mut chooser = Chooser::new(false);
    chooser.footprints = true;
    chooser.for_field = Some(field);
    s.chooser = Some(chooser);
    check_libraries(s, LibraryKind::Footprint);
    search_again(s);
}

pub fn open_blocks(s: &mut State, sheet: bool) {
    let on_board = s.ui.view == View::Board;
    if !(on_board || s.ui.view == View::Schematic) || s.engine.is_none() {
        return;
    }
    let reply = s.engine.as_ref().and_then(|engine| engine.query("design_block.list", &json!({})).ok());
    let text = |entry: &serde_json::Value, key: &str| entry[key].as_str().unwrap_or_default().to_owned();
    let pool: Vec<SearchHit> = reply
        .iter()
        .flat_map(|reply| reply["blocks"].as_array().into_iter().flatten())
        .filter(|entry| entry[if on_board { "has_board" } else { "has_schematic" }] == true)
        .map(|entry| SearchHit {
            lib_id: text(entry, "id"),
            library: text(entry, "library"),
            name: text(entry, "name"),
            description: text(entry, "description"),
            keywords: text(entry, "keywords"),
            score: 0,
            exact: false, unit: 0,
            pins: 0,
        })
        .collect();
    if pool.is_empty() {
        let (held, saved) = if on_board { ("a layout", "the board") } else { ("a schematic", "a sheet") };
        s.toast("No design blocks", format!("No design block library holds a block with {held}. Save {saved} as a design block first."), false);
        return;
    }
    tools::selection_tool(s);
    let mut chooser = Chooser::new(false);
    chooser.blocks = Some(Blocks { sheet, pool });
    s.chooser = Some(chooser);
    search_again(s);
}

pub fn open_unfold(s: &mut State) {
    if s.ui.view != View::Schematic || s.engine.is_none() {
        return;
    }
    let Some((bus, at)) = tools::find_bus(s) else {
        s.toast("No bus selected", "Select a bus, or point at one, then unfold.", false);
        return;
    };
    let reply = s.engine.as_ref().and_then(|engine| engine.query("bus.members", &json!({ "bus": bus.to_string(), "page": sheet_of(s).1 })).ok());
    let member = |entry: &serde_json::Value, group: &str| SearchHit {
        lib_id: entry["name"].as_str().unwrap_or_default().to_owned(),
        library: group.to_owned(),
        name: entry["ui"].as_str().unwrap_or_default().to_owned(),
        description: group.to_owned(),
        keywords: String::new(),
        score: 0,
        exact: false, unit: 0,
        pins: 0,
    };
    fn flatten(entries: &[serde_json::Value], path: &str, into: &mut Vec<SearchHit>, member: &dyn Fn(&serde_json::Value, &str) -> SearchHit) {
        for entry in entries {
            let inner = entry["members"].as_array().filter(|_| entry["submenu"] == true);
            match inner {
                Some(inner) => {
                    let here = if path.is_empty() { entry["ui"].as_str().unwrap_or_default().to_owned() } else { format!("{path} > {}", entry["ui"].as_str().unwrap_or_default()) };
                    flatten(inner, &here, into, member);
                }
                None => into.push(member(entry, path)),
            }
        }
    }
    let mut members = Vec::new();
    for entries in reply.iter().filter_map(|reply| reply["members"].as_array()) {
        flatten(entries, "", &mut members, &member);
    }
    if members.is_empty() {
        s.toast("Bus has no members", "Label the bus with a vector such as D[0..7], or a group, first.", false);
        return;
    }
    tools::selection_tool(s);
    let mut chooser = Chooser::new(false);
    chooser.unfold = Some(Unfold { bus, at, members });
    s.chooser = Some(chooser);
    search_again(s);
}

pub fn search_again(s: &mut State) {
    let searched = s.chooser.as_ref().filter(|chooser| chooser.blocks.is_none() && chooser.unfold.is_none() && !chooser.filter.text.trim().is_empty()).map(Chooser::kind);
    if let Some(kind) = searched {
        ensure_loading(s, kind);
    }
    let (Some(chooser), Some(engine)) = (s.chooser.as_mut(), s.engine.as_ref()) else { return };
    let text = chooser.filter.text.trim().to_owned();
    if let Some(blocks) = &chooser.blocks {
        let wanted = text.to_lowercase();
        chooser.hits = blocks.pool.iter().filter(|hit| [&hit.name, &hit.description, &hit.keywords].iter().any(|field| field.to_lowercase().contains(&wanted))).cloned().collect();
        chooser.total = chooser.hits.len();
    } else if let Some(unfold) = &chooser.unfold {
        let wanted = text.to_lowercase();
        chooser.hits = unfold.members.iter().filter(|hit| hit.name.to_lowercase().contains(&wanted)).cloned().collect();
        chooser.total = chooser.hits.len();
    } else if text.is_empty() && chooser.footprints {
        chooser.hits = browse(engine.libraries(), &s.tools.footprint_history, &chooser.expanded);
        chooser.total = chooser.hits.len();
    } else if text.is_empty() {
        chooser.hits = grouped_hits(engine, &s.tools.symbol_history, chooser.power, &chooser.expanded);
        chooser.total = chooser.hits.len();
    } else {
        let result = chooser_search(engine.libraries(), chooser.kind(), &text, LIMIT);
        chooser.hits = result.hits;
        chooser.total = result.total;
    }
    if chooser.symbols() {
        chooser.hits = with_units(engine.libraries(), std::mem::take(&mut chooser.hits), &chooser.units_open);
    }
    chooser.cursor = chooser.hits.iter().position(|hit| !(hit.lib_id.is_empty() && hit.library.is_empty())).unwrap_or(0);
    super::chooser_online::follow_filter(s);
    if s.waker.is_none() {
        refresh_preview(s);
    } else if let Some(chooser) = s.chooser.as_mut() {
        chooser.preview_due = PREVIEW_AFTER_POLLS;
    }
}

pub fn take_preview(s: &mut State) -> bool {
    let Some(chooser) = s.chooser.as_mut().filter(|chooser| chooser.preview_due > 0) else { return false };
    chooser.preview_due -= 1;
    if chooser.preview_due == 0 {
        refresh_preview(s);
    } else if let Some(waker) = &s.waker {
        waker();
    }
    true
}

const PREVIEW_AFTER_POLLS: u8 = 2;

fn ensure_loading(s: &mut State, kind: LibraryKind) {
    let Some(engine) = s.engine.as_ref() else { return };
    if engine.libraries().all_loaded(kind) {
        return;
    }
    if s.waker.is_none() {
        engine.libraries().load_all(kind);
    } else if s.library_load.is_none() {
        super::library_load::start(s, super::library_load::Then::Search(kind));
    }
}

fn check_libraries(s: &mut State, kind: LibraryKind) {
    match s.engine.as_ref() {
        Some(engine) if engine.libraries().all_loaded(kind) => engine.libraries().load_all(kind),
        _ => ensure_loading(s, kind),
    }
}

pub fn loading(s: &State) -> bool {
    s.library_load.is_some() && s.chooser.as_ref().is_some_and(|chooser| s.engine.as_ref().is_some_and(|engine| !engine.libraries().all_loaded(chooser.kind())))
}

fn units_of(libraries: &LibraryManager, hit: &SearchHit) -> i32 {
    if hit.lib_id.is_empty() || hit.unit > 0 {
        return 0;
    }
    libraries.symbol_library(&hit.library).ok().and_then(|library| library.infos.iter().find(|info| info.name == hit.name).map(|info| info.units)).unwrap_or(0)
}

fn with_units(libraries: &LibraryManager, hits: Vec<SearchHit>, open: &[String]) -> Vec<SearchHit> {
    let mut rows = Vec::with_capacity(hits.len());
    for hit in hits {
        let units = if open.contains(&hit.lib_id) { units_of(libraries, &hit) } else { 0 };
        let children: Vec<SearchHit> = (1..=units).filter(|_| units > 1).map(|unit| SearchHit { name: format!("Unit {}", char::from(b'A' + (unit - 1).clamp(0, 25) as u8)), unit, ..hit.clone() }).collect();
        rows.push(hit);
        rows.extend(children);
    }
    rows
}

pub fn toggle_units(s: &mut State, lib_id: &str) {
    let Some(chooser) = s.chooser.as_mut() else { return };
    match chooser.units_open.iter().position(|open| open == lib_id) {
        Some(at) => {
            chooser.units_open.remove(at);
        }
        None => chooser.units_open.push(lib_id.to_owned()),
    }
    let cursor = chooser.cursor;
    search_again(s);
    if let Some(chooser) = s.chooser.as_mut() {
        chooser.cursor = chooser.hits.iter().position(|hit| hit.lib_id == lib_id && hit.unit == 0).unwrap_or(cursor);
    }
    refresh_preview(s);
}

const RECENT: &str = "Recently Used";
const PLACED: &str = "Already Placed";

fn symbol_hit(libraries: &LibraryManager, lib_id: &str, power: bool) -> Option<SearchHit> {
    let lib = libraries.symbol(lib_id).ok().filter(|lib| (lib.power != PowerKind::Normal) == power)?;
    let (library, name) = lib_id.split_once(':')?;
    let description = lib.field_by_name("Description").map(|field| field.text.text.clone()).unwrap_or_default();
    Some(SearchHit { lib_id: lib_id.to_owned(), library: library.to_owned(), name: name.to_owned(), description, keywords: lib.keywords.clone(), score: 0, exact: false, unit: 0, pins: 0 })
}

fn footprint_hit(libraries: &LibraryManager, lib_id: &str) -> Option<SearchHit> {
    let footprint = libraries.footprint(lib_id).ok()?;
    let (library, name) = lib_id.split_once(':')?;
    Some(SearchHit { lib_id: lib_id.to_owned(), library: library.to_owned(), name: name.to_owned(), description: footprint.lib_description.clone(), keywords: footprint.keywords.clone(), score: 0, exact: false, unit: 0, pins: footprint.pads.len() })
}

fn placed_ids(design: &kelvin_engine::core::Design) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    for doc in design.documents() {
        if !matches!(doc, kelvin_engine::core::DocId::Screen(_)) {
            continue;
        }
        for item in &design.screen(doc).items {
            if let SchItem::Symbol(symbol) = item {
                let id = symbol.lib_id.format();
                if !found.contains(&id) {
                    found.push(id);
                }
            }
        }
    }
    found
}

fn grouped_hits(engine: &kelvin_engine::core::Engine, history: &[String], power: bool, expanded: &[String]) -> Vec<SearchHit> {
    let libraries = engine.libraries();
    let recent: Vec<SearchHit> = history.iter().filter_map(|id| symbol_hit(libraries, id, power)).collect();
    let mut placed: Vec<SearchHit> = placed_ids(engine.design()).iter().filter_map(|id| symbol_hit(libraries, id, power)).collect();
    placed.sort_by(|a, b| a.name.cmp(&b.name));
    let header = |title: &str| SearchHit { lib_id: String::new(), library: String::new(), name: title.to_owned(), description: String::new(), keywords: String::new(), score: 0, exact: false, unit: 0, pins: 0 };
    let mut hits = Vec::new();
    for (title, members) in [(RECENT, recent), (PLACED, placed)] {
        if !members.is_empty() {
            hits.push(header(title));
            hits.extend(members);
        }
    }
    if !power {
        hits.extend(symbol_tree(libraries, expanded));
    }
    hits
}

fn symbol_tree(libraries: &LibraryManager, expanded: &[String]) -> Vec<SearchHit> {
    let mut nicknames: Vec<&String> = libraries.chooser_rows(LibraryKind::Symbol).map(|library| &library.nickname).collect();
    nicknames.sort_by(|a, b| str_num_cmp_ignore_case(a, b));
    let mut rows = Vec::new();
    for nickname in nicknames {
        let loaded = expanded.contains(nickname).then(|| libraries.symbol_library(nickname).ok()).flatten();
        rows.push(SearchHit { lib_id: String::new(), library: nickname.clone(), name: nickname.clone(), description: String::new(), keywords: String::new(), score: 0, exact: false, unit: 0, pins: usize::from(loaded.is_some()) });
        for info in loaded.iter().flat_map(|loaded| loaded.infos.iter()) {
            rows.push(SearchHit { lib_id: format!("{nickname}:{}", info.name), library: nickname.clone(), name: info.name.clone(), description: info.description.clone(), keywords: info.keywords.clone(), score: 0, exact: false, unit: 0, pins: info.pins });
        }
    }
    rows
}

fn browse(libraries: &LibraryManager, history: &[String], expanded: &[String]) -> Vec<SearchHit> {
    let recent: Vec<SearchHit> = history.iter().filter_map(|id| footprint_hit(libraries, id)).collect();
    let mut nicknames: Vec<&String> = libraries.chooser_rows(LibraryKind::Footprint).map(|library| &library.nickname).collect();
    nicknames.sort_by(|a, b| str_num_cmp_ignore_case(a, b));
    let mut rows = Vec::new();
    if !recent.is_empty() {
        rows.push(SearchHit { lib_id: String::new(), library: String::new(), name: RECENT.to_owned(), description: String::new(), keywords: String::new(), score: 0, exact: false, unit: 0, pins: 0 });
        rows.extend(recent);
    }
    for nickname in nicknames {
        let loaded = expanded.contains(nickname).then(|| libraries.footprint_library(nickname).ok()).flatten();
        rows.push(SearchHit { lib_id: String::new(), library: nickname.clone(), name: nickname.clone(), description: String::new(), keywords: String::new(), score: 0, exact: false, unit: 0, pins: usize::from(loaded.is_some()) });
        for info in loaded.iter().flat_map(|loaded| loaded.infos.iter()) {
            rows.push(SearchHit {
                lib_id: format!("{nickname}:{}", info.name),
                library: nickname.clone(),
                name: info.name.clone(),
                description: info.description.clone(),
                keywords: info.keywords.clone(),
                score: 0,
                exact: false, unit: 0,
                pins: info.pad_count,
            });
        }
    }
    rows
}

pub fn expand_all(s: &mut State, expand: bool) -> bool {
    if !s.chooser.as_ref().is_some_and(Chooser::browsing) {
        return false;
    }
    if expand {
        super::library_load::start(s, super::library_load::Then::Chooser);
    } else if let Some(chooser) = s.chooser.as_mut() {
        chooser.expanded.clear();
        show_libraries(s);
    }
    true
}

pub(super) fn expanded_all(s: &mut State) {
    let (Some(chooser), Some(engine)) = (s.chooser.as_mut().filter(|chooser| chooser.browsing()), s.engine.as_ref()) else { return };
    let libraries = engine.libraries();
    chooser.expanded = libraries.chooser_rows(LibraryKind::Footprint).map(|library| library.nickname.clone()).filter(|nickname| libraries.footprint_library(nickname).is_ok()).collect();
    show_libraries(s);
}

fn show_libraries(s: &mut State) {
    let (Some(chooser), Some(engine)) = (s.chooser.as_mut(), s.engine.as_ref()) else { return };
    chooser.hits = browse(engine.libraries(), &s.tools.footprint_history, &chooser.expanded);
    chooser.total = chooser.hits.len();
    chooser.cursor = chooser.hits.iter().position(|hit| !(hit.lib_id.is_empty() && hit.library.is_empty())).unwrap_or(0);
    refresh_preview(s);
}

fn toggle_library(s: &mut State, nickname: &str) {
    let Some(chooser) = s.chooser.as_mut() else { return };
    match chooser.expanded.iter().position(|open| open == nickname) {
        Some(at) => {
            chooser.expanded.remove(at);
        }
        None => chooser.expanded.push(nickname.to_owned()),
    }
    let Some(engine) = s.engine.as_ref() else { return };
    chooser.hits = if chooser.footprints { browse(engine.libraries(), &s.tools.footprint_history, &chooser.expanded) } else { grouped_hits(engine, &s.tools.symbol_history, chooser.power, &chooser.expanded) };
    if chooser.symbols() {
        chooser.hits = with_units(engine.libraries(), std::mem::take(&mut chooser.hits), &chooser.units_open);
    }
    chooser.total = chooser.hits.len();
    chooser.cursor = chooser.hits.iter().position(|hit| hit.lib_id.is_empty() && hit.name == nickname).unwrap_or(0);
    refresh_preview(s);
}

pub(super) fn draw_block_preview(s: &mut State, block: Option<String>) -> bool {
    let overriding = s.override_item_colors();
    let colors = sheet_colors(s.ui.layer_colors, &s.theme.c, s.ui.user_theme.as_deref());
    let appearance = &s.ui.eeschema;
    let on_board = s.ui.view == View::Board;
    let info = block.zip(s.engine.as_ref()).and_then(|(block, engine)| engine.query("design_block.info", &json!({ "block": block })).ok());
    let file = info.as_ref().and_then(|info| info[if on_board { "board_file" } else { "schematic_file" }].as_str().map(std::path::PathBuf::from));
    let size = (PREVIEW_W as u32, PREVIEW_H as u32);
    let shown = file.and_then(|file| {
        if on_board {
            return board_preview(&file, s.ui.layer_colors.board(s.theme.c.appearance), size);
        }
        schematic_preview(&file, size, |render| {
            render.apply_appearance(appearance);
            render.layer_colors = colors.into_iter().collect();
            render.override_item_colors = overriding;
        })
    });
    let drawn = shown.is_some();
    if let Some(shown) = shown {
        let canvas = &mut s.canvases[PREVIEW];
        canvas.scene = shown.scene;
        canvas.jump_to((shown.camera.center, shown.camera.pixels_per_nm));
    }
    drawn
}

fn refresh_block_preview(s: &mut State, block: Option<String>) {
    let drawn = draw_block_preview(s, block);
    if let Some(chooser) = s.chooser.as_mut() {
        chooser.footprint.clear();
        chooser.drawn = drawn;
    }
}

fn refresh_preview(s: &mut State) {
    let Some(chooser) = s.chooser.as_mut() else { return };
    let lib_id = chooser.hit().map(|hit| hit.lib_id.clone()).filter(|id| !id.is_empty() && chooser.unfold.is_none());
    let unit = chooser.hit().map_or(1, |hit| hit.unit.max(1));
    let shown = lib_id.as_ref().map(|lib_id| (lib_id.clone(), unit, chooser.tab3d));
    if shown.is_some() && shown == chooser.previewed && chooser.blocks.is_none() {
        return;
    }
    chooser.previewed = shown;
    let chooser = &*chooser;
    if chooser.blocks.is_some() {
        refresh_block_preview(s, lib_id);
        return;
    }
    if chooser.footprints {
        if chooser.tab3d && let Some(lib_id) = &lib_id {
            let lib_id = lib_id.clone();
            s.start_footprint_3d(&lib_id);
        }
        let loaded = lib_id.zip(s.engine.as_ref()).and_then(|(lib_id, engine)| engine.libraries().footprint(&lib_id).ok());
        let shown = loaded.and_then(|footprint| footprint_preview(&footprint, s.ui.layer_colors.board(s.theme.c.appearance), (PREVIEW_W as u32, PREVIEW_H as u32)));
        let drawn = shown.is_some();
        if let Some(shown) = shown {
            let canvas = &mut s.canvases[PREVIEW];
            canvas.scene = shown.scene;
            canvas.jump_to((shown.camera.center, shown.camera.pixels_per_nm));
        }
        if let Some(chooser) = s.chooser.as_mut() {
            chooser.footprint.clear();
            chooser.drawn = drawn;
            chooser.footprint_status = if chooser.hit().is_none_or(|hit| hit.lib_id.is_empty()) { "No footprint selected" } else { "" };
        }
        return;
    }
    let overriding = s.override_item_colors();
    let colors = sheet_colors(s.ui.layer_colors, &s.theme.c, s.ui.user_theme.as_deref());
    let appearance = &s.ui.eeschema;
    let loaded = lib_id.clone().zip(s.engine.as_ref()).and_then(|(lib_id, engine)| engine.libraries().symbol(&lib_id).ok());
    let footprint = loaded.as_ref().and_then(|lib| lib.field_by_name("Footprint")).map(|field| field.text.text.clone()).unwrap_or_default();
    let symbol_status = match (&lib_id, &loaded) {
        (None, _) => "No symbol selected".to_owned(),
        (Some(lib_id), None) => {
            let (library, name) = lib_id.split_once(':').unwrap_or(("", lib_id));
            format!("Error loading symbol {name} from library '{library}'.")
        }
        _ => String::new(),
    };
    let footprint_status = match (&loaded, footprint.is_empty()) {
        (None, _) => "",
        (_, true) => "No footprint specified",
        _ if s.engine.as_ref().is_some_and(|engine| engine.libraries().footprint(&footprint).is_err()) => "Invalid footprint specified",
        _ => "",
    };
    let shown = loaded.and_then(|lib| {
        symbol_preview(&lib, unit, 1, (PREVIEW_W as u32, PREVIEW_H as u32), |render| {
            render.apply_appearance(appearance);
            render.layer_colors = colors.into_iter().collect();
            render.override_item_colors = overriding;
        })
    });
    let drawn = shown.is_some();
    if let Some(shown) = shown {
        let canvas = &mut s.canvases[PREVIEW];
        canvas.scene = shown.scene;
        canvas.jump_to((shown.camera.center, shown.camera.pixels_per_nm));
    }
    let fitted = (s.ui.eeschema.appearance_footprint_preview && footprint_status.is_empty() && !footprint.is_empty())
        .then(|| s.engine.as_ref().and_then(|engine| engine.libraries().footprint(&footprint).ok()))
        .flatten()
        .and_then(|footprint| footprint_preview(&footprint, s.ui.layer_colors.board(s.theme.c.appearance), (PREVIEW_W as u32, FOOTPRINT_H as u32)));
    let footprint_drawn = fitted.is_some();
    if let Some(shown) = fitted {
        let canvas = &mut s.canvases[PREVIEW_FOOTPRINT];
        canvas.scene = shown.scene;
        canvas.jump_to((shown.camera.center, shown.camera.pixels_per_nm));
    }
    if let Some(chooser) = s.chooser.as_mut() {
        chooser.footprint = footprint;
        chooser.drawn = drawn;
        chooser.footprint_drawn = footprint_drawn;
        chooser.symbol_status = symbol_status;
        chooser.footprint_status = footprint_status;
    }
}

pub fn close(s: &mut State) {
    super::chooser_online::drop_job(s);
    s.chooser = None;
}

pub(super) fn select(s: &mut State, lib_id: &str) {
    if let Some(chooser) = s.chooser.as_mut()
        && let Some(at) = chooser.hits.iter().position(|hit| hit.lib_id == lib_id && hit.unit == 0)
    {
        chooser.cursor = at;
    }
    refresh_preview(s);
}

fn step(s: &mut State, by: i32) {
    if let Some(chooser) = s.chooser.as_mut() {
        let last = (chooser.hits.len() + chooser.online.rows()).saturating_sub(1) as i32;
        let heading = |at: i32| chooser.tree() && chooser.hits.get(at as usize).is_some_and(|hit| hit.lib_id.is_empty() && hit.library.is_empty());
        let mut at = (chooser.cursor as i32 + by).clamp(0, last);
        while heading(at) && (0..=last).contains(&(at + by.signum())) {
            at += by.signum();
        }
        if !heading(at) {
            chooser.cursor = at as usize;
        }
    }
    refresh_preview(s);
}

pub fn pick(s: &mut State, index: Option<usize>) {
    let Some(chooser) = s.chooser.as_mut() else { return };
    if let Some(index) = index {
        chooser.cursor = index;
    }
    if let Some(at) = super::chooser_online::selected(chooser) {
        super::chooser_online::activate(s, at);
        return;
    }
    let Some(lib_id) = chooser.hit().map(|hit| hit.lib_id.clone()) else { return };
    if lib_id.is_empty() && (chooser.footprints || chooser.grouped()) {
        let nickname = chooser.hit().map(|hit| hit.library.clone()).unwrap_or_default();
        if !nickname.is_empty() {
            toggle_library(s, &nickname);
        }
        return;
    }
    if chooser.footprints {
        s.tools.footprint_history.retain(|id| *id != lib_id);
        s.tools.footprint_history.insert(0, lib_id.clone());
        s.tools.footprint_history.truncate(FOOTPRINT_HISTORY);
    }
    let Some(chooser) = s.chooser.as_mut() else { return };
    if let Some(field) = chooser.for_field {
        s.chooser = None;
        if let Some(form) = s.palette.form.as_mut() {
            form.fill(field, &lib_id);
        }
        return;
    }
    if chooser.footprints {
        s.chooser = None;
        tools::footprint_chosen(s, lib_id);
        return;
    }
    let (power, unfold) = (chooser.power, chooser.unfold.as_ref().map(|unfold| (unfold.bus, unfold.at)));
    let block = chooser.blocks.as_ref().map(|blocks| blocks.sheet);
    let (keep, all_units) = (chooser.keep, chooser.all_units);
    let unit = chooser.hit().map(|hit| hit.unit).filter(|&unit| unit > 0);
    s.chooser = None;
    match (unfold, block) {
        (Some((bus, at)), _) => tools::start_unfold(s, bus, lib_id, at),
        (_, Some(_)) if s.ui.view == View::Board => tools::start_board_block(s, lib_id, false),
        (_, Some(sheet)) => tools::start_block(s, lib_id, sheet),
        _ => {
            s.tools.symbol_history.retain(|id| *id != lib_id);
            s.tools.symbol_history.insert(0, lib_id.clone());
            tools::start_symbol_place_chosen(s, lib_id, power, keep, all_units, unit);
        }
    }
}

fn rows(s: &State, chooser: &Chooser) -> El {
    let c = &s.theme.c;
    let shown = SHOWN.saturating_sub(chooser.online.list_rows_taken()).max(1);
    let first = chooser.cursor.min(chooser.hits.len().saturating_sub(1)).saturating_sub(shown - 1);
    let columns = super::chooser_columns::shown(s, chooser);
    let with_description = columns.iter().any(|name| name == "Description");
    let repeated = repeated_names(chooser);
    let list = chooser.hits.iter().enumerate().skip(first).take(shown).map(|(i, hit)| {
        let lit = i == chooser.cursor;
        let header = hit.lib_id.is_empty() && hit.library.is_empty() && chooser.tree();
        let library = (chooser.browsing() || chooser.grouped()) && hit.lib_id.is_empty() && !hit.library.is_empty();
        let member = chooser.browsing() && !library;
        let base = row()
            .key(format!("chooser-row-{i}"))
            .h(space::ROW_H)
            .px(8.0)
            .gap(8.0)
            .items_center()
            .radius(radius::ROW)
            .motion(motion::FAST)
            .cursor(Cursor::Pointer)
            .fill(if lit { c.accent_wash } else { rune::Color::TRANSPARENT })
            .on_press(move |s: &mut State| pick(s, Some(i)));
        let base = if chooser.browsing() { base.on_secondary_press(|s: &mut State, at, _| super::palette::menu::open_tree_menu(s, [at.x, at.y], None, None)) } else { base };
        if header {
            return base.cursor(Cursor::Default).child(el().grow(1.0).min_w(0.0).child(text(hit.name.clone()).font(ty::LABEL_STRONG).color(c.ink_muted).truncate()));
        }
        if library {
            let chevron = icon(if hit.pins == 1 { &glyphs::CHEVRON_DOWN } else { &glyphs::CARET_RIGHT }, 12.0).color(c.ink_muted);
            return base.child(chevron).child(el().grow(1.0).min_w(0.0).child(text(hit.name.clone()).font(ty::LABEL_STRONG).color(c.ink).truncate()));
        }
        let units = if chooser.symbols() { s.engine.as_ref().map_or(0, |engine| units_of(engine.libraries(), hit)) } else { 0 };
        let lead = chooser.symbols().then(|| {
            let cell = el().w(16.0).h(16.0).center();
            if hit.unit > 0 {
                return el().w(16.0).h(16.0);
            }
            if units < 2 {
                return cell;
            }
            let (id, open) = (hit.lib_id.clone(), chooser.units_open.contains(&hit.lib_id));
            cell.key(format!("chooser-units-{i}")).cursor(Cursor::Pointer).role("button").label(if open { "Hide units" } else { "Show units" }).on_press(move |s: &mut State| toggle_units(s, &id)).child(icon(if open { &glyphs::CHEVRON_DOWN } else { &glyphs::CARET_RIGHT }, 12.0).color(c.ink_muted))
        });
        let count = (hit.pins > 0 && hit.unit == 0 && chooser.unfold.is_none() && chooser.blocks.is_none()).then(|| {
            let noun = match (chooser.footprints, hit.pins == 1) {
                (true, true) => "pad",
                (true, false) => "pads",
                (false, true) => "pin",
                (false, false) => "pins",
            };
            el().w(56.0).justify_end().child(text(format!("{} {noun}", hit.pins)).font(ty::FIGURE).color(c.ink_muted))
        });
        base.pl(if member || chooser.grouped() { 28.0 } else { 8.0 })
            .children(lead)
            .child(el().w(if chooser.unfold.is_some() { 130.0 } else { 200.0 }).child(marked_name(&hit.name, &chooser.filter.text, c).font(if lit { ty::LABEL_STRONG } else { ty::LABEL }).truncate_middle().help_when_truncated(hit.name.clone())))
            .child(el().grow(1.0).min_w(0.0).child(text(if chooser.unfold.is_some() || (with_description && (member || !chooser.browsing())) { described(hit, repeated.contains(hit.name.as_str())) } else if member { String::new() } else { hit.library.clone() }).font(ty::LABEL).color(c.ink_muted).truncate()))
            .children(count)
    });
    let header = (super::chooser_columns::configurable(chooser) && !(chooser.hits.is_empty() && chooser.online.rows() > 0)).then(|| {
        let name_w = el().w(200.0).child(text("Item").font(ty::LABEL).color(c.ink_muted));
        let header = row().key("chooser-header").h(space::ROW_H).px(8.0).gap(8.0).items_center().on_secondary_press(|s: &mut State, at, _| super::chooser_columns::menu(s, [at.x, at.y])).child(name_w);
        if with_description { header.child(el().grow(1.0).min_w(0.0).child(text("Description").font(ty::LABEL).color(c.ink_muted))) } else { header.child(el().grow(1.0)) }
    });
    col().key("chooser-rows").gap(2.0).children(header).children(list).children(super::chooser_online::section(s, chooser))
}

fn repeated_names(chooser: &Chooser) -> std::collections::HashSet<&str> {
    let (mut seen, mut repeated) = (std::collections::HashSet::new(), std::collections::HashSet::new());
    if chooser.tree() || chooser.unfold.is_some() {
        return repeated;
    }
    for hit in chooser.hits.iter().filter(|hit| hit.unit == 0 && !hit.lib_id.is_empty()) {
        if !seen.insert(hit.name.as_str()) {
            repeated.insert(hit.name.as_str());
        }
    }
    repeated
}

fn described(hit: &SearchHit, repeated: bool) -> String {
    match (repeated && !hit.library.is_empty(), hit.description.is_empty()) {
        (false, _) => hit.description.clone(),
        (true, true) => hit.library.clone(),
        (true, false) => format!("{}: {}", hit.library, hit.description),
    }
}

pub(super) fn marks(name: &str, filter: &str) -> Vec<(usize, usize)> {
    let lowered = name.to_lowercase();
    if lowered.len() != name.len() {
        return Vec::new();
    }
    let mut marks: Vec<(usize, usize)> = filter.split_whitespace().map(str::to_lowercase).filter_map(|word| lowered.find(&word).map(|at| (at, at + word.len()))).collect();
    marks.sort_unstable();
    marks
}

fn marked_name(name: &str, filter: &str, c: &crate::theme::Colors) -> El {
    let spans = marks(name, filter).into_iter().map(|(start, end)| rune::Span { start: start as u32, end: end as u32, color: Some(c.accent), ..rune::Span::default() }).collect();
    rune::rich(name.to_owned(), spans).font(ty::LABEL).color(c.ink)
}

fn buttons(s: &State, chooser: &Chooser) -> El {
    let k = kit(&s.theme.c);
    let keep = Checkbox::new(chooser.keep).label("Place repeated copies").on_toggle(|s: &mut State| flip(s, true)).build(&k).key("chooser-keep").help("Keep the symbol selected for subsequent clicks.");
    let units = Checkbox::new(chooser.all_units).label("Place all units").on_toggle(|s: &mut State| flip(s, false)).build(&k).key("chooser-all-units").help("Sequentially place all units of the symbol.");
    let cancel = Button::new("Cancel").variant(ButtonVariant::Neutral).on_press(|s: &mut State| close(s)).build(&k).key("chooser-cancel");
    let online = super::chooser_online::action(chooser);
    let (label, enabled) = online.unwrap_or(("OK", chooser.hit().is_some_and(|hit| !hit.lib_id.is_empty())));
    let help = if online.is_some() { "Wait for LCSC, or press Esc to cancel." } else { "Choose a symbol in the list first." };
    let ok = Button::new(label).variant(ButtonVariant::Submit).disabled(!enabled).help(help).on_press(|s: &mut State| pick(s, None)).build(&k).key("chooser-ok");
    row().key("chooser-buttons").h(space::CONTROL).px(8.0).gap(24.0).items_center().child(keep).child(units).child(spacer()).child(cancel).child(ok)
}

pub fn flip(s: &mut State, keep: bool) {
    if let Some(chooser) = s.chooser.as_mut() {
        if keep {
            chooser.keep = !chooser.keep;
        } else {
            chooser.all_units = !chooser.all_units;
        }
    }
}

fn tab(key: &'static str, label: &'static str, on: bool, three: bool, c: &crate::theme::Colors) -> El {
    row().key(key)
        .h(24.0)
        .px(10.0)
        .items_center()
        .radius(radius::ROW)
        .fill(if on { c.active } else { rune::Color::TRANSPARENT })
        .border(0.5, if on { c.edge } else { c.rule })
        .hover(c.hover).press(c.pressed)
        .cursor(Cursor::Pointer)
        .focusable(true)
        .role("tab")
        .checked(on)
        .on_press_tx(move |s: &mut State, tx| {
            tx.instant();
            show_3d(s, three);
        })
        .child(text(label).font(ty::LABEL_STRONG).color(if on { c.ink } else { c.ink_muted }))
}

pub fn show_3d(s: &mut State, on: bool) {
    if let Some(chooser) = s.chooser.as_mut() {
        chooser.tab3d = on;
    }
    refresh_preview(s);
}

fn preview(s: &State, chooser: &Chooser) -> El {
    if let Some(online) = super::chooser_online::preview(s, chooser, PREVIEW_W, PREVIEW_H) {
        return online;
    }
    let c = &s.theme.c;
    let hit = chooser.hit();
    let preview3d = &s.viewer3d.preview;
    let shows_model = chooser.footprints && chooser.tab3d && preview3d.built.is_some() && hit.is_some_and(|hit| hit.lib_id == preview3d.lib_id);
    let none_selected = (chooser.footprints && !chooser.tab3d && !chooser.drawn && !chooser.footprint_status.is_empty()).then(|| text(chooser.footprint_status).font(ty::LABEL).color(c.ink_muted).wrap());
    let note = (chooser.footprints && chooser.tab3d && !shows_model).then(|| {
        let words = match (&preview3d.failed, preview3d.building()) {
            (Some(message), _) => message.clone(),
            (None, true) => "Building the 3D view".to_owned(),
            (None, false) => "Choose a footprint to see it in 3D".to_owned(),
        };
        text(words).font(ty::LABEL).color(c.ink_muted).wrap()
    });
    let well = el()
        .key("chooser-preview")
        .w(PREVIEW_W)
        .h(PREVIEW_H)
        .radius(radius::ROW)
        .fill(c.well)
        .clip_rounded(radius::ROW)
        .center()
        .children(if chooser.tab3d && chooser.footprints { shows_model.then(|| super::viewer3d::preview::slot()) } else { chooser.drawn.then(|| rune::effect(CANVAS_MARK + PREVIEW as u32).w_full().h_full()) })
        .children(note)
        .children(none_selected)
        .children((chooser.symbols() && !chooser.drawn && !chooser.symbol_status.is_empty()).then(|| text(chooser.symbol_status.clone()).font(ty::LABEL).color(c.ink_muted).wrap()));
    let footprint_well = (chooser.symbols() && s.ui.eeschema.appearance_footprint_preview).then(|| {
        el().key("chooser-footprint-preview")
            .w(PREVIEW_W)
            .h(FOOTPRINT_H)
            .radius(radius::ROW)
            .fill(c.well)
            .clip_rounded(radius::ROW)
            .center()
            .children(chooser.footprint_drawn.then(|| rune::effect(CANVAS_MARK + PREVIEW_FOOTPRINT as u32).w_full().h_full()))
            .children((!chooser.footprint_drawn && !chooser.footprint_status.is_empty()).then(|| text(chooser.footprint_status).font(ty::LABEL).color(c.ink_muted).wrap()))
    });
    let pins = hit.map(|hit| if hit.pins == 0 { String::new() } else { format!(" · {} {}", hit.pins, if hit.pins == 1 { "pin" } else { "pins" }) }).unwrap_or_default();
    let line = |label: &'static str, value: String| {
        col()
            .gap(1.0)
            .child(text(label).font(ty::LABEL).color(c.ink_muted))
            .child(text(value).font(ty::LABEL).color(c.ink).wrap())
    };
    let tabs = chooser.footprints.then(|| {
        row().gap(6.0).child(tab("chooser-tab-2d", "Footprint", !chooser.tab3d, false, c)).child(tab("chooser-tab-3d", "3D", chooser.tab3d, true, c))
    });
    let mut details = col().key("chooser-detail").gap(8.0).w(PREVIEW_W).children(tabs).child(well).children(footprint_well);
    if let Some(hit) = hit {
        details = details.child(col().gap(1.0).child(text(hit.name.clone()).font(ty::LABEL_STRONG).color(c.ink).wrap()).child(text(format!("{}{pins}", hit.lib_id)).font(ty::LABEL).color(c.ink_muted).wrap()));
        if !hit.description.is_empty() {
            details = details.child(line("Description", hit.description.clone()));
        }
        if !hit.keywords.is_empty() {
            details = details.child(line("Keywords", hit.keywords.clone()));
        }
        if !chooser.footprint.is_empty() {
            details = details.child(line("Footprint", chooser.footprint.clone()));
        }
    }
    details
}

fn detail(s: &State, chooser: &Chooser) -> El {
    let c = &s.theme.c;
    let filter = chooser.filter.text.trim();
    let line = match (chooser.hit(), filter.is_empty()) {
        (Some(hit), _) if chooser.unfold.is_some() => format!("{} · a wire and a label of this name, from the bus", hit.lib_id),
        (Some(_), _) if chooser.browsing() => "Open a library to see its footprints, or type a name, a package such as 0603, or a keyword.".to_owned(),
        (Some(_), _) if chooser.grouped() => "Open a library to see its symbols, or type a name, a value such as 10k, or a keyword.".to_owned(),
        (_, false) if loading(s) => "Loading the libraries: the list completes when they are loaded.".to_owned(),
        (Some(_), _) if chooser.total > SHOWN => format!("{} more match; type to narrow the list.", chooser.total - SHOWN),
        (Some(_), _) => String::new(),
        (None, true) if chooser.footprints => "Type a name, a package such as 0603, or a keyword.".to_owned(),
        (None, true) => "Type a name, a value such as 10k, or a keyword.".to_owned(),
        (None, false) if chooser.online.rows() > 0 && chooser.hits.is_empty() => format!("\u{201c}{filter}\u{201d} is not in your libraries."),
        (None, false) if chooser.online.rows() > 0 => String::new(),
        (None, false) if chooser.footprints => format!("No footprint matches \u{201c}{filter}\u{201d}. The search reads names, descriptions and keywords."),
        (None, false) => format!("No symbol matches \u{201c}{filter}\u{201d}. The search reads names, descriptions and keywords."),
    };
    col().key("chooser-note").px(8.0).pt(8.0).child(text(line).font(ty::LABEL).color(c.ink_muted).wrap())
}

pub fn view(s: &State, window_h: f32) -> Option<El> {
    let chooser = s.chooser.as_ref()?;
    let c = &s.theme.c;
    let input = text_input(&chooser.filter, ty::BODY).color(c.ink)
        .key(FILTER)
        .label(if chooser.unfold.is_some() { "Filter members" } else if chooser.blocks.is_some() { "Filter design blocks" } else if chooser.footprints { "Filter footprints" } else { "Filter symbols" })
        .single_line()
        .autofocus()
        .grow(1.0)
        .min_w(0.0)
        .placeholder(if chooser.unfold.is_some() { "Filter members" } else if chooser.blocks.is_some() { "Search design blocks" } else if chooser.footprints { "Search footprints, or paste an LCSC number" } else if chooser.power { "Search symbols" } else { "Search symbols, or paste an LCSC number" }, c.ink_muted)
        .caret(c.accent, c.accent_wash)
        .on_edit(edit_access(|s: &mut State| &mut s.chooser.as_mut().expect("the chooser is open while its input shows").filter))
        .on_input_change(|s: &mut State, _| search_again(s))
        .on_input_key(|s: &mut State, ev, tx| match ev.key {
            Key::Down | Key::Up => {
                step(s, if ev.key == Key::Down { 1 } else { -1 });
                true
            }
            Key::Enter => {
                tx.instant();
                pick(s, None);
                true
            }
            Key::Escape => {
                tx.instant();
                if s.chooser.as_ref().is_some_and(|chooser| chooser.columns.is_some()) {
                    super::chooser_columns::cancel(s);
                } else if !super::chooser_online::cancel(s) {
                    close(s);
                }
                true
            }
            _ => false,
        });
    let title = match (&chooser.unfold, &chooser.blocks, chooser.power) {
        (Some(_), _, _) => "Unfold from bus",
        (_, Some(blocks), _) if blocks.sheet => "Draw sheet from design block",
        (_, Some(_), _) => "Place design block",
        (None, None, _) if chooser.footprints => if chooser.for_field.is_some() { "Choose footprint" } else { "Place footprint" },
        (None, None, true) => "Choose Power Symbol",
        (None, None, false) => "Choose Symbol",
    };
    let title = title.to_owned();
    let loaded = chooser.symbols().then(|| {
        let digits = s.engine.as_ref().map_or(0, |engine| engine.libraries().loaded_symbol_count()).to_string();
        let grouped: Vec<&str> = digits.as_bytes().rchunks(3).rev().map(|group| std::str::from_utf8(group).unwrap_or_default()).collect();
        text(format!("{} symbols", grouped.join(","))).font(ty::FIGURE).color(c.ink_muted)
    });
    let field = row().h(space::CONTROL).px(8.0).gap(8.0).items_center().radius(radius::ROW).fill(c.well).child(icon(&glyphs::SEARCH, 14.0).color(c.ink_muted)).child(input);
    let sheet = col()
        .key("chooser")
        .w(if chooser.unfold.is_some() { WIDTH } else { WIDTH_WITH_PREVIEW })
        .padding(radius::SHEET_INSET)
        .gap(6.0)
        .fill(c.raised)
        .radius(radius::SHEET)
        .border(0.5, c.edge)
        .shadow(24.0, 64.0, c.shadow)
        .role("dialog")
        .label(title.clone())
        .child(row().h(space::CONTROL).px(8.0).items_center().child(text(title).font(ty::LABEL_STRONG).color(c.ink)).child(spacer()).children(loaded))
        .children(chooser.columns.is_none().then_some(field))
        .child(if let Some(form) = &chooser.columns {
            row().min_h(BODY_MIN_H).child(super::chooser_columns::view(s, form))
        } else if chooser.unfold.is_some() {
            col().gap(0.0).child(rows(s, chooser)).child(detail(s, chooser))
        } else {
            row().gap(16.0).items_start().min_h(BODY_MIN_H).child(col().grow(1.0).min_w(0.0).child(rows(s, chooser)).child(detail(s, chooser))).child(preview(s, chooser))
        })
        .children(chooser.symbols().then(|| buttons(s, chooser)));
    Some(
        el().key("chooser-scrim")
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .fill(c.scrim)
            .modal_tx(true, |s: &mut State, tx| {
                tx.instant();
                close(s);
            })
            .child(el().w_full().pt((window_h * 0.14).max(48.0)).justify_center().items_start().child(sheet)),
    )
}

pub fn browse_scene(s: &mut State, nickname: &str) {
    if let Some(chooser) = s.chooser.as_mut() {
        chooser.filter = TextEdit::new("");
    }
    search_again(s);
    toggle_library(s, nickname);
    step(s, 3);
}

pub fn scene(s: &mut State, text: &str, power: bool) {
    s.set_view(View::Schematic);
    open(s, power);
    if let Some(chooser) = s.chooser.as_mut() {
        chooser.filter = TextEdit::new(text);
    }
    search_again(s);
}

pub fn tree_scene(s: &mut State, nickname: &str) {
    scene(s, "", false);
    toggle_library(s, nickname);
    step(s, 2);
}

pub fn units_scene(s: &mut State) {
    scene(s, "LM358", false);
    toggle_units(s, "Amplifier_Operational:LM358");
    step(s, 2);
}

pub fn place_scene(s: &mut State, lib_id: &str, at: (i32, i32)) {
    s.set_view(View::Schematic);
    s.ui.pointer = None;
    tools::start_symbol_place(s, lib_id.to_owned(), false);
    tools::sheet_draw_scene_cursor(s, at);
}

pub fn make_blocks(s: &mut State) {
    s.set_view(View::Schematic);
    let path = s.engine.as_ref().and_then(|engine| engine.design().schematic().hierarchy.get(1).map(|sheet| sheet.path.as_string()));
    let Some(path) = path else { return };
    for (command, args) in [
        ("design_block.create_library", json!({ "path": "Blocks.kicad_blocks", "description": "Scene blocks", "overwrite": true })),
        ("design_block.save_sheet", json!({ "sheet": path, "library": "Blocks", "name": "Sockets", "description": "The sockets of the programmer", "keywords": "socket connector", "overwrite": true })),
    ] {
        s.engine_call(kelvin_engine::core::Call { command: command.into(), args });
    }
}

pub fn blocks_scene(s: &mut State) {
    make_blocks(s);
    open_blocks(s, false);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hit(library: &str, name: &str, description: &str) -> SearchHit {
        SearchHit { lib_id: format!("{library}:{name}"), library: library.into(), name: name.into(), description: description.into(), keywords: String::new(), score: 0, exact: false, unit: 0, pins: 2 }
    }

    #[test]
    fn rows_of_one_name_from_two_libraries_name_their_library_and_other_rows_stay_as_they_were() {
        let mut chooser = Chooser::new(false);
        chooser.filter = TextEdit::new("c");
        chooser.hits = vec![hit("Device", "C", "Unpolarized capacitor"), hit("pic_programmer", "C", ""), hit("Device", "C_Small", "Unpolarized capacitor, small symbol")];
        let repeated = repeated_names(&chooser);
        assert_eq!(repeated, std::collections::HashSet::from(["C"]));
        let rows: Vec<String> = chooser.hits.iter().map(|hit| described(hit, repeated.contains(hit.name.as_str()))).collect();
        assert_eq!(rows, ["Device: Unpolarized capacitor", "pic_programmer", "Unpolarized capacitor, small symbol"]);
        chooser.filter = TextEdit::new("");
        assert!(repeated_names(&chooser).is_empty(), "the tree under library headers names its library already");
    }
}
