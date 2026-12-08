use kelvin_ax::ax::{Client, Link};
use rune::{Cursor, El, col, el, icon, row, spacer, text};
use rune_kit::glyphs;

use super::agents::{Progress, Row};
use super::view::{Weight, button, note, panel, section, tick};
use super::{StartWizard, marks};
use crate::shell::State;
use crate::shell::chrome::caps;
use crate::shell::keymap::Action;
use crate::theme::{Colors, motion, radius, step, stroke, text as ty};

const ROW_H: f32 = 56.0;
const HEAD_H: f32 = 36.0;
const ASIDE_W: f32 = 336.0;
const MARK_W: f32 = 24.0;
const QUIET_H: f32 = 28.0;

fn changes(row: &Row) -> String {
    if row.progress == Progress::Connected && row.seen.client == Client::ClaudeDesktop {
        return format!("In {}. Restart Claude Desktop to load it.", row.config);
    }
    let verb = if row.progress == Progress::Connected { "In" } else { "Adds a kelvin server to" };
    match &row.skill {
        Some(skill) => format!("{verb} {} and a skill in {}", row.config, skill.trim_end_matches("/SKILL.md")),
        None => format!("{verb} {}", row.config),
    }
}

fn status(p: &StartWizard, c: &Colors, entry: &Row) -> Option<El> {
    let client = entry.seen.client;
    Some(match (&entry.progress, &entry.seen.link) {
        (Progress::Connected, _) => row().gap(step::S1H).items_center().child(icon(&glyphs::CHECK, step::S3H).color(c.wire)).child(text("Connected").font(ty::BODY_MEDIUM).color(c.wire)),
        (Progress::Connecting, _) => row().child(text("Connecting\u{2026}").font(ty::BODY).color(c.ink_muted)),
        (Progress::Failed(_), _) => row().child(text("Not connected").font(ty::BODY_MEDIUM).color(c.error)),
        (Progress::Waiting, Link::Different(_)) => {
            let replace = button(c, &format!("wizard-replace-{}", client.id()), "Replace", Weight::Secondary, p.agents.exe.is_some() && !p.agents.busy());
            row().child(replace.label(format!("Replace the kelvin entry of {}", client.name())).on_press(move |s: &mut State| s.start_wizard_replace(client)))
        }
        _ => return None,
    })
}

fn found_row(p: &StartWizard, c: &Colors, entry: &Row, first: bool) -> El {
    let client = entry.seen.client;
    let waiting = matches!(entry.progress, Progress::Waiting | Progress::Failed(_));
    let tickable = waiting && p.agents.exe.is_some() && !matches!(entry.seen.link, Link::Different(_));
    let mark = if tickable {
        tick(c, format!("wizard-tick-{}", client.id()), format!("Connect {}", client.name()), entry.ticked).on_press(move |s: &mut State| s.start_wizard_tick(client))
    } else {
        el().w(MARK_W)
    };
    let detail = match (&entry.progress, &entry.seen.link) {
        (Progress::Failed(cause), _) => text(cause.clone()).font(ty::LABEL).color(c.error).wrap(),
        (Progress::Waiting, Link::Different(theirs)) => text(format!("A different kelvin entry is already there: {theirs}")).font(ty::LABEL).color(c.warning).truncate_middle(),
        _ => text(changes(entry)).font(ty::LABEL).color(c.ink_muted).truncate_middle(),
    };
    let face = row()
        .key(format!("wizard-agent-{}", client.id()))
        .min_h(ROW_H)
        .px(step::S4)
        .py(step::S2)
        .gap(step::S3)
        .items_center()
        .child(mark)
        .child(icon(marks::of(client), step::S5).color(c.ink))
        .child(col().gap(step::HALF).grow(1.0).min_w(0.0).child(text(client.name()).font(ty::BODY_STRONG).color(c.ink)).child(detail.min_w(0.0)))
        .children(status(p, c, entry));
    if first { face } else { face.border_sides([stroke::HAIRLINE, 0.0, 0.0, 0.0], c.rule) }
}

fn missing_row(c: &Colors, entry: &Row) -> El {
    row().key(format!("wizard-missing-{}", entry.seen.client.id()))
        .h(QUIET_H)
        .px(step::S4)
        .gap(step::S3)
        .items_center()
        .child(icon(marks::of(entry.seen.client), step::S3H).color(c.ink_muted))
        .child(text(entry.seen.client.name()).font(ty::LABEL_STRONG).color(c.ink_muted).w(112.0))
        .child(text(entry.config.clone()).font(ty::MONO).color(c.ink_muted).truncate_middle().grow(1.0).min_w(0.0))
}

fn spoken(names: &[&str], last: &str) -> String {
    match names {
        [rest @ .., end] if !rest.is_empty() => format!("{} {last} {end}", rest.join(", ")),
        _ => names.concat(),
    }
}

fn list(p: &StartWizard, c: &Colors) -> El {
    let found: Vec<&Row> = p.agents.found().collect();
    let missing: Vec<&Row> = p.agents.missing().collect();
    let title = match found.len() {
        0 => "No agent was found on this computer".to_owned(),
        1 => "1 agent found on this computer".to_owned(),
        n => format!("{n} agents found on this computer"),
    };
    let head = row().h(HEAD_H).items_center().child(section(c, title));
    let rows = (!found.is_empty()).then(|| panel(c).children(found.iter().enumerate().map(|(at, entry)| found_row(p, c, entry, at == 0))));
    let rest = (!missing.is_empty()).then(|| {
        let names: Vec<&str> = missing.iter().map(|entry| entry.seen.client.name()).collect();
        let lead = if found.is_empty() { "Works with" } else { "Also works with" };
        let one = if names.len() == 1 { "it" } else { "one" };
        let words = format!("{lead} {}. Install {one} later and add the command under \u{201c}Any other agent\u{201d}.", spoken(&names, "and"));
        let label = if p.agents.files { "Hide files" } else { "Show files" };
        let toggle = button(c, "wizard-files", label, Weight::Quiet, true).on_press(|s: &mut State| s.start_wizard_show_files());
        let files = p.agents.files.then(|| col().gap(step::S1).children(missing.iter().map(|entry| missing_row(c, entry))));
        col().gap(step::S1)
            .pt(step::S2)
            .child(col().px(step::S4).child(note(c, words)))
            .child(row().child(toggle))
            .children(files)
    });
    let no_command = p.agents.exe.is_none().then(|| note(c, "The kelvin command was not found beside this app, so nothing can be connected from here.").color(c.error));
    col().gap(step::S2).child(head).children(rows).children(no_command).children(rest)
}

fn aside(s: &State, p: &StartWizard, c: &Colors) -> El {
    let keys = s.keymap.caps(Action::AgentBar);
    let inside = (!p.agents.inside.is_empty()).then(|| {
        let names = spoken(&p.agents.inside, "or");
        panel(c)
            .px(step::S4)
            .py(step::S4)
            .gap(step::S2)
            .child(row().gap(step::S2).items_center().child(text("Inside Kelvin").font(ty::BODY_STRONG).color(c.ink)).child(spacer()).child(caps(c, &keys)))
            .child(note(c, format!("Ask {names} from the board you have open. Each change arrives as a proposal that you accept or reject.")))
    });
    let copied = match &p.agents.exe {
        Some(exe) if exe.contains(' ') => format!("\"{exe}\" mcp --attach"),
        Some(exe) => format!("{exe} mcp --attach"),
        None => "kelvin mcp --attach".to_owned(),
    };
    let copy = row()
        .key("wizard-copy-attach")
        .h(step::S6 + step::HALF * 2.0)
        .px(step::S2)
        .gap(step::S1H)
        .items_center()
        .radius(radius::ROW)
        .hover(c.hover)
        .press(c.pressed)
        .press_scale(motion::PRESS_SCALE)
        .motion(motion::FAST)
        .cursor(Cursor::Pointer)
        .role("button")
        .label("Copy the attach command")
        .focus_ring(2.0, 2.0, c.accent)
        .on_press_tx(move |_: &mut State, tx| tx.copy(copied.clone()))
        .child(icon(&glyphs::COPY, step::S3H).color(c.ink_muted))
        .child(text("Copy").font(ty::LABEL_STRONG).color(c.ink));
    let other = panel(c)
        .px(step::S4)
        .py(step::S4)
        .gap(step::S2)
        .child(row().items_center().child(text("Any other agent").font(ty::BODY_STRONG).color(c.ink)).child(spacer()).child(copy))
        .child(note(c, "Add this MCP command to it. It joins the Kelvin window you have open."))
        .child(el().px(step::S3).py(step::S2).radius(radius::ROW).fill(c.well).child(text("kelvin mcp --attach").font(ty::MONO).color(c.ink).selectable(true)));
    col().gap(step::S4).w(ASIDE_W).pt(HEAD_H + step::S2).children(inside).child(other)
}

pub fn view(s: &State, p: &StartWizard, c: &Colors, width: f32) -> El {
    row().gap(32.0).items_start().child(list(p, c).w(width - ASIDE_W - 32.0)).child(aside(s, p, c))
}
