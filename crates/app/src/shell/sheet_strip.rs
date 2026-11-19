use rune::{El, Icon, row};

use super::tools::{self, SheetDrawKind as DrawKind};
use super::chrome::{icon_button, pill};
use super::icons;
use super::keymap::Action;
use super::{State, View};
use crate::theme::space;

const BUTTON: f32 = 28.0;

const KINDS: [DrawKind; 10] = [
    DrawKind::Symbol,
    DrawKind::Power,
    DrawKind::Wire,
    DrawKind::Bus,
    DrawKind::Line,
    DrawKind::Junction,
    DrawKind::NoConnect,
    DrawKind::Label,
    DrawKind::GlobalLabel,
    DrawKind::HierLabel,
];

fn glyph(kind: DrawKind) -> &'static Icon {
    match kind {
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
    let buttons = KINDS.map(|kind| {
        let action = kind.action();
        let name = s.keymap.binding(action).name.clone();
        icon_button(c, format!("sch-tool-{name}"), glyph(kind), BUTTON, running == Some(kind))
            .label(name.clone())
            .help(name)
            .help_keys(s.keymap.caps(action))
            .on_press(move |s: &mut State| s.run(action))
    });
    Some(pill(c).key("sch-tools").px(4.0).gap(2.0).child(select).children(buttons))
}

pub fn row_of(s: &State) -> Option<El> {
    strip(s).map(|strip| row().key("sch-tools-row").pin(Some(0.0), Some(space::EDGE + 46.0), Some(0.0), None).justify_center().child(strip))
}
