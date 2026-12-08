use rune::{Cursor, El, col, el, icon, row, text};
use rune_kit::glyphs;

use super::StartWizard;
use super::open_with::Project;
use super::view::{Weight, button, note, panel, section};
use crate::shell::State;
use crate::shell::keymap::Action;
use crate::theme::{Colors, motion, radius, step, stroke, text as ty};

const ROW_H: f32 = 52.0;
const COLUMN_MIN_H: f32 = 400.0;
const COLUMN_MAX_H: f32 = 560.0;
const REST_H: f32 = 480.0;
const CAPTION_H: f32 = 28.0;

fn opens(c: &Colors, key: String, label: String, project: &Project) -> El {
    let file = project.file.clone();
    col().key(key)
        .hover_group()
        .cursor(Cursor::Pointer)
        .role("button")
        .label(label)
        .press_scale(motion::CARD_PRESS_SCALE)
        .motion(motion::FAST)
        .focus_ring(2.0, 2.0, c.accent)
        .on_press(move |s: &mut State| s.start_wizard_open_project(&file))
}

fn recent(p: &StartWizard, c: &Colors, height: f32) -> El {
    let rows = p.choices.recent.iter().enumerate().map(|(at, project)| {
        let face = opens(c, format!("wizard-recent-{at}"), format!("Open {}", project.name), project)
            .h(ROW_H)
            .px(step::S4)
            .justify_center()
            .gap(step::HALF)
            .hover(c.hover)
            .press(c.pressed)
            .child(text(project.name.clone()).font(ty::BODY_STRONG).color(c.ink).truncate())
            .child(text(project.file.parent().map(|folder| p.shown(folder)).unwrap_or_default()).font(ty::LABEL).color(c.ink_muted).truncate_head());
        if at == 0 { face } else { face.border_sides([stroke::HAIRLINE, 0.0, 0.0, 0.0], c.rule) }
    });
    let body = if p.choices.recent.is_empty() {
        let open = button(c, "wizard-open", "Open a project\u{2026}", Weight::Secondary, true).on_press(|s: &mut State| s.start_wizard_run(Action::OpenProject));
        panel(c).h(height).px(step::S4).py(step::S4).gap(step::S4).child(note(c, "No recent project was found in your KiCad settings.")).child(row().child(open))
    } else {
        let open = row().py(step::S2).child(button(c, "wizard-open", "Open another\u{2026}", Weight::Quiet, true).on_press(|s: &mut State| s.start_wizard_run(Action::OpenProject)));
        panel(c).h(height).children(rows).child(el().grow(1.0)).child(open.border_sides([stroke::HAIRLINE, 0.0, 0.0, 0.0], c.rule))
    };
    col().gap(step::S3).child(section(c, "Your recent KiCad projects")).child(body)
}

fn demos(p: &StartWizard, c: &Colors, width: f32, height: f32) -> El {
    let tray_h = (height - step::S4) / 2.0 - CAPTION_H;
    let cards = p.choices.demos.iter().enumerate().map(|(at, project)| {
        let picture = p.pictures.demos.get(at).and_then(Option::as_ref);
        let mut tray = el().h(tray_h).radius(radius::PLATE).fill(c.raised).border(0.5, c.edge).center().child(el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).radius(radius::PLATE).fill(c.hover).group_opacity(0.0, 1.0).motion(motion::FAST));
        if let Some(picture) = picture {
            let fit = ((width - step::S6) / picture.size[0]).min((tray_h - step::S4) / picture.size[1]).min(1.0);
            tray = tray.child(el().size(picture.size[0] * fit, picture.size[1] * fit).pixels(&picture.pixels).key(format!("wizard-demo-picture-{at}")).role("img").label(format!("{}, top side", project.name)));
        }
        let facts = picture.and_then(|picture| picture.facts).map(|facts| text(format!("{} footprints, {} layers", facts.footprints, facts.copper_layers)).font(ty::FIGURE).color(c.ink_muted));
        opens(c, format!("wizard-demo-{at}"), format!("Open the demo {}", project.name), project)
            .gap(step::S2)
            .child(tray)
            .child(row().px(step::S1).gap(step::S2).items_center().child(text(project.name.clone()).font(ty::BODY_STRONG).color(c.ink).truncate().shrink().grow(1.0)).children(facts))
    });
    let body = if p.choices.demos.is_empty() {
        panel(c).h(height).px(step::S4).py(step::S4).child(note(c, "This install of Kelvin has no demo projects."))
    } else {
        col().h(height).gap(step::S4).children(cards)
    };
    col().gap(step::S3).child(section(c, "Demo boards")).child(body)
}

fn fresh(c: &Colors, height: f32) -> El {
    let plus = el()
        .size(56.0, 56.0)
        .radius(radius::FULL)
        .fill(c.well)
        .center()
        .child(el().size(step::S5, stroke::RING).fill(c.ink).radius(radius::MARK))
        .child(el().pin(Some(56.0 / 2.0 - stroke::RING / 2.0), Some(56.0 / 2.0 - step::S5 / 2.0), None, None).size(stroke::RING, step::S5).fill(c.ink).radius(radius::MARK));
    let card = col()
        .key("wizard-new")
        .h(height)
        .px(step::S6)
        .gap(step::S4)
        .items_center()
        .justify_center()
        .radius(radius::PLATE)
        .fill(c.raised)
        .border(0.5, c.edge)
        .hover(c.hover)
        .press(c.pressed)
        .press_scale(motion::CARD_PRESS_SCALE)
        .motion(motion::FAST)
        .cursor(Cursor::Pointer)
        .role("button")
        .label("New project")
        .focus_ring(2.0, 2.0, c.accent)
        .on_press(|s: &mut State| s.start_wizard_run(Action::NewProject))
        .child(plus)
        .child(col().gap(step::S1).items_center().child(text("New project").font(ty::HEADING).color(c.ink)).child(text("Empty, or from a KiCad template").font(ty::LABEL).color(c.ink_muted)))
        .child(icon(&glyphs::ARROW_RIGHT, step::S4).color(c.ink_muted));
    col().gap(step::S3).child(section(c, "Something new")).child(card)
}

pub fn view(p: &StartWizard, c: &Colors, width: f32, window_h: f32) -> El {
    let height = (window_h - REST_H).clamp(COLUMN_MIN_H, COLUMN_MAX_H);
    let column = (width - 2.0 * step::S6) / 3.0;
    let connected = match p.agents.connected() {
        0 => None,
        1 => Some("1 agent is connected to Kelvin.".to_owned()),
        n => Some(format!("{n} agents are connected to Kelvin.")),
    };
    col().gap(step::S6)
        .child(row().gap(step::S6).items_start().child(recent(p, c, height).w(column)).child(demos(p, c, column, height).w(column)).child(fresh(c, height).w(column)))
        .child(
            col().gap(step::S1)
                .children(connected.map(|words| row().gap(step::S1H).items_center().child(icon(&glyphs::CHECK, step::S3H).color(c.wire)).child(text(words).font(ty::LABEL).color(c.ink))))
                .child(note(c, "Kelvin sends no usage data. It checks GitHub once a day for a new version; turn that off in Preferences.")),
        )
}
