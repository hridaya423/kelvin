// Port of KiCad 10.0.8 eeschema/sync_sheet_pin/dialog_sync_sheet_pins.cpp and panel_sync_sheet_pins.cpp: one page for each
// sheet, with the hierarchical labels that have no sheet pin, the sheet pins that have no label, and the pairs; the
// buttons change the design at once.

use std::collections::BTreeSet;

use kelvin_engine::core::Call;
use kelvin_engine::kiid::Kiid;
use kelvin_engine::sch::screen::SchItem;
use rune::{Cursor, El, ScrollSpec, col, el, row, spacer, text};
use serde_json::{Value, json};

use super::State;
use crate::theme::{motion, radius, space, text as ty};

const WIDTH: f32 = 720.0;

#[derive(Clone)]
pub struct Entry {
    pub id: Kiid,
    pub text: String,
    pub shape: String,
}

pub struct Pair {
    pub label: Entry,
    pub pin: Entry,
}

pub struct Page {
    pub sheet: Kiid,
    pub name: String,
    pub file: String,
    pub matched: Vec<Pair>,
    pub broken: Vec<(Kiid, Kiid)>,
    pub labels: Vec<Entry>,
    pub pins: Vec<Entry>,
    pub labels_on: BTreeSet<usize>,
    pub pins_on: BTreeSet<usize>,
    pub pairs_on: BTreeSet<usize>,
}

pub struct Placing {
    pub sheet: Kiid,
    pub templates: Vec<(String, String)>,
    pub pins: bool,
}

pub struct Dialog {
    pub pages: Vec<Page>,
    pub page: usize,
    pub placing: Option<Placing>,
}

fn entries(reply: &Value, key: &str) -> Vec<Entry> {
    reply[key]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|entry| {
            Some(Entry {
                id: Kiid::parse(entry["id"].as_str()?)?,
                text: entry["text"].as_str().unwrap_or_default().to_owned(),
                shape: entry["shape"].as_str().unwrap_or("input").to_owned(),
            })
        })
        .collect()
}

fn load(s: &State, sheet: Kiid, broken: &[(Kiid, Kiid)]) -> Option<Page> {
    let engine = s.engine.as_ref()?;
    let reply = engine.query("sheet.pin_sync", &json!({ "id": sheet.to_string() })).ok()?;
    let design = engine.design();
    let (doc, _) = design.find_one(sheet).ok()?;
    let (name, file) = design.screen(doc).items.iter().find_map(|item| match item {
        SchItem::Sheet(found) if found.uuid == sheet => Some((found.name().to_owned(), found.file_name().to_owned())),
        _ => None,
    })?;
    let mut labels = entries(&reply, "labels");
    let mut pins = entries(&reply, "pins");
    let mut matched = Vec::new();
    let mut kept = Vec::new();
    for pair in reply["matched"].as_array().into_iter().flatten() {
        let (Some(label), Some(pin)) = (pair["label"].as_str().and_then(Kiid::parse), pair["pin"].as_str().and_then(Kiid::parse)) else { continue };
        let text = pair["text"].as_str().unwrap_or_default().to_owned();
        let shape = pair["shape"].as_str().unwrap_or("input").to_owned();
        let pair = Pair { label: Entry { id: label, text: text.clone(), shape: shape.clone() }, pin: Entry { id: pin, text, shape } };
        if broken.contains(&(label, pin)) {
            labels.push(pair.label);
            pins.push(pair.pin);
            kept.push((label, pin));
        } else {
            matched.push(pair);
        }
    }
    Some(Page { sheet, name, file, matched, broken: kept, labels, pins, labels_on: BTreeSet::new(), pins_on: BTreeSet::new(), pairs_on: BTreeSet::new() })
}

pub fn open(s: &mut State, sheets: &[Kiid]) {
    let pages: Vec<Page> = sheets.iter().filter_map(|sheet| load(s, *sheet, &[])).collect();
    if pages.is_empty() {
        s.toast("Sync Sheet Pins", "Select a hierarchical sheet first.", false);
        return;
    }
    s.sheet_sync = Some(Dialog { pages, page: 0, placing: None });
}

pub fn open_selected(s: &mut State) {
    let selected = s.shown_selection();
    let sheets = sheets_of(s, |id| selected.contains(&id));
    open(s, &sheets);
}

pub fn open_all(s: &mut State) {
    let sheets = sheets_of(s, |_| true);
    open(s, &sheets);
}

fn sheets_of(s: &State, wanted: impl Fn(Kiid) -> bool) -> Vec<Kiid> {
    let Some(sheets) = s.sheets.as_ref() else { return Vec::new() };
    let Some(engine) = s.engine.as_ref() else { return Vec::new() };
    let design = engine.design();
    sheets
        .items
        .iter()
        .map(|item| item.uuid)
        .filter(|id| wanted(*id))
        .filter(|id| design.find_one(*id).is_ok_and(|(doc, _)| design.screen(doc).items.iter().any(|item| matches!(item, SchItem::Sheet(sheet) if sheet.uuid == *id))))
        .collect()
}

pub fn close(s: &mut State) {
    s.sheet_sync = None;
}

fn begin(s: &mut State, sheet: Kiid, templates: Vec<(String, String)>, pins: bool) {
    use super::tools::{Active, SheetDrawKind, start_sheet_draw};
    let Some(sheets) = s.sheets.as_ref() else { return };
    let target = if pins { sheets.holder_of(sheet) } else { sheets.entry_of(sheet) };
    if templates.is_empty() {
        return;
    }
    let Some(target) = target else { return };
    s.go_to_sheet(target);
    start_sheet_draw(s, if pins { SheetDrawKind::SheetPin } else { SheetDrawKind::HierLabel });
    if matches!(s.tools.active, Some(Active::SheetDraw(_)))
        && let Some(dialog) = s.sheet_sync.as_mut()
    {
        dialog.placing = Some(Placing { sheet, templates, pins });
    }
}

pub fn template(s: &State, pins: bool) -> Option<(Kiid, String, String)> {
    let placing = s.sheet_sync.as_ref()?.placing.as_ref().filter(|placing| placing.pins == pins)?;
    let (name, shape) = placing.templates.first()?;
    Some((placing.sheet, name.clone(), shape.clone()))
}

pub fn placed(s: &mut State) {
    let Some(placing) = s.sheet_sync.as_mut().and_then(|dialog| dialog.placing.as_mut()) else { return };
    placing.templates.remove(0);
    if placing.templates.is_empty() {
        s.tools.active = None;
        end_placement(s);
    }
}

pub fn end_placement(s: &mut State) {
    if s.sheet_sync.as_mut().and_then(|dialog| dialog.placing.take()).is_some() {
        refresh(s);
    }
}

fn refresh(s: &mut State) {
    let Some(dialog) = s.sheet_sync.take() else { return };
    let page = dialog.page;
    let pages: Vec<Page> = dialog.pages.iter().filter_map(|old| load(s, old.sheet, &old.broken)).collect();
    s.sheet_sync = Some(Dialog { page: page.min(pages.len().saturating_sub(1)), pages, placing: None });
}

fn ids(entries: &[Entry], on: &BTreeSet<usize>) -> Vec<String> {
    on.iter().filter_map(|index| entries.get(*index)).map(|entry| entry.id.to_string()).collect()
}

pub fn toggle_label(s: &mut State, index: usize) {
    if let Some(page) = s.sheet_sync.as_mut().and_then(|dialog| dialog.pages.get_mut(dialog.page)) {
        if !page.labels_on.remove(&index) {
            page.labels_on.insert(index);
        }
    }
}

pub fn toggle_pin(s: &mut State, index: usize) {
    if let Some(page) = s.sheet_sync.as_mut().and_then(|dialog| dialog.pages.get_mut(dialog.page)) {
        if !page.pins_on.remove(&index) {
            page.pins_on.insert(index);
        }
    }
}

pub fn toggle_pair(s: &mut State, index: usize) {
    if let Some(page) = s.sheet_sync.as_mut().and_then(|dialog| dialog.pages.get_mut(dialog.page)) {
        if !page.pairs_on.remove(&index) {
            page.pairs_on.insert(index);
        }
    }
}

fn break_pairs(s: &mut State) {
    let Some(page) = s.sheet_sync.as_mut().and_then(|dialog| dialog.pages.get_mut(dialog.page)) else { return };
    let chosen = std::mem::take(&mut page.pairs_on);
    let (taken, kept): (Vec<(usize, Pair)>, Vec<(usize, Pair)>) = std::mem::take(&mut page.matched).into_iter().enumerate().partition(|(index, _)| chosen.contains(index));
    page.matched = kept.into_iter().map(|(_, pair)| pair).collect();
    for (_, pair) in taken {
        page.broken.push((pair.label.id, pair.pin.id));
        page.labels.push(pair.label);
        page.pins.push(pair.pin);
    }
}

pub fn goto(s: &mut State, index: usize) {
    if let Some(dialog) = s.sheet_sync.as_mut() {
        dialog.page = index.min(dialog.pages.len().saturating_sub(1));
    }
}

#[derive(Clone, Copy)]
pub enum Change {
    AddSheetPins,
    DeleteLabels,
    AddLabels,
    DeletePins,
    UseLabelAsTemplate,
    UsePinAsTemplate,
    BreakPairs,
}

pub fn apply(s: &mut State, change: Change) {
    if matches!(change, Change::BreakPairs) {
        return break_pairs(s);
    }
    let Some(page) = s.sheet_sync.as_ref().and_then(|dialog| dialog.pages.get(dialog.page)) else { return };
    let sheet = page.sheet.to_string();
    let mut reassociated = None;
    let calls: Vec<Call> = match change {
        Change::AddSheetPins | Change::AddLabels => {
            let pins = matches!(change, Change::AddSheetPins);
            let (entries, on) = if pins { (&page.labels, &page.labels_on) } else { (&page.pins, &page.pins_on) };
            let templates: Vec<(String, String)> = on.iter().filter_map(|index| entries.get(*index)).map(|entry| (entry.text.clone(), entry.shape.clone())).collect();
            let sheet = page.sheet;
            begin(s, sheet, templates, pins);
            return;
        }
        Change::DeleteLabels => vec![Call { command: "item.delete".into(), args: json!({ "ids": ids(&page.labels, &page.labels_on) }) }],
        Change::DeletePins => vec![Call { command: "item.delete".into(), args: json!({ "ids": ids(&page.pins, &page.pins_on) }) }],
        Change::BreakPairs => return,
        Change::UseLabelAsTemplate | Change::UsePinAsTemplate => {
            let (Some(label), Some(pin)) = (page.labels_on.first().and_then(|i| page.labels.get(*i)), page.pins_on.first().and_then(|i| page.pins.get(*i))) else { return };
            let template = if matches!(change, Change::UseLabelAsTemplate) { "label" } else { "pin" };
            reassociated = Some((label.id, pin.id));
            vec![Call { command: "sheet.sync_pin".into(), args: json!({ "id": sheet, "pin": pin.id.to_string(), "label": label.id.to_string(), "template": template }) }]
        }
    };
    if calls.iter().any(|call| call.args.get("ids").and_then(Value::as_array).is_some_and(Vec::is_empty) || call.args.get("pins").and_then(Value::as_array).is_some_and(Vec::is_empty)) {
        return;
    }
    for call in calls {
        s.engine_call(call);
    }
    if let (Some((label, pin)), Some(dialog)) = (reassociated, s.sheet_sync.as_mut()) {
        for page in &mut dialog.pages {
            page.broken.retain(|(broken_label, broken_pin)| *broken_label != label && *broken_pin != pin);
        }
    }
    refresh(s);
}

fn button(s: &State, key: &'static str, label: &'static str, enabled: bool, change: Change) -> El {
    let c = &s.theme.c;
    let button = row()
        .key(key)
        .h(space::ROW_H + 4.0)
        .px(10.0)
        .items_center()
        .justify_center()
        .radius(radius::ROW)
        .fill(c.well)
        .role("button")
        .label(label)
        .child(text(label).font(ty::LABEL).color(if enabled { c.ink } else { c.ink_muted }).truncate());
    if enabled {
        button.cursor(Cursor::Pointer).hover(c.hover).motion(motion::FAST).on_press(move |s: &mut State| apply(s, change))
    } else {
        button.opacity(0.5)
    }
}

fn pair_list(s: &State, pairs: &[Pair], on: &BTreeSet<usize>) -> El {
    let c = &s.theme.c;
    let rows = pairs.iter().enumerate().map(|(i, pair)| {
        let lit = on.contains(&i);
        row()
            .key(format!("sheet-sync-pair-{i}"))
            .h(space::ROW_H)
            .px(8.0)
            .gap(8.0)
            .items_center()
            .radius(radius::ROW)
            .motion(motion::FAST)
            .cursor(Cursor::Pointer)
            .role("checkbox")
            .checked(lit)
            .label(pair.label.text.clone())
            .fill(if lit { c.accent_wash } else { rune::Color::TRANSPARENT })
            .hover(c.hover)
            .on_press(move |s: &mut State| toggle_pair(s, i))
            .child(el().grow(1.0).min_w(0.0).child(text(pair.label.text.clone()).font(if lit { ty::LABEL_STRONG } else { ty::LABEL }).color(c.ink).truncate()))
            .child(text(pair.label.shape.replace('_', " ")).font(ty::LABEL).color(c.ink_muted))
    });
    let empty = pairs.is_empty().then(|| text("None").font(ty::LABEL).color(c.ink_muted));
    col().grow(1.0).min_w(0.0).gap(4.0).child(text("Matching sheet pins and hierarchical labels".to_owned()).font(ty::LABEL_STRONG).color(c.ink)).child(col().h(96.0).scroll(ScrollSpec { stick_bottom: false }).gap(2.0).children(rows).children(empty))
}

fn list(s: &State, title: &str, entries: &[Entry], on: &BTreeSet<usize>, labels: bool) -> El {
    let c = &s.theme.c;
    let rows = entries.iter().enumerate().map(|(i, entry)| {
        let lit = on.contains(&i);
        row()
            .key(format!("sheet-sync-{}-{i}", if labels { "label" } else { "pin" }))
            .h(space::ROW_H)
            .px(8.0)
            .gap(8.0)
            .items_center()
            .radius(radius::ROW)
            .motion(motion::FAST)
            .cursor(Cursor::Pointer)
            .role("checkbox")
            .checked(lit)
            .label(entry.text.clone())
            .fill(if lit { c.accent_wash } else { rune::Color::TRANSPARENT })
            .hover(c.hover)
            .on_press(move |s: &mut State| if labels { toggle_label(s, i) } else { toggle_pin(s, i) })
            .child(el().grow(1.0).min_w(0.0).child(text(entry.text.clone()).font(if lit { ty::LABEL_STRONG } else { ty::LABEL }).color(c.ink).truncate()))
            .child(text(entry.shape.replace('_', " ")).font(ty::LABEL).color(c.ink_muted))
    });
    let empty = entries.is_empty().then(|| text("None").font(ty::LABEL).color(c.ink_muted));
    col().grow(1.0).min_w(0.0).gap(4.0).child(text(title.to_owned()).font(ty::LABEL_STRONG).color(c.ink)).child(col().h(132.0).scroll(ScrollSpec { stick_bottom: false }).gap(2.0).children(rows).children(empty))
}

pub fn view(s: &State, window_h: f32) -> Option<El> {
    let dialog = s.sheet_sync.as_ref()?;
    if dialog.placing.is_some() {
        return None;
    }
    let page = dialog.pages.get(dialog.page)?;
    let c = &s.theme.c;
    let tabs = dialog.pages.iter().enumerate().map(|(i, other)| {
        let on = i == dialog.page;
        row()
            .key(format!("sheet-sync-page-{i}"))
            .h(24.0)
            .px(10.0)
            .items_center()
            .radius(radius::ROW)
            .cursor(Cursor::Pointer)
            .fill(if on { c.accent_wash } else { c.well })
            .on_press(move |s: &mut State| goto(s, i))
            .child(text(other.name.clone()).font(if on { ty::LABEL_STRONG } else { ty::LABEL }).color(c.ink))
    });
    let labels_chosen = !page.labels_on.is_empty();
    let pins_chosen = !page.pins_on.is_empty();
    let title = "Synchronize sheet pins and hierarchical labels";
    let summary = format!("Sheet file {}.", page.file);
    let pairs_chosen = !page.pairs_on.is_empty();
    let sheet = col()
        .key("sheet-sync")
        .w(WIDTH)
        .padding(radius::SHEET_INSET)
        .gap(8.0)
        .fill(c.raised)
        .radius(radius::SHEET)
        .border(0.5, c.edge)
        .shadow(24.0, 64.0, c.shadow)
        .role("dialog")
        .label(title)
        .child(col().px(8.0).py(4.0).gap(2.0).child(text(title).font(ty::LABEL_STRONG).color(c.ink)).child(text("Changes made in this dialog occur immediately, use Undo in each affected document to undo them.").font(ty::LABEL).color(c.ink_muted).wrap()))
        .children((dialog.pages.len() > 1).then(|| row().gap(6.0).px(8.0).children(tabs)))
        .child(row().px(8.0).child(text(summary).font(ty::LABEL).color(c.ink_muted)))
        .child(
            row()
                .px(8.0)
                .gap(12.0)
                .child(list(s, "Hierarchical labels without a sheet pin", &page.labels, &page.labels_on, true))
                .child(list(s, "Sheet pins without a hierarchical label", &page.pins, &page.pins_on, false)),
        )
        .child(
            row()
                .px(8.0)
                .gap(6.0)
                .child(button(s, "sheet-sync-add-pins", "Add Sheet Pins", labels_chosen, Change::AddSheetPins))
                .child(button(s, "sheet-sync-delete-labels", "Delete Hierarchical Labels", labels_chosen, Change::DeleteLabels))
                .child(spacer())
                .child(button(s, "sheet-sync-add-labels", "Add Hierarchical Labels", pins_chosen, Change::AddLabels))
                .child(button(s, "sheet-sync-delete-pins", "Delete Sheet Pins", pins_chosen, Change::DeletePins)),
        )
        .child(row().px(8.0).gap(6.0).items_end().child(pair_list(s, &page.matched, &page.pairs_on)).child(button(s, "sheet-sync-break-pairs", "Break association", pairs_chosen, Change::BreakPairs)))
        .child(
            row()
                .px(8.0)
                .gap(6.0)
                .child(button(s, "sheet-sync-label-template", "Use label as template", labels_chosen && pins_chosen, Change::UseLabelAsTemplate))
                .child(button(s, "sheet-sync-pin-template", "Use pin as template", labels_chosen && pins_chosen, Change::UsePinAsTemplate))
                .child(spacer())
                .child(
                    row()
                        .key("sheet-sync-close")
                        .h(space::ROW_H + 4.0)
                        .px(14.0)
                        .items_center()
                        .radius(radius::ROW)
                        .fill(c.accent_wash)
                        .cursor(Cursor::Pointer)
                        .role("button")
                        .label("Close")
                        .on_press(|s: &mut State| close(s))
                        .child(text("Close").font(ty::LABEL_STRONG).color(c.ink)),
                ),
        );
    Some(
        el().key("sheet-sync-scrim")
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .fill(c.scrim)
            .modal_tx(true, |s: &mut State, tx| {
                tx.instant();
                close(s);
            })
            .child(el().w_full().pt((window_h * 0.14).max(48.0)).justify_center().items_start().child(sheet)),
    )
}

pub fn scene(s: &mut State) {
    s.set_view(super::View::Schematic);
    let Some(document) = s.engine.as_ref().and_then(|engine| {
        let schematic = engine.design().schematic();
        let current = schematic.hierarchy.first()?.screen;
        Some(schematic.screens[current].file.file_name()?.to_string_lossy().into_owned())
    }) else {
        return;
    };
    s.engine_call(Call {
        command: "sheet.add".into(),
        args: json!({ "document": document, "name": "Power", "file": "power.kicad_sch", "at": [12_700_000, 12_700_000], "size": [25_400_000, 25_400_000] }),
    });
    for (index, (name, shape)) in [("VIN", "input"), ("VOUT", "output"), ("ENABLE", "input"), ("PGOOD", "output")].into_iter().enumerate() {
        s.engine_call(Call {
            command: "label.add".into(),
            args: json!({ "document": "power.kicad_sch", "kind": "hierarchical_label", "text": name, "at": [2_540_000, 2_540_000 * (index as i64 + 1)], "shape": shape }),
        });
    }
    let Some(sheet) = s.engine.as_ref().and_then(|engine| {
        engine.design().schematic().screens.iter().flat_map(|loaded| loaded.screen.items.iter()).find_map(|item| match item {
            SchItem::Sheet(sheet) if sheet.name() == "Power" => Some(sheet.uuid),
            _ => None,
        })
    }) else {
        return;
    };
    for (name, shape) in [("VIN", "input"), ("VOUT", "output"), ("TEMP", "bidirectional"), ("FAULT", "output")] {
        s.engine_call(Call { command: "sheet_pin.add".into(), args: json!({ "sheet": sheet.to_string(), "name": name, "side": "left", "shape": shape }) });
    }
    open(s, &[sheet]);
    toggle_label(s, 0);
    toggle_pin(s, 0);
}
