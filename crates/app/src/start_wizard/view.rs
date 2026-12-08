use rune::{Cursor, El, ScrollSpec, col, el, icon, row, spacer, text};
use rune_kit::{Button, ButtonVariant, glyphs};

use super::{Page, StartWizard, TITLE, view_agents, view_kicad, view_start};
use crate::preferences::appearance::Choice;
use crate::project_manager::wordmark::wordmark;
use crate::shell::State;
use crate::theme::{Colors, motion, radius, size, step, stroke, text as ty};

const COLUMN_MIN: f32 = 1120.0;
const COLUMN_MAX: f32 = 1360.0;
const GUTTER: f32 = 48.0;
const HEADER_H: f32 = 64.0;
const FOOTER_H: f32 = 72.0;
const MARK_W: f32 = 112.0;
const CONTROL_H: f32 = 36.0;
const BADGE: f32 = 20.0;
const TICK: f32 = 16.0;
const PREVIEW_MIN_H: f32 = 200.0;
const PREVIEW_MAX_H: f32 = 480.0;
const PREVIEW_REST_H: f32 = 536.0;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Weight {
    Primary,
    Secondary,
    Quiet,
}

pub fn button(c: &Colors, key: &str, label: impl Into<String>, weight: Weight, enabled: bool) -> El {
    let label = label.into();
    let (fill, ink, over, down) = match weight {
        Weight::Primary => (c.primary, c.primary_ink, c.ground.alpha(0.1), c.ground.alpha(0.18)),
        Weight::Secondary => (c.raised, c.ink, c.hover, c.pressed),
        Weight::Quiet => (rune::Color::TRANSPARENT, c.ink_muted, c.hover, c.pressed),
    };
    let face = row()
        .key(key.to_owned())
        .h(CONTROL_H)
        .px(step::S4)
        .gap(step::S2)
        .items_center()
        .justify_center()
        .radius(radius::CONTROL)
        .fill(fill)
        .role("button")
        .label(label.clone())
        .focus_ring(2.0, 2.0, c.accent)
        .child(text(label).font(ty::BODY_MEDIUM).color(ink));
    let face = if weight == Weight::Secondary { face.border(0.5, c.edge).shadow(1.0, 2.0, c.shadow.alpha(0.07)) } else { face };
    if enabled {
        face.hover(over).press(down).press_scale(motion::PRESS_SCALE).motion(motion::FAST).cursor(Cursor::Pointer)
    } else {
        face.group_opacity(motion::DISABLED_OPACITY, motion::DISABLED_OPACITY).disabled(true)
    }
}

pub fn panel(c: &Colors) -> El {
    col().radius(radius::PANEL).fill(c.raised).border(0.5, c.edge).clip_rounded(radius::PANEL)
}

pub fn section(c: &Colors, label: impl Into<String>) -> El {
    text(label.into()).font(ty::LABEL_STRONG).color(c.ink_muted)
}

pub fn note(c: &Colors, words: impl Into<String>) -> El {
    text(words.into()).font(ty::LABEL).color(c.ink_muted).wrap().min_w(0.0)
}

pub fn radio_mark(c: &Colors, on: bool) -> El {
    let mark = el().size(step::S4, step::S4).radius(radius::FULL).center().a11y_hidden();
    if on {
        mark.fill(c.primary).child(el().size(size::DOT, size::DOT).radius(radius::FULL).fill(c.primary_ink))
    } else {
        mark.border(stroke::RING, c.ink.alpha(0.28))
    }
}

pub fn tick(c: &Colors, key: String, label: String, on: bool) -> El {
    let mark = el().size(TICK, TICK).radius(radius::CHECK).center();
    let mark = if on { mark.fill(c.primary).child(icon(&glyphs::CHECK_SMALL, step::S3).color(c.primary_ink)) } else { mark.border(stroke::RING, c.ink.alpha(0.28)) };
    el().key(key)
        .size(step::S6, step::S6)
        .center()
        .radius(radius::KEYCAP)
        .role("checkbox")
        .label(label)
        .checked(on)
        .press_scale(motion::PRESS_SCALE)
        .motion(motion::FAST)
        .cursor(Cursor::Pointer)
        .focus_ring(2.0, 0.0, c.accent)
        .child(mark)
}

fn heading(p: &StartWizard) -> (&'static str, &'static str) {
    match p.page() {
        Page::Welcome => ("Welcome to Kelvin", "An agent-native PCB tool that opens your KiCad projects as they are."),
        Page::Kicad if p.found.is_empty() => ("Your KiCad", "No KiCad settings were found here, so Kelvin starts with its defaults."),
        Page::Kicad => ("Bring your KiCad with you", "Your settings and libraries come along. Your KiCad folder is only read."),
        Page::Agents => ("Connect your agents", "Let your coding agents read, check and edit your boards. Nothing is written until you connect."),
        Page::Start => ("Where do you want to start?", "Open a board you know, look around a demo, or begin a new one."),
    }
}

fn page_name(page: Page) -> &'static str {
    match page {
        Page::Welcome => "Welcome",
        Page::Kicad => "Your KiCad",
        Page::Agents => "Agents",
        Page::Start => "Start",
    }
}

fn steps(p: &StartWizard, c: &Colors) -> El {
    let items = p.pages.iter().enumerate().map(|(at, page)| {
        let (done, now) = (at < p.at, at == p.at);
        let badge = el().size(BADGE, BADGE).radius(radius::FULL).center();
        let badge = if now {
            badge.fill(c.primary).child(text((at + 1).to_string()).font(ty::MICRO).color(c.primary_ink))
        } else if done {
            badge.fill(c.active).child(icon(&glyphs::CHECK_SMALL, step::S3).color(c.ink))
        } else {
            badge.border(stroke::HAIRLINE, c.edge).child(text((at + 1).to_string()).font(ty::MICRO).color(c.ink_muted))
        };
        row().key(format!("wizard-step-{at}"))
            .gap(step::S2)
            .items_center()
            .child(badge)
            .child(text(page_name(*page)).font(if now { ty::BODY_STRONG } else { ty::BODY }).color(if now { c.ink } else { c.ink_muted }))
    });
    row().gap(step::S6).items_center().role("list").label(format!("Step {} of {}", p.at + 1, p.pages.len())).children(items)
}

fn header(p: &StartWizard, c: &Colors, width: f32) -> El {
    row().w_full()
        .h(HEADER_H)
        .justify_center()
        .items_center()
        .window_drag()
        .child(row().w(width).items_center().child(wordmark(MARK_W, c.ink)).child(spacer()).child(steps(p, c)))
}

fn footer(p: &StartWizard, c: &Colors, width: f32) -> El {
    let free = !p.asking_cancel && !p.agents.busy();
    let cancel = button(c, "wizard-cancel", "Cancel setup", Weight::Quiet, free).on_press(|s: &mut State| s.start_wizard_ask_cancel());
    let back = (p.at > 0).then(|| button(c, "wizard-back", "Back", Weight::Secondary, free).on_press(|s: &mut State| s.start_wizard_back()));
    let skip = matches!(p.page(), Page::Kicad | Page::Agents).then(|| button(c, "wizard-skip", "Skip", Weight::Secondary, free).on_press(|s: &mut State| s.start_wizard_skip()));
    let go = if p.last() {
        button(c, "wizard-finish", "Finish", Weight::Primary, free && p.can_go_on()).on_press(|s: &mut State| s.start_wizard_finish())
    } else {
        let label = match (p.page(), p.agents.ticked()) {
            _ if p.agents.busy() => "Connecting\u{2026}".to_owned(),
            (Page::Agents, 1) => "Connect 1 agent and continue".to_owned(),
            (Page::Agents, n) if n > 1 => format!("Connect {n} agents and continue"),
            _ => "Next".to_owned(),
        };
        button(c, "wizard-next", label, Weight::Primary, free && p.can_go_on()).on_press(|s: &mut State| s.start_wizard_next())
    };
    row().w_full()
        .h(FOOTER_H)
        .justify_center()
        .items_center()
        .border_sides([stroke::HAIRLINE, 0.0, 0.0, 0.0], c.rule)
        .child(row().w(width).gap(step::S2).items_center().child(cancel.ml(-step::S4)).child(spacer()).children(back).children(skip).child(go.min_w(104.0)))
}

fn appearance_card(s: &State, p: &StartWizard, c: &Colors, at: usize, choice: Choice, width: f32, preview_h: f32) -> El {
    let on = s.appearance_choice() == choice;
    let inner = width - 2.0 * step::S2 - 2.0 * stroke::RING;
    let picture = p.pictures.previews[at].as_ref();
    let ground = picture.map_or(c.substrate, |picture| picture.ground);
    let mut face = el().h(preview_h).radius(radius::CONTROL).fill(ground).center().border(0.5, c.edge).clip_rounded(radius::CONTROL);
    if let Some(picture) = picture {
        let fit = (inner / picture.size[0]).max(preview_h / picture.size[1]);
        face = face.child(el().size(picture.size[0] * fit, picture.size[1] * fit).pixels(&picture.pixels).key(format!("wizard-preview-{at}")).role("img").label(format!("A board in the {} appearance", choice.name())));
    }
    let about = match choice {
        Choice::Light => "Porcelain paper, for daylight work",
        Choice::Dark => "Low glare, for long evenings",
        Choice::System => "Changes with your computer",
    };
    col().key(format!("wizard-appearance-{at}"))
        .w(width)
        .px(step::S2)
        .py(step::S2)
        .gap(step::S2)
        .radius(radius::PLATE)
        .fill(c.raised)
        .border(if on { stroke::RING } else { 0.5 }, if on { c.ink } else { c.edge })
        .shadow(1.0, 3.0, c.shadow.alpha(if on { 0.14 } else { 0.05 }))
        .press_scale(motion::CARD_PRESS_SCALE)
        .motion(motion::FAST)
        .cursor(Cursor::Pointer)
        .role("radio")
        .label(format!("{} appearance", choice.name()))
        .checked(on)
        .focus_ring(2.0, 3.0, c.accent)
        .on_press(move |s: &mut State| s.choose_appearance(choice))
        .child(face)
        .child(
            row().px(step::S2)
                .py(step::S2)
                .gap(step::S3)
                .items_center()
                .child(radio_mark(c, on))
                .child(col().gap(step::HALF).min_w(0.0).child(text(choice.name()).font(ty::BODY_STRONG).color(c.ink)).child(text(about).font(ty::LABEL).color(c.ink_muted).truncate())),
        )
}

fn welcome(s: &State, p: &StartWizard, c: &Colors, width: f32, window_h: f32) -> El {
    let card_w = (width - 2.0 * step::S6) / 3.0;
    let preview_h = (window_h - PREVIEW_REST_H).clamp(PREVIEW_MIN_H, PREVIEW_MAX_H);
    let cards = Choice::ALL.into_iter().enumerate().map(|(at, choice)| appearance_card(s, p, c, at, choice, card_w, preview_h));
    col().gap(step::S3)
        .child(section(c, "Appearance"))
        .child(row().role("radiogroup").label("Appearance").gap(step::S6).children(cards))
        .child(note(c, "You can change this later in Preferences."))
}

fn question(s: &State, p: &StartWizard) -> El {
    let c = &s.theme.c;
    let keep = Button::new("Keep going").variant(ButtonVariant::Submit).on_press(|s: &mut State| s.start_wizard_keep_going()).build(&p.kit).key("wizard-keep-going");
    let defaults = Button::new("Use default settings").variant(ButtonVariant::Neutral).on_press(|s: &mut State| s.start_wizard_cancel()).build(&p.kit).key("wizard-use-defaults");
    let sheet = col()
        .key("start-wizard-question")
        .w(440.0)
        .px(step::S6)
        .py(step::S6)
        .gap(step::S4)
        .fill(c.raised)
        .radius(radius::SHEET)
        .border(0.5, c.edge)
        .shadow(24.0, 64.0, c.shadow)
        .role("dialog")
        .label("Cancel the setup?")
        .child(text("Cancel the setup?").font(ty::HEADING).color(c.ink))
        .child(text("If you cancel the setup, Kelvin chooses default settings for you.").font(ty::BODY).color(c.ink_muted).wrap())
        .child(row().gap(step::S2).child(keep).child(defaults));
    el().key("start-wizard-scrim")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .fill(c.scrim)
        .modal_tx(false, |s: &mut State, tx| {
            tx.instant();
            s.start_wizard_keep_going();
        })
        .center()
        .child(sheet)
}

pub fn view(s: &State, p: &StartWizard, window: [f32; 2]) -> El {
    let c = &s.theme.c;
    let width = (window[0] * 0.72).clamp(COLUMN_MIN, COLUMN_MAX).min(window[0] - 2.0 * GUTTER);
    let body_h = window[1] - HEADER_H - FOOTER_H;
    let top = ((window[1] - 760.0) * 0.45).clamp(step::S6, 192.0);
    let page = p.page();
    let (title, lead) = heading(p);
    let content = match page {
        Page::Welcome => welcome(s, p, c, width, window[1]),
        Page::Kicad => view_kicad::view(s, p, c, width),
        Page::Agents => view_agents::view(s, p, c, width),
        Page::Start => view_start::view(p, c, width, window[1]),
    };
    let head = col().gap(step::S2).child(text(title).font(ty::DISPLAY).color(c.ink)).child(text(lead).font(ty::LEAD).color(c.ink_muted).wrap());
    let sheet = col().key(format!("wizard-page-{}", page_name(page))).w(width).pt(top).pb(step::S6).gap(32.0).transition(motion::enter_only(motion::SLOW)).child(head).child(content);
    let flow = col()
        .key("start-wizard")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .fill(c.ground)
        .role("dialog")
        .label(TITLE)
        .modal_tx(false, |s: &mut State, tx| {
            tx.instant();
            s.start_wizard_ask_cancel();
        })
        .child(header(p, c, width))
        .child(col().key("wizard-body").h(body_h).items_center().scroll(ScrollSpec { stick_bottom: false }).scroll_edge_fade(step::S6).child(sheet))
        .child(footer(p, c, width));
    if p.asking_cancel {
        el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).child(flow).child(question(s, p))
    } else {
        flow
    }
}
