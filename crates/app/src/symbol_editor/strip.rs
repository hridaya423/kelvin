use rune::{El, Icon, col, row, text};

use super::super::tools::{self, SymbolDrawKind as DrawKind};
use crate::shell::chrome::{icon_button, pill};
use crate::shell::icons;
use crate::shell::keymap::Action;
use crate::shell::{State, View};
use crate::theme::{space, text as ty};

const BUTTON: f32 = 28.0;

pub(crate) const KINDS: [DrawKind; 10] = [DrawKind::Pin, DrawKind::Rectangle, DrawKind::Circle, DrawKind::Arc, DrawKind::Bezier, DrawKind::Polyline, DrawKind::Polygon, DrawKind::Text, DrawKind::TextBox, DrawKind::Anchor];

fn glyph(kind: DrawKind) -> &'static Icon {
    match kind {
        DrawKind::Pin => &icons::PIN,
        DrawKind::Rectangle => &icons::RECTANGLE,
        DrawKind::Circle => &icons::CIRCLE,
        DrawKind::Arc => &icons::ARC,
        DrawKind::Bezier => &icons::BEZIER,
        DrawKind::Polyline => &icons::POLYLINE,
        DrawKind::Polygon => &icons::POLYGON,
        DrawKind::Text => &icons::TEXT,
        DrawKind::TextBox => &icons::TEXT_BOX,
        DrawKind::Anchor => &icons::ANCHOR,
    }
}

pub fn strip(s: &State) -> Option<El> {
    if s.ui.view != View::Symbol || s.symbol_editor.open.is_none() {
        return None;
    }
    let c = &s.theme.c;
    let running = tools::drawing(s);
    let locked = s.symbol_drawing_locked();
    let select = icon_button(c, "sym-tool-select".into(), &icons::POINTER, BUTTON, running.is_none())
        .label("Select")
        .help("Select")
        .help_keys(s.keymap.caps(Action::ClearSelection))
        .on_press(|s: &mut State| tools::selection_tool(s));
    let buttons = KINDS.map(|kind| {
        let action = kind.action();
        let name = s.keymap.binding(action).name.clone();
        let shown = s.action_name(action);
        icon_button(c, format!("sym-tool-{name}"), glyph(kind), BUTTON, running == Some(kind))
            .label(shown.clone())
            .help(shown)
            .help_keys(s.keymap.caps(action))
            .opacity(if locked.is_some() { 0.45 } else { 1.0 })
            .on_press(move |s: &mut State| s.run(action))
    });
    let delete = icon_button(c, "sym-tool-delete".into(), &icons::REMOVE, BUTTON, matches!(s.tools.active, Some(tools::Active::Delete)))
        .label("Delete")
        .help("Delete")
        .help_keys(s.keymap.caps(Action::DeleteTool))
        .on_press(|s: &mut State| s.run(Action::DeleteTool));
    let more = icon_button(c, "sym-tool-actions".into(), &icons::MORE, BUTTON, s.symbol_editor.actions_open)
        .label("Actions")
        .help("Toolbar actions")
        .on_press(|s: &mut State| s.symbol_editor.actions_open = !s.symbol_editor.actions_open);
    let flyout = s.symbol_editor.actions_open.then(|| crate::shell::palette::menu::toolbar_panel(s));
    let hint = locked.map(|_| text(format!("Derived from {}. Its drawing is the parent's.", s.symbol_editor.parent)).font(ty::LABEL).color(c.ink_muted));
    let pill = pill(c).key("sym-tools").px(4.0).gap(2.0).child(select).children(buttons).child(delete).child(more);
    Some(col().key("sym-strip").gap(6.0).items_center().child(pill).children(hint).children(flyout))
}

pub fn row_of(s: &State) -> Option<El> {
    strip(s).map(|strip| row().key("sym-tools-row").pin(Some(0.0), Some(space::TOOL_STRIP_TOP), Some(0.0), None).justify_center().child(strip))
}
