use rune::{El, Icon, el, row};

use super::chrome::{icon_button, pill};
use super::icons;
use super::keymap::Action;
use super::tools;
use super::{State, View};
use crate::theme::space;

const BUTTON: f32 = 28.0;
pub const WIDTH: f32 = 432.0;

pub(super) const GROUPS: [&[Action]; 4] = [
    &[Action::RouteSingleTrack, Action::RouteDiffPair],
    &[Action::DrawLine, Action::DrawRectangle, Action::DrawCircle, Action::DrawArc, Action::DrawBezier, Action::DrawPolygon],
    &[Action::DrawZone, Action::DrawRuleArea],
    &[Action::DrawText, Action::Measure],
];

fn glyph(action: Action) -> &'static Icon {
    match action {
        Action::RouteSingleTrack => &icons::ROUTE,
        Action::RouteDiffPair => &icons::ROUTE_PAIR,
        Action::DrawLine => &icons::LINE,
        Action::DrawRectangle => &icons::RECTANGLE,
        Action::DrawCircle => &icons::CIRCLE,
        Action::DrawArc => &icons::ARC,
        Action::DrawBezier => &icons::BEZIER,
        Action::DrawPolygon => &icons::POLYGON,
        Action::DrawZone => &icons::ZONE,
        Action::DrawRuleArea => &icons::RULE_AREA,
        Action::DrawText => &icons::TEXT,
        _ => &icons::RULER,
    }
}

pub fn strip(s: &State) -> Option<El> {
    let footprint = s.ui.view == View::Footprint && s.footprint_editor.open.is_some();
    if !footprint && (s.ui.view != View::Board || s.engine.as_ref().is_none_or(|engine| engine.design().board.is_none())) {
        return None;
    }
    let c = &s.theme.c;
    let running = tools::board_tool(s);
    let select = icon_button(c, "board-tool-select".into(), &icons::POINTER, BUTTON, running.is_none())
        .label("Select")
        .help("Select")
        .help_keys(s.keymap.caps(Action::ClearSelection))
        .on_press(|s: &mut State| tools::selection_tool(s));
    let button = |action: Action| {
        let name = s.keymap.binding(action).name.clone();
        icon_button(c, format!("board-tool-{name}"), glyph(action), BUTTON, running == Some(action))
            .label(name.clone())
            .help(name)
            .help_keys(s.keymap.caps(action))
            .on_press(move |s: &mut State| s.run(action))
    };
    let mut items = vec![select];
    let groups = if footprint { &GROUPS[1..2] } else { &GROUPS[..] };
    for (i, group) in groups.iter().enumerate() {
        items.push(el().key(format!("board-tools-gap-{i}")).w(1.0).h(16.0).mx(3.0).fill(c.edge));
        items.extend(group.iter().map(|&action| button(action)));
    }
    Some(pill(c).key("board-tools").px(4.0).gap(2.0).children(items))
}

pub fn row_of(s: &State) -> Option<El> {
    strip(s).map(|strip| row().key("board-tools-row").pin(Some(0.0), Some(space::TOOL_STRIP_TOP), Some(0.0), None).justify_center().child(strip))
}

pub fn crowds_right_column(s: &State, window_w: f32) -> bool {
    strip(s).is_some() && (window_w + WIDTH) / 2.0 + 8.0 > window_w - space::EDGE - super::inspector::WIDTH
}

pub const BOTTOM: f32 = space::TOOL_STRIP_TOP + space::CONTROL;
