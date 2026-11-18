use rune::{Cursor, El, Icon, Key, Span, col, el, icon, rich, row, spacer, text, text_input};

use super::chrome::caps;
use super::keymap::{Action, Binding, Scope};
use super::model::{ComponentEntry, Place};
use super::{List, State, View, icons};
use crate::theme::{Colors, motion, radius, space, text as ty};

const WIDTH: f32 = 600.0;
const ITEM_H: f32 = space::CONTROL;
const GROUP_H: f32 = space::ROW_H;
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
}

pub struct Group {
    pub title: &'static str,
    pub hits: Vec<Hit>,
}

fn word_start(prev: Option<char>, ch: char) -> bool {
    prev.is_none_or(|p| !p.is_alphanumeric() || (p.is_lowercase() && ch.is_uppercase()))
}

fn substring(q: &[char], candidate: &str) -> Option<(i32, Vec<usize>)> {
    let chars: Vec<(usize, char)> = candidate.char_indices().collect();
    let lower: Vec<char> = chars.iter().map(|&(_, c)| c.to_lowercase().next().unwrap_or(c)).collect();
    (0..=lower.len().checked_sub(q.len())?)
        .filter(|&i| lower[i..i + q.len()] == *q)
        .map(|i| {
            let start = word_start(i.checked_sub(1).map(|j| chars[j].1), chars[i].1);
            let score = 100 + if start { 50 } else { 0 } - (i as i32).min(40) / 4 - candidate.len() as i32 / 12;
            (score, chars[i..i + q.len()].iter().map(|&(b, _)| b).collect())
        })
        .max_by_key(|(score, _): &(i32, Vec<usize>)| *score)
}

pub fn fuzzy(query: &str, candidate: &str) -> Option<(i32, Vec<usize>)> {
    let q: Vec<char> = query.chars().filter(|c| !c.is_whitespace()).flat_map(char::to_lowercase).collect();
    if q.is_empty() {
        return Some((0, Vec::new()));
    }
    if let Some(hit) = substring(&q, candidate) {
        return Some(hit);
    }
    let (mut qi, mut score, mut matched) = (0, 0, Vec::new());
    let (mut prev_hit, mut prev_char): (Option<usize>, Option<char>) = (None, None);
    for (ci, (byte, ch)) in candidate.char_indices().enumerate() {
        let start = word_start(prev_char, ch);
        let follows = prev_hit.is_some_and(|p| p + 1 == ci);
        if qi < q.len() && (start || follows) && ch.to_lowercase().next() == Some(q[qi]) {
            score += 1 + if start { 8 } else { 0 };
            score += match prev_hit {
                Some(_) if follows => 6,
                Some(p) => -((ci - p - 1).min(4) as i32),
                None => -(ci.min(6) as i32),
            };
            matched.push(byte);
            prev_hit = Some(ci);
            qi += 1;
        }
        prev_char = Some(ch);
    }
    (qi == q.len()).then(|| (score - candidate.len() as i32 / 12, matched))
}

fn scope_of(query: &str) -> (Option<char>, &str) {
    match query.chars().next() {
        Some(p @ ('>' | '#' | '@' | '!')) => (Some(p), query[1..].trim_start()),
        _ => (None, query.trim()),
    }
}

fn ranked(mut hits: Vec<Hit>, limit: usize) -> Vec<Hit> {
    hits.sort_by(|a, b| b.score.cmp(&a.score).then(a.label.len().cmp(&b.label.len())));
    hits.truncate(limit);
    hits
}

pub fn search(s: &State) -> Vec<Group> {
    let (prefix, q) = scope_of(&s.ui.query.text);
    let wants = |p: char| prefix.is_none_or(|x| x == p);
    let schematic = s.ui.view == View::Schematic;
    let in_view = |scope: Scope| match scope {
        Scope::Everywhere => true,
        Scope::Board => !schematic,
        Scope::Schematic => schematic,
    };
    let mut groups = Vec::new();
    let meta = |b: &Binding| b.command.map_or_else(|| b.group.to_owned(), |command| format!("{} \u{b7} {command}", b.group));
    if q.is_empty() && prefix.is_none() {
        let hits = SUGGESTED
            .iter()
            .map(|&a| s.keymap.binding(a))
            .filter(|b| in_view(b.scope))
            .map(|b| Hit { target: Target::Command(b.action), label: b.name.clone(), matched: Vec::new(), meta: meta(b), score: 0 })
            .collect();
        groups.push(Group { title: "Suggested", hits });
        return groups;
    }
    if wants('>') {
        let hits = s
            .keymap
            .binds
            .iter()
            .filter(|b| in_view(b.scope))
            .filter_map(|b| fuzzy(q, &b.name).map(|(score, matched)| Hit { target: Target::Command(b.action), label: b.name.clone(), matched, meta: meta(b), score }))
            .collect();
        groups.push(Group { title: "Commands", hits: ranked(hits, if prefix.is_some() { 12 } else { 4 }) });
    }
    if wants('@') {
        let hits = s
            .doc
            .components
            .iter()
            .enumerate()
            .filter(|(_, p)| !schematic || !p.symbols.is_empty())
            .filter_map(|(index, p)| {
                let label = format!("{} {}", p.reference, p.value);
                fuzzy(q, &label).map(|(score, matched)| Hit {
                    target: Target::Part(index),
                    meta: part_meta(s, p),
                    label,
                    matched,
                    score,
                })
            })
            .collect();
        groups.push(Group { title: "Parts", hits: ranked(hits, if prefix.is_some() { 12 } else { 5 }) });
    }
    if wants('#') && s.board_drawn() && (prefix.is_some() || !q.is_empty()) {
        let hits = s
            .doc
            .nets
            .iter()
            .filter(|n| n.code > 0)
            .filter_map(|n| {
                fuzzy(q, &n.name).map(|(score, matched)| Hit { target: Target::Net(n.code), label: n.name.clone(), matched, meta: format!("{} pads \u{b7} {}", n.pads, n.class), score })
            })
            .collect();
        groups.push(Group { title: "Nets", hits: ranked(hits, if prefix.is_some() { 12 } else { 4 }) });
    }
    if wants('!') {
        let hits = s
            .doc
            .violations
            .iter()
            .filter_map(|v| {
                let label = v.items.first().unwrap_or(&v.rule);
                fuzzy(q, label).map(|(score, matched)| Hit { target: Target::Violation(v.id), label: label.clone(), matched, meta: v.rule.clone(), score })
            })
            .collect();
        groups.push(Group { title: "Checks", hits: ranked(hits, if prefix.is_some() { 9 } else { 3 }) });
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

fn verb(s: &State, hit: &Hit) -> String {
    match &hit.target {
        Target::Command(a) => s.keymap.binding(*a).name.clone(),
        Target::Part(index) => format!("Select {}", s.doc.components[*index].reference),
        Target::Violation(id) => match s.doc.violations.iter().find(|v| v.id == *id).map(|v| &v.place) {
            Some(Place::Board { .. }) => "Show on the board".into(),
            _ => "Show on the schematic".into(),
        },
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
        Target::Part(_) => &icons::PART,
        Target::Violation(_) => &icons::CHECKS,
        Target::Net(_) => &icons::NET,
    }
}

fn label(hit: &Hit, c: &Colors) -> El {
    let mut spans = Vec::new();
    for &b in &hit.matched {
        let len = hit.label[b..].chars().next().map_or(1, char::len_utf8);
        spans.push(Span { start: b as u32, end: (b + len) as u32, color: Some(c.ink), ..Span::default() });
    }
    rich(hit.label.clone(), spans).font(ty::BODY).color(if hit.matched.is_empty() { c.ink } else { c.ink_muted }).max_lines(1).truncate()
}

fn item(s: &State, hit: &Hit, index: usize, c: &Colors) -> El {
    let keys = match &hit.target {
        Target::Command(a) => Some(caps(c, &s.keymap.caps(*a))),
        _ => None,
    };
    row().key(format!("hit{index}"))
        .h(ITEM_H)
        .px(12.0)
        .gap(12.0)
        .items_center()
        .cursor(Cursor::Pointer)
        .on_press_tx(move |s: &mut State, tx| {
            tx.instant();
            s.ui.palette_index = index;
            s.activate_hit(tx);
        })
        .child(icon(glyph_for(s, &hit.target), 16.0).color(c.ink_muted))
        .child(el().grow(1.0).min_w(0.0).child(label(hit, c)))
        .child(text(hit.meta.clone()).font(ty::LABEL).color(c.ink_muted).max_w(200.0).truncate())
        .children(keys.map(|k| row().w(84.0).justify_end().child(k)))
}

fn footer(s: &State, selected: Option<&Hit>, c: &Colors) -> El {
    let hint = |keys: &[&str], words: String| {
        row().gap(6.0).items_center().child(caps(c, &keys.iter().map(|k| (*k).to_owned()).collect::<Vec<_>>())).child(text(words).font(ty::LABEL).color(c.ink_muted).truncate())
    };
    let nets = if s.board_drawn() { "   # nets" } else { "" };
    let checks = if s.doc.violations.is_empty() { "" } else { "   ! checks" };
    let scopes = s.ui.query.text.is_empty().then(|| text(format!("> commands   @ parts{nets}{checks}")).font(ty::MONO).color(c.ink_muted.alpha(0.8)));
    row().h(ITEM_H)
        .px(12.0)
        .gap(16.0)
        .items_center()
        .border_sides([0.5, 0.0, 0.0, 0.0], c.rule)
        .children(selected.map(|h| hint(&["\u{21b5}"], verb(s, h))))
        .child(hint(&["\u{2191}", "\u{2193}"], "Move".into()))
        .child(spacer())
        .children(scopes)
}

pub fn view(s: &State, window_h: f32) -> El {
    let c = &s.theme.c;
    let groups = search(s);
    let total: usize = groups.iter().map(|g| g.hits.len()).sum();
    let index = s.ui.palette_index.min(total.saturating_sub(1));
    let mut rows = Vec::new();
    let mut slots: Vec<(f32, f32, usize)> = Vec::new();
    let (mut y, mut n) = (0.0, 0);
    let mut selected = None;
    let mut highlight_y = 0.0;
    for g in &groups {
        rows.push(row().h(GROUP_H).px(12.0).items_center().child(text(g.title).font(ty::MICRO).color(c.ink_muted)));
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
            .motion(motion::FAST)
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
    let empty = (total == 0).then(|| {
        let hint = match scope_of(&s.ui.query.text) {
            (Some('>'), q) => format!("No command of the {} view matches \u{201c}{q}\u{201d}.", if s.ui.view == View::Schematic { "schematic" } else { "board" }),
            (None, _) if !s.doc.components.is_empty() => "No matches. Type a reference such as R1, or > for commands.".to_owned(),
            _ => "No matches.".to_owned(),
        };
        row().h(ITEM_H * 2.0).px(12.0).items_center().child(text(hint).font(ty::BODY).color(c.ink_muted))
    });
    let query = text_input(&s.ui.query, ty::QUERY)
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
            Key::Down => {
                s.step_palette(1);
                true
            }
            Key::Up => {
                s.step_palette(-1);
                true
            }
            Key::Enter => {
                tx.instant();
                s.activate_hit(tx);
                true
            }
            _ => false,
        });
    let top = (window_h * 0.12).max(window_h * 0.5 - 220.0);
    let sheet = col()
        .key("palette")
        .w(WIDTH)
        .padding(radius::SHEET_INSET)
        .fill(c.raised)
        .radius(radius::SHEET)
        .border(0.5, c.edge)
        .shadow(24.0, 64.0, c.shadow)
        .role("dialog")
        .label("Command palette")
        .child(row().h(44.0).px(12.0).gap(12.0).items_center().child(icon(&rune_kit::glyphs::SEARCH, 16.0).color(c.ink_muted)).child(query).child(caps(c, &["Esc".into()])))
        .child(el().h(0.5).fill(c.rule).my(2.0))
        .child(results.py(2.0))
        .children(empty)
        .child(footer(s, selected, c).mt(2.0));
    el().key("palette-scrim")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .fill(c.scrim)
        .modal_tx(true, |s: &mut State, tx| {
            tx.instant();
            s.ui.palette_open = false;
        })
        .child(el().w_full().pt(top).justify_center().items_start().child(sheet))
}

#[cfg(test)]
mod tests {
    use super::fuzzy;

    #[test]
    fn subsequence_takes_word_starts_and_runs_only() {
        assert!(fuzzy("lay", "Switch between Kelvin and KiCad keys").is_none());
        assert!(fuzzy("necl", "Next copper layer").is_some());
        assert!(fuzzy("nxcl", "Next copper layer").is_none());
        assert_eq!(fuzzy("lay", "Next copper layer").map(|h| h.1), Some(vec![12, 13, 14]));
    }
}
