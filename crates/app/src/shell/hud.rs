use rune::{Color, Cursor, El, Icon, el, icon, row, spacer, text};
use rune_kit::glyphs;

use super::chrome::{caps, pill, swap};
use super::keymap::Action;
use super::model::{Severity, Units};
use super::{State, View, checks, icons};
use crate::theme::{Colors, motion, radius, space, text as ty};

const SEGMENTS: [(View, &str, f32, Action); 2] = [(View::Board, "Board", 64.0, Action::ViewBoard), (View::Schematic, "Schematic", 88.0, Action::ViewSchematic)];

fn switch(s: &State, c: &Colors) -> El {
    let mut x = 0.0;
    let mut indicator = (0.0, 0.0);
    let mut segments = Vec::new();
    for (view, name, w, action) in SEGMENTS {
        let on = s.ui.view == view;
        if on {
            indicator = (x, w);
        }
        x += w;
        segments.push(
            el().key(format!("view-{name}"))
                .size(w, space::ROW_H)
                .center()
                .cursor(Cursor::Pointer)
                .help(format!("Show the {}", name.to_lowercase()))
                .help_keys(s.keymap.caps(action))
                .on_press(move |s: &mut State| s.run(action))
                .child(text(name).font(ty::LABEL_STRONG).color(if on { c.ink } else { c.ink_muted }).motion(motion::FAST)),
        );
    }
    el().key("view-switch")
        .child(el().key("view-indicator").pin(Some(indicator.0), Some(0.0), None, None).size(indicator.1, space::ROW_H).radius(radius::ROW).fill(c.active).motion(motion::FAST))
        .child(row().children(segments))
}

pub fn identity(s: &State) -> El {
    let c = &s.theme.c;
    pill(c)
        .key("identity")
        .pl(10.0)
        .pr(4.0)
        .gap(10.0)
        .child(icon(&icons::MARK, 16.0).color(c.ink))
        .child(text(s.doc.project.clone()).font(ty::LABEL_STRONG).color(c.ink))
        .children(s.doc.dirty.then(|| el().size(6.0, 6.0).radius(3.0).fill(c.ink_muted).help("Unsaved changes").help_keys(s.keymap.caps(Action::Save))))
        .child(el().size(0.5, 16.0).fill(c.rule))
        .child(switch(s, c))
}

pub fn search_trigger(s: &State) -> El {
    let c = &s.theme.c;
    pill(c)
        .key("search")
        .pl(12.0)
        .pr(8.0)
        .gap(10.0)
        .cursor(Cursor::Pointer)
        .hover(c.hover)
        .on_press_tx(|s: &mut State, tx| {
            tx.instant();
            s.run(Action::Palette);
        })
        .child(icon(&glyphs::SEARCH, 16.0).color(c.ink_muted))
        .child(text("Search or run a command").font(ty::LABEL).color(c.ink_muted))
        .child(el().w(24.0))
        .child(caps(c, &s.keymap.caps(Action::Palette)))
}

struct Tool {
    action: Action,
    name: &'static str,
    glyph: &'static Icon,
}

fn tools(view: View) -> [Tool; 4] {
    let t = |action, name, glyph| Tool { action, name, glyph };
    match view {
        View::Board => [
            t(Action::Select, "Select", &icons::SELECT),
            t(Action::Route, "Route", &icons::ROUTE),
            t(Action::PlaceFootprint, "Place footprint", &icons::PLACE),
            t(Action::Measure, "Measure", &icons::MEASURE),
        ],
        View::Schematic => [
            t(Action::Select, "Select", &icons::SELECT),
            t(Action::DrawWire, "Wire", &icons::WIRE),
            t(Action::PlaceSymbol, "Place symbol", &icons::SYMBOL),
            t(Action::PlaceLabel, "Label", &icons::LABEL),
        ],
    }
}

pub fn tool_strip(s: &State) -> El {
    let c = &s.theme.c;
    let board = tools(View::Board);
    let sheet = tools(View::Schematic);
    let schematic = s.ui.view == View::Schematic;
    let cells = board.iter().zip(sheet.iter()).enumerate().map(|(i, (b, sc))| {
        let tool = if schematic { sc } else { b };
        let active = s.ui.tool == tool.action;
        let ink = if active { c.ink } else { c.ink_muted };
        let action = tool.action;
        el().key(format!("tool{i}"))
            .size(space::CONTROL, space::CONTROL)
            .center()
            .radius(radius::ROW)
            .fill(if active { c.active } else { Color::TRANSPARENT })
            .hover(c.hover)
            .press(c.active)
            .cursor(Cursor::Pointer)
            .motion(motion::FAST)
            .help(tool.name)
            .help_keys(s.keymap.caps(action))
            .on_press(move |s: &mut State| s.run(action))
            .child(if std::ptr::eq(b.glyph, sc.glyph) { icon(b.glyph, 16.0).color(ink) } else { swap(b.glyph, sc.glyph, schematic, 16.0, ink) })
    });
    pill(c).key("tools").h(space::CONTROL + 8.0).padding(4.0).gap(2.0).children(cells)
}

fn field(label: &str, value: String, c: &Colors) -> El {
    row().gap(6.0).items_center().child(text(label.to_owned()).font(ty::LABEL).color(c.ink_muted)).child(text(value).font(ty::FIGURE).color(c.ink))
}

pub fn status(s: &State) -> El {
    let c = &s.theme.c;
    let cur = &s.doc.cursor;
    let (scale, unit) = match cur.units {
        Units::Mm => (1e6, "mm"),
        Units::Mil => (25_400.0, "mil"),
    };
    let fmt = |nm: i32| if cur.units == Units::Mm { format!("{:.3}", nm as f64 / scale) } else { format!("{:.1}", nm as f64 / scale) };
    let active = s.doc.layer(s.doc.active_layer).map(|l| l.name.clone()).unwrap_or_default();
    let zoom = (s.ui.zoom as f32 / 1000.0 / (96.0 / 25.4) * 100.0).round();
    let count = |n: usize, severity: Severity| row().gap(6.0).items_center().child(checks::severity_mark(severity, c)).child(text(n.to_string()).font(ty::FIGURE).color(c.ink));
    let left = row()
        .gap(20.0)
        .items_center()
        .child(row().gap(12.0).child(field("X", fmt(cur.pos.x), c)).child(field("Y", fmt(cur.pos.y), c)).child(text(unit).font(ty::LABEL).color(c.ink_muted)))
        .child(field("Grid", fmt(cur.grid), c))
        .child(field("Zoom", format!("{zoom}%"), c))
        .children((s.ui.view == View::Board).then(|| {
            row().gap(8.0)
                .items_center()
                .child(el().size(10.0, 10.0).radius(3.0).fill(s.ui.layer_colors.color(s.doc.active_layer)))
                .child(text(active).font(ty::LABEL).color(c.ink))
        }));
    let right = row()
        .gap(20.0)
        .items_center()
        .child(row().gap(12.0).child(count(s.doc.errors(), Severity::Error)).child(count(s.doc.warnings(), Severity::Warning)))
        .child(text(s.keymap.preset.name()).font(ty::LABEL).color(c.ink_muted))
        .child(text(if s.doc.dirty { "Edited" } else { "Saved" }).font(ty::LABEL).color(c.ink_muted));
    row().key("status")
        .h(space::STATUS_H)
        .px(space::EDGE)
        .items_center()
        .fill(c.substrate)
        .border_sides([0.5, 0.0, 0.0, 0.0], c.rule)
        .child(left)
        .child(spacer())
        .child(right)
}
