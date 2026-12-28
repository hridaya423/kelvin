use std::path::Path;

use rune::{Color, Cursor, El, Key, Tx, el, row, text};
use serde_json::{Value, json};

use super::super::menubar;
use super::{Menu, Row, SHEETS, first_item};
use crate::shell::agentbar::tasks;
use crate::shell::frame::Frame;
use crate::shell::{State, View, modal_open, native_menu, titlebar};
use crate::theme::{motion, radius, space, stroke, text as ty};

pub(crate) const LABEL: &str = "Use standard menu bar";
pub(in crate::shell) const H: f32 = space::ROW_H;
const KEYS: [&str; 12] = ["menu-title-0", "menu-title-1", "menu-title-2", "menu-title-3", "menu-title-4", "menu-title-5", "menu-title-6", "menu-title-7", "menu-title-8", "menu-title-9", "menu-title-10", "menu-title-11"];

pub(crate) fn at_start() -> bool {
    !crate::dialogs::session_only() && kelvin_engine::project::user_settings_dir().is_some_and(|dir| crate::kelvin_json::read(&dir).pointer("/window/menu_bar").and_then(Value::as_bool) == Some(true))
}

pub(crate) fn save(dir: &Path, on: bool) -> std::io::Result<()> {
    crate::kelvin_json::update(dir, |settings| settings["window"]["menu_bar"] = json!(on)).map_err(std::io::Error::other)
}

pub(in crate::shell) fn shown(s: &State) -> bool {
    s.ui.standard_menu && !cfg!(target_os = "macos") && s.tour.is_none() && s.ds.is_none() && !s.bots.shown && (modal_open(s) || !tasks::shown(s))
}

fn titles(s: &State) -> Vec<&'static str> {
    if s.manager.shown {
        return menubar::manager::titles().collect();
    }
    let mut titles: Vec<&'static str> = menubar::bar(s).iter().map(|menu| menu.0).collect();
    if !matches!(s.ui.view, View::Gerber | View::Board3d) {
        let edit = titles.iter().position(|title| *title == "Edit").map_or(titles.len(), |at| at + 1);
        titles.insert(edit, super::SELECTION_MENU);
    }
    titles
}

fn opened(s: &State) -> Option<usize> {
    let anchor = s.palette.menu.as_ref()?.anchor?;
    KEYS.iter().position(|key| *key == anchor)
}

fn open(s: &mut State, index: usize, tx: Option<&mut Tx>) {
    let title = titles(s)[index];
    let rows = native_menu::rows(s).into_iter().find_map(|row| match row {
        Row::Submenu { title: own, rows } if own == title => Some(rows),
        _ => None,
    });
    let rows = rows.unwrap_or_default();
    let first = first_item(&rows);
    s.palette.menu = Some(Menu { at: [0.0, 0.0], rows, open: None, open_sub: None, clear: None, anchor: Some(KEYS[index]) });
    if let Some(tx) = tx {
        tx.focus_when_shown(format!("{}-{first}", SHEETS[0]), true);
    }
}

pub(super) fn toggle(s: &mut State, tx: Option<&mut Tx>) {
    if opened(s).is_some() {
        s.palette.menu = None;
    } else {
        open(s, 0, tx);
    }
}

pub(super) fn step(s: &mut State, key: &Key, tx: &mut Tx) -> bool {
    let Some(at) = opened(s) else { return false };
    let count = titles(s).len();
    let next = match key {
        Key::Right => (at + 1) % count,
        Key::Left => (at + count - 1) % count,
        _ => return false,
    };
    open(s, next, Some(tx));
    true
}

pub(super) fn top(s: &State) -> f32 {
    if opened(s).is_some() { H } else { space::EDGE }
}

pub(super) fn place(s: &State, anchor: [f32; 4], width: f32, window_w: f32) -> Option<[f32; 2]> {
    opened(s).map(|_| [anchor[0].min(window_w - width - space::EDGE).max(space::EDGE), H])
}

fn bar(s: &State, frame: &Frame, over: bool) -> El {
    let c = &s.theme.c;
    let open_at = opened(s);
    let titles = titles(s).into_iter().enumerate().map(|(index, title)| {
        let key = if over { format!("{}-over", KEYS[index]) } else { KEYS[index].to_owned() };
        let title = s.tr(title).to_owned();
        let button = row()
            .key(key)
            .h(space::BUTTON_H)
            .px(space::ROW_PAD)
            .items_center()
            .radius(radius::ROW)
            .fill(if open_at == Some(index) { c.active } else { Color::TRANSPARENT })
            .hover(c.hover)
            .press(c.pressed)
            .cursor(Cursor::Pointer)
            .role("menuitem")
            .focusable(!over)
            .focus_ring(stroke::RING, -stroke::RING, c.focus_ring)
            .preserve_focus_on_press(true)
            .label(title.clone())
            .on_press_tx(move |s: &mut State, tx| {
                tx.instant();
                if opened(s) == Some(index) {
                    s.palette.menu = None;
                } else {
                    let keys = tx.by_keys();
                    open(s, index, keys.then_some(tx));
                }
            })
            .child(text(title).font(ty::BODY).color(c.ink));
        if over {
            button.on_pointer_move(move |s: &mut State, _| {
                if opened(s).is_some_and(|at| at != index) {
                    open(s, index, None);
                }
            })
        } else {
            button.on_key(move |s: &mut State, ev: &rune::KeyEvent, tx: &mut Tx| {
                let down = ev.key == Key::Down;
                if down {
                    open(s, index, Some(tx));
                }
                down
            })
        }
    });
    let sidebar = titlebar::sidebar_button(s, frame, if over { "bar-sidebar-over" } else { "bar-sidebar" }).map(|button| button.h(space::BUTTON_H).focus_ring(stroke::RING, -stroke::RING, c.focus_ring).preserve_focus_on_press(true));
    let menus = row().gap(space::STRIP_GAP).items_center();
    let bar = row().key(if over { "menu-strip-over" } else { "menu-strip" }).pin(Some(0.0), Some(0.0), Some(0.0), None).h(H).px(space::EDGE).gap(space::STRIP_GAP).items_center().fill(c.panel).transition(motion::at_once());
    if over {
        bar.a11y_hidden().children(sidebar.map(El::inert)).child(menus.children(titles))
    } else {
        bar.tab_index(1).children(sidebar).child(menus.role("menubar").label("Menu bar").focus_group().children(titles))
    }
}

pub(in crate::shell) fn view(s: &State, frame: &Frame) -> Option<El> {
    shown(s).then(|| bar(s, frame, false))
}

pub(super) fn over(s: &State, window: [f32; 2]) -> Option<El> {
    opened(s).map(|_| el().key("menu-strip-layer").pin(Some(0.0), Some(0.0), Some(0.0), None).h(H).child(bar(s, &Frame::of(s, window), true)))
}
