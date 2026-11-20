use rune::{El, Icon, el, row};

use super::tools::{self, SheetDrawKind as DrawKind};
use super::chrome::{icon_button, pill};
use super::icons;
use super::keymap::Action;
use super::{State, View};
use crate::theme::space;

const BUTTON: f32 = 28.0;

const GROUPS: [&[DrawKind]; 4] = [
    &[DrawKind::Symbol, DrawKind::Power],
    &[DrawKind::Wire, DrawKind::Bus, DrawKind::BusEntry, DrawKind::Junction, DrawKind::NoConnect],
    &[DrawKind::Label, DrawKind::GlobalLabel, DrawKind::HierLabel, DrawKind::ClassLabel, DrawKind::Text, DrawKind::TextBox, DrawKind::Table, DrawKind::Sheet, DrawKind::SheetPin],
    &[DrawKind::Line, DrawKind::Rectangle, DrawKind::Circle, DrawKind::Arc, DrawKind::Bezier, DrawKind::RuleArea, DrawKind::Image],
];

fn glyph(kind: DrawKind) -> &'static Icon {
    match kind {
        DrawKind::Text => &icons::TEXT,
        DrawKind::Sheet => &icons::SHEET,
        DrawKind::SheetPin => &icons::SHEET_PIN,
        DrawKind::Bezier => &icons::BEZIER,
        DrawKind::TextBox => &icons::TEXT_BOX,
        DrawKind::Table => &icons::TABLE,
        DrawKind::RuleArea => &icons::RULE_AREA,
        DrawKind::Image => &icons::IMAGE,
        DrawKind::ClassLabel => &icons::CLASS_LABEL,
        DrawKind::BusEntry => &icons::BUS_ENTRY,
        DrawKind::Rectangle => &icons::RECTANGLE,
        DrawKind::Circle => &icons::CIRCLE,
        DrawKind::Arc => &icons::ARC,
        DrawKind::Symbol => &icons::SYMBOL,
        DrawKind::Power => &icons::POWER,
        DrawKind::Wire => &icons::WIRE,
        DrawKind::Bus => &icons::BUS,
        DrawKind::Line => &icons::POLYLINE,
        DrawKind::Junction => &icons::JUNCTION,
        DrawKind::NoConnect => &icons::NO_CONNECT,
        DrawKind::Label => &icons::LABEL,
        DrawKind::GlobalLabel => &icons::GLOBAL_LABEL,
        DrawKind::HierLabel => &icons::HIER_LABEL,
    }
}

pub fn strip(s: &State) -> Option<El> {
    if s.ui.view != View::Schematic || s.sheets.is_none() {
        return None;
    }
    let c = &s.theme.c;
    let running = tools::sheet_drawing_kind(s);
    let select = icon_button(c, "sch-tool-select".into(), &icons::POINTER, BUTTON, running.is_none())
        .label("Select")
        .help("Select")
        .help_keys(s.keymap.caps(Action::ClearSelection))
        .on_press(|s: &mut State| tools::selection_tool(s));
    let button = |kind: DrawKind| {
        let action = kind.action();
        let name = s.keymap.binding(action).name.clone();
        icon_button(c, format!("sch-tool-{name}"), glyph(kind), BUTTON, running == Some(kind))
            .label(name.clone())
            .help(name)
            .help_keys(s.keymap.caps(action))
            .on_press(move |s: &mut State| s.run(action))
    };
    let mut items = vec![select];
    for (i, group) in GROUPS.iter().enumerate() {
        items.push(el().key(format!("sch-tools-gap-{i}")).w(1.0).h(16.0).mx(3.0).fill(c.edge));
        items.extend(group.iter().map(|&kind| button(kind)));
    }
    Some(pill(c).key("sch-tools").px(4.0).gap(2.0).children(items))
}

pub fn row_of(s: &State) -> Option<El> {
    strip(s).map(|strip| row().key("sch-tools-row").pin(Some(0.0), Some(space::TOOL_STRIP_TOP), Some(0.0), None).justify_center().child(strip))
}
