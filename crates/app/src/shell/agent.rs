use rune::{El, ScrollSpec, col, el, icon, row, spacer, text};
use rune_kit::glyphs;

use super::State;
use super::chrome::{pill, surface};
use super::keymap::Action;
use super::model::{AgentSession, Proposal};
use crate::theme::{Colors, motion, radius, size as sizes, text as ty};

pub const CARD_W: f32 = 440.0;
const LINE_CHARS: usize = 52;
const LINE_H: f32 = 18.0;
pub(super) const LINES_SHOWN: usize = 12;

pub(super) fn proposal_lines(p: &Proposal) -> usize {
    let wrapped: usize = p.commands.iter().take(p.files).map(|line| line.chars().count().div_ceil(LINE_CHARS).max(1)).sum();
    wrapped + p.commands.len() - p.files.min(p.commands.len())
}

pub(super) fn presence_dot(c: &Colors, busy: bool) -> El {
    let halo = el().key("presence-halo")
        .absolute(-4.0, -4.0)
        .size(14.0, 14.0)
        .radius(radius::FULL)
        .fill(c.ink.alpha(0.18))
        .looping(motion::breathe(1.0, 0.0));
    el().size(6.0, 6.0).radius(radius::FULL).fill(c.ink).children(busy.then_some(halo))
}

fn elapsed(secs: u32) -> String {
    format!("{}:{:02}", secs / 60, secs % 60)
}

pub fn presence(s: &State, session: &AgentSession) -> El {
    let c = &s.theme.c;
    let pending = s.doc.agent.proposal.is_some();
    let doing = if pending { "Waiting for your review".to_owned() } else { session.activity.clone() };
    pill(c)
        .key("agent")
        .pl(14.0)
        .pr(12.0)
        .gap(10.0)
        .max_w(520.0)
        .role("status")
        .label(format!("{} is attached", session.name))
        .child(presence_dot(c, !pending))
        .child(text(session.name.clone()).font(ty::LABEL_STRONG).color(c.ink))
        .child(text(doing).font(ty::LABEL).color(c.ink_muted).truncate().shrink())
        .child(text(elapsed(session.elapsed_s)).font(ty::FIGURE).color(c.ink_muted))
}

fn button(s: &State, key: &str, label: &str, caps: Vec<String>, primary: bool) -> El {
    super::chrome::button_caps(&s.theme.kit, &s.theme.c, key, label, caps, super::chrome::Weight::of(primary))
}

fn answers(s: &State) -> El {
    let c = &s.theme.c;
    let line = row().padding(8.0).pt(12.0).gap(8.0).items_center();
    let reject = |label, primary| button(s, "reject", label, s.keymap.caps(Action::RejectProposal), primary).on_press(|s: &mut State| s.run(Action::RejectProposal));
    if s.proposal_stale() {
        return line
            .child(el().ml(4.0).size(sizes::STATUS_DOT, sizes::STATUS_DOT).radius(radius::FULL).fill(c.error).a11y_hidden())
            .child(text("No longer applies").font(ty::LABEL_STRONG).color(c.ink))
            .child(spacer())
            .child(reject("Dismiss", true));
    }
    line.child(spacer())
        .child(reject("Reject", false))
        .child(button(s, "accept", "Accept", s.keymap.caps(Action::AcceptProposal), true).on_press(|s: &mut State| s.run(Action::AcceptProposal)))
}

pub fn proposal(s: &State, p: &Proposal, width: f32) -> El {
    let c = &s.theme.c;
    let line = |(index, cmd): (usize, &String)| {
        let line = text(cmd.clone()).font(ty::MONO);
        if index < p.files { line.color(c.ink).wrap() } else { line.color(c.ink_muted).max_lines(1).truncate() }
    };
    let commands = col()
        .key("proposal-lines")
        .padding(10.0)
        .gap(2.0)
        .radius(radius::ROW)
        .fill(c.well)
        .children(p.commands.iter().enumerate().map(line));
    let commands = if proposal_lines(p) > LINES_SHOWN { commands.max_h(LINE_H * LINES_SHOWN as f32).scroll(ScrollSpec { stick_bottom: false }).scroll_edge_fade(LINE_H) } else { commands };
    surface(c)
        .key("proposal")
        .w(width)
        .on_layout(|s: &mut State, [_, y, _, height]| s.agent_bar.card_bottom = Some(y + height))
        .padding(4.0)
        .transition(motion::rise(motion::MODERATE, motion::MODERATE_EXIT, -6.0))
        .role("dialog")
        .label(format!("Proposal from {}", p.author))
        .child(
            col().px(12.0)
                .pt(10.0)
                .pb(12.0)
                .gap(6.0)
                .child(row().gap(8.0).items_center().child(icon(&glyphs::SPARKLE, 14.0).color(c.ink_muted)).child(text(format!("Proposal from {}", p.author)).font(ty::LABEL).color(c.ink_muted)))
                .child(text(p.title.clone()).font(ty::BODY_STRONG).color(c.ink).truncate())
                .child(text(p.summary.clone()).font(ty::LABEL).color(c.ink_muted)),
        )
        .child(commands.mx(8.0))
        .child(answers(s))
}
