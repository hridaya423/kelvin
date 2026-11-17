// Port of KiCad 10.0.8 the selection filters: PCB_SELECTION_TOOL::itemPassesFilter, SCH_SELECTION_TOOL::itemPassesFilter,
// PCB_SELECTION_FILTER_OPTIONS and SCH_SELECTION_FILTER_OPTIONS, and the check boxes of
// pcbnew/widgets/panel_selection_filter.cpp and eeschema/widgets/panel_sch_selection_filter.cpp, with
// HighlightSelectionFilter.

use std::collections::HashSet;

use kelvin_engine::pcb::board::Board;
use kelvin_engine::pcb::expr::item::ItemId;
use rune::{Color, Cursor, El, col, el, icon, row, text};
use rune_kit::glyphs;

use super::super::{State, View};
use super::board;
use crate::theme::{motion, radius, space, text as ty};

pub const FILTER_W: f32 = 200.0;
/// How long the rows that rejected a click stay marked, in seconds.
const FLASH: f64 = 1.5;

/// One check box of a selection filter.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Row {
    Locked,
    Footprints,
    Symbols,
    Text,
    Tracks,
    Vias,
    Pads,
    Pins,
    Wires,
    Labels,
    Graphics,
    Images,
    Zones,
    RuleAreas,
    Dimensions,
    Points,
    Other,
}

const BOARD_ROWS: [Row; 12] = [Row::Locked, Row::Footprints, Row::Text, Row::Tracks, Row::Vias, Row::Pads, Row::Graphics, Row::Zones, Row::RuleAreas, Row::Dimensions, Row::Points, Row::Other];
const SHEET_ROWS: [Row; 10] = [Row::Locked, Row::Symbols, Row::Pins, Row::Wires, Row::Labels, Row::Graphics, Row::Images, Row::Text, Row::RuleAreas, Row::Other];

impl Row {
    fn label(self) -> &'static str {
        match self {
            Row::Locked => "Locked items",
            Row::Footprints => "Footprints",
            Row::Symbols => "Symbols",
            Row::Text => "Text",
            Row::Tracks => "Tracks",
            Row::Vias => "Vias",
            Row::Pads => "Pads",
            Row::Pins => "Pins",
            Row::Wires => "Wires",
            Row::Labels => "Labels",
            Row::Graphics => "Graphics",
            Row::Images => "Images",
            Row::Zones => "Zones",
            Row::RuleAreas => "Rule Areas",
            Row::Dimensions => "Dimensions",
            Row::Points => "Points",
            Row::Other => "Other items",
        }
    }
}

/// The kind of a board item, as `itemPassesFilter` sorts it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BoardKind {
    Footprint,
    Pad,
    Track,
    Via,
    Zone,
    Keepout,
    Graphics,
    TextOfFootprintImage,
    Text,
    Dimension,
    Point,
    Other,
}

/// The filters of both editors: the rows that are off, and the rows that rejected the last click.
#[derive(Default)]
pub struct Filters {
    pub board_off: HashSet<Row>,
    pub sheet_off: HashSet<Row>,
    flashed: Option<(View, Vec<Row>, f64)>,
}

impl Filters {
    pub fn off(&self, view: View) -> &HashSet<Row> {
        match view {
            View::Board => &self.board_off,
            View::Schematic => &self.sheet_off,
        }
    }

    fn off_mut(&mut self, view: View) -> &mut HashSet<Row> {
        match view {
            View::Board => &mut self.board_off,
            View::Schematic => &mut self.sheet_off,
        }
    }

    /// `HighlightSelectionFilter`: marks the rows that rejected the click.
    pub fn flash(&mut self, view: View, rows: Vec<Row>, now: f64) {
        self.flashed = Some((view, rows, now + FLASH));
    }

    /// The row that rejects a board item, or `None` when the item passes: `PCB_SELECTION_TOOL::itemPassesFilter`.
    pub fn board_rejects(&self, b: &Board, item: ItemId, multi_select: bool) -> Option<Row> {
        let off = &self.board_off;
        if off.contains(&Row::Locked) && board::locked(b, item) && (multi_select || !matches!(item, ItemId::Pad { .. })) {
            return Some(Row::Locked);
        }
        let row = match board::kind(b, item) {
            BoardKind::Footprint => Row::Footprints,
            BoardKind::Pad => Row::Pads,
            BoardKind::Track => Row::Tracks,
            BoardKind::Via => Row::Vias,
            BoardKind::Zone => Row::Zones,
            BoardKind::Keepout => Row::RuleAreas,
            BoardKind::Graphics => Row::Graphics,
            BoardKind::TextOfFootprintImage => return Some(Row::Text),
            BoardKind::Text => Row::Text,
            BoardKind::Dimension => Row::Dimensions,
            BoardKind::Point => Row::Points,
            BoardKind::Other => Row::Other,
        };
        off.contains(&row).then_some(row)
    }

    pub fn board_passes(&self, b: &Board, item: ItemId, multi_select: bool) -> bool {
        self.board_rejects(b, item, multi_select).is_none()
    }
}

/// `PANEL_SELECTION_FILTER::OnFilterChanged`: "All items" sets every row; any other box sets its own.
fn toggle(s: &mut State, row: Option<Row>) {
    let view = s.ui.view;
    let rows: &[Row] = if view == View::Board { &BOARD_ROWS } else { &SHEET_ROWS };
    let off = s.tools.select.filter.off_mut(view);
    match row {
        None if off.is_empty() => off.extend(rows.iter().copied()),
        None => off.clear(),
        Some(row) if !off.remove(&row) => {
            off.insert(row);
        }
        Some(_) => {}
    }
}

fn check_row(s: &State, key: String, label: &str, on: bool, marked: bool, target: Option<Row>) -> El {
    let c = &s.theme.c;
    let mark = el().size(14.0, 14.0)
        .center()
        .radius(radius::TIP)
        .fill(if on { c.accent } else { Color::TRANSPARENT })
        .border(if on { 0.0 } else { 1.0 }, c.edge)
        .motion(motion::FAST)
        .child(icon(&glyphs::CHECK, 12.0).color(c.panel).opacity(if on { 1.0 } else { 0.0 }).opacity_motion(motion::FAST));
    row()
        .key(key)
        .h(space::ROW_H)
        .px(space::ROW_PAD)
        .gap(8.0)
        .items_center()
        .radius(radius::ROW)
        .fill(if marked { c.warning.alpha(0.16) } else { Color::TRANSPARENT })
        .hover(c.hover)
        .motion(motion::FAST)
        .cursor(Cursor::Pointer)
        .role("checkbox")
        .checked(on)
        .on_press(move |s: &mut State| toggle(s, target))
        .child(mark)
        .child(text(label.to_owned()).font(ty::LABEL).color(c.ink))
}

/// The selection filter of the shown view, as a floating card.
pub fn view(s: &State, now: f64) -> El {
    let c = &s.theme.c;
    let view = s.ui.view;
    let rows: &[Row] = if view == View::Board { &BOARD_ROWS } else { &SHEET_ROWS };
    let off = s.tools.select.filter.off(view);
    let marked: Vec<Row> = match &s.tools.select.filter.flashed {
        Some((v, rows, until)) if *v == view && now < *until => rows.clone(),
        _ => Vec::new(),
    };
    let all = rows.iter().all(|r| *r == Row::Locked || !off.contains(r));
    super::super::chrome::surface(c)
        .key("selection-filter")
        .pin(None, Some(space::EDGE + space::CONTROL + 8.0), Some(space::EDGE), None)
        .w(FILTER_W)
        .padding(4.0)
        .transition(motion::rise(motion::MODERATE, motion::FAST_EXIT, -4.0))
        .child(super::super::chrome::group_label(c, "Selection Filter"))
        .child(check_row(s, "filter-all".into(), "All items", all, false, None))
        .child(col().children(rows.iter().map(|&r| check_row(s, format!("filter-{r:?}"), r.label(), !off.contains(&r), marked.contains(&r), Some(r)))))
}

/// Whether a flash still shows at `now`.
pub fn flashing(s: &State, now: f64) -> Option<f64> {
    s.tools.select.filter.flashed.as_ref().map(|f| f.2).filter(|&until| now < until)
}
