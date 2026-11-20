// Port of KiCad 10.0.8 eeschema/dialogs/dialog_symbol_chooser.cpp over the engine's library search: the dialog that
// the Place Symbols and Place Power Symbols tools open first.

use kelvin_engine::geom::V2;
use kelvin_engine::kiid::Kiid;
use kelvin_engine::library::search::{SearchHit, search};
use kelvin_engine::library::LibraryKind;
use rune::{Cursor, El, Key, TextEdit, col, edit_access, el, icon, row, spacer, text, text_input};
use rune_kit::glyphs;
use serde_json::json;

use super::palette::form::sheet_of;
use super::{State, View, tools};
use crate::theme::{motion, radius, space, text as ty};

const FILTER: &str = "chooser-filter";
const LIMIT: usize = 40;
const SHOWN: usize = 9;
const WIDTH: f32 = 560.0;

pub struct Chooser {
    pub filter: TextEdit,
    pub hits: Vec<SearchHit>,
    pub total: usize,
    pub cursor: usize,
    pub power: bool,
    pub unfold: Option<Unfold>,
}

pub struct Unfold {
    pub bus: Kiid,
    pub at: V2,
    pub members: Vec<SearchHit>,
}

impl Chooser {
    fn new(power: bool) -> Chooser {
        let start = if power { "power " } else { "" };
        Chooser { filter: TextEdit::new(start), hits: Vec::new(), total: 0, cursor: 0, power, unfold: None }
    }

    pub fn hit(&self) -> Option<&SearchHit> {
        self.hits.get(self.cursor)
    }
}

pub fn open(s: &mut State, power: bool) {
    if s.ui.view != View::Schematic || s.engine.is_none() {
        return;
    }
    tools::selection_tool(s);
    s.chooser = Some(Chooser::new(power));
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
        description: String::new(),
        keywords: String::new(),
        score: 0,
        exact: false,
        pins: 0,
    };
    let mut members = Vec::new();
    for entry in reply.iter().flat_map(|reply| reply["members"].as_array().into_iter().flatten()) {
        let nested = entry["members"].as_array().filter(|nested| !nested.is_empty());
        match nested {
            Some(nested) => members.extend(nested.iter().map(|sub| member(sub, entry["ui"].as_str().unwrap_or_default()))),
            None => members.push(member(entry, "")),
        }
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
    let (Some(chooser), Some(engine)) = (s.chooser.as_mut(), s.engine.as_ref()) else { return };
    let text = chooser.filter.text.trim().to_owned();
    if let Some(unfold) = &chooser.unfold {
        let wanted = text.to_lowercase();
        chooser.hits = unfold.members.iter().filter(|hit| hit.name.to_lowercase().contains(&wanted)).cloned().collect();
        chooser.total = chooser.hits.len();
    } else if text.is_empty() {
        chooser.hits.clear();
        chooser.total = 0;
    } else {
        let result = search(engine.libraries(), LibraryKind::Symbol, &text, LIMIT, None);
        chooser.hits = result.hits;
        chooser.total = result.total;
    }
    chooser.cursor = 0;
}

pub fn close(s: &mut State) {
    s.chooser = None;
}

fn step(s: &mut State, by: i32) {
    if let Some(chooser) = s.chooser.as_mut() {
        let last = chooser.hits.len().saturating_sub(1) as i32;
        chooser.cursor = (chooser.cursor as i32 + by).clamp(0, last) as usize;
    }
}

pub fn pick(s: &mut State, index: Option<usize>) {
    let Some(chooser) = s.chooser.as_mut() else { return };
    if let Some(index) = index {
        chooser.cursor = index;
    }
    let Some(lib_id) = chooser.hit().map(|hit| hit.lib_id.clone()) else { return };
    let (power, unfold) = (chooser.power, chooser.unfold.as_ref().map(|unfold| (unfold.bus, unfold.at)));
    s.chooser = None;
    match unfold {
        Some((bus, at)) => tools::start_unfold(s, bus, lib_id, at),
        None => tools::start_symbol_place(s, lib_id, power),
    }
}

fn rows(s: &State, chooser: &Chooser) -> El {
    let c = &s.theme.c;
    let list = chooser.hits.iter().take(SHOWN).enumerate().map(|(i, hit)| {
        let lit = i == chooser.cursor;
        row()
            .key(format!("chooser-row-{i}"))
            .h(space::ROW_H)
            .px(8.0)
            .gap(8.0)
            .items_center()
            .radius(radius::ROW)
            .motion(motion::FAST)
            .cursor(Cursor::Pointer)
            .fill(if lit { c.accent_wash } else { rune::Color::TRANSPARENT })
            .on_press(move |s: &mut State| pick(s, Some(i)))
            .child(el().w(130.0).child(text(hit.name.clone()).font(if lit { ty::LABEL_STRONG } else { ty::LABEL }).color(c.ink).truncate()))
            .child(el().w(170.0).child(text(hit.library.clone()).font(ty::LABEL).color(c.ink_muted).truncate()))
            .child(el().grow(1.0).min_w(0.0).child(text(hit.description.clone()).font(ty::LABEL).color(c.ink_muted).truncate()))
    });
    col().key("chooser-rows").gap(2.0).children(list)
}

fn detail(s: &State, chooser: &Chooser) -> El {
    let c = &s.theme.c;
    let filter = chooser.filter.text.trim();
    let line = match (chooser.hit(), filter.is_empty()) {
        (Some(hit), _) if chooser.unfold.is_some() => format!("{} · a wire and a label of this name, from the bus", hit.lib_id),
        (Some(hit), _) => {
            let more = if chooser.total > chooser.hits.len() { format!(" · {} more match", chooser.total - chooser.hits.len().min(SHOWN)) } else { String::new() };
            format!("{} · {} {}{more}", hit.lib_id, hit.pins, if hit.pins == 1 { "pin" } else { "pins" })
        }
        (None, true) => "Type a name, a value such as 10k, or a keyword.".to_owned(),
        (None, false) => format!("No symbol matches \u{201c}{filter}\u{201d}. The search reads names, descriptions and keywords."),
    };
    let keywords = chooser.hit().map(|hit| hit.keywords.clone()).filter(|k| !k.is_empty());
    col().key("chooser-detail").px(8.0).pt(8.0).gap(2.0).child(text(line).font(ty::LABEL).color(c.ink_muted).wrap()).children(keywords.map(|k| text(k).font(ty::LABEL).color(c.ink_muted).truncate()))
}

pub fn view(s: &State, window_h: f32) -> Option<El> {
    let chooser = s.chooser.as_ref()?;
    let c = &s.theme.c;
    let input = text_input(&chooser.filter, ty::BODY)
        .key(FILTER)
        .label(if chooser.unfold.is_some() { "Filter members" } else { "Filter symbols" })
        .single_line()
        .autofocus()
        .grow(1.0)
        .min_w(0.0)
        .placeholder(if chooser.unfold.is_some() { "Filter members" } else { "Search symbols" }, c.ink_muted)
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
                close(s);
                true
            }
            _ => false,
        });
    let title = match (&chooser.unfold, chooser.power) {
        (Some(_), _) => "Unfold from bus",
        (None, true) => "Place power symbol",
        (None, false) => "Place symbol",
    };
    let field = row().h(space::CONTROL).px(8.0).gap(8.0).items_center().radius(radius::ROW).fill(c.well).child(icon(&glyphs::SEARCH, 14.0).color(c.ink_muted)).child(input);
    let sheet = col()
        .key("chooser")
        .w(WIDTH)
        .padding(radius::SHEET_INSET)
        .gap(6.0)
        .fill(c.raised)
        .radius(radius::SHEET)
        .border(0.5, c.edge)
        .shadow(24.0, 64.0, c.shadow)
        .role("dialog")
        .label(title)
        .child(row().h(space::CONTROL).px(8.0).items_center().child(text(title).font(ty::LABEL_STRONG).color(c.ink)).child(spacer()))
        .child(field)
        .child(rows(s, chooser))
        .child(detail(s, chooser));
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

pub fn scene(s: &mut State, text: &str, power: bool) {
    s.set_view(View::Schematic);
    open(s, power);
    if let Some(chooser) = s.chooser.as_mut() {
        chooser.filter = TextEdit::new(text);
    }
    search_again(s);
}

pub fn place_scene(s: &mut State, lib_id: &str, at: (i32, i32)) {
    s.set_view(View::Schematic);
    s.ui.pointer = None;
    tools::start_symbol_place(s, lib_id.to_owned(), false);
    tools::sheet_draw_scene_cursor(s, at);
}
