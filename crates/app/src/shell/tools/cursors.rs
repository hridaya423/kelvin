use rune::Cursor;

use super::sheet_draw::Kind as SheetKind;
use super::symbol_draw::Kind as SymbolKind;
use super::{Active, autostart, draw, edit, point_edit};
use crate::shell::{State, View};

pub fn shape(s: &State) -> Cursor {
    if s.tools.select.panning {
        return Cursor::Grabbing;
    }
    if edit::warns(s) {
        return Cursor::NotAllowed;
    }
    if s.tools.select.busy(s.ui.now) {
        return Cursor::Progress;
    }
    match &s.tools.active {
        None if s.ui.view == View::Gerber && s.gerbview.measure.is_some() => Cursor::Crosshair,
        None => point_edit::hovered(s).map_or_else(|| autostart::cursor(s), |target| point_edit::grip_cursor(s, target)),
        Some(Active::Move(_) | Active::PlaceFootprint(_)) => Cursor::Move,
        Some(Active::PointEdit(edit)) => point_edit::grip_cursor(s, edit.target()),
        Some(Active::ZoomArea) => Cursor::ZoomIn,
        Some(Active::Draw(d)) if matches!(d.kind(), draw::Kind::Text | draw::Kind::TextBox) => Cursor::Text,
        Some(Active::SheetDraw(d)) if matches!(d.kind(), SheetKind::Text | SheetKind::TextBox | SheetKind::Label | SheetKind::GlobalLabel | SheetKind::HierLabel | SheetKind::ClassLabel) => Cursor::Text,
        Some(Active::SymbolDraw(d)) if matches!(d.kind(), SymbolKind::Text | SymbolKind::TextBox) => Cursor::Text,
        Some(_) => Cursor::Crosshair,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shell::tools::{draw, sheet_draw};

    fn with(tool: Option<Active>) -> Cursor {
        let mut s = State::blank();
        s.tools.active = tool;
        shape(&s)
    }

    #[test]
    fn each_tool_has_its_cursor_and_the_select_tool_has_the_arrow() {
        assert_eq!(with(None), Cursor::Default, "the select tool shows the arrow");
        assert_eq!(with(Some(Active::Draw(draw::Draw::new(draw::Kind::Line)))), Cursor::Crosshair);
        assert_eq!(with(Some(Active::Draw(draw::Draw::new(draw::Kind::Circle)))), Cursor::Crosshair);
        assert_eq!(with(Some(Active::Draw(draw::Draw::new(draw::Kind::Text)))), Cursor::Text);
        assert_eq!(with(Some(Active::Draw(draw::Draw::new(draw::Kind::TextBox)))), Cursor::Text);
        assert_eq!(with(Some(Active::SheetDraw(sheet_draw::Draw::new(SheetKind::Wire)))), Cursor::Crosshair);
        assert_eq!(with(Some(Active::SheetDraw(sheet_draw::Draw::new(SheetKind::Label)))), Cursor::Text);
        assert_eq!(with(Some(Active::SheetDraw(sheet_draw::Draw::new(SheetKind::Text)))), Cursor::Text);
        assert_eq!(with(Some(Active::ZoomArea)), Cursor::ZoomIn);
        assert_eq!(with(Some(Active::Delete)), Cursor::Crosshair);
        assert_eq!(with(Some(Active::Probe)), Cursor::Crosshair);
    }

    #[test]
    fn a_pan_shows_the_grabbing_hand_and_the_arrow_comes_back_after_it() {
        let mut s = State::blank();
        s.tools.select.panning = true;
        assert_eq!(shape(&s), Cursor::Grabbing);
        s.tools.select.panning = false;
        assert_eq!(shape(&s), Cursor::Default);
    }
}
