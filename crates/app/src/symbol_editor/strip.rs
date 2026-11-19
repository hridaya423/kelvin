// The tool strip of the symbol view: KiCad's right toolbar of the symbol editor (selection, Draw Pins, Draw Rectangles,
// Draw Circles, Draw Arcs, Draw Lines, Draw Text) above the drawing, with the reason that the tools are off.

use rune::{El, Icon, col, row, text};

use super::super::tools::{self, SymbolDrawKind as DrawKind};
use crate::shell::chrome::{icon_button, pill};
use crate::shell::icons;
use crate::shell::keymap::Action;
use crate::shell::{State, View};
use crate::theme::{space, text as ty};

const BUTTON: f32 = 28.0;

const KINDS: [DrawKind; 6] = [DrawKind::Pin, DrawKind::Rectangle, DrawKind::Circle, DrawKind::Arc, DrawKind::Polyline, DrawKind::Text];

fn glyph(kind: DrawKind) -> &'static Icon {
    match kind {
        DrawKind::Pin => &icons::PIN,
        DrawKind::Rectangle => &icons::RECTANGLE,
        DrawKind::Circle => &icons::CIRCLE,
        DrawKind::Arc => &icons::ARC,
        DrawKind::Polyline => &icons::POLYLINE,
        DrawKind::Text => &icons::TEXT,
    }
}

/// The strip at the top of the view, while a symbol is open.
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
        icon_button(c, format!("sym-tool-{name}"), glyph(kind), BUTTON, running == Some(kind))
            .label(name.clone())
            .help(name)
            .help_keys(s.keymap.caps(action))
            .opacity(if locked.is_some() { 0.45 } else { 1.0 })
            .on_press(move |s: &mut State| s.run(action))
    });
    let hint = locked.map(|_| text(format!("Derived from {}. Its drawing is the parent's.", s.symbol_editor.parent)).font(ty::LABEL).color(c.ink_muted));
    let pill = pill(c).key("sym-tools").px(4.0).gap(2.0).child(select).children(buttons);
    Some(col().key("sym-strip").gap(6.0).items_center().child(pill).children(hint))
}

/// The strip's row over the view, centred between the window's edges like the agent's.
pub fn row_of(s: &State) -> Option<El> {
    strip(s).map(|strip| row().key("sym-tools-row").pin(Some(0.0), Some(space::EDGE), Some(0.0), None).justify_center().child(strip))
}
