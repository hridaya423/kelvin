use rune::{El, col, el, row, spacer, text};
use rune_kit::glyphs;

use super::chrome::{face, glide, group_label, hovered, icon_button, surface};
use super::keymap::Action;
use super::model::{PropValue, Property, Selection, Units};
use super::{List, State, icons};
use crate::theme::{Colors, motion, radius, space, text as ty};

pub const WIDTH: f32 = 296.0;

fn length(nm: i32, units: Units) -> (String, &'static str) {
    match units {
        Units::Mm => (format!("{:.3}", nm as f64 / 1e6), "mm"),
        Units::Mil => (format!("{:.1}", nm as f64 / 25_400.0), "mil"),
    }
}

fn value(s: &State, p: &Property, c: &Colors) -> El {
    let figure = |v: String, unit: &str| {
        row().gap(4.0).items_center().child(text(v).font(ty::FIGURE).color(c.ink)).child(text(unit.to_owned()).font(ty::LABEL).color(c.ink_muted))
    };
    match &p.value {
        PropValue::Text(t) => text(t.clone()).font(ty::LABEL).color(c.ink).truncate().help_when_truncated(t.clone()),
        PropValue::Length(nm) => {
            let (v, unit) = length(*nm, s.doc.cursor.units);
            figure(v, unit)
        }
        PropValue::Angle(deg) => text(format!("{deg}\u{b0}")).font(ty::FIGURE).color(c.ink),
        PropValue::Count(n) => text(n.to_string()).font(ty::FIGURE).color(c.ink),
        PropValue::Flag(on) => {
            let name = p.name.clone();
            rune_kit::Switch::new(*on)
                .label(p.name.clone())
                .hide_label()
                .web()
                .on_toggle(move |s: &mut State| {
                    let props = s.doc.selection.iter_mut().flat_map(|sel| sel.groups.iter_mut()).flat_map(|g| g.props.iter_mut());
                    for prop in props.filter(|prop| prop.name == name) {
                        if let PropValue::Flag(v) = &mut prop.value {
                            *v = !*v;
                        }
                    }
                })
                .build(&s.theme.kit)
        }
        PropValue::Layer(id) => {
            let name = s.doc.layer(*id).map(|l| l.name.clone()).unwrap_or_default();
            row().gap(8.0)
                .items_center()
                .child(el().size(10.0, 10.0).radius(3.0).fill(s.ui.layer_colors.color(*id)))
                .child(text(name).font(ty::LABEL).color(c.ink))
        }
    }
}

fn prop_row(s: &State, p: &Property, c: &Colors) -> El {
    row().h(space::ROW_H)
        .px(space::ROW_PAD)
        .gap(8.0)
        .items_center()
        .child(text(p.name.clone()).font(ty::LABEL).color(c.ink_muted).w(76.0).shrink())
        .child(el().grow(1.0).min_w(0.0).child(value(s, p, c)))
}

fn title(s: &State, sel: &Selection, c: &Colors) -> El {
    row().h(space::CONTROL + 8.0)
        .pl(12.0)
        .pr(4.0)
        .gap(8.0)
        .items_center()
        .child(
            col().min_w(0.0)
                .shrink()
                .child(row().gap(8.0).items_center().child(text(sel.reference.clone()).font(ty::BODY_STRONG).color(c.ink)).child(text(sel.kind.clone()).font(ty::LABEL).color(c.ink_muted)))
                .child(text(sel.value.clone()).font(ty::LABEL).color(c.ink_muted).truncate()),
        )
        .child(spacer())
        .child(icon_button(c, "lock".into(), &glyphs::LOCK, space::ROW_H, false).help("Lock").help_keys(s.keymap.caps(Action::ToggleLock)))
        .child(
            icon_button(c, "inspector-hide".into(), &icons::PANEL_HIDE, space::ROW_H, false)
                .help("Hide Inspector")
                .help_keys(s.keymap.caps(Action::ToggleInspector))
                .on_press(|s: &mut State| s.run(Action::ToggleInspector)),
        )
}

pub fn view(s: &State, sel: &Selection) -> El {
    let c = &s.theme.c;
    let hover = hovered(s, List::Inspector);
    let mut rows = Vec::new();
    for g in &sel.groups {
        rows.push(group_label(c, &g.title));
        rows.extend(g.props.iter().map(|p| prop_row(s, p, c)));
    }
    surface(c)
        .key("inspector")
        .w(WIDTH)
        .clip_rounded(radius::PANEL)
        .motion(motion::MODERATE)
        .child(face(col(), "inspector-face").child(title(s, sel, c)).child(col().px(4.0).pb(4.0).child(glide(List::Inspector, hover, space::ROW_H, rows, c))))
}
