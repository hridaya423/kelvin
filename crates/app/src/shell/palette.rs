pub(in crate::shell) mod enable;
pub mod about;
pub mod form;
pub mod form_export;
pub mod form_many;
pub mod form_import;
pub mod form_table;
pub mod form_alternates;
pub mod form_report;
mod form_names;
mod form_zone;
pub mod hotkeys;
pub mod menu;
pub mod menubar;

use kelvin_engine::core::{COMMANDS, CommandDef, find_command};
use rune::{Cursor, El, Icon, Key, Span, TextEdit, Tx, col, el, icon, rich, row, spacer, text, text_input};

use super::chrome::caps;
use super::classified::classified;
use super::keymap::{Action, Binding, Preset, Scope, command_scope, kicad_caps};
use super::model::{ComponentEntry, Place};
use super::{List, State, View, checks, icons};
use crate::dialogs::Dialog;
use crate::theme::{Colors, motion, radius, space, text as ty};

pub use enable::disabled;

const WIDTH: f32 = 600.0;
const DIALOG_CHROME_H: f32 = 140.0;
const ITEM_H: f32 = space::CONTROL;
const GROUP_H: f32 = space::ROW_H;
const RECENT: usize = 5;
const ENGINE_META: &str = "Engine command";
const ENGINE_RANK: i32 = 10_000;
const KEYWORD_BONUS: i32 = 20;
const KEYWORDS: [(Action, &str); 4] = [(Action::RunErc, "ERC"), (Action::RunDrc, "DRC"), (Action::PlaceSymbol, "Add Symbol"), (Action::Rotate, "Rotate")];
const SUGGESTED: [Action; 8] = [
    Action::ZoomFit,
    Action::ZoomSelection,
    Action::ViewBoard,
    Action::ViewSchematic,
    Action::SheetBack,
    Action::CycleLayerColors,
    Action::ToggleUnits,
    Action::SwitchKeymap,
];

#[derive(Clone, Debug, PartialEq)]
pub enum Target {
    Command(Action),
    Engine(&'static str),
    Menu(&'static str),
    Language(usize),
    Plugin(usize),
    Native(String),
    Part(usize),
    Violation(u32),
    Net(i32),
}

#[derive(Clone, Debug)]
pub struct Hit {
    pub target: Target,
    pub label: String,
    pub matched: Vec<usize>,
    pub meta: String,
    pub score: i32,
    pub disabled: Option<&'static str>,
}

classified! {
#[derive(Default)]
pub struct Session {
    Tab pub form: Option<form::Form>,
    Tab pub form_from_list: bool,
    Window pub recent: Vec<Target>,
    Window pub spare: TextEdit,
    Window pub list_orders: std::collections::HashMap<&'static str, Vec<String>>,
    Window pub recent_lengths: std::collections::HashMap<&'static str, Vec<i32>>,
    Window pub hotkeys: Option<super::keymap::editor::Editor>,
    Window pub about: Option<about::About>,
    Window pub menu: Option<menu::Menu>,
    Window pub alt_down: Option<i64>,
    Window pub dialogs: Option<std::collections::HashMap<String, crate::dialogs::Values>>,
    Tab pub import_layers: Option<ImportLayers>,
    Window pub exports: Vec<form::Running>,
    Window pub exports_started: u64,
}
}

pub struct ImportLayers {
    pub file: std::path::PathBuf,
    pub layers: Vec<serde_json::Value>,
    pub chosen: Option<(serde_json::Value, bool)>,
}

impl Session {
    pub fn remember(&mut self, target: Target) {
        self.recent.retain(|t| *t != target);
        self.recent.insert(0, target);
        self.recent.truncate(RECENT);
    }
}

#[derive(Clone)]
struct Runnable {
    target: Target,
    label: String,
    name: Option<&'static str>,
    meta: String,
}

fn runnables(s: &State, in_view: impl Fn(Scope) -> bool) -> Vec<Runnable> {
    let meta = |b: &Binding| {
        let meta = b.group.to_owned();
        match s.checked(b.action) {
            Some(on) => format!("{meta} \u{b7} {}", if on { "On" } else { "Off" }),
            None => meta,
        }
    };
    let binds = &s.keymap.binds;
    let own = |b: &Binding| b.scope != Scope::Everywhere && in_view(b.scope);
    let replaced = |b: &Binding| b.scope == Scope::Everywhere && binds.iter().any(|o| own(o) && o.name == b.name);
    let actions = binds.iter().filter(|b| in_view(b.scope) && !replaced(b)).map(|b| Runnable { target: Target::Command(b.action), label: super::chrome::ellipsis(s.tr(&b.name)), name: None, meta: meta(b) });
    let commands = COMMANDS.iter().filter(|def| in_view(command_scope(def)) && Dialog::of_command(def.name).is_none()).map(|def: &'static CommandDef| Runnable {
        target: Target::Engine(def.name),
        label: def.title.to_owned(),
        name: Some(def.name),
        meta: ENGINE_META.to_owned(),
    });
    actions.chain(commands).chain(natives(s)).collect()
}

fn natives(s: &State) -> Vec<Runnable> {
    if !matches!(s.ui.view, View::Board | View::Schematic) {
        return Vec::new();
    }
    let listed = s.native.listed().map(|plugin| {
        let meta = match plugin.scope {
            kelvin_plugins::Scope::Project => "Project plugin",
            kelvin_plugins::Scope::User => "Plugin",
            kelvin_plugins::Scope::BuiltIn => "Built-in",
        };
        Runnable { target: Target::Native(plugin.manifest.id.clone()), label: plugin.manifest.name.clone(), name: None, meta: meta.to_owned() }
    });
    let broken = s.native.broken().iter().map(|broken| Runnable { target: Target::Native(broken.id.clone()), label: broken.id.clone(), name: None, meta: "Plugin with an error".to_owned() });
    listed.chain(broken).collect()
}

#[cfg(test)]
pub(crate) fn listed(s: &State) -> Vec<Target> {
    runnables(s, |scope| scope.applies(s.area())).into_iter().map(|r| r.target).collect()
}

fn recency(s: &State, target: &Target) -> i32 {
    s.palette.recent.iter().position(|t| t == target).map_or(0, |p| 24 - 4 * p as i32)
}

fn hit(s: &State, r: Runnable, score: i32, matched: Vec<usize>) -> Hit {
    with_reason(s, Hit { target: r.target, label: r.label, matched, meta: r.meta, score, disabled: None })
}

fn with_reason(s: &State, mut hit: Hit) -> Hit {
    hit.disabled = disabled(s, &hit.target);
    if let Some(reason) = hit.disabled {
        hit.meta = reason.to_owned();
    }
    hit
}

pub struct Group {
    pub title: String,
    pub hits: Vec<Hit>,
}

fn word_start(prev: Option<char>, ch: char) -> bool {
    prev.is_none_or(|p| !p.is_alphanumeric() || (p.is_lowercase() && ch.is_uppercase()))
}

#[derive(Default)]
struct Scratch {
    chars: Vec<(usize, char)>,
    lower: Vec<char>,
}

thread_local! {
    static SCRATCH: std::cell::RefCell<Scratch> = std::cell::RefCell::new(Scratch::default());
}

fn lowered(c: char) -> char {
    c.to_lowercase().next().unwrap_or(c)
}

fn contains_in_order(q: &[char], candidate: &str) -> bool {
    let mut wanted = q.iter();
    let mut next = wanted.next();
    for c in candidate.chars() {
        match next {
            None => return true,
            Some(&w) if lowered(c) == w => next = wanted.next(),
            Some(_) => {}
        }
    }
    next.is_none()
}

struct Query {
    chars: Vec<char>,
    ascii: Option<Vec<u8>>,
}

fn prepared(query: &str) -> Query {
    let chars: Vec<char> = query.chars().filter(|c| !c.is_whitespace()).flat_map(char::to_lowercase).collect();
    let ascii = chars.iter().all(char::is_ascii).then(|| chars.iter().map(|&c| c as u8).collect());
    Query { chars, ascii }
}

fn fuzzy_ascii(q: &[u8], candidate: &str, mut matched: Option<&mut Vec<usize>>) -> Option<i32> {
    let text = candidate.as_bytes();
    let mut wanted = q.iter();
    let mut next = wanted.next();
    for b in text {
        match next {
            None => break,
            Some(&w) if b.to_ascii_lowercase() == w => next = wanted.next(),
            Some(_) => {}
        }
    }
    if next.is_some() {
        return None;
    }
    let at = |i: usize| -> Option<char> { i.checked_sub(1).map(|j| text[j] as char) };
    let mut best: Option<(i32, usize)> = None;
    if let Some(last) = text.len().checked_sub(q.len()) {
        for i in 0..=last {
            if !text[i..i + q.len()].iter().zip(q).all(|(b, &w)| b.to_ascii_lowercase() == w) {
                continue;
            }
            let start = word_start(at(i), text[i] as char);
            let score = 100 + if start { 50 } else { 0 } - (i as i32).min(40) / 4 - text.len() as i32 / 12;
            if best.is_none_or(|(top, _)| score >= top) {
                best = Some((score, i));
            }
        }
    }
    if let Some((score, i)) = best {
        if let Some(out) = matched.as_mut() {
            out.clear();
            out.extend(i..i + q.len());
        }
        return Some(score);
    }
    if let Some(out) = matched.as_mut() {
        out.clear();
    }
    let (mut qi, mut score) = (0, 0);
    let (mut prev_hit, mut prev_char): (Option<usize>, Option<char>) = (None, None);
    for (ci, &b) in text.iter().enumerate() {
        let ch = b as char;
        let start = word_start(prev_char, ch);
        let follows = prev_hit.is_some_and(|p| p + 1 == ci);
        if qi < q.len() && (start || follows) && b.to_ascii_lowercase() == q[qi] {
            score += 1 + if start { 8 } else { 0 };
            score += match prev_hit {
                Some(_) if follows => 6,
                Some(p) => -((ci - p - 1).min(4) as i32),
                None => -(ci.min(6) as i32),
            };
            if let Some(out) = matched.as_mut() {
                out.push(ci);
            }
            prev_hit = Some(ci);
            qi += 1;
        }
        prev_char = Some(ch);
    }
    (qi == q.len()).then(|| score - text.len() as i32 / 12)
}

fn fuzzy_with(query: &Query, candidate: &str, mut matched: Option<&mut Vec<usize>>) -> Option<i32> {
    let q = &query.chars[..];
    if q.is_empty() {
        return Some(0);
    }
    if let (Some(ascii), true) = (&query.ascii, candidate.is_ascii()) {
        return fuzzy_ascii(ascii, candidate, matched);
    }
    SCRATCH.with_borrow_mut(|scratch| {
        let Scratch { chars, lower } = scratch;
        if !contains_in_order(q, candidate) {
            return None;
        }
        chars.clear();
        chars.extend(candidate.char_indices());
        lower.clear();
        lower.extend(chars.iter().map(|&(_, c)| lowered(c)));
        let mut best: Option<(i32, usize)> = None;
        if let Some(last) = lower.len().checked_sub(q.len()) {
            for i in 0..=last {
                if lower[i..i + q.len()] != *q {
                    continue;
                }
                let start = word_start(i.checked_sub(1).map(|j| chars[j].1), chars[i].1);
                let score = 100 + if start { 50 } else { 0 } - (i as i32).min(40) / 4 - candidate.len() as i32 / 12;
                if best.is_none_or(|(top, _)| score >= top) {
                    best = Some((score, i));
                }
            }
        }
        if let Some((score, at)) = best {
            if let Some(out) = matched.as_mut() {
                out.clear();
                out.extend(chars[at..at + q.len()].iter().map(|&(b, _)| b));
            }
            return Some(score);
        }
        let (mut qi, mut score) = (0, 0);
        let (mut prev_hit, mut prev_char): (Option<usize>, Option<char>) = (None, None);
        if let Some(out) = matched.as_mut() {
            out.clear();
        }
        for (ci, &(byte, ch)) in chars.iter().enumerate() {
            let start = word_start(prev_char, ch);
            let follows = prev_hit.is_some_and(|p| p + 1 == ci);
            if qi < q.len() && (start || follows) && lower[ci] == q[qi] {
                score += 1 + if start { 8 } else { 0 };
                score += match prev_hit {
                    Some(_) if follows => 6,
                    Some(p) => -((ci - p - 1).min(4) as i32),
                    None => -(ci.min(6) as i32),
                };
                if let Some(out) = matched.as_mut() {
                    out.push(byte);
                }
                prev_hit = Some(ci);
                qi += 1;
            }
            prev_char = Some(ch);
        }
        (qi == q.len()).then(|| score - candidate.len() as i32 / 12)
    })
}

pub fn fuzzy(query: &str, candidate: &str) -> Option<(i32, Vec<usize>)> {
    let mut matched = Vec::new();
    fuzzy_with(&prepared(query), candidate, Some(&mut matched)).map(|score| (score, matched))
}

fn fuzzy_score(q: &Query, candidate: &str) -> Option<i32> {
    fuzzy_with(q, candidate, None)
}

fn fuzzy_matched(q: &Query, candidate: &str) -> Vec<usize> {
    let mut matched = Vec::new();
    fuzzy_with(q, candidate, Some(&mut matched));
    matched
}

fn scope_of(query: &str) -> (Option<char>, &str) {
    match query.chars().next() {
        Some(p @ ('>' | '/' | '#' | '@' | '!')) =>(Some(p), query[1..].trim_start()),
        _ => (None, query.trim()),
    }
}

fn ranked(mut hits: Vec<Hit>, limit: usize) -> Vec<Hit> {
    hits.sort_by(|a, b| b.score.cmp(&a.score).then(a.label.len().cmp(&b.label.len())));
    hits.truncate(limit);
    hits
}

fn best<T>(mut found: Vec<(i32, usize, T)>, limit: usize) -> Vec<(i32, T)> {
    found.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    found.truncate(limit);
    found.into_iter().map(|(score, _, item)| (score, item)).collect()
}

pub fn search(s: &State) -> Vec<Group> {
    let (prefix, q) = scope_of(&s.ui.query.text);
    if prefix == Some('/') {
        let mut groups = menubar::groups(s, q);
        for group in &mut groups {
            group.hits.retain(|hit| !matches!(hit.target, Target::Menu(_)));
        }
        groups.retain(|g| !g.hits.is_empty());
        return groups;
    }
    let wants = |p: char| prefix.is_none_or(|x| x == p);
    let schematic = s.ui.view == View::Schematic;
    let area = s.area();
    let in_view = |scope: Scope| scope.applies(area);
    let mut groups = Vec::new();
    let pq = prepared(q);
    let all = if q.is_empty() || wants('>') { runnables(s, in_view) } else { Vec::new() };
    if q.is_empty() && prefix.is_none() {
        let pick = |targets: &[Target]| -> Vec<Hit> {
            targets.iter().filter_map(|t| all.iter().find(|r| r.target == *t)).map(|r| hit(s, r.clone(), 0, Vec::new())).collect()
        };
        groups.push(Group { title: "Recent".to_owned(), hits: pick(&s.palette.recent) });
        let suggested: Vec<Target> = SUGGESTED.iter().map(|&a| Target::Command(a)).filter(|t| !s.palette.recent.contains(t)).collect();
        groups.push(Group { title: "Suggested".to_owned(), hits: pick(&suggested) });
        let plugins: Vec<Target> = natives(s).into_iter().map(|r| r.target).filter(|t| !s.palette.recent.contains(t)).take(RECENT).collect();
        groups.push(Group { title: "Plugins".to_owned(), hits: pick(&plugins) });
        groups.retain(|g| !g.hits.is_empty());
        return groups;
    }
    if wants('>') {
        let mut found = Vec::new();
        for (at, r) in all.iter().enumerate() {
            let by_label = fuzzy_score(&pq, &r.label);
            let by_name = r.name.and_then(|name| fuzzy_score(&pq, name)).map(|score| score - 10);
            let plugin = matches!(r.target, Target::Native(_)).then_some("plugin");
            let by_keyword = KEYWORDS.iter().filter(|(action, _)| r.target == Target::Command(*action)).map(|(_, word)| *word).chain(plugin).filter_map(|word| fuzzy_score(&pq, word)).map(|score| score + KEYWORD_BONUS).max();
            let Some((score, labelled)) = [(by_label, true), (by_name, false), (by_keyword, false)].into_iter().filter_map(|(score, labelled)| Some((score?, labelled))).reduce(|a, b| if b.0 > a.0 { b } else { a }) else { continue };
            let engine = if matches!(r.target, Target::Engine(_)) { ENGINE_RANK } else { 0 };
            found.push((score + recency(s, &r.target) - engine, r.label.len(), (at, labelled)));
        }
        let mut taken: Vec<Option<Runnable>> = all.into_iter().map(Some).collect();
        let hits = best(found, if prefix.is_some() { 12 } else { 4 })
            .into_iter()
            .filter_map(|(score, (at, labelled))| {
                let r = taken[at].take()?;
                let matched = if labelled { fuzzy_matched(&pq, &r.label) } else { Vec::new() };
                Some(with_reason(s, Hit { target: r.target, label: r.label, matched, meta: r.meta, score, disabled: None }))
            })
            .collect();
        groups.push(Group { title: "Commands".to_owned(), hits });
    }
    if wants('@') {
        let mut found = Vec::new();
        let mut label = String::new();
        for (index, p) in s.doc.components.iter().enumerate().filter(|(_, p)| !schematic || !p.symbols.is_empty()) {
            label.clear();
            label.push_str(&p.reference);
            label.push(' ');
            label.push_str(&p.value);
            if let Some(score) = fuzzy_score(&pq, &label) {
                found.push((score, label.len(), index));
            }
        }
        let hits = best(found, if prefix.is_some() { 12 } else { 5 })
            .into_iter()
            .map(|(score, index)| {
                let p = &s.doc.components[index];
                let label = format!("{} {}", p.reference, p.value);
                let matched = fuzzy_matched(&pq, &label);
                Hit { target: Target::Part(index), meta: part_meta(s, p), label, matched, score, disabled: None }
            })
            .collect();
        groups.push(Group { title: "Parts".to_owned(), hits });
    }
    if wants('#') && nets_reachable(s) && (prefix.is_some() || !q.is_empty()) {
        let mut found = Vec::new();
        for (at, n) in s.doc.nets.iter().enumerate().filter(|(_, n)| n.code > 0) {
            let label = if n.name.contains('{') { std::borrow::Cow::Owned(n.label()) } else { std::borrow::Cow::Borrowed(n.name.as_str()) };
            if let Some(score) = fuzzy_score(&pq, &label) {
                found.push((score, label.len(), at));
            }
        }
        let hits = best(found, if prefix.is_some() { 12 } else { 4 })
            .into_iter()
            .map(|(score, at)| {
                let n = &s.doc.nets[at];
                let label = n.label();
                let matched = fuzzy_matched(&pq, &label);
                Hit { target: Target::Net(n.code), label, matched, meta: format!("{} pads \u{b7} {}", n.pads, n.class), score, disabled: None }
            })
            .collect();
        groups.push(Group { title: "Nets".to_owned(), hits });
    }
    if wants('!') {
        let hits = s
            .doc
            .violations
            .iter()
            .filter_map(|v| {
                let label = v.items.first().unwrap_or(&v.rule);
                fuzzy(q, label).map(|(score, matched)| Hit { target: Target::Violation(v.id), label: label.clone(), matched, meta: v.rule.clone(), score, disabled: None })
            })
            .collect();
        groups.push(Group { title: "Checks".to_owned(), hits: ranked(hits, if prefix.is_some() { 9 } else { 3 }) });
    }
    groups.retain(|g| !g.hits.is_empty());
    groups
}

pub fn hits(s: &State) -> Vec<Hit> {
    search(s).into_iter().flat_map(|g| g.hits).collect()
}

fn part_meta(s: &State, p: &ComponentEntry) -> String {
    let footprint = p.footprint.split(':').next_back().unwrap_or_default();
    match (s.ui.view, p.symbols.first(), &s.sheets) {
        (View::Schematic, Some(symbol), Some(sheets)) => format!("Page {}", sheets.entries[symbol.sheet].page),
        _ => footprint.to_owned(),
    }
}

pub(super) fn verb(s: &State, hit: &Hit) -> String {
    match &hit.target {
        Target::Command(a) => s.keymap.binding(*a).name.clone(),
        Target::Engine(_) => "Fill in the arguments".into(),
        Target::Menu(_) => String::new(),
        Target::Language(_) => "Set the language".into(),
        Target::Plugin(_) => "Run the plugin".into(),
        Target::Native(_) => "Open the plugin".into(),
        Target::Part(index) => format!("Select {}", s.doc.components[*index].reference),
        Target::Violation(id) => match s.doc.violations.iter().find(|v| v.id == *id).map(|v| &v.place) {
            Some(Place::Board { .. }) => "Show on the board".into(),
            _ => "Show on the schematic".into(),
        },
        Target::Net(_) if s.ui.view == View::Schematic => "Highlight on the sheet".into(),
        Target::Net(_) => "Highlight on the board".into(),
    }
}

fn glyph_for(s: &State, target: &Target) -> &'static Icon {
    match target {
        Target::Command(a) => match s.keymap.binding(*a).group {
            "Layers" => &icons::LAYERS,
            "Sheets" => &icons::SHEETS,
            _ => &icons::COMMAND,
        },
        Target::Engine(_) | Target::Menu(_) | Target::Language(_) | Target::Plugin(_) | Target::Native(_) => &icons::COMMAND,
        Target::Part(_) => &icons::PART,
        Target::Violation(_) => &icons::CHECKS,
        Target::Net(_) => &icons::NET,
    }
}

fn label(hit: &Hit, c: &Colors) -> El {
    let mut spans = Vec::new();
    let path = hit.label.rfind(menubar::STEP).map_or(0, |i| i + menubar::STEP.len());
    if hit.matched.is_empty() && path > 0 {
        spans.push(Span { start: 0, end: path as u32, color: Some(c.ink_muted), ..Span::default() });
    }
    let ink = if hit.disabled.is_some() { c.ink_muted } else { c.ink };
    for &b in &hit.matched {
        let len = hit.label[b..].chars().next().map_or(1, char::len_utf8);
        spans.push(Span { start: b as u32, end: (b + len) as u32, color: Some(ink), ..Span::default() });
    }
    rich(hit.label.clone(), spans).font(ty::BODY).color(if hit.matched.is_empty() { ink } else { c.ink_muted }).max_lines(1).truncate()
}

fn item(s: &State, hit: &Hit, index: usize, c: &Colors) -> El {
    let keys = match &hit.target {
        Target::Command(a) => Some(caps(c, &s.keymap.caps(*a))),
        Target::Menu(name) if s.keymap.preset == Preset::KiCad => Some(caps(c, &kicad_caps(name))),
        _ => None,
    };
    let off = hit.disabled.is_some();
    row().key(format!("hit{index}"))
        .opacity(if off { 0.55 } else { 1.0 })
        .h(ITEM_H)
        .px(12.0)
        .gap(12.0)
        .items_center()
        .cursor(if off { Cursor::Default } else { Cursor::Pointer })
        .disabled(off)
        .on_press_tx(move |s: &mut State, tx| {
            tx.instant();
            s.ui.palette_index = index;
            activate(s, tx);
        })
        .child(icon(glyph_for(s, &hit.target), 16.0).color(c.ink_muted.alpha(if off { 0.6 } else { 1.0 })))
        .child(el().grow(1.0).min_w(0.0).child(label(hit, c)))
        .child(text(hit.meta.clone()).font(ty::LABEL).color(c.ink_muted).max_w(if off { 260.0 } else { 200.0 }).truncate())
        .children(keys.map(|k| row().w(84.0).justify_end().opacity(if off { 0.5 } else { 1.0 }).child(k)))
}

pub fn activate(s: &mut State, tx: &mut Tx) {
    let Some(hit) = hits(s).into_iter().nth(s.ui.palette_index) else { return };
    if hit.disabled.is_some() {
        return;
    }
    if let Target::Engine(name) = hit.target {
        open_form(s, name);
        s.palette.form_from_list = true;
        if let Some(key) = s.palette.form.as_ref().and_then(form::Form::first_focus) {
            tx.focus_when_shown(key, false);
        }
        return;
    }
    s.ui.palette_open = false;
    match hit.target {
        Target::Command(a) => {
            s.palette.remember(hit.target);
            s.run_soon(a);
        }
        Target::Language(index) => s.select_language(index),
        Target::Plugin(index) => s.run_plugin(index),
        Target::Native(ref id) => {
            let id = id.clone();
            s.palette.remember(hit.target);
            s.open_plugin(&id, tx);
        }
        Target::Engine(_) | Target::Menu(_) => {}
        Target::Part(index) => s.travel_to_component(index, true),
        Target::Violation(id) => {
            s.travel_to_violation(id);
            tx.scroll_into_view(checks::row_key(id));
        }
        Target::Net(code) => go_to_net(s, code),
    }
}

pub fn open_form(s: &mut State, name: &str) {
    s.palette.form_from_list = false;
    if let Some(dialog) = Dialog::of_command(name) {
        crate::dialogs::open(s, dialog);
        return;
    }
    let Some(command) = find_command(name) else { return };
    s.palette.form = Some(form::Form::new(s, command));
    form::check(s);
}

fn footer(s: &State, selected: Option<&Hit>, c: &Colors) -> El {
    let hint = |keys: &[&str], words: String| {
        row().gap(crate::theme::step::S1H).items_center().child(caps(c, &keys.iter().map(|k| (*k).to_owned()).collect::<Vec<_>>())).child(text(words).font(ty::LABEL).color(c.ink_muted).truncate())
    };
    let reason = selected.and_then(|h| h.disabled).filter(|_| scope_of(&s.ui.query.text).0 == Some('/'));
    let selected = selected.filter(|h| h.disabled.is_none());
    let nets = if nets_reachable(s) { "   # nets" } else { "" };
    let checks = if s.doc.violations.is_empty() { "" } else { "   ! checks" };
    let scopes = s.ui.query.text.is_empty().then(|| text(format!("> commands   / menus   @ parts{nets}{checks}")).font(ty::MONO).color(c.ink_muted.alpha(0.8)));
    row().h(ITEM_H)
        .px(12.0)
        .gap(16.0)
        .items_center()
        .border_sides([0.5, 0.0, 0.0, 0.0], c.rule)
        .children(selected.map(|h| hint(&["Enter"], verb(s, h))))
        .child(hint(&["\u{2191}", "\u{2193}"], "Move".into()))
        .children(reason.map(|r| text(r).font(ty::LABEL).color(c.ink_muted).truncate()))
        .child(spacer())
        .children(scopes)
}

enum Line {
    Title(String),
    Hit(Hit, usize),
}

fn tree(s: &State, groups: Vec<Group>, index: usize) -> (El, Option<Hit>) {
    let mut lines = Vec::new();
    let mut n = 0;
    for g in groups {
        lines.push(Line::Title(g.title.clone()));
        for hit in g.hits {
            lines.push(Line::Hit(hit, n));
            n += 1;
        }
    }
    let selected = lines.iter().find_map(|l| match l {
        Line::Hit(hit, i) if *i == index => Some(hit.clone()),
        _ => None,
    });
    let version = (s.ui.query.text.clone(), index, s.keymap.preset, lines.iter().map(|l| matches!(l, Line::Hit(h, _) if h.disabled.is_some())).collect::<Vec<_>>());
    let window_h = rune::memo::layout_size("shell").map_or(900.0, |[_, h]| h);
    let room = (window_h * 0.5).min(lines.len() as f32 * ITEM_H);
    let count = lines.len();
    let lines = std::rc::Rc::new(lines);
    let keys = lines.clone();
    let rows = col()
        .key("palette-tree-rows")
        .w_full()
        .growth(rune::GrowthSpec::default())
        .virtual_rows(
            count,
            ITEM_H,
            move |_: &State, i| match &keys[i] {
                Line::Title(title) => format!("menu-{title}").into(),
                Line::Hit(_, n) => format!("hit{n}").into(),
            },
            move |s: &State, i| {
                let c = &s.theme.c;
                match &lines[i] {
                    Line::Title(title) => row().h(GROUP_H).px(12.0).items_end().pb(4.0).child(text(title.clone()).font(ty::MICRO).color(c.ink_muted)),
                    Line::Hit(hit, n) => item(s, hit, *n, c).radius(radius::SHEET_ROW).fill(if *n == index { c.active } else { rune::Color::TRANSPARENT }).hover(c.hover).press(c.pressed),
                }
            },
        )
        .virtual_rows_version(version);
    (col().key("palette-tree").w_full().h(room).scroll(rune::ScrollSpec { stick_bottom: false }).child(rows), selected)
}

fn list(s: &State) -> El {
    let c = &s.theme.c;
    let groups = search(s);
    let total: usize = groups.iter().map(|g| g.hits.len()).sum();
    let index = s.ui.palette_index.min(total.saturating_sub(1));
    if scope_of(&s.ui.query.text).0 == Some('/') {
        let (results, selected) = tree(s, groups, index);
        return frame(s, results.py(crate::theme::step::HALF), (total == 0).then(|| empty(s)), selected.as_ref());
    }
    let mut rows = Vec::new();
    let mut slots: Vec<(f32, f32, usize)> = Vec::new();
    let (mut y, mut n) = (0.0, 0);
    let mut selected = None;
    let mut highlight_y = 0.0;
    for g in &groups {
        rows.push(row().h(GROUP_H).px(12.0).items_center().child(text(g.title.clone()).font(ty::MICRO).color(c.ink_muted)));
        y += GROUP_H;
        for hit in &g.hits {
            if n == index {
                selected = Some(hit);
                highlight_y = y;
            }
            slots.push((y, y + ITEM_H, n));
            rows.push(item(s, hit, n, c));
            y += ITEM_H;
            n += 1;
        }
    }
    let highlight = selected.map(|_| {
        el().key("palette-glide")
            .pin(Some(0.0), Some(highlight_y), Some(0.0), None)
            .h(ITEM_H)
            .radius(radius::SHEET_ROW)
            .fill(c.active)
            .motion(motion::AT_ONCE)
    });
    let results = el()
        .key("palette-results")
        .children(highlight)
        .child(col().w_full().instant_changes().children(rows))
        .on_pointer_move_local(move |s: &mut State, ev, tx| match slots.iter().find(|(a, b, _)| ev.y >= *a && ev.y < *b) {
            Some(&(_, _, i)) if s.ui.palette_index != i => {
                s.ui.palette_index = i;
                s.ui.hover = Some((List::Palette, i));
            }
            _ => tx.live_only(),
        });
    frame(s, results.py(crate::theme::step::HALF), (total == 0).then(|| empty(s)), selected)
}

fn empty(s: &State) -> El {
    let view = s.ui.view.name();
    let hint = match scope_of(&s.ui.query.text) {
        (Some('>'), q) => format!("No command of the {view} view matches \u{201c}{q}\u{201d}."),
        (Some('/'), q) => format!("No item of the {view} editor\u{2019}s menus matches \u{201c}{q}\u{201d}."),
        (None, _) if !s.doc.components.is_empty() => "No matches. Type a reference such as R1, or > for commands.".to_owned(),
        _ => "No matches.".to_owned(),
    };
    row().h(ITEM_H * 2.0).px(12.0).items_center().child(text(hint).font(ty::BODY).color(s.theme.c.ink_muted))
}

fn frame(s: &State, results: El, empty: Option<El>, selected: Option<&Hit>) -> El {
    let c = &s.theme.c;
    let query = text_input(&s.ui.query, ty::QUERY).color(c.ink)
        .key("query")
        .label("Search")
        .single_line()
        .autofocus()
        .grow(1.0)
        .placeholder("Search commands and parts", c.ink_muted)
        .caret(c.accent, c.accent_wash)
        .on_edit(|s: &mut State| &mut s.ui.query)
        .on_input_change(|s: &mut State, _| s.ui.palette_index = 0)
        .on_input_key(|s: &mut State, ev, tx| match ev.key {
            Key::Down | Key::Up => {
                s.step_palette(if ev.key == Key::Down { 1 } else { -1 });
                tx.scroll_into_view_in("palette-tree", format!("hit{}", s.ui.palette_index));
                true
            }
            Key::Enter => {
                tx.instant();
                activate(s, tx);
                true
            }
            _ => false,
        });
    col().key("palette-list")
        .w_full()
        .child(row().h(44.0).px(12.0).gap(12.0).items_center().child(icon(&rune_kit::glyphs::SEARCH, 16.0).color(c.ink_muted)).child(query).child(caps(c, &["Esc".into()])))
        .child(el().h(0.5).fill(c.rule).my(crate::theme::step::HALF))
        .child(results)
        .children(empty)
        .child(footer(s, selected, c).mt(crate::theme::step::HALF))
}

pub const DIALOG_TOP: f32 = 0.08;

pub fn view(s: &State, window_h: f32) -> El {
    let c = &s.theme.c;
    let window_w = rune::memo::layout_size("shell").map_or(1440.0, |[w, _]| w);
    let (body, label, width, top) = match (&s.palette.hotkeys, &s.palette.form) {
        _ if s.palette.about.is_some() => (s.palette.about.as_ref().map_or_else(el, |about| about::view(s, about)), "About", about::WIDTH, None),
        (Some(editor), _) => (hotkeys::view(s, editor, window_h), "Hotkeys", hotkeys::WIDTH, None),
        (None, Some(form)) if form.dialog.is_some() || form.export.is_some() => {
            (form::view(s, form, window_h - 2.0 * space::EDGE - DIALOG_CHROME_H), s.tr(form.dialog.map_or(form.title, |d| d.title)), WIDTH, None)
        }
        (None, Some(form)) => {
            let top = (window_h * 0.12).max(window_h * 0.5 - 220.0);
            (form::view(s, form, window_h - top - DIALOG_CHROME_H), s.tr(form.title), WIDTH, Some(top))
        }
        (None, None) => (list(s), "Command palette", WIDTH, Some((window_h * 0.12).max(window_h * 0.5 - 220.0))),
    };
    let listed = s.palette.form.is_none() && s.palette.hotkeys.is_none() && s.palette.about.is_none();
    let sheet = col()
        .key("palette")
        .w(width)
        .max_w(window_w - 2.0 * space::EDGE)
        .max_h(window_h - 2.0 * space::EDGE)
        .padding(if listed { radius::SHEET_INSET } else { 0.0 })
        .fill(c.raised)
        .radius(radius::SHEET)
        .border(0.5, c.edge)
        .shadow(24.0, 64.0, c.shadow)
        .clip_rounded(radius::SHEET)
        .role("dialog")
        .label(label)
        .transition(motion::at_once())
        .child(body);
    el().key("palette-scrim")
        .transition(motion::at_once())
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .fill(c.scrim)
        .modal_tx(true, |s: &mut State, tx| {
            tx.instant();
            if let Some(editor) = s.palette.hotkeys.as_mut().filter(|e| e.conflict.is_some() || e.capture.is_some()) {
                editor.reject_conflict();
                editor.capture = None;
                return;
            }
            if s.palette.about.take().is_some() {
                s.ui.palette_open = false;
            } else if s.palette.hotkeys.take().is_some() {
                s.ui.palette_open = false;
            } else if s.palette.form.is_some() {
                form::close(s);
            } else {
                s.ui.palette_open = false;
            }
        })
        .on_wheel(|s: &mut State, e: rune::WheelEvent, tx: &mut rune::Tx| s.palette.form.is_some() && super::stage::wheel_under_dialog(s, &e, tx))
        .child(match top {
            Some(top) => el().w_full().pt(top).justify_center().items_start().child(sheet),
            None => el().w_full().h_full().center().child(sheet),
        })
}

pub mod scenes {
    use rune::TextEdit;

    use super::super::keymap::Action;
    use super::super::{State, select_first_component};
    use super::form;
    use super::{Target, open_form};

    fn query(s: &mut State, text: &str) {
        s.ui.palette_open = true;
        s.ui.query = TextEdit::new(text);
    }

    fn fill(s: &mut State, name: &str, text: &str) {
        if let Some(form) = s.palette.form.as_mut() {
            form.fill(name, text);
        }
        form::check(s);
    }

    fn form_for(s: &mut State, command: &str, selected: bool) {
        if selected {
            select_first_component(s);
        }
        s.ui.palette_open = true;
        open_form(s, command);
    }

    pub fn recent(s: &mut State) {
        for target in [Target::Command(Action::ZoomFit), Target::Engine("item.move"), Target::Command(Action::ToggleUnits)] {
            s.palette.remember(target);
        }
        query(s, "");
    }

    pub fn engine(s: &mut State) {
        query(s, ">item");
    }

    pub fn disabled(s: &mut State) {
        query(s, ">undo");
    }

    pub fn form(s: &mut State) {
        form_for(s, "item.move", true);
        fill(s, "dx", "2.54");
    }

    pub fn form_error(s: &mut State) {
        form_for(s, "item.move", true);
        fill(s, "dx", "two");
    }

    pub fn form_missing(s: &mut State) {
        form_for(s, "item.set", false);
    }

    pub fn context_menu(s: &mut State) {
        select_first_component(s);
        super::menu::open(s, [720.0, 420.0]);
    }

    pub fn show_context_menu_action(s: &mut State) {
        use super::super::{SHEET, View, keymap::Action, tools};
        s.set_view(View::Schematic);
        let Some((lo, hi)) = s.sheets.as_ref().and_then(|sheets| sheets.bounds_of(&s.canvases[SHEET].scene, 0)) else { return };
        let local = tools::screen(s, kelvin_engine::geom::V2::new((lo.x + hi.x) / 2, (lo.y + hi.y) / 2));
        s.ui.pointer = Some(local);
        s.ui.pointer_window = Some([local[0] + 40.0, local[1] + 30.0]);
        s.run(Action::ShowContextMenu);
    }

    pub fn context_select(s: &mut State) {
        s.set_view(super::super::View::Board);
        let track = s.engine.as_ref().and_then(|engine| engine.design().board.as_ref().and_then(|(_, board)| board.tracks.first().map(|track| track.uuid())));
        if let Some(track) = track {
            s.set_selection([track].into_iter().collect());
        }
        super::menu::open(s, [720.0, 300.0]);
        if let Some(menu) = s.palette.menu.as_mut() {
            menu.open = menu.rows.iter().position(|r| matches!(r, super::menu::Row::Submenu { title: "Select", .. }));
        }
    }

    pub fn context_footprint(s: &mut State) {
        s.set_view(super::super::View::Board);
        let footprint = s.engine.as_ref().and_then(|engine| engine.design().board.as_ref().and_then(|(_, board)| board.footprints.iter().find(|f| !f.pads.is_empty()).map(|f| f.uuid)));
        if let Some(footprint) = footprint {
            s.set_selection([footprint].into_iter().collect());
        }
        super::menu::open(s, [720.0, 120.0]);
        if let Some(menu) = s.palette.menu.as_mut() {
            menu.open = menu.rows.iter().position(|r| matches!(r, super::menu::Row::Submenu { title: "Position", .. }));
        }
    }

    fn footprint_editor_pad(s: &mut State) {
        s.show_footprint_editor();
        s.open_library_footprint("footprints:TO-92".into(), true);
        let Some(document) = s.footprint_editor.open.clone() else { return };
        let pad = s.engine.as_ref().and_then(|engine| {
            let doc = engine.design().document(&document).ok()?;
            engine.design().footprint(doc).pads.iter().find(|pad| pad.number == "2").map(|pad| pad.uuid)
        });
        s.set_selection(pad.into_iter().collect());
        super::menu::open(s, [720.0, 120.0]);
    }

    pub fn context_footprint_editor_pad(s: &mut State) {
        footprint_editor_pad(s);
    }

    pub fn context_footprint_editor_zoom(s: &mut State) {
        footprint_editor_pad(s);
        if let Some(menu) = s.palette.menu.as_mut() {
            menu.open = menu.rows.iter().position(|r| matches!(r, super::menu::Row::Submenu { title: "Zoom", .. }));
        }
    }

    pub fn context_zone(s: &mut State) {
        s.set_view(super::super::View::Board);
        let zone = s.engine.as_ref().and_then(|engine| engine.design().board.as_ref().and_then(|(_, board)| board.zones.first().map(|z| z.uuid)));
        if let Some(zone) = zone {
            s.set_selection([zone].into_iter().collect());
        }
        super::menu::open(s, [720.0, 60.0]);
        if let Some(menu) = s.palette.menu.as_mut() {
            menu.open = menu.rows.iter().position(|r| matches!(r, super::menu::Row::Submenu { title: "Zones", .. }));
        }
    }

    pub fn context_symbol(s: &mut State) {
        s.set_view(super::super::View::Schematic);
        let symbol = s.sheets.as_ref().zip(s.engine.as_ref().and_then(|engine| engine.design().schematic.as_ref())).and_then(|(sheets, schematic)| {
            let screen = sheets.screen(schematic);
            screen.items.iter().find_map(|item| match item {
                kelvin_engine::sch::screen::SchItem::Symbol(symbol) if screen.lib_symbols.get(&symbol.sch_symbol_library_name()).is_some_and(|lib| lib.power == kelvin_engine::sch::lib_symbol::PowerKind::Normal) => Some(symbol.uuid),
                _ => None,
            })
        });
        if let Some(symbol) = symbol {
            s.set_selection([symbol].into_iter().collect());
        }
        super::menu::open(s, [720.0, 60.0]);
        if let Some(menu) = s.palette.menu.as_mut() {
            menu.open = menu.rows.iter().position(|r| matches!(r, super::menu::Row::Submenu { title: "Attributes", .. }));
        }
    }

    pub fn context_symbol_units(s: &mut State) {
        s.set_view(super::super::View::Schematic);
        let count = s.engine.as_ref().and_then(|engine| engine.design().schematic.as_ref()).map_or(0, |schematic| schematic.hierarchy.len());
        for index in 0..count {
            s.go_to_sheet(index);
            let symbol = s.sheets.as_ref().zip(s.engine.as_ref().and_then(|engine| engine.design().schematic.as_ref())).and_then(|(sheets, schematic)| {
                let screen = sheets.screen(schematic);
                screen.items.iter().find_map(|item| match item {
                    kelvin_engine::sch::screen::SchItem::Symbol(symbol) if screen.lib_symbols.get(&symbol.sch_symbol_library_name()).is_some_and(|lib| lib.unit_count >= 2) => Some(symbol.uuid),
                    _ => None,
                })
            });
            if let Some(symbol) = symbol {
                s.set_selection([symbol].into_iter().collect());
                break;
            }
        }
        super::menu::open(s, [720.0, 60.0]);
        if let Some(menu) = s.palette.menu.as_mut() {
            menu.open = menu.rows.iter().position(|r| matches!(r, super::menu::Row::Submenu { title: "Symbol Unit", .. }));
        }
    }

    pub fn context_table_cell(s: &mut State) {
        s.set_view(super::super::View::Schematic);
        s.canvases[super::super::SHEET].points_per_nm = 0.01;
        let document = s.engine.as_ref().map(|engine| {
            let schematic = engine.design().schematic();
            schematic.screens[schematic.hierarchy[0].screen].file.file_name().unwrap_or_default().to_string_lossy().into_owned()
        });
        let Some(document) = document else { return };
        s.engine_call(kelvin_engine::core::Call {
            command: "table.add".into(),
            args: serde_json::json!({ "document": document, "start": [20_000_000, 20_000_000], "end": [140_000_000, 60_000_000], "cells": (0..40).map(|k| format!("c{k}")).collect::<Vec<_>>() }),
        });
        let table = s.engine.as_ref().and_then(|engine| engine.design().schematic.as_ref()).and_then(|schematic| {
            s.sheets.as_ref()?.screen(schematic).items.iter().find_map(|item| match item {
                kelvin_engine::sch::screen::SchItem::Table(table) => Some((table.column_count as usize, table.cells.iter().map(|cell| cell.uuid).collect::<Vec<_>>())),
                _ => None,
            })
        });
        if let Some((columns, ids)) = table {
            s.set_selection([ids[0], ids[1], ids[columns], ids[columns + 1]].into_iter().collect());
        }
        super::menu::open(s, [720.0, 60.0]);
    }

    pub fn edit_symbol_copy(s: &mut State) {
        s.set_view(super::super::View::Schematic);
        let id = s.engine.as_ref().and_then(|engine| engine.design().schematic.as_ref()).and_then(|schematic| {
            schematic.screens.iter().flat_map(|loaded| &loaded.screen.items).find_map(|item| match item {
                kelvin_engine::sch::screen::SchItem::Symbol(symbol) if symbol.lib_id.is_valid() && !symbol.lib_id.lib_nickname.is_empty() => Some(symbol.uuid),
                _ => None,
            })
        });
        if let Some(id) = id {
            std::sync::Arc::make_mut(&mut s.selected).insert(id);
            s.edit_schematic_symbol();
            s.symbol_call("lib_field.set", serde_json::json!({ "field": "Value", "text": "EDITED" }));
        }
    }

    pub fn probe_pin(s: &mut State) {
        s.set_view(super::super::View::Schematic);
        let reference = s.doc.components.iter().find(|component| s.pin_of(&component.reference, "1").is_some()).map(|component| component.reference.clone()).unwrap_or_default();
        let mut mail = format!(r#"$PART: "{reference}" $PAD: "1""#);
        s.express_mail(crate::shell::kiway::Frame::Schematic, crate::shell::kiway::Mail::CrossProbe, &mut mail);
        s.zoom_to_selection(false);
        s.canvases[super::super::SHEET].points_per_nm *= 0.04;
    }

    pub fn context_pins(s: &mut State) {
        s.set_view(super::super::View::Schematic);
        s.ui.eeschema.input_allow_unconstrained_pin_swaps = true;
        let count = s.engine.as_ref().and_then(|engine| engine.design().schematic.as_ref()).map_or(0, |schematic| schematic.hierarchy.len());
        for index in 0..count {
            s.go_to_sheet(index);
            let pins = s.sheets.as_ref().zip(s.engine.as_ref().and_then(|engine| engine.design().schematic.as_ref())).and_then(|(sheets, schematic)| {
                let screen = sheets.screen(schematic);
                screen.items.iter().find_map(|item| match item {
                    kelvin_engine::sch::screen::SchItem::Symbol(symbol) if symbol.pins.len() >= 2 && screen.lib_symbols.get(&symbol.sch_symbol_library_name()).is_some_and(|lib| lib.power == kelvin_engine::sch::lib_symbol::PowerKind::Normal) => {
                        Some(symbol.pins.iter().take(2).map(|pin| pin.uuid).collect::<std::collections::HashSet<_>>())
                    }
                    _ => None,
                })
            });
            if let Some(pins) = pins {
                s.set_selection(pins);
                break;
            }
        }
        super::menu::open(s, [720.0, 60.0]);
        if let Some(menu) = s.palette.menu.as_mut() {
            menu.open = menu.rows.iter().position(|r| matches!(r, super::menu::Row::Submenu { title: "Pin Helpers", .. }));
        }
    }

    pub fn wire_tool_menu(s: &mut State) {
        s.set_view(super::super::View::Schematic);
        super::super::tools::sheet_draw_scene(s, super::super::tools::SheetDrawKind::Wire, &[(100_000_000, 60_000_000)], (115_000_000, 60_000_000), true);
        super::menu::open(s, [720.0, 300.0]);
    }

    pub fn symbol_context_menu(s: &mut State) {
        s.show_symbol_editor();
        s.open_library_symbol("Device:R".into(), true);
        let pin = s.symbol_editor.parts.iter().find(|p| p.label.starts_with("Pin 1")).map(|p| p.id);
        s.set_selection(pin.into_iter().collect());
        super::menu::open(s, [720.0, 420.0]);
    }

    pub fn symbol_context_zoom(s: &mut State) {
        symbol_context_menu(s);
        if let Some(menu) = s.palette.menu.as_mut() {
            menu.open = menu.rows.iter().position(|r| matches!(r, super::menu::Row::Submenu { title: "Zoom", .. }));
        }
    }

    pub fn route_menu(s: &mut State) {
        super::super::tools::route_scene(s, "head");
        super::menu::open(s, [720.0, 300.0]);
    }

    pub fn draw_menu(s: &mut State) {
        super::super::tools::draw_scene(s, "polygon", "started");
        super::menu::open(s, [720.0, 420.0]);
    }

    pub fn tune_menu(s: &mut State) {
        super::super::tools::tune_scene(s, "hover");
        super::menu::open(s, [720.0, 420.0]);
    }

    pub fn via_menu(s: &mut State) {
        super::super::tools::draw_scene(s, "via", "started");
        super::menu::open(s, [720.0, 420.0]);
    }

    pub fn route_menu_corners(s: &mut State) {
        route_menu(s);
        if let Some(menu) = s.palette.menu.as_mut() {
            menu.open = menu.rows.iter().position(|r| matches!(r, super::menu::Row::Submenu { title: "Track Corner Mode", .. }));
        }
    }

    pub fn context_zoom(s: &mut State) {
        context_menu(s);
        if let Some(menu) = s.palette.menu.as_mut() {
            menu.open = menu.rows.iter().position(|r| matches!(r, super::menu::Row::Submenu { title: "Zoom", .. }));
        }
    }

    pub fn context_grid(s: &mut State) {
        context_menu(s);
        if let Some(menu) = s.palette.menu.as_mut() {
            menu.open = menu.rows.iter().position(|r| matches!(r, super::menu::Row::Submenu { .. }));
        }
    }

    pub fn menus(s: &mut State) {
        query(s, "/");
    }

    pub fn menus_search(s: &mut State) {
        query(s, "/export");
    }

    pub fn form_failed(s: &mut State) {
        form_for(s, "item.set", true);
        fill(s, "property", "Color of the moon");
        fill(s, "value", "1");
    }
}

#[cfg(test)]
mod tests {
    use rune::TextEdit;

    use super::super::keymap::Action;
    use super::super::{State, View};
    use super::{COMMANDS, Dialog, Target, fuzzy, hits};

    fn finds(s: &mut State, label: &str, target: &Target) -> bool {
        s.ui.query = TextEdit::new(&format!(">{label}"));
        hits(s).iter().any(|h| h.target == *target)
    }

    #[test]
    fn every_command_and_handled_action_is_reachable() {
        let mut s = State::blank();
        let rows: Vec<(String, Target)> = s.keymap.binds.iter().map(|b| (b.name.clone(), Target::Command(b.action))).collect();
        let commands = COMMANDS
            .iter()
            .filter(|def| Dialog::of_command(def.name).is_none())
            .flat_map(|def| [(def.title.to_owned(), Target::Engine(def.name)), (def.name.to_owned(), Target::Engine(def.name))]);
        for dialog in crate::dialogs::pcb::DIALOGS {
            let by_properties = COMMANDS.iter().any(|def| def.name == dialog.command && def.kicad_actions.contains(&"pcbnew.InteractiveEdit.properties"));
            let by_query = kelvin_engine::core::find_query(dialog.command).is_some() && s.keymap.binds.iter().any(|b| b.id == "pcbnew.InteractiveSelection.FilterSelection");
            let by_action = COMMANDS.iter().any(|def| def.name == dialog.command && def.kicad_actions.iter().any(|id| s.keymap.binds.iter().any(|b| b.id == *id)));
            assert!(by_properties || by_query || by_action || s.keymap.binds.iter().any(|b| b.command == Some(dialog.command)), "{} has no action row", dialog.title);
        }
        let sheet = std::env::temp_dir().join(format!("kelvin-palette-{}.kicad_wks", std::process::id()));
        std::fs::write(&sheet, kelvin_engine::project::drawing_sheet::DEFAULT_DRAWING_SHEET).expect("the drawing sheet is written");
        let mut editing_sheet = State::blank();
        crate::shell::drawing_sheet_editor::open(&mut editing_sheet, &sheet).expect("the drawing sheet opens");
        let _ = std::fs::remove_file(&sheet);
        let views = [(View::Board, false), (View::Schematic, false), (View::Symbol, false), (View::Gerber, false), (View::Board3d, false), (View::Board, true)];
        for (label, target) in rows.into_iter().chain(commands) {
            let label = crate::shell::chrome::ellipsis(&label);
            let reached = views.into_iter().any(|(view, manager)| {
                s.ui.view = view;
                s.manager.shown = manager;
                finds(&mut s, &label, &target)
            });
            assert!(reached || finds(&mut editing_sheet, &label, &target), "{label} is not reachable from the palette");
        }
    }

    #[test]
    fn a_row_of_the_area_replaces_a_row_of_every_area_with_the_same_name() {
        let mut s = State::blank();
        s.ui.query = TextEdit::new("calculator tools");
        let calculators = |s: &State| hits(s).into_iter().filter(|h| h.label == "Calculator Tools").map(|h| h.target).collect::<Vec<_>>();
        s.manager.shown = true;
        assert_eq!(calculators(&s), [Target::Command(Action::ManagerCalculator)]);
        s.manager.shown = false;
        assert_eq!(calculators(&s), [Target::Command(Action::ShowCalculator)]);
    }

    #[test]
    fn the_menu_tree_keeps_kicads_bar_and_runs_what_is_handled() {
        let mut s = State::blank();
        s.ui.query = TextEdit::new("/");
        for (view, bar) in [(View::Board, ["File", "Edit", "View", "Place", "Route", "Inspect", "Tools", "Preferences", "Help"].as_slice()), (View::Schematic, &["File", "Edit", "View", "Place", "Inspect", "Tools", "Preferences", "Help"])] {
            s.ui.view = view;
            let groups = super::search(&s);
            assert_eq!(groups.iter().map(|g| g.title.as_str()).collect::<Vec<_>>(), bar);
            assert!(groups[1].hits.iter().any(|h| h.label == "Undo" && h.target == Target::Command(Action::Undo)));
            assert!(groups.iter().flat_map(|g| &g.hits).any(|h| h.target == Target::Command(Action::Hotkeys)));
        }
        s.ui.query = TextEdit::new("/export step");
        s.ui.view = View::Board;
        let found: Vec<String> = hits(&s).into_iter().map(|h| h.label).collect();
        assert_eq!(found.first().map(String::as_str), Some("Export \u{203a} STEP/GLB/BREP/XAO/PLY/STL\u{2026}"));
    }

    #[test]
    #[ignore = "a wall-clock bound for an idle machine: run it alone"]
    fn every_typed_letter_on_the_largest_bench_board_finds_its_rows_well_inside_a_frame() {
        let source = crate::test_ref::reference("kicad/demos/jetson-agx-thor-baseboard");
        let dir = std::env::temp_dir().join(format!("kelvin-palette-speed-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        for entry in std::fs::read_dir(source).unwrap().flatten().filter(|entry| entry.path().is_file() && !entry.file_name().to_string_lossy().starts_with('~')) {
            std::fs::copy(entry.path(), dir.join(entry.file_name())).unwrap();
        }
        let mut s = State::blank();
        s.install(crate::shell::open::open(&dir.join("jetson-agx-thor-baseboard.kicad_pro"), s.look(), None).unwrap());
        s.set_view(View::Board);
        s.ui.palette_open = true;
        let mut slow = Vec::new();
        for query in ["a", "r", "g", "as", "rule area", "repeat layout", "@u", "#g"] {
            s.ui.query = TextEdit::new(query);
            assert!(!hits(&s).is_empty(), "{query:?} finds nothing");
            let fastest = (0..5).map(|_| {
                let started = std::time::Instant::now();
                std::hint::black_box(hits(&s));
                started.elapsed().as_secs_f64() * 1000.0
            });
            let fastest = fastest.fold(f64::MAX, f64::min);
            if fastest > 4.0 {
                slow.push(format!("{query:?} {fastest:.1} ms"));
            }
        }
        let _ = std::fs::remove_dir_all(&dir);
        assert!(slow.is_empty(), "queries that take most of a frame: {slow:?}");
    }

    #[test]
    fn the_ascii_path_of_the_search_scores_and_marks_exactly_as_the_general_path_does() {
        let s = State::blank();
        let mut candidates: Vec<String> = s.keymap.binds.iter().map(|b| b.name.clone()).collect();
        candidates.extend(COMMANDS.iter().flat_map(|def| [def.title.to_owned(), def.name.to_owned()]));
        candidates.extend(["R12 100nF", "GND", "/CSI0/CLK_P", "Rotate \u{b0}", "\u{c9}diter"].map(str::to_owned));
        for query in ["a", "r", "ro", "rot", "pl sy", "gnd", "ERC", "nxcl", "necl", "lay", "x", "\u{e9}d", "12 1"] {
            let fast = super::prepared(query);
            let general = super::Query { chars: fast.chars.clone(), ascii: None };
            for candidate in &candidates {
                let (mut a, mut b) = (Vec::new(), Vec::new());
                let one = super::fuzzy_with(&fast, candidate, Some(&mut a));
                let two = super::fuzzy_with(&general, candidate, Some(&mut b));
                assert_eq!((one, one.map(|_| a)), (two, two.map(|_| b)), "{query:?} against {candidate:?}");
            }
        }
    }

    #[test]
    fn subsequence_takes_word_starts_and_runs_only() {
        assert!(fuzzy("lay", "Switch between Kelvin and KiCad keys").is_none());
        assert!(fuzzy("necl", "Next copper layer").is_some());
        assert!(fuzzy("nxcl", "Next copper layer").is_none());
        assert_eq!(fuzzy("lay", "Next copper layer").map(|h| h.1), Some(vec![12, 13, 14]));
    }
}

pub(super) fn nets_reachable(s: &State) -> bool {
    match s.ui.view {
        View::Schematic => s.sheets.is_some() && s.doc.nets.iter().any(|net| net.code > 0),
        _ => s.board_drawn(),
    }
}

pub(super) fn go_to_net(s: &mut State, code: i32) {
    s.set_selection(Default::default());
    let name = s.doc.nets.iter().find(|net| net.code == code).map(|net| net.name.clone());
    match (s.ui.view, name) {
        (View::Schematic, Some(name)) if s.sheets.is_some() => super::sch_highlight::set_connection(s, name),
        _ => s.travel_to_net(code),
    }
}
