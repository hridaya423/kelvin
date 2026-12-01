// Port of KiCad 10.0.8 gerbview/widgets/gerbview_layer_widget.cpp (ReFill: one row per loaded image with its colour, name and visibility).

use rune::{Color, Cursor, El, GrowthSpec, ScrollSpec, col, el, icon, row, spacer, text};
use rune_kit::glyphs;

use super::super::chrome::{caps, face, glide, hovered, icon_button, pill, surface, swap};
use super::super::keymap::Action;
use super::super::stage::{notice, slot};
use super::super::{GERBER, List, State, icons};
use super::Gerbview;
use crate::theme::{Colors, motion, radius, space, text as ty};

pub const WIDTH: f32 = 300.0;

fn color(g: &Gerbview, slot: usize) -> Color {
    let c = g.layer_color(slot);
    Color { r: rune::color::srgb_decode(c.r as f32), g: rune::color::srgb_decode(c.g as f32), b: rune::color::srgb_decode(c.b as f32), a: 1.0 }
}

fn swatch(g: &Gerbview, slot: usize, visible: bool) -> El {
    el().size(10.0, 10.0).radius(radius::MARK).fill(color(g, slot)).opacity(if visible { 1.0 } else { 0.35 }).motion(motion::FAST)
}

fn layer_row(s: &State, slot: usize) -> El {
    let c = &s.theme.c;
    let g = &s.gerbview;
    let Some(file) = g.slots[slot] else { return el() };
    let visible = g.files[file].visible;
    let active = g.active == slot;
    let ink = if visible { c.ink } else { c.ink_muted };
    let eye = el().key(format!("gerber-eye{slot}"))
        .size(24.0, 24.0)
        .center()
        .radius(radius::TIP)
        .cursor(Cursor::Pointer)
        .hover(c.hover).press(c.pressed)
        .help(if visible { "Hide layer" } else { "Show layer" })
        .on_press(move |s: &mut State| s.show_gerber_file(file, !visible))
        .child(swap(&glyphs::EYE, &glyphs::EYE_OFF, !visible, 16.0, c.ink_muted));
    row().key(format!("gerber-layer{slot}"))
        .h(space::ROW_H)
        .pl(8.0)
        .pr(2.0)
        .gap(10.0)
        .items_center()
        .radius(radius::ROW)
        .fill(if active { c.accent_wash } else { Color::TRANSPARENT })
        .motion(motion::FAST)
        .cursor(Cursor::Pointer)
        .press(c.pressed)
        .help(g.files[file].name.clone())
        .on_press(move |s: &mut State| s.activate_gerber_slot(slot))
        .child(el().w(16.0).center().child(swatch(g, slot, visible)))
        .child(el().grow(1.0).min_w(0.0).child(text(g.name(slot)).font(if active { ty::LABEL_STRONG } else { ty::LABEL }).color(ink).truncate()))
        .child(eye)
}

fn header(s: &State, c: &Colors) -> El {
    row().h(space::CONTROL)
        .pl(12.0)
        .pr(4.0)
        .items_center()
        .gap(8.0)
        .child(text("Gerber layers").font(ty::LABEL_STRONG).color(c.ink))
        .child(text(s.gerbview.loaded().to_string()).font(ty::FIGURE).color(c.ink_muted))
        .child(spacer())
        .child(
            icon_button(c, "gerber-layers-hide".into(), &icons::PANEL_HIDE, space::ROW_H, false)
                .help("Hide Layers")
                .help_keys(s.keymap.caps(Action::GerbToggleLayers))
                .on_press(|s: &mut State| s.run(Action::GerbToggleLayers)),
        )
}

fn value_row(s: &State, key: &str, label: &str, value: &str, strong: bool, help: &str, action: Action) -> El {
    let c = &s.theme.c;
    row().key(key.to_owned())
        .h(space::ROW_H)
        .px(8.0)
        .gap(8.0)
        .items_center()
        .radius(radius::ROW)
        .cursor(Cursor::Pointer)
        .hover(c.hover).press(c.pressed)
        .help(help.to_owned())
        .help_keys(s.keymap.caps(action))
        .on_press(move |s: &mut State| s.run(action))
        .child(text(label.to_owned()).font(ty::LABEL).color(c.ink_muted))
        .child(spacer())
        .child(text(value.to_owned()).font(ty::LABEL_STRONG).color(if strong { c.ink } else { c.ink_muted }))
}

fn toggle_row(s: &State, key: &str, label: &str, on: bool, action: Action) -> El {
    value_row(s, key, label, if on { "On" } else { "Off" }, on, "", action)
}

fn page_rows(s: &State) -> Vec<El> {
    let c = &s.theme.c;
    let g = &s.gerbview;
    let limits = match (g.page_limits, g.page_sheet) {
        (false, _) => "Off",
        (true, true) => "On",
        (true, false) => "On, no sheet",
    };
    let mut rows = vec![
        toggle_row(s, "gerber-page-sheet", "Border and Title Block", g.page_sheet, Action::GerbBorderTitleBlock),
        value_row(s, "gerber-page-limits", "Page Limits", limits, g.page_limits && g.page_sheet, "The page limits show with the border and title block.", Action::GerbPageLimits),
    ];
    if g.page_sheet {
        let sizes = [(Action::GerbPageFull, "Full"), (Action::GerbPageA4, "A4"), (Action::GerbPageA3, "A3"), (Action::GerbPageA2, "A2"), (Action::GerbPageA, "A"), (Action::GerbPageB, "B"), (Action::GerbPageC, "C")];
        rows.push(row().h(space::ROW_H).pl(8.0).items_center().child(text("Page Size").font(ty::MICRO).color(c.ink_muted)));
        let chips = sizes.into_iter().map(|(action, label)| {
            let on = s.gerbview_checked(action) == Some(true);
            el().key(format!("gerber-page-size-{label}"))
                .h(24.0)
                .grow(1.0)
                .center()
                .radius(radius::ROW)
                .fill(if on { c.active } else { Color::TRANSPARENT })
                .border(0.5, if on { c.edge } else { c.rule })
                .hover(c.hover).press(c.pressed)
                .cursor(Cursor::Pointer)
                .focusable(true)
                .role("radio")
                .checked(on)
                .motion(motion::FAST)
                .help(match action {
                    Action::GerbPageFull => "Full size: 32 x 32 in".to_owned(),
                    _ => format!("Size {label}"),
                })
                .on_press(move |s: &mut State| s.run(action))
                .child(text(label).font(ty::LABEL_STRONG).color(if on { c.ink } else { c.ink_muted }))
        });
        rows.push(row().h(space::ROW_H).px(4.0).gap(2.0).items_center().children(chips));
    }
    rows
}

fn highlight_row(s: &State) -> Option<El> {
    let c = &s.theme.c;
    let h = &s.gerbview.highlight;
    let what = [("Net", h.net.clone()), ("Component", h.component.clone()), ("Attribute", h.attribute.clone()), ("D code", if h.dcode > 0 { format!("D{}", h.dcode) } else { String::new() })];
    let shown: Vec<String> = what.into_iter().filter(|(_, v)| !v.is_empty()).map(|(k, v)| format!("{k} {v}")).collect();
    (!shown.is_empty()).then(|| {
        row().key("gerber-highlight")
            .h(space::ROW_H)
            .pl(8.0)
            .pr(2.0)
            .gap(8.0)
            .items_center()
            .child(text("Highlight").font(ty::LABEL).color(c.ink_muted))
            .child(el().grow(1.0).min_w(0.0).child(text(shown.join(", ")).font(ty::LABEL_STRONG).color(c.ink).truncate()))
            .child(icon_button(c, "gerber-highlight-clear".into(), &glyphs::CLOSE, 24.0, false).help("Clear Highlight").help_keys(s.keymap.caps(Action::GerbHighlightClear)).on_press(|s: &mut State| s.run(Action::GerbHighlightClear)))
    })
}

pub fn view(s: &State, room: f32) -> El {
    let c = &s.theme.c;
    let count = s.gerbview.loaded();
    let hover = hovered(s, List::Gerbers);
    let has_clear = s.gerbview.files.iter().any(|f| f.image.items.iter().any(|i| i.clear));
    let footer: Vec<El> = highlight_row(s).into_iter().chain(has_clear.then(|| toggle_row(s, "gerber-ghost", "Ghost Negative Objects", s.gerbview.ghost, Action::GerbNegative))).chain(page_rows(s)).collect();
    let room = room - space::CONTROL - footer.len() as f32 * space::ROW_H - 8.0;
    let rows = col().key("gerber-rows").growth(GrowthSpec::default()).virtual_rows(count, space::ROW_H, |_: &State, i| format!("gerber-row{i}").into(), |s: &State, i| layer_row(s, i));
    let list = col().px(4.0).pb(4.0).child(glide(List::Gerbers, hover, space::ROW_H, count, [rows], c));
    let list = list.max_h(room.max(space::ROW_H)).scroll(ScrollSpec { stick_bottom: false });
    surface(c)
        .key("gerber-layers")
        .w(WIDTH)
        .clip_rounded(radius::PANEL)
        .motion(motion::MODERATE)
        .child(face(col(), "gerber-layers-face").child(header(s, c)).child(list).children((!footer.is_empty()).then(|| col().px(4.0).pb(4.0).border_sides([0.5, 0.0, 0.0, 0.0], c.rule).pt(4.0).children(footer))))
}

pub fn collapsed(s: &State) -> El {
    let c = &s.theme.c;
    let active = s.gerbview.active;
    pill(c)
        .key("gerber-layers")
        .clip_rounded(radius::PANEL)
        .motion(motion::MODERATE)
        .px(12.0)
        .cursor(Cursor::Pointer)
        .help("Show Layers Manager")
        .help_keys(s.keymap.caps(Action::GerbToggleLayers))
        .on_press(|s: &mut State| s.run(Action::GerbToggleLayers))
        .child(
            face(row(), "gerber-layers-pill-face")
                .gap(8.0)
                .items_center()
                .child(icon(&icons::LAYERS, 16.0).color(c.ink_muted))
                .child(swatch(&s.gerbview, active, true))
                .child(text(s.gerbview.name(active)).font(ty::LABEL_STRONG).color(c.ink))
                .child(caps(c, &s.keymap.caps(Action::GerbToggleLayers))),
        )
}

fn measure_readout(s: &State) -> Option<El> {
    let m = s.gerbview.measure.as_ref()?;
    let c = &s.theme.c;
    Some(
        row().key("gerber-measure").pin(Some(0.0), Some(space::EDGE + space::CONTROL + 8.0), Some(0.0), None).justify_center().child(
            pill(c)
                .px(12.0)
                .gap(10.0)
                .child(text("Measure Tool").font(ty::LABEL_STRONG).color(c.ink))
                .child(text("D 00000.000 mm   \u{394}X 00000.000   \u{394}Y 00000.000   -000.0\u{b0}").live_text(&m.text).font(ty::FIGURE).color(c.ink))
                .child(caps(c, &["Esc".to_owned()])),
        ),
    )
}

pub fn stage(s: &State) -> El {
    let content = if s.gerbers_loading() && s.gerbview.loaded() == 0 {
        notice(s, "gerber-notice", "Reading Gerber files".into(), "The plot and drill files load in the background.".into(), true)
    } else if s.gerbview.loaded() == 0 {
        notice(s, "gerber-notice", "No Gerber files are open".into(), "Drop Gerber, drill, job, or zip files here. Kelvin also opens them from its command line.".into(), false).child(
            crate::shell::chrome::button(&crate::theme::kit(&s.theme.c), "gerber-open", &s.action_name(Action::GerbOpenAutodetected), crate::shell::chrome::Weight::Secondary)
                .on_press(|s: &mut State| s.run(Action::GerbOpenAutodetected))
                .mt(6.0),
        )
    } else {
        slot(s, GERBER)
    };
    let centered = s.gerbview.loaded() == 0;
    let area = el().key("gerber-stage").w_full().h_full().on_drop_files(|s: &mut State, files, _| s.drop_gerbers(files));
    let area = if centered { area.center().child(content) } else { area.child(content) };
    area.children(measure_readout(s))
}
