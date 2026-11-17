use rune::{Color, Cursor, El, LoopSpec, col, el, icon, row, spacer, text};
use rune_kit::glyphs;

use super::State;
use super::chrome::{keycaps, pill, surface};
use super::keymap::Action;
use super::model::{AgentSession, Proposal};
use crate::theme::{Colors, motion, radius, space, text as ty};

const CARD_W: f32 = 440.0;

fn presence_dot(c: &Colors, busy: bool) -> El {
    let halo = el().key("presence-halo")
        .absolute(-4.0, -4.0)
        .size(14.0, 14.0)
        .radius(7.0)
        .fill(c.ink.alpha(0.18))
        .looping(LoopSpec::opacity(1.6, 0.0, 0.0, 1.0));
    el().size(6.0, 6.0).radius(3.0).fill(c.ink).children(busy.then_some(halo))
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

fn button(c: &Colors, key: &str, label: &str, caps: Vec<String>, primary: bool) -> El {
    let (fill, ink, cap_fill) = if primary { (c.accent, c.accent_ink, c.accent_ink.alpha(0.12)) } else { (c.ink.alpha(0.06), c.ink, c.ink.alpha(0.05)) };
    row().key(key.to_owned())
        .h(space::ROW_H)
        .pl(12.0)
        .pr(5.0)
        .gap(10.0)
        .items_center()
        .radius(radius::ROW)
        .fill(fill)
        .hover(if primary { Color::WHITE.alpha(0.12) } else { c.hover })
        .press(if primary { Color::BLACK.alpha(0.08) } else { c.active })
        .cursor(Cursor::Pointer)
        .child(text(label.to_owned()).font(ty::LABEL_STRONG).color(ink))
        .child(keycaps(c, &caps, if primary { c.accent_ink } else { c.ink_muted }, cap_fill))
}

pub fn proposal(s: &State, p: &Proposal) -> El {
    let c = &s.theme.c;
    let delta = row()
        .gap(6.0)
        .items_center()
        .child(text("Errors").font(ty::LABEL).color(c.ink_muted))
        .child(text(p.errors_before.to_string()).font(ty::FIGURE).color(c.ink_muted))
        .child(icon(&glyphs::ARROW_RIGHT, 12.0).color(c.ink_muted))
        .child(text(p.errors_after.to_string()).font(ty::FIGURE).color(c.ink));
    let commands = col()
        .padding(10.0)
        .gap(2.0)
        .radius(radius::ROW)
        .fill(c.well)
        .children(p.commands.iter().map(|cmd| text(cmd.clone()).font(ty::MONO).color(c.ink_muted).truncate()));
    surface(c)
        .key("proposal")
        .w(CARD_W)
        .padding(4.0)
        .transition(motion::rise(motion::MODERATE, motion::MODERATE_EXIT, -6.0))
        .role("dialog")
        .label(format!("Proposal from {}", p.author))
        .child(
            col().px(12.0)
                .pt(10.0)
                .pb(12.0)
                .gap(6.0)
                .child(row().gap(8.0).items_center().child(icon(&glyphs::SPARKLE, 14.0).color(c.ink_muted)).child(text(format!("Proposal from {}", p.author)).font(ty::LABEL).color(c.ink_muted)).child(spacer()).child(delta))
                .child(text(p.title.clone()).font(ty::BODY_STRONG).color(c.ink))
                .child(text(p.summary.clone()).font(ty::LABEL).color(c.ink_muted)),
        )
        .child(commands.mx(8.0))
        .child(
            row().padding(8.0)
                .pt(12.0)
                .gap(8.0)
                .items_center()
                .child(text("The preview is drawn on the board.").font(ty::LABEL).color(c.ink_muted).shrink())
                .child(spacer())
                .child(button(c, "reject", "Reject", s.keymap.caps(Action::RejectProposal), false).on_press(|s: &mut State| s.run(Action::RejectProposal)))
                .child(button(c, "accept", "Accept", s.keymap.caps(Action::AcceptProposal), true).on_press(|s: &mut State| s.run(Action::AcceptProposal))),
        )
}
