use rune::{Color, Cursor, El, el, icon, row, text};

use super::super::keymap::Action;
use super::super::{State, icons};
use super::{Memory, TabInfo, tabs};
use crate::theme::{Colors, motion, radius, size, space, text as ty};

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
        .size(size::TAB_CLOSE, size::TAB_CLOSE)
        .center()
        .radius(radius::TIP)
        .role("button")
        .label(format!("Close {title}"))
        .help(format!("Close {title}"))
        .cursor(Cursor::Pointer)
        .hover(c.hover)
        .press(c.pressed)
        .motion(motion::FAST)
        .on_press(move |s: &mut State| super::close_tab(s, index))
        .child(icon(&rune_kit::glyphs::CLOSE, 10.0).color(c.ink_muted))
}

fn tab(s: &State, c: &Colors, tab: &TabInfo, closable: bool, width: f32) -> El {
    let index = tab.index;
    let ink = if tab.active { c.ink } else { c.ink_muted };
    let dot = match (&tab.agent, tab.unsaved) {
        (Some(_), _) => Some(el().size(size::DOT, size::DOT).radius(radius::FULL).fill(c.accent).a11y_hidden()),
        (None, true) => Some(el().size(size::DOT, size::DOT).radius(radius::FULL).fill(c.ink_muted).a11y_hidden()),
        (None, false) => None,
    };
    let name = text(tab.title.clone()).font(ty::LABEL_STRONG).color(ink).truncate_middle().min_w(0.0).motion(motion::AT_ONCE);
    let mut body = row().key(format!("tab-{index}"))
        .h(space::ROW_H)
        .max_w(width)
        .min_w(0.0)
        .pl(space::ROW_PAD)
        .pr(if closable { space::STRIP_PAD } else { space::ROW_PAD })
        .gap(size::DOT)
        .items_center()
        .radius(radius::ROW)
        .fill(if tab.active && closable { c.active } else { Color::TRANSPARENT })
        .role("tab")
        .label(tab.title.clone())
        .focus_selected(tab.active)
        .help(help_of(tab))
        .on_press_tx(move |s: &mut State, tx| {
            tx.instant();
            super::show(s, index);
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

fn room_for_chips() -> Option<f32> {
    let (identity, search, strip) = (rune::memo::layout("identity"), rune::memo::layout("search"), rune::memo::layout_size("tabs"));
    let ([identity_x, _, identity_w, _], [search_x, ..], [strip_w, _]) = (identity?, search?, strip?);
    let others = identity_w - strip_w;
    Some(search_x - space::EDGE - identity_x - others - 2.0 * (space::ROW_H + space::STRIP_GAP))
}

fn shown(list: &[TabInfo], room: Option<f32>) -> (Vec<&TabInfo>, Vec<&TabInfo>) {
    let fit = room.map_or(list.len(), |room| (((room + space::STRIP_GAP) / (size::TAB_MIN_W + space::STRIP_GAP)).floor().max(1.0)) as usize);
    if fit >= list.len() {
        return (list.iter().collect(), Vec::new());
    }
    let active = list.iter().position(|tab| tab.active).unwrap_or(0);
    let start = active.saturating_sub(fit - 1).min(list.len() - fit);
    let shown: Vec<&TabInfo> = list[start..start + fit].iter().collect();
    let hidden: Vec<&TabInfo> = list[..start].iter().chain(&list[start + fit..]).collect();
    (shown, hidden)
}

fn more_button(c: &Colors, hidden: &[&TabInfo]) -> El {
    let next = hidden[0].index;
    let names: Vec<&str> = hidden.iter().map(|tab| tab.title.as_str()).collect();
    el().key("tab-more")
        .h(space::ROW_H)
        .min_w(space::ROW_H)
        .px(space::STRIP_PAD)
        .center()
        .radius(radius::ROW)
        .role("button")
        .label(format!("{} more tabs", hidden.len()))
        .help(if names.len() > 1 { format!("Show {}. Also open: {}", names[0], names[1..].join(", ")) } else { format!("Show {}", names[0]) })
        .cursor(Cursor::Pointer)
        .hover(c.hover)
        .press(c.pressed)
        .motion(motion::FAST)
        .on_press_tx(move |s: &mut State, tx| {
            tx.instant();
            super::show(s, next);
        })
        .child(text(format!("+{}", hidden.len())).font(ty::LABEL_STRONG).color(c.ink_muted))
}

pub fn view(s: &State) -> El {
    let c = &s.theme.c;
    let list = tabs(s);
    let closable = list.len() > 1;
    let room = room_for_chips();
    let (chips, hidden) = shown(&list, room);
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
    let width = room.map_or(size::TAB_W, |room| (room / chips.len() as f32 - space::STRIP_GAP).clamp(size::TAB_MIN_W, size::TAB_W));
    row().key("tabs")
        .role("tablist")
        .label("Projects")
        .focus_group()
        .gap(space::STRIP_GAP)
        .items_center()
        .min_w(0.0)
        .children(chips.into_iter().map(|info| tab(s, c, info, closable, width)))
        .children((!hidden.is_empty()).then(|| more_button(c, &hidden)))
        .child(add)
}
