use rune::{Cursor, El, Key, LoopSpec, col, edit_access, el, icon, row, spacer, text, text_input};
use rune_kit::glyphs;

use super::super::State;
use super::super::chrome::{caps, surface};
use super::super::keymap::Action;
use super::store::{Outcome, Turn};
use super::{choose_next, close, new_conversation, shown_path, submit};
use crate::theme::{Colors, motion, radius, text as ty};

pub const WIDTH: f32 = 640.0;
const SHOWN_TURNS: usize = 3;
const REPLY_LINES: usize = 8;
const SHOWN_STEPS: usize = 6;
const SPEAKER: f32 = 52.0;
const INDENT: f32 = SPEAKER + 8.0;

fn on_key(s: &mut State, ev: &rune::KeyEvent, tx: &mut rune::Tx) -> bool {
    let passed = s.keymap.actions(ev, tx, s.area()).into_iter().find(|action| matches!(action, Action::AcceptProposal | Action::RejectProposal | Action::StopAgent | Action::AgentBar));
    if let Some(action) = passed {
        tx.instant();
        s.run(action);
        return true;
    }
    match ev.key {
        Key::Enter if !ev.mods.shift => {
            tx.instant();
            submit(s);
            true
        }
        Key::Escape => {
            tx.instant();
            close(s);
            true
        }
        _ => false,
    }
}

fn dot(c: &Colors, busy: bool) -> El {
    let halo = el().key("agent-bar-halo").absolute(-4.0, -4.0).size(14.0, 14.0).radius(radius::FULL).fill(c.ink.alpha(0.18)).looping(LoopSpec::opacity(1.6, 0.0, 0.0, 1.0));
    el().size(6.0, 6.0).radius(radius::FULL).fill(c.ink).children(busy.then_some(halo))
}

fn elapsed(secs: u32) -> String {
    format!("{}:{:02}", secs / 60, secs % 60)
}

fn step_row(c: &Colors, key: String, words: &str, current: bool) -> El {
    let mark = if current { el().w(14.0).h(16.0).items_center().justify_center().child(dot(c, true)) } else { el().w(14.0).h(16.0).items_center().justify_center().child(icon(&glyphs::CHECK_SMALL, 14.0).color(c.ink_muted)) };
    row().key(key).gap(8.0).items_center().child(mark).child(text(words.to_owned()).font(ty::MONO).color(c.ink_muted).max_lines(1).truncate().shrink())
}

fn turn_view(s: &State, k: usize, turn: &Turn, last: bool) -> El {
    let c = &s.theme.c;
    let running = turn.outcome == Outcome::Running;
    let waiting = running && last && s.agent_bar.running.as_ref().is_some_and(|run| s.agents.pending.as_ref().is_some_and(|pending| run.sessions.contains(&pending.session)));
    let hidden = turn.steps.len().saturating_sub(SHOWN_STEPS);
    let steps = col().gap(2.0).children((hidden > 0).then(|| text(format!("{hidden} earlier steps")).font(ty::LABEL).color(c.ink_muted).pl(22.0))).children(
        turn.steps.iter().enumerate().skip(hidden).map(|(n, words)| step_row(c, format!("agent-step-{k}-{n}"), words, running && !waiting && n + 1 == turn.steps.len())),
    );
    let waiting_row = waiting.then(|| {
        row().key(format!("agent-waiting-{k}"))
            .gap(8.0)
            .items_center()
            .px(8.0)
            .h(28.0)
            .radius(radius::ROW)
            .fill(c.accent_wash)
            .child(icon(&glyphs::SPARKLE, 14.0).color(c.accent))
            .child(text("The proposal is on the canvas").font(ty::LABEL_STRONG).color(c.ink))
            .child(spacer())
            .child(text("Accept").font(ty::LABEL).color(c.ink_muted))
            .child(caps(c, &s.keymap.caps(Action::AcceptProposal)))
            .child(text("Reject").font(ty::LABEL).color(c.ink_muted))
            .child(caps(c, &s.keymap.caps(Action::RejectProposal)))
    });
    let thinking = running && !waiting && turn.steps.is_empty() && turn.reply.is_empty();
    let answer = match &turn.outcome {
        Outcome::Failed(cause) => Some(text(format!("{} stopped with an error: {cause}", turn.agent)).font(ty::BODY).color(c.error).max_lines(REPLY_LINES)),
        Outcome::Stopped if turn.reply.is_empty() => Some(text("Stopped. The design is as the accepted proposals left it.").font(ty::BODY).color(c.ink_muted)),
        _ if thinking => Some(text(format!("{} is reading the design\u{2026}", turn.agent)).font(ty::BODY).color(c.ink_muted)),
        _ if turn.reply.is_empty() => None,
        _ => Some(text(turn.reply.clone()).font(ty::BODY).color(if running { c.ink_muted } else { c.ink }).max_lines(REPLY_LINES)),
    };
    col().key(format!("agent-turn-{k}"))
        .gap(6.0)
        .child(row().gap(8.0).items_start().child(text("You").font(ty::LABEL_STRONG).color(c.ink_muted).w(SPEAKER).min_w(SPEAKER).pt(2.0)).child(text(turn.prompt.clone()).font(ty::BODY_MEDIUM).color(c.ink).max_lines(4).shrink()))
        .children((!turn.steps.is_empty()).then(|| steps.pl(INDENT)))
        .children(waiting_row.map(|row| row.ml(INDENT)))
        .children(answer.map(|answer| row().gap(8.0).items_start().child(text(turn.agent.clone()).font(ty::LABEL_STRONG).color(c.ink_muted).max_lines(1).truncate().w(SPEAKER).min_w(SPEAKER).pt(2.0)).child(answer.shrink())))
}

fn chip(s: &State) -> El {
    let c = &s.theme.c;
    let bar = &s.agent_bar;
    let name = bar.agent().map_or_else(String::new, |agent| agent.name.clone());
    let many = bar.agents.len() > 1 && bar.running.is_none();
    let label = match bar.agent() {
        Some(agent) => format!("Agent {name}, {}", shown_path(&agent.program)),
        None => "No agent".to_owned(),
    };
    row().key("agent-chip")
        .h(28.0)
        .pl(10.0)
        .pr(if many { 6.0 } else { 10.0 })
        .gap(4.0)
        .items_center()
        .radius(radius::ROW)
        .fill(c.well)
        .hover(c.hover)
        .press(c.pressed)
        .cursor(if many { Cursor::Pointer } else { Cursor::Default })
        .focusable(many)
        .role("button")
        .label(label)
        .child(text(name).font(ty::LABEL_STRONG).color(c.ink))
        .children(many.then(|| icon(&glyphs::CHEVRON_DOWN, 14.0).color(c.ink_muted)))
        .on_press(choose_next)
}

fn button(s: &State, key: &str, label: &str, action: Action) -> El {
    super::super::chrome::button_caps(&s.theme.kit, &s.theme.c, key, label, s.keymap.caps(action), super::super::chrome::Weight::of(false)).on_press(move |s: &mut State| s.run(action))
}

fn input_row(s: &State) -> El {
    let c = &s.theme.c;
    let bar = &s.agent_bar;
    let name = bar.agent().map_or("the agent", |agent| agent.name.as_str());
    let running = bar.running.as_ref();
    let input = text_input(&bar.edit, ty::BODY)
        .color(c.ink)
        .key("agent-input")
        .label(format!("Ask {name}"))
        .single_line()
        .autofocus()
        .grow(1.0)
        .min_w(0.0)
        .placeholder(if running.is_some() { format!(" {name} is working; Stop ends the run") } else { format!(" Ask {name} to check or change the design") }, c.ink_muted)
        .caret(c.accent, c.accent_wash)
        .on_edit(edit_access(|s: &mut State| &mut s.agent_bar.edit))
        .on_input_key(on_key);
    let trailing = match running {
        Some(run) => row().gap(8.0).items_center().child(text(elapsed((s.ui.now - run.started).max(0.0) as u32)).font(ty::FIGURE).color(c.ink_muted)).child(button(s, "agent-stop", "Stop", Action::StopAgent)),
        None => row().gap(6.0).items_center().child(text("Send").font(ty::LABEL).color(c.ink_muted)).child(caps(c, &["Enter".into()])),
    };
    row().h(44.0).px(8.0).gap(8.0).items_center().child(chip(s)).child(input).child(trailing)
}

fn no_agent(s: &State) -> El {
    let c = &s.theme.c;
    let config = s.agent_bar.home.as_ref().map(|home| shown_path(&home.config)).unwrap_or_default();
    col().key("agent-none")
        .px(16.0)
        .py(14.0)
        .gap(6.0)
        .child(text("No agent found on this computer").font(ty::BODY_STRONG).color(c.ink))
        .child(text("Kelvin hands your request to Claude Code, Codex or Droid when one is installed, or to an agent you list in").font(ty::BODY).color(c.ink_muted).max_lines(3))
        .child(text(config).font(ty::MONO).color(c.ink).max_lines(3))
        .child(row().pt(6.0).gap(6.0).items_center().child(spacer()).child(text("Close").font(ty::LABEL).color(c.ink_muted)).child(caps(c, &["Esc".into()])))
}

pub fn view(s: &State) -> Option<El> {
    let bar = &s.agent_bar;
    if !bar.open {
        return None;
    }
    let c = &s.theme.c;
    let turns = &bar.conversation.turns;
    let earlier = turns.len().saturating_sub(SHOWN_TURNS);
    let transcript = (!turns.is_empty()).then(|| {
        col().key("agent-transcript")
            .px(12.0)
            .pt(10.0)
            .pb(12.0)
            .gap(14.0)
            .child(
                row().gap(8.0)
                    .items_center()
                    .child(text(if earlier > 0 { format!("{earlier} earlier requests") } else { "This project".to_owned() }).font(ty::LABEL).color(c.ink_muted))
                    .child(spacer())
                    .children(bar.running.is_none().then(|| {
                        row().key("agent-new")
                            .h(24.0)
                            .px(8.0)
                            .items_center()
                            .radius(radius::ROW)
                            .hover(c.hover)
                            .press(c.pressed)
                            .cursor(Cursor::Pointer)
                            .focusable(true)
                            .role("button")
                            .label("Start a new conversation")
                            .child(text("New conversation").font(ty::LABEL).color(c.ink_muted))
                            .on_press(new_conversation)
                    })),
            )
            .children(turns.iter().enumerate().skip(earlier).map(|(k, turn)| turn_view(s, k, turn, k + 1 == turns.len())))
    });
    let problem = bar.problem.as_ref().map(|problem| row().key("agent-problem").px(16.0).py(8.0).gap(8.0).items_start().child(icon(&glyphs::CIRCLE_X, 14.0).color(c.warning)).child(text(problem.clone()).font(ty::LABEL).color(c.ink).max_lines(3).shrink()));
    let body = if bar.agents.is_empty() { no_agent(s) } else { input_row(s) };
    Some(
        surface(c)
            .key("agent-bar")
            .w(WIDTH)
            .padding(4.0)
            .transition(motion::at_once())
            .role("dialog")
            .label("Ask an agent")
            .children(transcript)
            .children((!turns.is_empty()).then(|| el().h(1.0).mx(8.0).fill(c.rule)))
            .children(problem)
            .child(body),
    )
}
