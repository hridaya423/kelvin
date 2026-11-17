use kelvin_engine::libeval::units::{EdaDataType, EdaUnits, IuScale, PCB_IU_SCALE, SCH_IU_SCALE};
use kelvin_engine::properties::units::{get_text, string_from_value};
use rune::{El, ScrollSpec, col, el, row, spacer, text};

use super::chrome::{face, glide, group_label, hovered, icon_button, surface};
use super::keymap::Action;
use super::model::{PropValue, Property, Selection, Units};
use super::{List, State, icons};
use crate::theme::{Colors, motion, radius, space, text as ty};

pub const WIDTH: f32 = 296.0;
const NAME_WIDTH: f32 = 144.0;
const SWATCH: f32 = 12.0;
const VISIBLE_ROWS: f32 = 20.0;

fn units_of(units: Units) -> EdaUnits {
    match units {
        Units::Mm => EdaUnits::Mm,
        Units::Mil => EdaUnits::Mils,
    }
}

fn plain(t: &str, c: &Colors) -> El {
    text(t.to_owned()).font(ty::LABEL).color(c.ink).truncate().help_when_truncated(t.to_owned())
}

fn quiet(t: &str, help: &str, c: &Colors) -> El {
    text(t.to_owned()).font(ty::LABEL).color(c.ink_muted).help(help.to_owned())
}

fn measure(scale: &IuScale, units: EdaUnits, iu: i64, data_type: EdaDataType, c: &Colors) -> El {
    let figure = string_from_value(scale, units, iu as f64, false, data_type);
    let unit = get_text(units, data_type);
    row().gap(4.0).items_center().child(text(figure).font(ty::FIGURE).color(c.ink)).child(text(unit.trim().to_owned()).font(ty::LABEL).color(c.ink_muted))
}

fn value(s: &State, p: &Property, c: &Colors) -> El {
    match &p.value {
        PropValue::Text(t) => plain(t, c),
        PropValue::Distance { iu, schematic, area } => {
            let scale = if *schematic { &SCH_IU_SCALE } else { &PCB_IU_SCALE };
            measure(scale, units_of(s.doc.cursor.units), *iu, if *area { EdaDataType::Area } else { EdaDataType::Distance }, c)
        }
        PropValue::Time { iu } => measure(&PCB_IU_SCALE, EdaUnits::Ps, *iu, EdaDataType::Time, c),
        PropValue::Flag(on) => plain(if *on { "Yes" } else { "No" }, c),
        PropValue::Color { css, hex } => row().gap(8.0).items_center().min_w(0.0).child(
            el().w(SWATCH).h(SWATCH).radius(radius::ROW / 2.0).fill(rune::color::hex(hex).unwrap_or(rune::Color::TRANSPARENT)).border(0.5, c.edge),
        )
        .child(plain(css, c)),
        PropValue::Mixed => quiet("Mixed", "The selected items have different values.", c),
        PropValue::Unavailable => quiet("Unavailable", "Kelvin cannot read this property yet.", c),
    }
}

fn prop_row(s: &State, p: &Property, c: &Colors) -> El {
    row().h(space::ROW_H)
        .px(space::ROW_PAD)
        .gap(8.0)
        .items_center()
        .child(text(p.name.clone()).font(ty::LABEL).color(c.ink_muted).w(NAME_WIDTH).truncate().help_when_truncated(p.name.clone()))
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

/// The inspector in at most `room` points of height: the property list scrolls when it is longer.
pub fn view(s: &State, sel: &Selection, room: f32) -> El {
    let c = &s.theme.c;
    let hover = hovered(s, List::Inspector);
    let mut rows = Vec::new();
    for g in &sel.groups {
        rows.push(group_label(c, &g.title));
        rows.extend(g.props.iter().map(|p| prop_row(s, p, c)));
    }
    let chrome = match (rune::memo::layout_size("inspector"), rune::memo::layout_size("inspector-list")) {
        (Some([_, panel]), Some([_, list])) => panel - list,
        _ => space::CONTROL,
    };
    let most = (room - chrome).min(space::ROW_H * VISIBLE_ROWS).max(space::ROW_H * 3.0);
    let long = rows.len() as f32 * space::ROW_H > most;
    let list = (!rows.is_empty()).then(|| {
        let list = col().key("inspector-list").px(4.0).child(glide(List::Inspector, hover, space::ROW_H, rows.len(), rows, c));
        if long { list.max_h(most).scroll(ScrollSpec { stick_bottom: false }) } else { list }
    });
    let note = row().px(12.0).pt(4.0).pb(12.0).child(text("Read only. This build has no property editor.").font(ty::LABEL).color(c.ink_muted).wrap());
    surface(c)
        .key("inspector")
        .w(WIDTH)
        .clip_rounded(radius::PANEL)
        .motion(motion::MODERATE)
        .child(face(col(), "inspector-face").child(title(s, sel, c)).children(list).child(note))
}
