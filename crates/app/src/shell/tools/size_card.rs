// Port of KiCad 10.0.8 pcbnew/router/router_tool.cpp (TRACK_WIDTH_MENU: the starting width, the net class values, the
// track width and via size lists, and the custom values) and pcbnew/dialogs/dialog_track_via_size.cpp (the custom track
// width, via diameter and via drill, checked when applied).

use kelvin_engine::core::CommandError;
use kelvin_engine::router::pns_kicad_iface::SizeChoice;
use rune::{Color, Cursor, El, Key, KeyEvent, TextEdit, Tx, col, edit_access, el, icon, row, spacer, text, text_input};
use serde_json::json;

use super::super::chrome::surface;
use super::super::model::{Units, length};
use super::super::palette::form::length_nm;
use super::super::{State, View};
use super::route;
use crate::theme::{motion, radius, space, text as ty};

const CARD_W: f32 = 300.0;
const FIELD_H: f32 = 28.0;
const FIELD_W: f32 = 120.0;
const VISIBLE_ROWS: f32 = 12.0;

#[derive(Clone, Copy, PartialEq)]
enum Field {
    Width,
    Diameter,
    Drill,
}

impl Field {
    const ALL: [Field; 3] = [Field::Width, Field::Diameter, Field::Drill];

    fn arg(self) -> &'static str {
        match self {
            Field::Width => "width",
            Field::Diameter => "via_diameter",
            Field::Drill => "via_drill",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Field::Width => "Track width",
            Field::Diameter => "Via diameter",
            Field::Drill => "Via drill",
        }
    }

    fn key(self) -> String {
        format!("size-{}", self.arg())
    }
}

pub struct SizeCard {
    width: TextEdit,
    diameter: TextEdit,
    drill: TextEdit,
    error: Option<(Field, String)>,
    focus: bool,
    walk: Option<usize>,
}

impl SizeCard {
    fn edit(&mut self, field: Field) -> &mut TextEdit {
        match field {
            Field::Width => &mut self.width,
            Field::Diameter => &mut self.diameter,
            Field::Drill => &mut self.drill,
        }
    }
}

pub fn open(s: &mut State) {
    if s.ui.view != View::Board {
        return;
    }
    let Some(engine) = s.engine.as_ref() else { return };
    let sizes = engine.route_sizes();
    let units = s.doc.cursor.units;
    let shown = |nm: i32| TextEdit::new(&length(i64::from(nm), units).0);
    let mut width = shown(sizes.custom_track_width);
    width.set_selection(0, width.text.len());
    s.tools.pair_card = false;
    s.tools.via_card = None;
    s.tools.sizes = Some(SizeCard { width, diameter: shown(sizes.custom_via_size.diameter), drill: shown(sizes.custom_via_size.drill), error: None, focus: true, walk: None });
}

pub fn close(s: &mut State) {
    s.tools.sizes = None;
}

pub fn on_key(s: &mut State, ev: &KeyEvent, tx: &mut Tx) -> bool {
    if s.tools.sizes.is_some() && ev.key == Key::Escape {
        tx.instant();
        close(s);
        return true;
    }
    walk_key(s, ev, tx)
}

struct Entry {
    key: String,
    label: String,
    on: bool,
    args: serde_json::Value,
}

fn entries(sizes: &SizeChoice, units: Units) -> Vec<Entry> {
    let rows = Rows { sizes, units };
    let by_index = rows.by_index();
    let mut list = vec![
        Entry { key: "size-auto".into(), label: "Use starting track width".into(), on: sizes.use_connected_track_width && !sizes.use_custom_track_via, args: json!({ "choice": "auto" }) },
        Entry { key: "size-net-class".into(), label: "Use net class values".into(), on: by_index && sizes.track_width_index == 0 && sizes.via_size_index == 0, args: json!({ "choice": "net_class" }) },
    ];
    for (i, &width) in sizes.track_widths.iter().enumerate() {
        list.push(Entry { key: format!("size-track-{i}"), label: rows.track_label(i, width), on: by_index && sizes.track_width_index == i, args: json!({ "choice": "list", "track_width_index": i }) });
    }
    for (i, &via) in sizes.via_dimensions.iter().enumerate() {
        list.push(Entry { key: format!("size-via-{i}"), label: rows.via_label(i, via), on: by_index && sizes.via_size_index == i, args: json!({ "choice": "list", "via_size_index": i }) });
    }
    list
}

fn walk_key(s: &mut State, ev: &KeyEvent, tx: &mut Tx) -> bool {
    let Some(card) = s.tools.sizes.as_ref() else { return false };
    let walk = card.walk;
    let Some(engine) = s.engine.as_ref() else { return false };
    let list = entries(&engine.route_sizes(), s.doc.cursor.units);
    match ev.key {
        Key::Down | Key::Up if !list.is_empty() => {
            let next = match (walk, ev.key == Key::Down) {
                (None, true) => 0,
                (None, false) => list.len() - 1,
                (Some(at), true) => (at + 1) % list.len(),
                (Some(at), false) => (at + list.len() - 1) % list.len(),
            };
            tx.instant();
            tx.scroll_into_view(list[next].key.clone());
            if let Some(card) = s.tools.sizes.as_mut() {
                card.walk = Some(next);
            }
            true
        }
        Key::Enter => {
            let Some(entry) = walk.and_then(|at| list.get(at)) else { return false };
            let args = entry.args.clone();
            tx.instant();
            choose(s, args);
            true
        }
        _ => false,
    }
}

fn choose(s: &mut State, args: serde_json::Value) {
    match route::session_step(s, "route.set_sizes", args, "Track and via sizes") {
        Ok(()) => close(s),
        Err(error) => s.toast_refusal("Track and via sizes", "route.set_sizes", &error),
    }
}

fn apply(s: &mut State) {
    let units = s.doc.cursor.units;
    let Some(card) = s.tools.sizes.as_mut() else { return };
    if card.error.is_some() {
        return;
    }
    let mut args = json!({ "choice": "custom" });
    for field in Field::ALL {
        match length_nm(&card.edit(field).text, units) {
            Some(nm) => args[field.arg()] = json!(nm),
            None => {
                card.error = Some((field, "Enter a length.".to_owned()));
                return;
            }
        }
    }
    match route::session_step(s, "route.set_sizes", args, "Track and via sizes") {
        Ok(()) => close(s),
        Err(CommandError::Argument { name, reason }) => {
            if let Some(card) = s.tools.sizes.as_mut() {
                card.error = Field::ALL.into_iter().find(|f| f.arg() == name).map(|field| (field, reason));
            }
        }
        Err(error) => s.toast_refusal("Track and via sizes", "route.set_sizes", &error),
    }
}

struct Rows<'a> {
    sizes: &'a SizeChoice,
    units: Units,
}

impl Rows<'_> {
    fn by_index(&self) -> bool {
        !self.sizes.use_connected_track_width && !self.sizes.use_custom_track_via
    }

    fn mm(&self, nm: i32) -> String {
        let (number, unit) = length(i64::from(nm), self.units);
        format!("{number} {unit}")
    }

    fn track_label(&self, index: usize, width: i32) -> String {
        if index == 0 { "Net class width".to_owned() } else { self.mm(width) }
    }

    fn via_label(&self, index: usize, via: kelvin_engine::router::pns_kicad_iface::ViaSize) -> String {
        match (index, via.drill > 0) {
            (0, _) => "Net class via size".to_owned(),
            (_, true) => format!("{}, hole {}", self.mm(via.diameter), self.mm(via.drill)),
            (_, false) => self.mm(via.diameter),
        }
    }
}

pub(super) fn menu_row(s: &State, key: String, label: String, on: bool, press: impl Fn(&mut State) + 'static) -> El {
    let c = &s.theme.c;
    row()
        .key(key)
        .h(space::ROW_H)
        .px(space::ROW_PAD)
        .gap(8.0)
        .items_center()
        .radius(radius::ROW)
        .fill(if on { c.hover } else { Color::TRANSPARENT })
        .motion(motion::FAST)
        .cursor(Cursor::Pointer)
        .role("menuitem")
        .on_press(press)
        .child(el().w(16.0).children(on.then(|| icon(&rune_kit::glyphs::CHECK, 14.0).color(c.ink))))
        .child(text(label).font(ty::LABEL).color(c.ink).truncate())
        .child(spacer())
}

pub(super) fn heading(s: &State, label: &str) -> El {
    let c = &s.theme.c;
    row().h(space::ROW_H).px(space::ROW_PAD).items_center().child(text(label.to_owned()).font(ty::MICRO).color(c.ink_muted))
}

fn field_row(s: &State, card: &SizeCard, field: Field) -> El {
    let c = &s.theme.c;
    let units = s.doc.cursor.units;
    let invalid = card.error.as_ref().is_some_and(|(f, _)| *f == field);
    let input = text_input(match field {
        Field::Width => &card.width,
        Field::Diameter => &card.diameter,
        Field::Drill => &card.drill,
    }, ty::BODY)
    .key(field.key())
    .label(field.label())
    .invalid(invalid)
    .single_line()
    .grow(1.0)
    .min_w(0.0)
    .caret(c.accent, c.accent_wash)
    .on_edit(edit_access(move |s: &mut State| match s.tools.sizes.as_mut() {
        Some(card) => card.edit(field),
        None => &mut s.palette.spare,
    }))
    .on_input_change(move |s: &mut State, _| {
        if let Some(card) = s.tools.sizes.as_mut() {
            card.error = None;
        }
    })
    .on_input_key(|s: &mut State, ev, tx| match ev.key {
        Key::Enter | Key::Down | Key::Up if walk_key(s, ev, tx) => true,
        Key::Enter => {
            tx.instant();
            apply(s);
            true
        }
        Key::Escape => {
            tx.instant();
            close(s);
            true
        }
        _ => false,
    });
    let box_ = row()
        .h(FIELD_H)
        .w(FIELD_W)
        .px(8.0)
        .gap(6.0)
        .items_center()
        .fill(c.well)
        .radius(radius::ROW)
        .border(0.5, if invalid { c.error } else { c.edge })
        .focus_within_ring(1.0, -1.0, c.accent)
        .child(input)
        .child(text(length(0, units).1).font(ty::LABEL).color(c.ink_muted));
    row()
        .h(space::ROW_H + 4.0)
        .px(space::ROW_PAD)
        .gap(12.0)
        .items_center()
        .child(text(field.label()).font(ty::LABEL).color(c.ink).w(90.0))
        .child(box_)
}

fn custom_button(s: &State, blocked: bool) -> El {
    let c = &s.theme.c;
    let button = row()
        .key("size-custom-apply")
        .h(FIELD_H)
        .px(12.0)
        .items_center()
        .justify_center()
        .radius(radius::ROW)
        .role("button")
        .disabled(blocked);
    if blocked {
        button.fill(c.well).border(0.5, c.edge).child(text("Use custom values").font(ty::LABEL_STRONG).color(c.ink_muted))
    } else {
        button.fill(c.accent).cursor(Cursor::Pointer).on_press(apply).child(text("Use custom values").font(ty::LABEL_STRONG).color(c.accent_ink))
    }
}

pub fn view(s: &State, card: &SizeCard) -> Option<El> {
    if s.ui.view != View::Board {
        return None;
    }
    let sizes = s.engine.as_ref()?.route_sizes();
    let c = &s.theme.c;
    let tracks = sizes.track_widths.len();
    let mut list = col();
    for (k, entry) in entries(&sizes, s.doc.cursor.units).into_iter().enumerate() {
        if k == 2 {
            list = list.child(heading(s, "Track width"));
        }
        if k == 2 + tracks {
            list = list.child(heading(s, "Via size"));
        }
        let walked = card.walk == Some(k);
        let args = entry.args;
        let row = menu_row(s, entry.key, entry.label, entry.on, move |s: &mut State| choose(s, args.clone()));
        list = list.child(if walked { row.fill(c.accent_wash) } else { row });
    }
    let list = list.shrink().min_h(0.0).max_h(space::ROW_H * VISIBLE_ROWS).scroll(rune::ScrollSpec { stick_bottom: false });
    let error = card.error.as_ref().map(|(_, message)| row().px(space::ROW_PAD).child(text(message.clone()).font(ty::MICRO).color(c.error)));
    let custom = col()
        .gap(2.0)
        .child(heading(s, if sizes.use_custom_track_via { "Custom values (in use)" } else { "Custom values" }))
        .children(Field::ALL.into_iter().map(|field| field_row(s, card, field)))
        .children(error)
        .child(row().px(space::ROW_PAD).py(4.0).child(custom_button(s, card.error.is_some())));
    let panel = surface(c)
        .key("size-card")
        .w(CARD_W)
        .padding(4.0)
        .role("menu")
        .transition(motion::fade(motion::FAST, motion::FAST_EXIT))
        .child(row().h(space::ROW_H).px(space::ROW_PAD).items_center().child(text("Track and via sizes").font(ty::LABEL_STRONG).color(c.ink)).child(spacer()))
        .child(el().h(1.0).mx(space::ROW_PAD).my(4.0).fill(c.rule))
        .child(list)
        .child(el().h(1.0).mx(space::ROW_PAD).my(4.0).fill(c.rule))
        .child(custom);
    Some(row().key("size-card-row").pin(Some(0.0), Some(space::TOOL_STRIP_TOP + 44.0), Some(0.0), None).justify_center().child(panel))
}

pub fn scene(s: &mut State, kind: &str) {
    s.ui.view = View::Board;
    open(s);
    if kind == "walk" {
        if let Some(card) = s.tools.sizes.as_mut() {
            card.walk = Some(3);
        }
    }
    if kind == "error" {
        if let Some(card) = s.tools.sizes.as_mut() {
            card.drill = TextEdit::new("1.2");
        }
        apply(s);
    }
}

pub fn poll(s: &mut State, tx: &mut Tx) {
    if let Some(card) = s.tools.sizes.as_mut()
        && std::mem::take(&mut card.focus)
    {
        tx.focus_when_shown(Field::Width.key(), true);
    }
}
