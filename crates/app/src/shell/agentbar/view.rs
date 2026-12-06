use rune::{Cursor, El, Key, ScrollSpec, col, edit_access, el, icon, row, spacer, text, text_input};
use rune_kit::glyphs;

use super::super::State;
use super::super::agent::presence_dot;
use super::super::chrome::{Weight, button_caps, caps, surface};
use super::super::keymap::Action;
use super::super::open::Opening;
use super::store::{Outcome, Turn};
use super::{choose_next, close, new_conversation, shown_path, submit};
use crate::theme::{Colors, motion, radius, size, space, text as ty};

pub const WIDTH: f32 = 640.0;
const SHOWN_TURNS: usize = 3;
const REPLY_LINES: usize = 8;
const SHOWN_STEPS: usize = 6;
const SPEAKER: f32 = 52.0;
const INDENT: f32 = SPEAKER + 8.0;
const SURFACE_PAD: f32 = 4.0;
const INPUT_H: f32 = space::CONTROL + space::ROW_PAD;
const WAITING_PAD: f32 = 10.0;
const TRANSCRIPT_TOP: f32 = 10.0;
const TRANSCRIPT_BOTTOM: f32 = 12.0;
const TURN_GAP: f32 = 14.0;
pub const WAITING_H: f32 = 2.0 * SURFACE_PAD + 2.0 * WAITING_PAD + space::ROW_H + 1.0 + INPUT_H;
const ROOM_BESIDE_REVIEW: f32 = 560.0;

fn review_turns_h(s: &State) -> f32 {
    (s.canvases[s.ui.view.canvas()].viewport()[1] as f32 - ROOM_BESIDE_REVIEW).clamp(size::TRANSCRIPT_REVIEW_MIN_H, size::TRANSCRIPT_REVIEW_H)
}

pub fn review_transcript_h(s: &State) -> f32 {
    TRANSCRIPT_TOP + review_turns_h(s) + TRANSCRIPT_BOTTOM
}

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

fn elapsed(secs: u32) -> String {
    format!("{}:{:02}", secs / 60, secs % 60)
}

fn step_row(c: &Colors, key: String, words: &str, current: bool) -> El {
    let mark = if current { el().w(14.0).h(16.0).items_center().justify_center().child(presence_dot(c, true)) } else { el().w(14.0).h(16.0).items_center().justify_center().child(icon(&glyphs::CHECK_SMALL, 14.0).color(c.ink_muted)) };
    row().key(key).gap(8.0).items_center().child(mark).child(text(words.to_owned()).font(ty::MONO).color(c.ink_muted).max_lines(1).truncate().shrink())
}

fn waiting_row(s: &State, k: usize) -> El {
    let c = &s.theme.c;
    let stale = s.proposal_stale();
    row().key(format!("agent-waiting-{k}"))
        .gap(space::ROW_PAD)
        .items_center()
        .pl(space::ROW_PAD)
        .pr(space::STRIP_GAP)
        .h(space::ROW_H)
        .radius(radius::CONTROL)
        .fill(c.accent_wash)
        .child(icon(&glyphs::SPARKLE, 14.0).color(c.accent))
        .child(text(if stale { "The proposal no longer applies" } else { "The proposal is on the canvas above" }).font(ty::LABEL_STRONG).color(c.ink).max_lines(1).truncate().shrink())
        .child(spacer())
        .child(button(s, "agent-reject", if stale { "Dismiss" } else { "Reject" }, Action::RejectProposal, false))
        .children((!stale).then(|| button(s, "agent-accept", "Accept", Action::AcceptProposal, false)))
}

fn turn_view(s: &State, k: usize, turn: &Turn, last: bool) -> El {
    let c = &s.theme.c;
    let running = turn.outcome == Outcome::Running;
    let hidden = turn.steps.len().saturating_sub(SHOWN_STEPS);
    let steps = col().gap(2.0).children((hidden > 0).then(|| text(format!("{hidden} earlier steps")).font(ty::LABEL).color(c.ink_muted).pl(22.0))).children(
        turn.steps.iter().enumerate().skip(hidden).map(|(n, words)| step_row(c, format!("agent-step-{k}-{n}"), words, running && last && n + 1 == turn.steps.len())),
    );
    let thinking = running && turn.steps.is_empty() && turn.reply.is_empty();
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
        .h(space::ROW_H)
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

fn button(s: &State, key: &str, label: &str, action: Action, primary: bool) -> El {
    button_caps(&s.theme.kit, &s.theme.c, key, label, s.keymap.caps(action), Weight::of(primary)).on_press(move |s: &mut State| s.run(action))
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
        .placeholder(if running.is_some() { format!("{name} is working; Stop ends the run") } else { format!("Ask {name} to check or change the design") }, c.ink_muted)
        .caret(c.accent, c.accent_wash)
        .on_edit(edit_access(|s: &mut State| &mut s.agent_bar.edit))
        .on_input_key(on_key);
    let trailing = match running {
        Some(run) => row().gap(8.0).items_center().child(text(elapsed((s.ui.now - run.started).max(0.0) as u32)).font(ty::FIGURE).color(c.ink_muted)).child(button(s, "agent-stop", "Stop", Action::StopAgent, false)),
        None => row().gap(6.0).items_center().child(text("Send").font(ty::LABEL).color(c.ink_muted)).child(caps(c, &["Enter".into()])),
    };
    row().h(INPUT_H).px(space::ROW_PAD).gap(space::ROW_PAD).items_center().child(chip(s)).child(input).child(trailing)
}

fn card(key: &'static str) -> El {
    col().key(key).px(space::DIALOG_PAD).py(14.0).gap(6.0).autofocus()
}

fn close_hint(c: &Colors) -> El {
    row().gap(6.0).items_center().child(text("Close").font(ty::LABEL).color(c.ink_muted)).child(caps(c, &["Esc".into()]))
}

fn no_project(s: &State) -> El {
    let c = &s.theme.c;
    let loading = matches!(s.opening, Opening::Loading { .. });
    let (title, words) = if loading { ("The project is still opening", "Ask again when the board or schematic shows.") } else { ("Open a project first", "The agent bar works on the schematic or board that is open.") };
    let open = (!loading).then(|| {
        button_caps(&s.theme.kit, c, "agent-open", "Open project\u{2026}", s.keymap.caps(Action::OpenProject), Weight::Primary)
            .press_scale(motion::PRESS_SCALE)
            .on_press(|s: &mut State| {
                close(s);
                s.run(Action::OpenProject);
            })
    });
    card("agent-no-project")
        .child(text(title).font(ty::BODY_STRONG).color(c.ink))
        .child(text(words).font(ty::BODY).color(c.ink_muted).max_lines(3))
        .child(row().pt(6.0).gap(6.0).items_center().children(open).child(spacer()).child(close_hint(c)))
}

fn no_agent(s: &State) -> El {
    let c = &s.theme.c;
    let config = s.agent_bar.home.as_ref().map(|home| shown_path(&home.config)).unwrap_or_default();
    card("agent-none")
        .child(text("No agent found on this computer").font(ty::BODY_STRONG).color(c.ink))
        .child(text("Kelvin hands your request to Claude Code, Codex or Droid when one is installed, or to an agent you list in").font(ty::BODY).color(c.ink_muted).max_lines(3))
        .child(text(config).font(ty::MONO).color(c.ink).max_lines(3))
        .child(
            row().pt(6.0)
                .gap(6.0)
                .items_center()
                .child(
                    row().key("agent-look-again")
                        .h(space::ROW_H)
                        .px(space::ROW_PAD)
                        .items_center()
                        .radius(radius::ROW)
                        .fill(c.well)
                        .hover(c.hover)
                        .press(c.pressed)
                        .cursor(Cursor::Pointer)
                        .focusable(true)
                        .role("button")
                        .label("Look for agents again")
                        .child(text("Look again").font(ty::LABEL_STRONG).color(c.ink))
                        .on_press(|s: &mut State| s.agent_bar.scan()),
                )
                .child(spacer())
                .child(close_hint(c)),
        )
}

fn transcript(s: &State, waiting: bool) -> El {
    let c = &s.theme.c;
    let bar = &s.agent_bar;
    let turns = &bar.conversation.turns;
    let earlier = turns.len().saturating_sub(SHOWN_TURNS);
    let header = (!waiting).then(|| row()
        .gap(8.0)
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
        })));
    let shown = col()
        .key("agent-turns")
        .max_h(if waiting { review_turns_h(s) } else { size::TRANSCRIPT_H })
        .min_h(0.0)
        .gap(TURN_GAP)
        .scroll(ScrollSpec { stick_bottom: true })
        .scroll_edge_fade(2.0 * space::ROW_PAD)
        .focusable(true)
        .role("region")
        .label("Conversation")
        .children(turns.iter().enumerate().skip(earlier).map(|(k, turn)| turn_view(s, k, turn, k + 1 == turns.len())));
    col().key("agent-transcript").px(12.0).pt(TRANSCRIPT_TOP).pb(TRANSCRIPT_BOTTOM).gap(TURN_GAP).children(header).child(shown)
}

pub fn view(s: &State) -> Option<El> {
    let bar = &s.agent_bar;
    if !bar.open {
        return None;
    }
    let c = &s.theme.c;
    let turns = &bar.conversation.turns;
    let project = s.engine.is_some();
    let waiting = super::waiting(s);
    let talked = project && !turns.is_empty();
    let problem = bar.problem.as_ref().filter(|_| project).map(|problem| row().key("agent-problem").px(space::DIALOG_PAD).py(8.0).gap(8.0).items_start().child(icon(&glyphs::CIRCLE_X, 14.0).color(c.warning)).child(text(problem.clone()).font(ty::LABEL).color(c.ink).max_lines(3).shrink()));
    let (body, card) = match (project, bar.agents.is_empty()) {
        (false, _) => (no_project(s), true),
        (true, true) => (no_agent(s), true),
        (true, false) => (input_row(s), false),
    };
    let mut panel = surface(c)
        .key("agent-bar")
        .w(WIDTH)
        .min_w(0.0)
        .shrink()
        .padding(SURFACE_PAD)
        .transition(motion::at_once())
        .role("dialog")
        .label("Ask an agent")
        .children(talked.then(|| transcript(s, waiting)))
        .children(waiting.then(|| col().key("agent-waiting").px(WAITING_PAD).py(WAITING_PAD).child(waiting_row(s, turns.len().saturating_sub(1)))))
        .children(talked.then(|| el().h(1.0).mx(space::ROW_PAD).fill(c.rule)))
        .children(problem)
        .child(body);
    if card {
        panel = panel.on_key(|s: &mut State, ev: &rune::KeyEvent, tx: &mut rune::Tx| {
            let closes = ev.key == Key::Escape;
            if closes {
                tx.instant();
                close(s);
            }
            closes
        });
    }
    Some(row().w_full().px(space::EDGE).justify_center().child(panel))
}
