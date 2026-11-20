// Port of KiCad 10.0.8 pcbnew/widgets/appearance_controls.cpp (rebuildNets, onNetContextMenu: the net list with its ratsnest toggles, Show All Nets, Hide All Other Nets).

use std::borrow::Cow;

use rune::{Cursor, El, GrowthSpec, ScrollSpec, TextEdit, col, el, row, spacer, text};
use rune_kit::{Button, ButtonVariant, ControlSize, TextInput, glyphs};

use super::super::State;
use super::super::checks::panel_kit;
use super::super::chrome::{swap, weighted};
use super::WIDTH;
use crate::theme::{radius, space, text as ty};

const ROW_H: f32 = space::ROW_H;
const TOOLBAR_H: f32 = 68.0;

pub fn shown(s: &State) -> Vec<usize> {
    let needle = s.net_filter.text.trim().to_lowercase();
    (0..s.doc.nets.len()).filter(|&at| !s.doc.nets[at].name.is_empty() && (needle.is_empty() || s.doc.nets[at].name.to_lowercase().contains(&needle))).collect()
}

fn net_at(s: &State, position: usize) -> Option<usize> {
    if s.net_filter.text.trim().is_empty() {
        let mut named = (0..s.doc.nets.len()).filter(|&at| !s.doc.nets[at].name.is_empty());
        named.nth(position)
    } else {
        shown(s).get(position).copied()
    }
}

fn row_key(s: &State, position: usize) -> Cow<'_, str> {
    Cow::Owned(net_at(s, position).map_or_else(String::new, |at| format!("net-row-{}", s.doc.nets[at].code)))
}

fn net_row(s: &State, position: usize) -> El {
    let c = &s.theme.c;
    let Some(at) = net_at(s, position) else { return el() };
    let net = &s.doc.nets[at];
    let (name, code) = (net.name.clone(), net.code);
    let visible = !s.appearance.hidden_nets.contains(&net.name);
    let lit = s.net == Some(code);
    let toggle = name.clone();
    row().key(format!("net-row-{code}"))
        .h(ROW_H)
        .pl(8.0)
        .pr(2.0)
        .gap(8.0)
        .items_center()
        .radius(radius::ROW)
        .fill(if lit { c.accent_wash } else { rune::Color::TRANSPARENT })
        .hover(c.hover)
        .cursor(Cursor::Pointer)
        .help(format!("Jump to {} \u{b7} {} pads", net.name, net.pads))
        .on_press(move |s: &mut State| s.travel_to_net(code))
        .child(weighted(&net.name, ty::LABEL, ty::LABEL_STRONG, lit, if visible { c.ink } else { c.ink_muted }).truncate().min_w(0.0).grow(1.0))
        .child(text(net.pads.to_string()).font(ty::MICRO).color(c.ink_muted))
        .child(
            el().key(format!("eye-net-{code}"))
                .size(24.0, 24.0)
                .center()
                .radius(radius::TIP)
                .cursor(Cursor::Pointer)
                .hover(c.hover)
                .help(format!("Click to {} ratsnest for {}", if visible { "hide" } else { "show" }, net.name))
                .on_press(move |s: &mut State| s.toggle_net_ratsnest(&toggle))
                .child(swap(&glyphs::EYE, &glyphs::EYE_OFF, !visible, 16.0, if visible { c.ink_muted } else { c.ink_muted.alpha(0.7) })),
        )
}

fn filter_of(s: &mut State) -> &mut TextEdit {
    &mut s.net_filter
}

pub fn body(s: &State, room: f32) -> El {
    let c = &s.theme.c;
    let k = panel_kit(c);
    let listed = if s.net_filter.text.trim().is_empty() { s.doc.nets.iter().filter(|net| !net.name.is_empty()).count() } else { shown(s).len() };
    let filter = TextInput::new(&s.net_filter).width(None).label("Filter nets").placeholder("Filter nets").text_style(ty::LABEL).height(28.0).on_edit(filter_of).build(&k).key("net-filter").w_full();
    let button = |key: &'static str, title: &'static str, press: fn(&mut State)| Button::new(title).variant(ButtonVariant::Outline).control_size(ControlSize::Small).on_press(press).build(&k).key(key).grow(1.0);
    let toolbar = col().key("nets-toolbar").h(TOOLBAR_H).px(4.0).pt(4.0).gap(6.0).child(filter).child(row().gap(6.0).child(button("nets-show-all", "Show All", State::show_all_nets)).child(button("nets-hide-others", "Hide Others", State::hide_other_nets)));
    let list_h = (room - TOOLBAR_H - 8.0).max(ROW_H * 3.0).min(listed as f32 * ROW_H);
    let rows = col().key("nets-rows").growth(GrowthSpec::default()).virtual_rows(listed, ROW_H, row_key, net_row);
    let list = if listed == 0 {
        row().h(ROW_H * 2.0).px(8.0).items_center().child(text(if s.doc.nets.is_empty() { "The board has no nets." } else { "No net matches." }).font(ty::LABEL).color(c.ink_muted)).child(spacer())
    } else {
        col().key("nets-list").w(WIDTH - 8.0).h(list_h).scroll(ScrollSpec { stick_bottom: false }).child(rows)
    };
    col().child(toolbar).child(list)
}

impl State {
    pub fn toggle_net_ratsnest(&mut self, name: &str) {
        if !self.appearance.hidden_nets.remove(name) {
            self.appearance.hidden_nets.insert(name.to_owned());
        }
        self.show_appearance();
    }

    pub fn show_all_nets(&mut self) {
        self.appearance.hidden_nets.clear();
        self.show_appearance();
    }

    pub fn hide_other_nets(&mut self) {
        let Some(keep) = self.net.and_then(|code| self.doc.nets.iter().find(|net| net.code == code)).map(|net| net.name.clone()) else {
            self.toast("Nets", "Select a net first: press its name in the list.", false);
            return;
        };
        self.appearance.hidden_nets = self.doc.nets.iter().map(|net| net.name.clone()).filter(|name| !name.is_empty() && *name != keep).collect();
        self.show_appearance();
    }
}
