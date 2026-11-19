use std::collections::HashSet;

use kelvin_engine::kiid::Kiid;
use kelvin_engine::pcb::board::Board;
use kelvin_engine::pcb::item::Drawing;
use kelvin_engine::pcb::track::BoardTrack;
use kelvin_engine::sch::hierarchy::Schematic;
use kelvin_engine::sch::screen::{SchItem, Screen};
use rune::Tx;

use super::super::{State, View};

fn tracks(board: &Board) -> impl Iterator<Item = (Kiid, i32)> + '_ {
    board.tracks.iter().filter_map(|t| match t {
        BoardTrack::Track(t) => Some((t.uuid, t.width)),
        BoardTrack::Via(_) => None,
    })
}

fn via(board: &Board) -> Option<Kiid> {
    board.tracks.iter().find_map(|t| match t {
        BoardTrack::Via(v) => Some(v.uuid),
        BoardTrack::Track(_) => None,
    })
}

fn drawing(board: &Board, wanted: fn(&Drawing) -> bool) -> Option<Kiid> {
    board.drawings.iter().find(|d| wanted(d)).map(Drawing::uuid)
}

/// The first footprint whose id no schematic item shares: KiCad 5 gave a footprint its symbol's time stamp, and the
/// engine refuses such an id as ambiguous.
pub fn lone_footprint(board: &Board, schematic: Option<&Schematic>) -> Option<Kiid> {
    let on_sheets: HashSet<Kiid> = schematic.into_iter().flat_map(|s| &s.screens).flat_map(|s| &s.screen.items).map(SchItem::uuid).collect();
    board.footprints.iter().map(|f| f.uuid).find(|id| !on_sheets.contains(id))
}

/// The first item of `kind` on the board; for "mixed", two tracks of different widths.
fn on_board(board: &Board, schematic: Option<&Schematic>, kind: &str) -> Vec<Kiid> {
    let first = tracks(board).next();
    match kind {
        "track" => first.map(|t| t.0).into_iter().collect(),
        "via" => via(board).into_iter().collect(),
        "footprint" => lone_footprint(board, schematic).into_iter().collect(),
        "pad" => board.footprints.iter().find_map(|f| f.pads.first()).map(|p| p.uuid).into_iter().collect(),
        "zone" | "error" => board.zones.first().map(|z| z.uuid).into_iter().collect(),
        "dimension" => drawing(board, |d| matches!(d, Drawing::Dimension(_))).into_iter().collect(),
        "text" => drawing(board, |d| matches!(d, Drawing::Text(_))).into_iter().collect(),
        "mixed" => {
            let other = first.and_then(|(_, w)| tracks(board).find(|t| t.1 != w));
            first.into_iter().chain(other).map(|t| t.0).collect()
        }
        _ => Vec::new(),
    }
}

fn on_screen(screen: &Screen, kind: &str) -> Vec<Kiid> {
    let found = screen.items.iter().find(|item| match (kind, item) {
        ("symbol" | "symbol-field", SchItem::Symbol(s)) => !s.prefix.starts_with('#'),
        ("label", SchItem::Label(_)) => true,
        ("sheet", SchItem::Sheet(_)) => true,
        _ => false,
    });
    found.map(SchItem::uuid).into_iter().collect()
}

/// The property each scene edits, and the text an error scene types into it.
fn edited(kind: &str) -> Option<(&'static str, Option<&'static str>)> {
    Some(match kind {
        "track" | "mixed" => ("Width", None),
        "error" => ("Clearance", Some("-1")),
        "via" => ("Net", None),
        "footprint" => ("Keywords", None),
        "zone" => ("Fill Mode", None),
        "dimension" => ("Units", None),
        "text" => ("Text", None),
        "symbol" => ("Value", None),
        "symbol-field" => ("Footprint", None),
        "label" => ("Color", None),
        "sheet" => ("Background Color", None),
        _ => return None,
    })
}

/// Selects the first item of `kind` in its view and, with `edit`, opens the editor of one of its properties.
pub fn scene(s: &mut State, kind: &str, edit: bool) {
    let schematic = matches!(kind, "symbol" | "symbol-field" | "label" | "sheet");
    s.set_view(if schematic { View::Schematic } else { View::Board });
    let ids = match (&s.engine, &s.sheets) {
        (Some(engine), Some(sheets)) if schematic => engine.design().schematic.as_ref().map(|sch| on_screen(sheets.screen(sch), kind)),
        (Some(engine), _) => engine.design().board.as_ref().map(|(_, board)| on_board(board, engine.design().schematic.as_ref(), kind)),
        _ => None,
    };
    s.set_selection(ids.unwrap_or_default().into_iter().collect::<HashSet<_>>());
    s.zoom_to_selection(false);
    let Some((name, typed)) = edit.then(|| edited(kind)).flatten() else { return };
    let mut tx = Tx::default();
    s.begin_edit(name, &mut tx);
    if let Some(typed) = typed {
        s.ui.inspect.field = rune::TextEdit::new(typed);
        s.ui.inspect.field.focused = true;
        s.commit_edit(&mut tx);
    }
}
