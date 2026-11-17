use rune::{El, col, el, row, spacer, text};

use super::chrome::{face, glide, group_label, hovered, icon_button, surface};
use super::keymap::Action;
use super::model::{PropValue, Property, Selection, length};
use super::{List, State, icons};
use crate::theme::{Colors, motion, radius, space, text as ty};

pub const WIDTH: f32 = 296.0;

fn value(s: &State, p: &Property, c: &Colors) -> El {
    match &p.value {
        PropValue::Text(t) => text(t.clone()).font(ty::LABEL).color(c.ink).truncate().help_when_truncated(t.clone()),
        PropValue::Length(nm) => {
            let (v, unit) = length(*nm, s.doc.cursor.units);
            row().gap(4.0).items_center().child(text(v).font(ty::FIGURE).color(c.ink)).child(text(unit).font(ty::LABEL).color(c.ink_muted))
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
                .child(row().gap(8.0).items_center().child(text(sel.reference.clone()).font(ty::BODY_STRONG).color(c.ink).truncate()).child(text(sel.kind.clone()).font(ty::LABEL).color(c.ink_muted)))
                .children((!sel.value.is_empty()).then(|| text(sel.value.clone()).font(ty::LABEL).color(c.ink_muted).truncate())),
        )
        .child(spacer())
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
    let note = row().px(12.0).pt(4.0).pb(12.0).child(text("Read only. This build has no property editor.").font(ty::LABEL).color(c.ink_muted).wrap());
    surface(c)
        .key("inspector")
        .w(WIDTH)
        .clip_rounded(radius::PANEL)
        .motion(motion::MODERATE)
        .child(
            face(col(), "inspector-face")
                .child(title(s, sel, c))
                .children((!rows.is_empty()).then(|| col().px(4.0).child(glide(List::Inspector, hover, space::ROW_H, rows, c))))
                .child(note),
        )
}
