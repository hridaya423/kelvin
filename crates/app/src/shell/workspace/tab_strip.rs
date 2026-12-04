use rune::{Color, Cursor, El, el, icon, row, text};

use super::super::keymap::Action;
use super::super::{State, icons};
use super::{Memory, TabInfo, tabs};
use crate::theme::{Colors, motion, radius, space, text as ty};

const TAB_MAX_W: f32 = 168.0;
const CLOSE: f32 = 18.0;

fn memory_note(memory: Memory) -> Option<String> {
    match memory {
        Memory::Measured(bytes) => Some(format!("{:.0} MB of memory", bytes as f64 / 1e6)),
        Memory::Opening(_) => Some("Opening".to_owned()),
        Memory::Unknown => None,
    }
}

fn help_of(tab: &TabInfo) -> String {
    let mut help = tab.title.clone();
    if tab.unsaved {
        help.push_str(" · unsaved changes");
    }
    if let Some(agent) = &tab.agent {
        help.push_str(&format!(" · {agent} proposes a change for review"));
    }
    if let Some(note) = memory_note(tab.memory) {
        help.push_str(" · ");
        help.push_str(&note);
    }
    help
}

fn close_button(c: &Colors, index: usize, title: &str) -> El {
    el().key(format!("tab-close-{index}"))
        .size(CLOSE, CLOSE)
        .center()
        .radius(radius::TIP)
        .role("button")
        .label(format!("Close {title}"))
        .cursor(Cursor::Pointer)
        .hover(c.hover)
        .press(c.pressed)
        .motion(motion::FAST)
        .on_press(move |s: &mut State| super::close_tab(s, index))
        .child(icon(&rune_kit::glyphs::CLOSE, 10.0).color(c.ink_muted))
}

fn tab(s: &State, c: &Colors, tab: &TabInfo, closable: bool) -> El {
    let index = tab.index;
    let ink = if tab.active { c.ink } else { c.ink_muted };
    let dot = match (&tab.agent, tab.unsaved) {
        (Some(_), _) => Some(el().size(6.0, 6.0).radius(radius::FULL).fill(c.accent).a11y_hidden()),
        (None, true) => Some(el().size(6.0, 6.0).radius(radius::FULL).fill(c.ink_muted).a11y_hidden()),
        (None, false) => None,
    };
    let name = text(tab.title.clone()).font(ty::LABEL_STRONG).color(ink).truncate().min_w(0.0).motion(motion::AT_ONCE);
    let mut body = row().key(format!("tab-{index}"))
        .h(space::ROW_H)
        .max_w(TAB_MAX_W)
        .min_w(0.0)
        .pl(8.0)
        .pr(if closable { 4.0 } else { 8.0 })
        .gap(6.0)
        .items_center()
        .radius(radius::ROW)
        .fill(if tab.active && closable { c.active } else { Color::TRANSPARENT })
        .role("tab")
        .label(tab.title.clone())
        .focus_selected(tab.active)
        .help(help_of(tab))
        .on_press_tx(move |s: &mut State, tx| {
            tx.instant();
            super::activate(s, index);
        })
        .child(name)
        .children(dot);
    if !tab.active {
        body = body.cursor(Cursor::Pointer).hover(c.hover).press(c.pressed).motion(motion::FAST);
    }
    if tab.active && closable {
        body = body.help_keys(s.keymap.caps(Action::NextTab));
    }
    if closable { body.child(close_button(c, index, &tab.title)) } else { body }
}

pub fn view(s: &State) -> El {
    let c = &s.theme.c;
    let list = tabs(s);
    let closable = list.len() > 1;
    let add = el().key("tab-new")
        .size(space::ROW_H, space::ROW_H)
        .center()
        .radius(radius::ROW)
        .role("button")
        .label("Open another project")
        .help("Open another project in a new tab")
        .help_keys(s.keymap.caps(Action::NewTab))
        .cursor(Cursor::Pointer)
        .hover(c.hover)
        .press(c.pressed)
        .motion(motion::FAST)
        .on_press_tx(|s: &mut State, tx| {
            tx.instant();
            s.run(Action::NewTab);
        })
        .child(icon(&icons::PLUS, 14.0).color(c.ink_muted));
    row().key("tabs")
        .role("tablist")
        .label("Projects")
        .focus_group()
        .gap(2.0)
        .items_center()
        .min_w(0.0)
        .children(list.iter().map(|info| tab(s, c, info, closable)))
        .child(add)
}
