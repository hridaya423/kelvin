use kelvin_engine::pcb::track::BoardTrack;
use rune::{Color, Cursor, El, col, el, row, spacer, text};

use super::super::chrome::surface;
use super::super::{State, View};
use super::draw::Draw;
use super::Active;
use crate::theme::{motion, radius, space, text as ty};

const CARD_W: f32 = 260.0;
const SUGGESTED: usize = 3;

pub struct Candidate {
    pub net: Option<i32>,
    pub name: String,
    pub reason: &'static str,
}

fn selected_net(s: &State) -> Option<i32> {
    let board = s.engine.as_ref()?.design().board.as_ref().map(|(_, b)| b)?;
    s.selected.iter().find_map(|id| match board.tracks.iter().find(|t| t.uuid() == *id)? {
        BoardTrack::Track(t) => Some(t.net),
        BoardTrack::Via(v) => Some(v.net),
    })
    .filter(|net| *net > 0)
}

pub fn start_net(s: &State) -> Option<i32> {
    s.net.filter(|net| *net > 0).or_else(|| selected_net(s)).or(s.tools.zone_net)
}

fn name_of(s: &State, net: i32) -> Option<String> {
    s.doc.nets.iter().find(|n| n.code == net).map(|n| n.name.clone()).filter(|name| !name.is_empty())
}

pub fn candidates(s: &State, chosen: Option<i32>) -> Vec<Candidate> {
    let mut out: Vec<Candidate> = Vec::new();
    let offer = |net: Option<i32>, reason: &'static str, out: &mut Vec<Candidate>| {
        let Some(net) = net.filter(|net| *net > 0) else { return };
        if out.iter().any(|c| c.net == Some(net)) {
            return;
        }
        if let Some(name) = name_of(s, net) {
            out.push(Candidate { net: Some(net), name, reason });
        }
    };
    offer(chosen, "chosen", &mut out);
    offer(s.net, "highlighted", &mut out);
    offer(selected_net(s), "selected", &mut out);
    offer(s.tools.zone_net, "last zone", &mut out);
    let mut by_pads: Vec<_> = s.doc.nets.iter().filter(|n| n.code > 0 && !n.name.is_empty()).collect();
    by_pads.sort_by_key(|n| std::cmp::Reverse(n.pads));
    for n in by_pads.into_iter().take(SUGGESTED) {
        offer(Some(n.code), "most pads", &mut out);
    }
    out
}

pub fn choose(s: &mut State, net: Option<i32>) {
    if let Some(Active::Draw(d)) = &mut s.tools.active {
        d.set_net(net);
    }
}

fn entry(s: &State, candidate: &Candidate, on: bool) -> El {
    let c = &s.theme.c;
    let net = candidate.net;
    let none = net.is_none();
    let ink = if none && on { c.warning } else { c.ink };
    row()
        .key(format!("zone-net-{}", net.unwrap_or(0)))
        .h(space::ROW_H)
        .px(space::ROW_PAD)
        .gap(12.0)
        .items_center()
        .radius(radius::ROW)
        .fill(if on { c.hover } else { Color::TRANSPARENT })
        .motion(motion::FAST)
        .cursor(Cursor::Pointer)
        .role("menuitem")
        .on_press(move |s: &mut State| choose(s, net))
        .child(text(candidate.name.clone()).font(ty::LABEL).color(ink).truncate())
        .child(spacer())
        .child(text(candidate.reason).font(ty::MICRO).color(c.ink_muted))
}

pub fn view(s: &State, d: &Draw) -> Option<El> {
    if s.ui.view != View::Board || !d.zone() || d.started() {
        return None;
    }
    let c = &s.theme.c;
    let chosen = d.net();
    let layer = s.doc.layer(s.doc.active_layer).map(|l| l.name.clone()).unwrap_or_default();
    let mut rows: Vec<Candidate> = candidates(s, chosen);
    rows.push(Candidate { net: None, name: "No net".into(), reason: "" });
    let card = surface(c)
        .key("zone-card")
        .w(CARD_W)
        .padding(4.0)
        .role("menu")
        .transition(motion::fade(motion::FAST, motion::FAST_EXIT))
        .child(
            row()
                .h(space::ROW_H)
                .px(space::ROW_PAD)
                .items_center()
                .child(text(format!("Net of the zone on {layer}")).font(ty::LABEL_STRONG).color(c.ink))
                .child(spacer()),
        )
        .child(el().h(1.0).mx(space::ROW_PAD).my(4.0).fill(c.rule))
        .child(col().children(rows.iter().map(|candidate| entry(s, candidate, candidate.net == chosen))));
    Some(row().key("zone-card-row").pin(Some(0.0), Some(space::TOOL_STRIP_TOP + 44.0), Some(0.0), None).justify_center().child(card))
}
