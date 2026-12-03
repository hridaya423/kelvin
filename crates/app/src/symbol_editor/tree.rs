// Port of KiCad 10.0.8 common/lib_tree_model_adapter.cpp (UpdateSearchString: the rows of the tree under its filter).

use kelvin_engine::library::search::search;
use kelvin_engine::library::{LibraryKind, LibraryManager};
use kelvin_engine::sch::lib_symbol::str_num_cmp_ignore_case;
use rune::{Color, Cursor, El, GrowthSpec, Key, ScrollSpec, col, edit_access, el, icon, row, spacer, text, text_input};
use rune_kit::glyphs;

use super::{FILTER, TREE, WIDTH};
use crate::shell::chrome::{face, glide, hovered, surface};
use crate::shell::{List, State};
use crate::theme::{motion, radius, space, text as ty};

#[derive(Debug, Clone, PartialEq)]
pub enum TreeRow {
    Library { nickname: String, matches: Option<usize> },
    Symbol { nickname: String, name: String },
}

impl TreeRow {
    pub(super) fn key(&self) -> String {
        match self {
            TreeRow::Library { nickname, .. } => format!("sym-lib:{nickname}"),
            TreeRow::Symbol { nickname, name, .. } => format!("sym:{nickname}:{name}"),
        }
    }
}

pub(super) fn rows(libraries: &LibraryManager, filter: &str, expanded: &[String], pinned: &[String]) -> Vec<TreeRow> {
    let filter = filter.trim();
    if !filter.is_empty() {
        return filtered_rows(libraries, filter);
    }
    let mut nicknames: Vec<&String> = libraries.chooser_rows(LibraryKind::Symbol).map(|library| &library.nickname).collect();
    nicknames.sort_by(|a, b| pinned.contains(*b).cmp(&pinned.contains(*a)).then_with(|| str_num_cmp_ignore_case(a, b)));
    let mut rows = Vec::new();
    for nickname in nicknames {
        rows.push(TreeRow::Library { nickname: nickname.clone(), matches: None });
        if expanded.contains(nickname)
            && let Ok(loaded) = libraries.symbol_library(nickname)
        {
            rows.extend(loaded.infos.iter().map(|info| TreeRow::Symbol { nickname: nickname.clone(), name: info.name.clone() }));
        }
    }
    rows
}

fn filtered_rows(libraries: &LibraryManager, filter: &str) -> Vec<TreeRow> {
    let found = search(libraries, LibraryKind::Symbol, filter, usize::MAX, None);
    let mut groups: Vec<(&str, bool, i32, Vec<&str>)> = Vec::new();
    for hit in &found.hits {
        match groups.iter_mut().find(|group| group.0 == hit.library) {
            Some(group) => {
                group.1 |= hit.exact;
                group.2 = group.2.max(hit.score);
                group.3.push(&hit.name);
            }
            None => groups.push((&hit.library, hit.exact, hit.score, vec![&hit.name])),
        }
    }
    groups.sort_by(|a, b| b.1.cmp(&a.1).then(b.2.cmp(&a.2)).then_with(|| str_num_cmp_ignore_case(a.0, b.0)));
    let mut rows = Vec::new();
    for (nickname, _, _, names) in groups {
        rows.push(TreeRow::Library { nickname: nickname.to_owned(), matches: Some(names.len()) });
        for name in names {
            rows.push(TreeRow::Symbol { nickname: nickname.to_owned(), name: name.to_owned() });
        }
    }
    rows
}

fn tree_row(s: &State, i: usize) -> El {
    let c = &s.theme.c;
    let editor = &s.symbol_editor;
    let Some(entry) = editor.rows.get(i) else { return el() };
    let base = row().key(entry.key()).h(space::ROW_H).pr(8.0).gap(6.0).items_center().radius(radius::ROW).motion(motion::FAST).cursor(Cursor::Pointer).press(c.pressed);
    match entry {
        TreeRow::Library { nickname, matches } => {
            let open = matches.is_some() || editor.expanded.contains(nickname);
            let failed = editor.failed.iter().any(|(failed, _)| failed == nickname);
            let pinned = editor.pinned.contains(nickname);
            let toggled = nickname.clone();
            let chevron = icon(&glyphs::CHEVRON_DOWN, 14.0).color(c.ink_muted).rotate(if open { 0.0 } else { -std::f32::consts::FRAC_PI_2 }).rotate_motion(motion::FAST);
            let menu_of = nickname.clone();
            base.pl(6.0)
                .help(if failed { "Try to load the library again" } else if open { "Collapse library" } else { "Expand library" })
                .on_press(move |s: &mut State| s.toggle_symbol_library(toggled.clone()))
                .on_secondary_press(move |s: &mut State, at, _| {
                    let file = s.symbol_library_file(&menu_of);
                    crate::shell::palette::menu::open_tree_menu(s, [at.x, at.y], file, Some((LibraryKind::Symbol, menu_of.clone())))
                })
                .child(el().size(16.0, 16.0).center().child(chevron))
                .child(el().grow(1.0).min_w(0.0).child(text(nickname.clone()).font(ty::LABEL).color(c.ink).truncate()))
                .children(pinned.then(|| text("Pinned").font(ty::MICRO).color(c.ink_muted)))
                .children(failed.then(|| text("Not loaded").font(ty::LABEL).color(c.error)))
                .children(matches.map(|n| text(n.to_string()).font(ty::FIGURE).color(c.ink_muted)))
        }
        TreeRow::Symbol { nickname, name } => {
            let lib_id = format!("{nickname}:{name}");
            let active = editor.open.as_deref() == Some(lib_id.as_str());
            let menu_of = nickname.clone();
            base.pl(28.0)
                .fill(if active { c.accent_wash } else { Color::TRANSPARENT })
                .help(lib_id.clone())
                .on_press(move |s: &mut State| s.open_library_symbol(lib_id.clone(), false))
                .on_secondary_press(move |s: &mut State, at, _| {
                    let file = s.symbol_library_file(&menu_of);
                    crate::shell::palette::menu::open_tree_menu(s, [at.x, at.y], file, Some((LibraryKind::Symbol, menu_of.clone())))
                })
                .child(el().grow(1.0).min_w(0.0).child(text(name.clone()).font(if active { ty::LABEL_STRONG } else { ty::LABEL }).color(if active { c.ink } else { c.ink_muted }).truncate_middle().help_when_truncated(name.clone())))
        }
    }
}

fn filter_field(s: &State) -> El {
    let c = &s.theme.c;
    let input = text_input(&s.symbol_editor.filter, ty::BODY).color(c.ink)
        .key(FILTER)
        .label("Filter symbols")
        .single_line()
        .grow(1.0)
        .min_w(0.0)
        .placeholder("Filter", c.ink_muted)
        .caret(c.accent, c.accent_wash)
        .on_edit(edit_access(|s: &mut State| &mut s.symbol_editor.filter))
        .on_input_change(|s: &mut State, _| s.symbol_filter_changed())
        .on_input_key(|s: &mut State, ev, tx| match ev.key {
            Key::Down | Key::Up => {
                s.step_symbol_cursor(if ev.key == Key::Down { 1 } else { -1 }, tx);
                true
            }
            Key::Enter => {
                tx.instant();
                s.activate_symbol_row();
                true
            }
            Key::PageDown | Key::PageUp => {
                s.step_symbol_unit(if ev.key == Key::PageDown { 1 } else { -1 });
                true
            }
            Key::Tab => {
                s.step_symbol_field(if ev.mods.shift { -1 } else { 1 }, tx);
                true
            }
            Key::Escape => s.clear_symbol_filter(),
            _ => false,
        });
    row().key("sym-filter-box")
        .h(space::CONTROL)
        .mx(8.0)
        .px(8.0)
        .gap(8.0)
        .items_center()
        .radius(radius::ROW)
        .fill(c.well)
        .child(icon(&glyphs::SEARCH, 14.0).color(c.ink_muted))
        .child(input)
}

fn empty(s: &State) -> El {
    let c = &s.theme.c;
    let filter = s.symbol_editor.filter.text.trim();
    let (title, detail) = if filter.is_empty() {
        ("No symbol libraries".to_owned(), "The library tables of the project and the user list none. Add one in Preferences > Manage Symbol Libraries.".to_owned())
    } else {
        (format!("No symbol matches \u{201c}{filter}\u{201d}"), "The filter reads names, descriptions and keywords. Press Esc to clear it.".to_owned())
    };
    col().key("sym-empty").px(12.0).py(8.0).gap(4.0).child(text(title).font(ty::LABEL_STRONG).color(c.ink)).child(text(detail).font(ty::LABEL).color(c.ink_muted).wrap())
}

fn failure(s: &State) -> Option<El> {
    let c = &s.theme.c;
    let (nickname, cause) = s.symbol_editor.failed.last()?;
    Some(
        col().key("sym-failed")
            .mx(8.0)
            .px(12.0)
            .py(6.0)
            .gap(2.0)
            .radius(radius::ROW)
            .fill(c.well)
            .child(text(format!("{nickname} did not load")).font(ty::LABEL_STRONG).color(c.ink))
            .child(text(format!("{cause}. Fix its path in Preferences > Manage Symbol Libraries, then press its row to try again.")).font(ty::LABEL).color(c.ink_muted).wrap()),
    )
}

pub fn panel(s: &State, room: f32) -> El {
    let c = &s.theme.c;
    let editor = &s.symbol_editor;
    let count = editor.rows.len();
    let libraries = editor.rows.iter().filter(|r| matches!(r, TreeRow::Library { .. })).count();
    let header = row()
        .h(space::CONTROL)
        .px(12.0)
        .items_center()
        .gap(8.0)
        .on_secondary_press(|s: &mut State, at, _| crate::shell::palette::menu::open_tree_menu(s, [at.x, at.y], None, None))
        .child(text("Symbol libraries").font(ty::LABEL_STRONG).color(c.ink))
        .child(spacer())
        .child(text(libraries.to_string()).font(ty::FIGURE).color(c.ink_muted));
    let failure = failure(s);
    let body = if count == 0 {
        empty(s)
    } else {
        let lit = hovered(s, List::Symbols).or(editor.keyed.then_some(editor.cursor));
        let rows = col().key("sym-rows").growth(GrowthSpec::default()).virtual_rows(count, space::ROW_H, |s: &State, i| s.symbol_editor.rows.get(i).map(TreeRow::key).unwrap_or_default().into(), tree_row);
        let room = room - 2.0 * space::CONTROL - 16.0 - if failure.is_some() { 112.0 } else { 0.0 };
        col().px(4.0).pb(4.0).child(glide(List::Symbols, lit, space::ROW_H, count, [rows], c)).max_h(room.max(space::ROW_H)).scroll(ScrollSpec { stick_bottom: false })
    };
    surface(c)
        .key(TREE)
        .w(WIDTH)
        .clip_rounded(radius::PANEL)
        .motion(motion::MODERATE)
        .child(face(col(), "sym-tree-face").gap(4.0).child(header).child(filter_field(s)).children(failure).child(body))
}
