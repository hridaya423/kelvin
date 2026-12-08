pub(in crate::shell) mod edit;
pub(crate) mod inspect;
mod run;

pub use edit::{CheckPick, pick};
pub use run::{Checker, Checks, Row, Section};
use inspect::Block;

use kelvin_engine::jobs::{RPT_SEVERITY_ERROR, RPT_SEVERITY_EXCLUSION, RPT_SEVERITY_WARNING};
use rune::{Color, Cursor, Drag, El, GrowthSpec, Phase, Icon, Key, ScrollSpec, col, el, row, spacer, text};
use rune_kit::{Button, ButtonVariant, Checkbox, ControlSize, Kit, Progress, SegmentedControl, TextInput};

use super::chrome::{face, glide, hovered, icon_button, surface};
use super::keymap::Action;
use super::model::{Severity, Violation};
use super::{List, State, icons};
use crate::theme::{Colors, kit, motion, radius, space, text as ty};

const VISIBLE_ROWS: f32 = 12.0;
const MIN_ROWS: f32 = 5.0;
pub const FULL_H: f32 = 220.0;
pub const COMPACT_H: f32 = space::CONTROL + space::ROW_H + 4.0;
const CHECKERS: [Checker; 2] = [Checker::Electrical, Checker::Design];

static PREVIOUS: Icon = Icon {
    name: "kelvin-marker-previous",
    view: 16.0,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="1.25" stroke-linecap="round" stroke-linejoin="round"><path d="M4.5 10L8 6.5L11.5 10"/></g>"#,
};
static NEXT: Icon = Icon {
    name: "kelvin-marker-next",
    view: 16.0,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="1.25" stroke-linecap="round" stroke-linejoin="round"><path d="M4.5 6.5L8 10L11.5 6.5"/></g>"#,
};

pub fn row_key(id: u32) -> String {
    format!("violation{id}")
}

pub fn severity_mark(severity: Severity, c: &Colors) -> El {
    match severity {
        Severity::Error => el().size(8.0, 8.0).radius(radius::FULL).fill(c.error),
        Severity::Warning => el().size(7.0, 7.0).radius(radius::MARK).fill(c.warning).rotate(std::f32::consts::FRAC_PI_4),
        Severity::Exclusion => el().size(8.0, 8.0).radius(radius::FULL).border(1.25, c.ink_muted),
    }
}

pub(super) fn panel_kit(c: &Colors) -> Kit {
    let mut k = kit(c);
    k.ty.ui = ty::LABEL;
    k.ty.ui_medium = ty::LABEL_STRONG;
    k.ty.ui_compact = ty::LABEL;
    k
}

fn header(s: &State, k: &Kit, c: &Colors) -> El {
    let shown = CHECKERS.iter().position(|&checker| checker == s.checks.shown);
    let switch = SegmentedControl::new(&CHECKERS.map(Checker::short), shown)
        .fit()
        .label("Checker")
        .on_pick(|s: &mut State, i, _| s.show_checker(CHECKERS[i]))
        .build(k)
        .key("checks-checker");
    let step = |key: &str, glyph: &'static Icon, action: Action| {
        icon_button(c, key.into(), glyph, space::ROW_H, false)
            .role("button")
            .label(s.action_name(action))
            .help(s.action_name(action))
            .help_keys(s.keymap.caps(action))
            .on_press(move |s: &mut State| s.run(action))
    };
    row().h(space::CONTROL)
        .pl(12.0)
        .pr(4.0)
        .gap(4.0)
        .items_center()
        .child(text("Checks").font(ty::LABEL_STRONG).color(c.ink))
        .child(spacer())
        .child(switch)
        .child(el().w(4.0))
        .child(step("checks-previous", &PREVIOUS, Action::PrevMarker))
        .child(step("checks-next", &NEXT, Action::NextMarker))
        .child(
            icon_button(c, "checks-hide".into(), &icons::PANEL_HIDE, space::ROW_H, false)
                .label("Hide Checks")
                .help("Hide Checks")
                .help_keys(s.keymap.caps(Action::ToggleChecks))
                .on_press(|s: &mut State| s.run(Action::ToggleChecks)),
        )
}

fn severity_toggle(s: &State, severity: Severity, bit: i32, (count, overflowed): (usize, bool), c: &Colors) -> El {
    let on = s.checks.severities() & bit != 0;
    let name = match severity {
        Severity::Error => "errors",
        Severity::Warning => "warnings",
        Severity::Exclusion => "exclusions",
    };
    let figure = format!("{count}{}", if overflowed { "+" } else { "" });
    row().key(format!("checks-show-{name}"))
        .h(24.0)
        .px(8.0)
        .gap(6.0)
        .items_center()
        .radius(radius::TIP)
        .fill(if on { c.active } else { Color::TRANSPARENT })
        .hover(c.hover).press(c.pressed)
        .cursor(Cursor::Pointer)
        .motion(motion::FAST)
        .role("checkbox")
        .checked(on)
        .label(format!("Show {name}"))
        .focusable(true)
        .help(if on { format!("Hide {name}") } else { format!("Show {name}") })
        .on_press(move |s: &mut State| s.toggle_severity(bit))
        .child(el().size(10.0, 10.0).center().opacity(if on { 1.0 } else { 0.45 }).child(severity_mark(severity, c)))
        .child(text(figure).font(ty::FIGURE).color(if on { c.ink } else { c.ink_muted }))
}

fn filter(s: &State, k: &Kit, c: &Colors) -> El {
    let available = s.engine.as_ref().is_some_and(|engine| match s.checks.shown {
        Checker::Electrical => engine.design().schematic.is_some(),
        Checker::Design => engine.design().board.is_some(),
    });
    let action = if s.checks.shown == Checker::Design { Action::RunDrc } else { Action::RunErc };
    let short = s.checks.shown.short();
    let why = if s.checks.running.is_some() {
        Some(format!("A check is running. Cancel it to start {short} again."))
    } else if !available {
        Some(format!("Open a {} to run {short}.", if s.checks.shown == Checker::Design { "board" } else { "schematic" }))
    } else {
        None
    };
    let run = Button::new(format!("Run {short}"))
        .control_size(ControlSize::Regular)
        .disabled(why.is_some())
        .help(why.unwrap_or_else(|| s.action_name(action)))
        .on_press(move |s: &mut State| s.run(action))
        .build(k)
        .key("checks-run");
    let badges = s.checks.badges().unwrap_or([(0, false); 3]);
    let marks = [(Severity::Error, RPT_SEVERITY_ERROR), (Severity::Warning, RPT_SEVERITY_WARNING), (Severity::Exclusion, RPT_SEVERITY_EXCLUSION)];
    row().h(space::ROW_H + 4.0)
        .px(space::ROW_PAD)
        .gap(2.0)
        .items_center()
        .children(marks.into_iter().zip(badges).map(|((severity, bit), badge)| severity_toggle(s, severity, bit, badge, c)))
        .child(spacer())
        .child(run)
}

fn options(s: &State, k: &Kit) -> El {
    let busy = s.checks.running.is_some();
    let option = |label: &str, on: bool, flip: fn(&mut State)| {
        Checkbox::new(on).label(label).disabled(busy).on_toggle(move |s: &mut State| flip(s)).build(k).key(format!("checks-option-{}", label.to_lowercase().replace(' ', "-")))
    };
    let open = s.checks.options_open;
    let header = super::layers_panel::disclosure(s, "checks-options", "Options", None, open, |s| s.checks.options_open = !s.checks.options_open).px(space::ROW_PAD + 4.0);
    let options = col().key("checks-options-body").transition(motion::fade(motion::FAST, motion::FAST_EXIT)).px(space::ROW_PAD + 4.0).pb(6.0).gap(2.0);
    let options = if s.checks.shown == Checker::Electrical {
        options
            .child(option("Cross-probe Selected Items", s.ui.eeschema.erc_crossprobe, State::toggle_erc_crossprobe))
            .child(option("Center on Cross-probe", s.ui.eeschema.erc_scroll_on_crossprobe, State::toggle_erc_scroll_on_crossprobe))
            .child(option("Show all errors", s.ui.eeschema.erc_show_all_errors, State::toggle_show_all_errors))
    } else {
        options
            .child(option("Refill all zones before performing DRC", s.checks.refill_zones, |s| s.checks.refill_zones ^= true))
            .child(option("Test for parity between PCB and schematic", s.checks.test_footprints, |s| s.checks.test_footprints ^= true))
            .child(option("Report all errors for each track", s.ui.pcbnew.drc_report_all_track_errors, State::toggle_report_all_track_errors))
    };
    col().child(header).children(open.then_some(options))
}

fn progress(s: &State, k: &Kit, c: &Colors) -> Option<El> {
    let running = s.checks.running.as_ref().filter(|running| running.busy)?;
    let phase = running.progress.message();
    let phase = if phase.is_empty() { "Starting\u{2026}".to_owned() } else { phase };
    let cancel = Button::new(if running.progress.is_cancelled() { "Canceling\u{2026}" } else { "Cancel" })
        .variant(ButtonVariant::Ghost)
        .control_size(ControlSize::Regular)
        .disabled(running.progress.is_cancelled())
        .help(s.action_name(Action::CancelCheck))
        .on_press(|s: &mut State| s.run(Action::CancelCheck))
        .build(k)
        .key("checks-cancel");
    Some(
        col().key("checks-progress")
            .transition(motion::enter_only(motion::FAST))
            .px(12.0)
            .pb(12.0)
            .gap(4.0)
            .child(text(phase).font(ty::LABEL).color(c.ink).wrap())
            .child(row().gap(10.0).items_center().child(Progress::new(running.progress.fraction().map(|f| f as f32)).build(k).label(format!("{} progress", running.checker.short())).grow(1.0)).child(cancel)),
    )
}

fn group_row(s: &State, first: u32, count: u32, c: &Colors) -> El {
    let title = s.doc.violations.iter().find(|v| v.id == first).map(|v| v.rule.clone()).unwrap_or_default();
    row().key(format!("checks-group-{first}"))
        .h(space::ROW_H)
        .px(space::ROW_PAD)
        .gap(10.0)
        .items_end()
        .pb(2.0)
        .role("heading")
        .label(format!("{title}, {count}"))
        .cursor(Cursor::Pointer)
        .on_press(move |s: &mut State| edit::pick_group(s, first, count))
        .on_secondary_press_local(move |s: &mut State, at, _| {
            edit::pick_group(s, first, count);
            edit::marker_menu(s, first, edit::row_rect(at))
        })
        .child(text(title).font(ty::LABEL_STRONG).color(c.ink).truncate().shrink())
        .child(spacer())
        .child(text(count.to_string()).font(ty::FIGURE).color(c.ink_muted))
}

fn violation_row(s: &State, v: &Violation, detail: &str, c: &Colors) -> El {
    let id = v.id;
    let selected = s.ui.selected_violation == Some(id) || s.checks.picked.contains(&id);
    row().key(row_key(id))
        .h(space::ROW_H)
        .px(space::ROW_PAD)
        .gap(10.0)
        .items_center()
        .radius(radius::ROW)
        .fill(if selected { c.accent_wash } else { Color::TRANSPARENT })
        .motion(motion::FAST)
        .cursor(Cursor::Pointer)
        .press(c.pressed)
        .focusable(true)
        .label(format!("{}, {}", v.rule, subject(s, v)))
        .on_press_tx(move |s: &mut State, tx| {
            let mods = tx.mods();
            s.ui.by_key = tx.by_keys();
            edit::press_row(s, id, mods.cmd, mods.shift);
            s.ui.by_key = false;
        })
        .on_secondary_press_local(move |s: &mut State, at, _| edit::marker_menu(s, id, edit::row_rect(at)))
        .help(v.message.clone())
        .child(el().size(10.0, 10.0).center().child(severity_mark(v.severity, c)))
        .child(text(subject(s, v)).font(ty::LABEL_STRONG).color(if v.severity == Severity::Exclusion { c.ink_muted } else { c.ink }).min_w(54.0))
        .child(if detail == v.rule { text(detail.to_owned()).font(ty::LABEL).color(c.ink_muted).truncate_middle().shrink() } else { text(last_words(detail)).font(ty::LABEL).color(c.ink_muted).truncate_head().shrink() })
}

const ROW_LETTERS: usize = 30;

pub(crate) fn last_words(message: &str) -> String {
    if message.chars().count() <= ROW_LETTERS {
        return message.to_owned();
    }
    let mut kept: Vec<&str> = Vec::new();
    let mut letters = 2;
    for word in message.split(' ').rev() {
        letters += word.chars().count() + 1;
        if letters > ROW_LETTERS && !kept.is_empty() {
            break;
        }
        kept.push(word);
    }
    kept.reverse();
    let tail = kept.join(" ");
    if tail.len() == message.len() { tail } else { format!("\u{2026} {tail}") }
}

fn subject(s: &State, v: &Violation) -> String {
    let id = v.ids.first();
    let component = id.and_then(|id| s.doc.components.iter().find(|c| c.symbols.iter().any(|r| r.id == *id))).map(|c| c.reference.clone());
    let footprint = || {
        let (id, (_, board)) = (id?, s.engine.as_ref()?.design().board.as_ref()?);
        board.footprints.iter().find(|fp| fp.uuid == *id || fp.pads.iter().any(|pad| pad.uuid == *id)).map(|fp| fp.reference().to_owned())
    };
    component.or_else(footprint).unwrap_or_else(|| v.items.first().cloned().unwrap_or_default())
}

fn page_tabs(s: &State, c: &Colors) -> El {
    let shown = s.checks.page();
    let tab = |section: Section| {
        let on = section == shown;
        let ink = if on { c.ink } else { c.ink_muted };
        col().key(format!("checks-page-{section:?}"))
            .pt(4.0)
            .gap(2.0)
            .radius(radius::TIP)
            .hover(c.hover).press(c.pressed)
            .cursor(Cursor::Pointer)
            .motion(motion::FAST)
            .role("tab")
            .checked(on)
            .label(format!("{} {}", section.full_title(), s.checks.count(section)))
            .focusable(true)
            .help(section.full_title())
            .on_press_tx(move |s: &mut State, tx| {
                tx.instant();
                s.show_page(section);
            })
            .child(text(section.title()).font(ty::MICRO).color(ink).px(6.0))
            .child(text(s.checks.count(section)).font(ty::FIGURE).color(ink).px(6.0))
            .child(el().h(2.0).w_full().mt(2.0).radius(radius::FULL).fill(if on { c.accent } else { Color::TRANSPARENT }).motion(motion::AT_ONCE))
    };
    row().key("checks-pages").px(space::ROW_PAD).pb(4.0).gap(4.0).role("tablist").children(s.checks.pages().iter().map(|&section| tab(section)))
}

fn ignored_row(s: &State, index: usize, c: &Colors) -> El {
    let title = s.checks.ignored().get(index).map(|text| text.trim_start_matches([' ', '\u{2022}']).to_owned()).unwrap_or_default();
    row().key(format!("checks-ignored-{index}"))
        .h(space::ROW_H)
        .px(space::ROW_PAD)
        .gap(10.0)
        .items_center()
        .radius(radius::ROW)
        .hover(c.hover).press(c.pressed)
        .on_secondary_press(move |s: &mut State, at, _| edit::ignored_menu(s, index, [at.x, at.y]))
        .help("Right-click to change the severity of this test")
        .child(el().size(10.0, 10.0).center().child(el().size(6.0, 1.5).radius(radius::FULL).fill(c.ink_muted)))
        .child(text(title).font(ty::LABEL).color(c.ink_muted).truncate().shrink())
}

fn list_row(s: &State, i: usize) -> El {
    let c = &s.theme.c;
    match s.checks.rows[i] {
        Row::Marker(id) => match s.doc.violations.iter().find(|v| v.id == id) {
            Some(v) => violation_row(s, v, s.checks.row_text.get(i).map_or("", String::as_str), c),
            None => el().h(space::ROW_H),
        },
        Row::Group { first, count } => group_row(s, first, count, c),
        Row::Ignored(index) => ignored_row(s, index, c),
    }
}

fn list_key(s: &State, i: usize) -> String {
    match s.checks.rows[i] {
        Row::Marker(id) => row_key(id),
        Row::Group { first, .. } => format!("checks-group-{first}"),
        Row::Ignored(index) => format!("checks-ignored-{index}"),
    }
}

fn comment_field(s: &State, v: &Violation, k: &Kit) -> Option<El> {
    let edit = edit::comment_of(s, v.id)?;
    let keep = if edit.excluded { "Save comment" } else { "Exclude with comment" };
    let field = TextInput::new(&edit.edit)
        .placeholder("Exclusion comment")
        .label("Exclusion comment")
        .width(None)
        .on_edit(|s: &mut State| &mut s.checks.comment.as_mut().expect("the comment shows while it is in edit").edit)
        .on_submit(|s: &mut State, _| edit::commit_comment(s))
        .on_key(|s: &mut State, ev: &rune::KeyEvent, _| {
            let cancel = ev.key == Key::Escape && s.checks.comment.is_some();
            if cancel {
                s.checks.comment = None;
            }
            cancel
        })
        .build(k)
        .key(edit::COMMENT_FIELD);
    let keep = Button::new(keep).control_size(ControlSize::Regular).on_press(|s: &mut State| edit::commit_comment(s)).build(k).key("checks-comment-keep");
    let cancel = Button::new("Cancel").variant(ButtonVariant::Neutral).control_size(ControlSize::Regular).on_press(|s: &mut State| s.checks.comment = None).build(k).key("checks-comment-cancel");
    Some(col().gap(6.0).child(field).child(row().gap(4.0).child(keep).child(cancel)))
}

fn marker_actions(s: &State, v: &Violation, k: &Kit) -> El {
    let id = v.id;
    let excluded = v.severity == Severity::Exclusion;
    let button = |key: &str, label: &str, pick: CheckPick| {
        Button::new(label).variant(ButtonVariant::Ghost).control_size(ControlSize::Regular).on_press(move |s: &mut State| edit::pick_now(s, pick.clone())).build(k).key(key.to_owned())
    };
    let first = if excluded { button("checks-include", "Remove exclusion", CheckPick::RemoveExclusion(id)) } else { button("checks-exclude", "Exclude", CheckPick::Exclude(id)) };
    let commented = s.checks.node(id).and_then(|node| node.comment.as_ref()).is_some();
    let inspect = s.checks.subject(id).and_then(|subject| inspect::kind_of(s.checks.shown, subject.code));
    row().flex_wrap()
        .gap(2.0)
        .child(first)
        .child(button("checks-comment", if commented { "Edit comment" } else { "Add comment" }, CheckPick::Comment(id)))
        .children(inspect.map(|kind| button("checks-inspect", kind, CheckPick::Inspect(id))))
        .child(spacer())
        .child(button("checks-delete", "Delete", CheckPick::Delete(id)))
}

fn detail(s: &State, v: &Violation, k: &Kit, c: &Colors) -> El {
    let comment = s.checks.node(v.id).and_then(|node| node.comment.clone());
    let editing = comment_field(s, v, k);
    col().key("violation-detail")
        .mx(4.0)
        .mb(4.0)
        .padding(10.0)
        .gap(6.0)
        .radius(radius::ROW)
        .fill(c.well)
        .transition(motion::fade(motion::FAST, motion::FAST_EXIT))
        .child(text(v.rule.clone()).font(ty::LABEL_STRONG).color(c.ink).wrap())
        .child(text(v.message.clone()).font(ty::LABEL).color(c.ink).wrap())
        .children(v.items.iter().map(|item| text(item.clone()).font(ty::LABEL).color(c.ink_muted).wrap()))
        .children(if editing.is_none() { comment.map(|comment| text(comment).font(ty::LABEL).color(c.ink_muted).wrap()) } else { None })
        .children(editing.or_else(|| Some(marker_actions(s, v, k))))
}

fn report_chip(key: String, label: &str, on: bool, c: &Colors, pick: impl Fn(&mut State) + 'static) -> El {
    row().key(key)
        .h(24.0)
        .px(8.0)
        .items_center()
        .radius(radius::TIP)
        .fill(if on { c.active } else { Color::TRANSPARENT })
        .hover(c.hover).press(c.pressed)
        .cursor(Cursor::Pointer)
        .motion(motion::FAST)
        .role("tab")
        .checked(on)
        .label(label.to_owned())
        .focusable(true)
        .on_press_tx(move |s: &mut State, tx| {
            tx.instant();
            pick(s);
        })
        .child(text(label.to_owned()).font(ty::LABEL).color(if on { c.ink } else { c.ink_muted }))
}

pub(crate) fn follow(s: &mut State, target: &str) {
    match target {
        "CUSTOM_RULES" => s.run(Action::DrcRuleEditor),
        "DRC" => s.run(Action::RunDrc),
        _ => s.toast("Footprint libraries", "The library tables are the files fp-lib-table of the project and of the user settings. This build has no library manager to edit them.", false),
    }
}

pub(crate) fn report_block(block: &Block, k: &Kit, c: &Colors) -> El {
    match block {
        Block::Heading(title) => text(title.clone()).font(ty::LABEL_STRONG).color(c.ink).wrap(),
        Block::Item(item) => row().gap(6.0).pl(4.0).child(el().size(4.0, 4.0).mt(6.0).radius(radius::FULL).fill(c.ink_muted)).child(text(item.replace('_', "_\u{200b}")).font(ty::LABEL).color(c.ink_muted).wrap().shrink()),
        Block::Text(line) => text(line.clone()).font(ty::LABEL).color(c.ink).wrap(),
        Block::Link { before, label, target } => {
            let target = target.clone();
            let link = Button::new(label.clone()).variant(ButtonVariant::Ghost).control_size(ControlSize::Regular).on_press(move |s: &mut State| follow(s, &target)).build(k);
            col().child(text(before.clone()).font(ty::LABEL).color(c.ink).wrap()).child(row().child(link))
        }
        Block::Gap => el().h(4.0),
    }
}

fn visual_diff(report: &inspect::Inspection, c: &Colors) -> Option<El> {
    use inspect::Shown;
    let visual = report.visual.as_ref()?;
    let canvas = el()
        .key("checks-visual")
        .w(inspect::VISUAL_W)
        .h(inspect::VISUAL_H)
        .radius(radius::ROW)
        .fill(c.well)
        .clip_rounded(radius::ROW)
        .children(visual.drawn.then(|| rune::effect(kelvin_app::canvas::CANVAS_MARK + super::PREVIEW as u32).w_full().h_full()));
    let chips = [(Shown::Schematic, visual.first_label()), (Shown::Both, "Both"), (Shown::Library, "Library")].map(|(shown, label)| {
        report_chip(format!("checks-visual-{label}"), label, visual.is_shown(shown), c, move |s: &mut State| s.set_visual_shown(shown))
    });
    let slider = matches!(visual.subject, inspect::VisualSubject::Footprint { .. }).then(|| blend_slider(visual.blend, c));
    Some(col().gap(6.0).child(canvas).children(slider).child(row().gap(2.0).role("tablist").label("Show").children(chips)))
}

fn blend_slider(blend: u8, c: &Colors) -> El {
    const TRACK_H: f32 = 4.0;
    const KNOB: f32 = 10.0;
    let track = row()
        .key("checks-visual-blend")
        .items_center()
        .grow(1.0)
        .h(space::ROW_H)
        .cursor(Cursor::Grab)
        .help(format!("Blend the board footprint into the library footprint: {blend}%"))
        .on_drag(|s: &mut State, d: &mut Drag, _| {
            if d.phase == Phase::Up && d.cancelled() {
                return;
            }
            s.set_visual_blend(((d.x / d.w).clamp(0.0, 1.0) * 100.0).round() as u8);
        })
        .child(el().grow(f32::from(blend)).h(TRACK_H).radius(radius::MARK).fill(c.ink_muted))
        .child(el().size(KNOB, KNOB).radius(KNOB / 2.0).fill(c.ink))
        .child(el().grow(f32::from(100 - blend)).h(TRACK_H).radius(radius::MARK).fill(c.ink.alpha(0.1)));
    row().gap(6.0).items_center().child(text("Board").font(ty::LABEL).color(c.ink_muted)).child(track).child(text("Library").font(ty::LABEL).color(c.ink_muted))
}

fn inspection(s: &State, k: &Kit, c: &Colors) -> Option<El> {
    let report = s.checks.inspection.as_ref()?;
    let page = report.shown()?;
    let close = Button::new("Close")
        .variant(ButtonVariant::Neutral)
        .control_size(ControlSize::Regular)
        .on_press(|s: &mut State| s.checks.inspection = None)
        .build(k)
        .key("checks-inspection-close");
    let pages = (report.pages.len() > 1).then(|| {
        row().flex_wrap().gap(2.0).role("tablist").children(report.pages.iter().enumerate().map(|(i, page)| {
            report_chip(format!("checks-inspection-page-{i}"), &page.title, i == report.page, c, move |s: &mut State| {
                if let Some(report) = s.checks.inspection.as_mut() {
                    report.page = i;
                    report.layer = 0;
                }
            })
        }))
    });
    let layers = (!page.layers.is_empty()).then(|| {
        row().flex_wrap().gap(2.0).role("tablist").label("Layer").children(page.layers.iter().enumerate().map(|(i, (name, _))| {
            report_chip(format!("checks-inspection-layer-{i}"), name, i == report.layer, c, move |s: &mut State| {
                if let Some(report) = s.checks.inspection.as_mut() {
                    report.layer = i;
                }
            })
        }))
    });
    let answer = report.answer();
    let answer = (!answer.is_empty()).then(|| col().key("checks-inspection-answer").gap(2.0).children(answer.into_iter().map(|line| text(line).font(ty::LABEL_STRONG).color(c.ink).wrap())));
    let trace = col().key("checks-inspection-trace").gap(2.0).children(page.shown(report.layer).iter().map(|block| report_block(block, k, c)));
    let trace = col().shrink().max_h(260.0).scroll(ScrollSpec { stick_bottom: false }).child(trace);
    let visual = (page.title == "Visual").then(|| visual_diff(report, c)).flatten();
    let trace = if visual.is_some() { None } else { Some(trace) };
    Some(
        col().key("checks-inspection")
            .mx(4.0)
            .mb(4.0)
            .padding(10.0)
            .gap(8.0)
            .radius(radius::ROW)
            .fill(c.well)
            .transition(motion::fade(motion::FAST, motion::FAST_EXIT))
            .child(row().items_center().child(text(report.title.clone()).font(ty::LABEL_STRONG).color(c.ink)).child(spacer()).child(close))
            .children(pages)
            .children(layers)
            .children(answer)
            .children(visual)
            .children(trace),
    )
}

fn note(title: &str, line: String, c: &Colors) -> El {
    col().key("checks-note").transition(motion::at_once()).px(12.0).pb(12.0).gap(4.0).child(text(title.to_owned()).font(ty::LABEL).color(c.ink)).child(text(line).font(ty::LABEL).color(c.ink_muted).wrap())
}

fn empty_page(s: &State) -> &'static str {
    match s.checks.page() {
        Section::Ignored => "No test is set to ignore.",
        Section::Parity if s.checks.drc.as_ref().is_some_and(|f| !f.markers.footprint_tests_run) => {
            "The parity test did not run. Open Options, check \u{201c}Test for parity between PCB and schematic\u{201d} and run DRC again."
        }
        _ if s.checks.hides_markers() => "The filter hides the markers of this page. Press a severity above to show them.",
        Section::Unconnected => "Every connection is routed.",
        _ => "No errors or warnings.",
    }
}

fn status(s: &State, k: &Kit, c: &Colors) -> Option<El> {
    let (seconds, cancelled) = s.checks.finished()?;
    let elapsed = if seconds >= 60.0 { format!("{} min {} s", seconds as u64 / 60, seconds as u64 % 60) } else { format!("{seconds:.2} s") };
    let line = if cancelled { format!("Canceled after {elapsed}. The lists hold what the tests found before.") } else { format!("Completed in {elapsed}.") };
    let line = if s.checks.rows.is_empty() { format!("{} {line}", empty_page(s)) } else { line };
    let exclusions = s.checks.badges().is_some_and(|badges| badges[2].0 > 0);
    let action = |key: &str, label: &str, pick: CheckPick| {
        Button::new(label).variant(ButtonVariant::Ghost).control_size(ControlSize::Regular).on_press(move |s: &mut State| edit::pick_now(s, pick.clone())).build(k).key(key.to_owned())
    };
    let actions = row()
        .flex_wrap()
        .gap(2.0)
        .child(action("checks-save", "Save report", CheckPick::Save))
        .child(action("checks-delete-all", "Delete all markers", CheckPick::DeleteAll(false)))
        .children(exclusions.then(|| action("checks-delete-everything", "Delete exclusions too", CheckPick::DeleteAll(true))));
    Some(col().key("checks-status").px(12.0).pt(4.0).pb(10.0).gap(4.0).child(text(line).font(ty::LABEL).color(c.ink_muted).wrap()).child(actions))
}

fn list(s: &State, c: &Colors) -> El {
    let hover = hovered(s, List::Checks);
    let count = s.checks.rows.len();
    let rows = col().key("violations").growth(GrowthSpec::default()).virtual_rows(count, space::ROW_H, |s: &State, i| list_key(s, i).into(), list_row);
    let list = col().px(4.0).pb(4.0).child(glide(List::Checks, hover, space::ROW_H, count, [rows], c));
    let height = |n: f32| space::ROW_H * n + 4.0;
    list.shrink().min_h(height((count as f32).min(MIN_ROWS))).max_h(height(VISIBLE_ROWS)).scroll(ScrollSpec { stick_bottom: false })
}

pub fn scene(s: &mut State, name: &str) {
    match name {
        "not-run" => s.show_checker(Checker::Design),
        "filtered" => {
            s.run(Action::RunErc);
            s.toggle_severity(RPT_SEVERITY_ERROR);
            s.toggle_severity(RPT_SEVERITY_WARNING);
        }
        "parity" => {
            s.set_view(super::View::Board);
            s.checks.test_footprints = true;
            s.run(Action::RunDrc);
            s.show_page(Section::Parity);
        }
        "ignored" => {
            s.run(Action::RunErc);
            s.show_page(Section::Ignored);
        }
        "detail" | "comment" | "excluded" | "menu" => marked(s, name),
        name if name.starts_with("inspect-") => inspected(s, name),
        "drc-path" => {
            if let Ok(opened) = super::open::open(std::path::Path::new(hole_clearance_board_path()), s.look(), None) {
                s.install(opened);
            }
            s.set_view(super::View::Board);
            s.run(Action::RunDrc);
            s.wait_for_check();
            let paths = |s: &State, apart: bool| s.checks.drc.as_ref().and_then(|f| f.markers.markers.iter().position(|m| m.drawn() && m.path.is_some_and(|(a, b)| (a != b) == apart)));
            if let Some(index) = paths(s, true).or_else(|| paths(s, false)) {
                s.travel_to_violation(index as u32 + 1);
                let at = s.doc.violations.iter().find(|v| v.id == index as u32 + 1).map(|v| v.at);
                if let Some(at) = at {
                    let reach = kelvin_engine::geom::V2::new(PATH_REACH_NM, PATH_REACH_NM);
                    s.probe_to(at - reach, at + reach, false);
                }
            }
        }
        "refill" => {
            s.set_view(super::View::Board);
            s.checks.refill_zones = true;
            s.run(Action::RunDrc);
            let fill_started = |s: &State| s.checks.running.as_ref().is_some_and(|running| running.progress.message().ends_with("zone fills..."));
            for _ in 0..1000 {
                if fill_started(s) {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
        }
        "drc" => {
            s.set_view(super::View::Board);
            s.run(Action::RunDrc);
            s.wait_for_check();
            s.ui.selected_violation = s.doc.violations.first().map(|v| v.id);
        }
        _ => {}
    }
}

fn hole_clearance_board_path() -> &'static str {
    crate::test_ref::corpus("kicad/qa/data/pcbnew/issue24355/issue24355.kicad_pro")
}
const PATH_REACH_NM: i32 = 400_000;

fn rival_tracks(s: &State) -> Option<(kelvin_engine::kiid::Kiid, kelvin_engine::kiid::Kiid)> {
    use kelvin_engine::pcb::track::BoardTrack;
    let engine = s.engine.as_ref()?;
    let tracks: Vec<_> = engine.design().pcb().tracks.iter().filter_map(|t| if let BoardTrack::Track(t) = t { Some((t.uuid, t.net, t.layer)) } else { None }).collect();
    tracks.iter().find_map(|(a, net, layer)| tracks.iter().find(|(_, other, same)| other != net && same == layer).map(|(b, _, _)| (*a, *b)))
}

fn inspected(s: &mut State, name: &str) {
    if name == "inspect-symbol" {
        s.set_view(super::View::Schematic);
        let first = s.doc.components.iter().find_map(|c| c.symbols.first().map(|r| r.id));
        std::sync::Arc::make_mut(&mut s.selected).extend(first);
        s.diff_selected_symbol();
        return;
    }
    s.set_view(super::View::Board);
    match name {
        "inspect-violation" => {
            s.run(Action::RunDrc);
            s.wait_for_check();
            let found = s.doc.violations.iter().map(|v| v.id).find(|id| {
                s.checks.subject(*id).and_then(|subject| inspect::kind_of(Checker::Design, subject.code)).is_some_and(|kind| kind.ends_with("Resolution"))
            });
            if let Some(id) = found {
                s.ui.selected_violation = Some(id);
                s.inspect_violation(id);
            }
        }
        "inspect-clearance" => {
            let rivals = rival_tracks(s);
            std::sync::Arc::make_mut(&mut s.selected).extend(rivals.into_iter().flat_map(|(a, b)| [a, b]));
            s.inspect_clearance();
        }
        "inspect-constraints" => {
            let rival = rival_tracks(s);
            std::sync::Arc::make_mut(&mut s.selected).extend(rival.map(|(a, _)| a));
            s.inspect_constraints();
        }
        "inspect-diff" => {
            let footprint = s.engine.as_ref().and_then(|engine| engine.design().pcb().footprints.first().map(|fp| fp.uuid));
            std::sync::Arc::make_mut(&mut s.selected).extend(footprint);
            s.diff_selected_footprint();
        }
        _ => s.inspect_clearance(),
    }
}

fn marked(s: &mut State, name: &str) {
    s.run(Action::RunErc);
    s.wait_for_check();
    let Some(id) = s.doc.violations.first().map(|v| v.id) else { return };
    s.ui.selected_violation = Some(id);
    match name {
        "comment" => edit::pick_now(s, CheckPick::Comment(id)),
        "excluded" => {
            s.toggle_severity(RPT_SEVERITY_EXCLUSION);
            edit::exclude(s, id, "Checked by hand on the bench");
        }
        "menu" => edit::marker_menu(s, id, [1136.0, 199.0, 1424.0, 199.0 + space::ROW_H]),
        _ => {}
    }
}

pub fn compact(s: &State) -> El {
    let c = &s.theme.c;
    let k = panel_kit(c);
    surface(c)
        .key("checks")
        .w(super::inspector::WIDTH)
        .h(COMPACT_H)
        .clip_rounded(radius::PANEL)
        .motion(motion::MODERATE)
        .child(face(col(), "checks-face").child(header(s, &k, c)).child(filter(s, &k, c)))
}

pub fn view(s: &State) -> El {
    let c = &s.theme.c;
    let k = panel_kit(c);
    let shown = s.checks.shown;
    let selected = s.ui.selected_violation.and_then(|id| s.doc.violations.iter().find(|v| v.id == id));
    let available = s.engine.as_ref().map(|engine| match shown {
        Checker::Electrical => engine.design().schematic.is_some(),
        Checker::Design => engine.design().board.is_some(),
    });
    let body = if let Some(progress) = progress(s, &k, c) {
        progress
    } else if available.is_none() {
        note("No project", "Open a project to run its checks.".to_owned(), c)
    } else if available == Some(false) {
        let (title, what) = match shown {
            Checker::Electrical => ("No schematic", "The project has no schematic to check. Open a project with a schematic to run the ERC."),
            Checker::Design => ("No board", "The project has no board to check. Open a project with a board to run the DRC."),
        };
        note(title, what.to_owned(), c)
    } else if !s.checks.ran() {
        note("Not checked yet", format!("Run {} to show the {} markers here and on the canvas.", shown.short(), shown.name()), c)
    } else {
        let rows = (!s.checks.rows.is_empty()).then(|| list(s, c));
        col().key("checks-results").transition(motion::at_once()).shrink().min_h(0.0).child(page_tabs(s, c)).children(rows).children(status(s, &k, c))
    };
    let face = face(col(), "checks-face").shrink().min_h(0.0).child(header(s, &k, c)).child(filter(s, &k, c));
    let face = if available == Some(true) { face.child(options(s, &k)) } else { face };
    let (detail, inspection) = (selected.map(|v| detail(s, v, &k, c)), inspection(s, &k, c));
    let lower = (detail.is_some() || inspection.is_some())
        .then(|| col().key("checks-lower").shrink().min_h(160.0).scroll(ScrollSpec { stick_bottom: false }).children(inspection).children(detail));
    surface(c)
        .key("checks")
        .w(super::inspector::WIDTH)
        .shrink().min_h(0.0)
        .clip_rounded(radius::PANEL)
        .motion(motion::MODERATE)
        .child(face.child(body))
        .children(lower)
}
