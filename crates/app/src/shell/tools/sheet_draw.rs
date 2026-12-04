// Port of KiCad 10.0.8 eeschema/tools/sch_line_wire_bus_tool.cpp (doDrawSegments, startSegments and computeBreakPoint
// in the 90-degree line mode that KiCad starts in) and eeschema/tools/sch_drawing_tools.cpp (SingleClickPlace for
// junctions and no-connect flags; TwoClickPlace for labels, whose first click opens the label's form). A wire, a bus and
// a graphic line are two segments from the last click to the cursor; a click that lands on a terminal point ends the
// chain, as a double click, Enter and End do. The tool stays after each item; Escape drops the chain, a second Escape
// leaves the tool.

use std::collections::HashSet;

use kelvin_engine::core::Call;
use kelvin_engine::geom::V2;
use kelvin_engine::geom::point_types::PT_END;
use kelvin_engine::kiid::Kiid;
use kelvin_render::Emphasis;
use rune::{Drag, El, Key, LineCap, Mods, Phase, Shape, Tx, canvas, text};
use serde_json::json;

use super::super::keymap::Action;
use super::super::palette::form::sheet_of;
use super::super::{SHEET, State, View};
use crate::theme::schematic::sheet_colors;
use crate::theme::text as ty;
use super::grid::{self, Anchor};
use super::{Active, screen, world};

const WIRE_WIDTH: f64 = 1_524.0;
const BUS_WIDTH: f64 = 3_048.0;
const JUNCTION_DIAMETER: f64 = 9_144.0;
const NO_CONNECT_SIZE: f64 = 12_192.0;
const BUS_ENTRY: i32 = 25_400;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Wire,
    Bus,
    Line,
    Junction,
    NoConnect,
    Label,
    GlobalLabel,
    HierLabel,
    Symbol,
    Power,
    Text,
    Rectangle,
    Circle,
    Arc,
    Sheet,
    SheetPin,
    BusEntry,
    Bezier,
    TextBox,
    Table,
    RuleArea,
    Image,
    ClassLabel,
    Import,
}

pub struct Placing {
    pub lib_id: String,
    pub unit_of: Option<Kiid>,
    pub unit: Option<i32>,
    pub body_style: Option<i32>,
    pub block: bool,
    pub linked: bool,
    pub angle: i32,
    pub mirror: &'static str,
    pub keep: bool,
    pub chain: bool,
}

impl Placing {
    fn plain(lib_id: String) -> Placing {
        Placing { lib_id, unit_of: None, unit: None, body_style: None, block: false, linked: false, angle: 0, mirror: "none", keep: true, chain: false }
    }
}

impl Kind {
    pub fn action(self) -> Action {
        match self {
            Kind::Wire => Action::DrawWires,
            Kind::Bus => Action::DrawBuses,
            Kind::Line => Action::DrawGraphicLines,
            Kind::Junction => Action::PlaceJunction,
            Kind::NoConnect => Action::PlaceNoConnect,
            Kind::Label => Action::PlaceLabel,
            Kind::GlobalLabel => Action::PlaceGlobalLabel,
            Kind::HierLabel => Action::PlaceHierLabel,
            Kind::Symbol => Action::PlaceSymbol,
            Kind::Power => Action::PlacePower,
            Kind::Text => Action::PlaceSchText,
            Kind::Rectangle => Action::SymbolRectangle,
            Kind::Circle => Action::SymbolCircle,
            Kind::Arc => Action::SymbolArc,
            Kind::Sheet => Action::DrawSheet,
            Kind::SheetPin => Action::PlaceSheetPin,
            Kind::BusEntry => Action::PlaceBusEntry,
            Kind::Bezier => Action::DrawBezier,
            Kind::TextBox => Action::DrawTextBox,
            Kind::Table => Action::DrawTable,
            Kind::RuleArea => Action::DrawRuleArea,
            Kind::Image => Action::PlaceImage,
            Kind::ClassLabel => Action::PlaceClassLabel,
            Kind::Import => Action::ImportSheetGraphics,
        }
    }

    fn chain(self) -> Option<(&'static str, &'static str)> {
        match self {
            Kind::Wire => Some(("wire", "wire.add")),
            Kind::Bus => Some(("bus", "bus.add")),
            Kind::Line => Some(("notes", "line.add")),
            _ => None,
        }
    }

    fn grid(self) -> &'static str {
        match self {
            Kind::Wire | Kind::Bus | Kind::Junction => "wires",
            Kind::Line | Kind::Rectangle | Kind::Circle | Kind::Arc | Kind::Bezier | Kind::TextBox | Kind::Table | Kind::RuleArea | Kind::Image | Kind::Import => "graphics",
            Kind::Text => "text",
            Kind::BusEntry => "wires",
            _ => "connectable",
        }
    }

    fn corners(self) -> Option<usize> {
        match self {
            Kind::Rectangle | Kind::Circle | Kind::Sheet | Kind::TextBox | Kind::Table => Some(2),
            Kind::Arc => Some(3),
            Kind::Bezier => Some(4),
            _ => None,
        }
    }

    fn label(self) -> Option<&'static str> {
        match self {
            Kind::Label => Some("label"),
            Kind::GlobalLabel => Some("global_label"),
            Kind::HierLabel => Some("hierarchical_label"),
            Kind::ClassLabel => Some("netclass_flag"),
            _ => None,
        }
    }
}

struct Unfold {
    bus: Kiid,
    member: String,
    at: V2,
    origin: V2,
}

pub struct Draw {
    kind: Kind,
    segments: Vec<(V2, V2)>,
    cursor: Option<(V2, bool)>,
    pub placing: Option<Placing>,
    corners: Vec<V2>,
    entry: usize,
    unfold: Option<Unfold>,
    block: Option<String>,
    source: Option<std::path::PathBuf>,
    mode: i32,
    posture: bool,
    pins: Vec<(V2, bool)>,
    grid: i32,
    staged: Option<Call>,
    quit_on_draw: bool,
    source_segment: Option<Kiid>,
}

const LINE_MODE_FREE: i32 = 0;
const LINE_MODE_45: i32 = 2;

impl Draw {
    pub fn new(kind: Kind) -> Draw {
        Draw { kind, segments: Vec::new(), cursor: None, placing: None, corners: Vec::new(), entry: 0, unfold: None, block: None, source: None, mode: 1, posture: false, pins: Vec::new(), grid: 0, staged: None, quit_on_draw: false, source_segment: None }
    }

    pub fn rigged(kind: Kind, points: &[V2], cursor: V2, anchored: bool, mode: i32) -> Draw {
        let mut draw = Draw { kind, segments: Vec::new(), cursor: Some((cursor, anchored)), placing: None, corners: Vec::new(), entry: 0, unfold: None, block: None, source: None, mode, posture: false, pins: Vec::new(), grid: 0, staged: None, quit_on_draw: false, source_segment: None };
        if kind.corners().is_some() {
            draw.corners = points.to_vec();
        } else if let Some(&first) = points.first() {
            draw.click(first);
            for &point in &points[1..] {
                draw.follow(point);
                draw.click(point);
            }
            draw.follow(cursor);
        }
        draw
    }

    pub fn kind(&self) -> Kind {
        self.kind
    }

    pub fn has_ghost(&self) -> bool {
        self.placing.is_some() || self.staged.is_some() || self.unfold.is_some() || self.block.is_some()
    }

    pub fn first_point(&self) -> Option<V2> {
        self.segments.first().map(|segment| segment.0).or_else(|| self.corners.first().copied())
    }

    pub fn drawing(&self) -> bool {
        !self.segments.is_empty() || !self.corners.is_empty() || self.staged.is_some()
    }

    pub fn hint(&self) -> String {
        if self.placing.is_none() && matches!(self.kind, Kind::Symbol | Kind::Power) && self.staged.is_none() {
            return "click to choose the next symbol".to_owned();
        }
        if let Some(placing) = &self.placing {
            if placing.unit_of.is_some() {
                return format!("click to place the next unit of {}", placing.lib_id);
            }
            if placing.linked {
                return "click to place another copy of the design block that the group links to".to_owned();
            }
            if placing.block {
                return format!("click to place the design block {}", placing.lib_id);
            }
            return format!("click to place {}; R turns it, X and Y mirror it", placing.lib_id);
        }
        if self.staged.is_some() {
            return "click where it goes; Esc drops it".to_owned();
        }
        if self.unfold.is_some() {
            return "click where the label goes; more clicks bend the wire; a pin, double-click or Enter ends it".to_owned();
        }
        let hint = match (self.kind, self.drawing()) {
            (Kind::Wire | Kind::Bus | Kind::Line, false) => "click where it starts",
            (Kind::Wire | Kind::Bus | Kind::Line, true) => "click to bend; double-click, Enter or a pin ends it; / turns the corner; Shift+Space changes the line mode",
            (Kind::Junction, _) => "click to place a junction",
            (Kind::Text, _) => "click where the text goes",
            (Kind::SheetPin, _) => "click on the edge of a sheet",
            (Kind::BusEntry, _) => "click to place the entry; R turns it, X and Y mirror it",
            (Kind::Rectangle | Kind::Sheet, false) => "click the first corner",
            (Kind::Rectangle | Kind::Sheet, true) => "click the opposite corner",
            (Kind::Circle, false) => "click the center",
            (Kind::Circle, true) => "click a point on the circle",
            (Kind::Arc, false) => "click the start",
            (Kind::Arc, true) => "click the next point of the arc",
            (Kind::Bezier, false) => "click the start of the curve",
            (Kind::Bezier, true) => "click the two control points, then the end",
            (Kind::TextBox | Kind::Table, false) => "click the first corner",
            (Kind::TextBox | Kind::Table, true) => "click the opposite corner",
            (Kind::RuleArea, false) => "click the first corner",
            (Kind::RuleArea, true) => "click the next corner; double-click or Enter closes the area",
            (Kind::Image, _) => "click where the center of the image goes",
            (Kind::NoConnect, _) => "click a pin to place a no-connect flag",
            _ => "click where the label goes",
        };
        hint.to_owned()
    }

    fn follow(&mut self, at: V2) {
        let n = self.segments.len();
        if n < 2 {
            return;
        }
        let (start, end) = self.segments[n - 2];
        if self.mode == LINE_MODE_FREE {
            self.segments[n - 2].1 = at;
            self.segments[n - 1] = (at, at);
            return;
        }
        let forced_side = self.pins.iter().find(|(position, _)| *position == start).map(|&(_, left)| left);
        let mut at = at;
        let forty_five = self.mode == LINE_MODE_45;
        let posture = self.posture;
        let delta = at - start;
        let (x_dir, y_dir) = (if delta.x > 0 { 1 } else { -1 }, if delta.y > 0 { 1 } else { -1 });
        let (next_start, next_end) = self.segments[n - 1];
        let (mut prefer_horizontal, mut prefer_vertical) = if forty_five && posture {
            (next_end.x != next_start.x, next_end.y != next_start.y)
        } else {
            (end.x != start.x, end.y != start.y)
        };
        if let Some(left) = forced_side {
            if at.x == start.x {
                at.x += if left { -self.grid } else { self.grid };
            }
            (prefer_horizontal, prefer_vertical) = (true, false);
        }
        let break_vertical = || match (forty_five, posture) {
            (true, false) => V2::new(start.x, at.y - y_dir * delta.x.abs()),
            (true, true) => V2::new(at.x, start.y + y_dir * delta.x.abs()),
            _ => V2::new(start.x, at.y),
        };
        let break_horizontal = || match (forty_five, posture) {
            (true, false) => V2::new(at.x - x_dir * delta.y.abs(), start.y),
            (true, true) => V2::new(start.x + x_dir * delta.y.abs(), at.y),
            _ => V2::new(at.x, start.y),
        };
        let mut mid = V2::ZERO;
        if prefer_vertical {
            mid = break_vertical();
        } else if prefer_horizontal {
            mid = break_horizontal();
        }
        let from_mid = mid - start;
        if forty_five && !posture && ((from_mid.x < 0) != (delta.x < 0) || (from_mid.y < 0) != (delta.y < 0)) {
            (prefer_vertical, prefer_horizontal) = (false, false);
        } else if forty_five && posture && (from_mid.x.abs() > delta.x.abs() || from_mid.y.abs() > delta.y.abs()) {
            (prefer_vertical, prefer_horizontal) = (false, false);
        }
        if !prefer_horizontal && !prefer_vertical {
            mid = if delta.x.abs() < delta.y.abs() { break_vertical() } else { break_horizontal() };
        }
        self.segments[n - 2].1 = mid;
        self.segments[n - 1] = (mid, at);
    }

    fn track(&mut self, at: V2) {
        if self.segments.len() <= 2
            && let Some(unfold) = &self.unfold
        {
            let start = unfold_start(unfold.origin, at);
            self.segments = vec![(start, start), (start, start)];
        }
        self.follow(at);
    }

    fn click(&mut self, at: V2) {
        let n = self.segments.len();
        if n == 0 {
            self.segments = vec![(at, at), (at, at)];
            return;
        }
        let null = |segment: (V2, V2)| segment.0 == segment.1;
        if !null(self.segments[n - 1]) || !null(self.segments[n - 2]) {
            self.segments[n - 1].1 = at;
            self.segments.push((at, at));
            if self.mode == LINE_MODE_45 {
                self.segments.push((at, at));
            }
        }
    }

    fn points(&self) -> Vec<V2> {
        let mut points: Vec<V2> = Vec::new();
        for &(a, b) in self.segments.iter().filter(|(a, b)| a != b) {
            if points.last() != Some(&a) {
                points.push(a);
            }
            points.push(b);
        }
        points
    }

    fn undo_last_segment(&mut self) -> bool {
        if self.segments.len() <= 2 {
            return false;
        }
        self.segments.pop();
        if self.mode == LINE_MODE_FREE {
            self.segments.pop();
            let end = self.segments[self.segments.len() - 1].1;
            self.segments.push((end, end));
        }
        let at = self.segments[self.segments.len() - 1].1;
        self.follow(at);
        true
    }

    fn switch_posture(&mut self) {
        let n = self.segments.len();
        if n < 2 {
            return;
        }
        if self.mode == LINE_MODE_45 {
            self.posture = !self.posture;
            let at = self.segments[n - 1].1;
            self.follow(at);
            return;
        }
        let (second, first) = (self.segments[n - 1], self.segments[n - 2]);
        let (delta_first, delta_second) = (first.1 - first.0, second.1 - second.0);
        self.segments[n - 1].0 = second.1 - delta_first;
        self.segments[n - 2].1 = first.0 + delta_second;
    }
}

fn unfold_start(origin: V2, toward: V2) -> V2 {
    let delta = toward - origin;
    V2::new(origin.x + if delta.x < 0 { -BUS_ENTRY } else { BUS_ENTRY }, origin.y + if delta.y < 0 { -BUS_ENTRY } else { BUS_ENTRY })
}

fn nm(p: V2) -> [i64; 2] {
    [i64::from(p.x) * 100, i64::from(p.y) * 100]
}

fn draw(s: &mut State) -> Option<&mut Draw> {
    match s.tools.active.as_mut() {
        Some(Active::SheetDraw(d)) => Some(d),
        _ => None,
    }
}

pub fn start_at(s: &mut State, kind: Kind, at: V2, quit_on_draw: bool) {
    start(s, kind);
    if let Some(d) = draw(s) {
        d.quit_on_draw = quit_on_draw;
    }
    press(s, kind, at, &mut Tx::default());
}

pub fn start_at_line(s: &mut State, kind: Kind, at: V2, source: Kiid) {
    start_at(s, kind, at, true);
    if let Some(d) = draw(s) {
        d.source_segment = Some(source);
    }
}

pub fn start(s: &mut State, kind: Kind) {
    if s.ui.view != View::Schematic || s.sheets.is_none() || s.engine.is_none() {
        return;
    }
    s.tools.select.cancel();
    if let Some(dialog) = s.sheet_sync.as_mut() {
        dialog.placing = None;
    }
    s.tools.active = Some(Active::SheetDraw(Draw::new(kind)));
}

pub(super) fn snap(s: &State, kind: Kind, point: [f32; 2], mods: Mods) -> (V2, bool) {
    let at = world(s, point);
    let (Some(engine), (Some(document), _)) = (s.engine.as_ref(), sheet_of(s)) else { return (at, false) };
    let reply = engine.query("grid.snap", &grid::with_sheet_grids(s, json!({ "document": document, "at": nm(at), "grid": kind.grid(), "snap_to_grid": !mods.cmd && super::grid_snapping(s) })));
    let Ok(reply) = reply else { return (at, false) };
    let [x, y] = [0, 1].map(|k| reply["at"][k].as_i64().unwrap_or(0) as i32 / 100);
    let anchored = reply["snapped_to"] == "anchor";
    if mods.shift && anchored {
        let size = reply["grid"].as_f64().unwrap_or(0.0) / 100.0;
        return (grid::align(at, size, V2::ZERO), false);
    }
    (V2::new(x, y), anchored)
}

fn terminal(s: &State, layer: &str, at: V2) -> bool {
    let (Some(engine), (Some(document), _)) = (s.engine.as_ref(), sheet_of(s)) else { return false };
    engine.query("terminal.point", &json!({ "document": document, "at": nm(at), "layer": layer })).is_ok_and(|reply| reply["terminal"] == true)
}

pub fn refresh(s: &mut State) {
    sync_line_mode(s);
    if let Some(d) = draw(s)
        && let Some((at, _)) = d.cursor
    {
        d.track(at);
    }
}

fn sheet_pins(s: &State) -> Vec<(V2, bool)> {
    use kelvin_engine::sch::screen::SchItem;
    use kelvin_engine::sch::sheet::SheetSide;
    let Some(design) = s.engine.as_ref().map(|engine| engine.design()) else { return Vec::new() };
    let Some(doc) = sheet_of(s).0.and_then(|document| design.document(&document).ok()) else { return Vec::new() };
    design
        .screen(doc)
        .items
        .iter()
        .filter_map(|item| match item {
            SchItem::Sheet(sheet) => Some(sheet),
            _ => None,
        })
        .flat_map(|sheet| sheet.pins.iter())
        .filter(|pin| matches!(pin.side, SheetSide::Left | SheetSide::Right))
        .map(|pin| (pin.text.pos, pin.side == SheetSide::Left))
        .collect()
}

fn sync_line_mode(s: &mut State) {
    let mode = s.ui.eeschema.drawing_line_mode;
    let grid = (s.grid() / 100) as i32;
    let kind = draw(s).map(|d| d.kind);
    let pins = if kind.is_some_and(|kind| kind.chain().is_some()) && draw(s).is_some_and(|d| d.pins.is_empty() && d.segments.len() <= 2) { sheet_pins(s) } else { Vec::new() };
    if let Some(d) = draw(s) {
        d.mode = mode;
        d.grid = grid;
        if !pins.is_empty() {
            d.pins = pins;
        }
    }
}

pub fn moved(s: &mut State, point: [f32; 2], mods: Mods) -> bool {
    sync_line_mode(s);
    let Some(kind) = draw(s).map(|d| d.kind) else { return false };
    let (at, anchored) = snap(s, kind, point, mods);
    let mut moved_to = false;
    if let Some(d) = draw(s) {
        moved_to = d.cursor.map(|(p, _)| p) != Some(at);
        d.cursor = Some((at, anchored));
        d.track(at);
    }
    if moved_to {
        ghost(s);
    }
    true
}

pub fn prime(s: &mut State, point: [f32; 2], tx: &mut Tx) {
    moved(s, point, tx.mods());
    let Some((kind, Some((at, _)))) = draw(s).map(|d| (d.kind, d.cursor)) else { return };
    if !matches!(kind, Kind::SheetPin | Kind::Import) {
        press(s, kind, at, tx);
    }
}

pub fn primary(s: &mut State, d: &Drag, tx: &mut Tx) {
    sync_line_mode(s);
    let Some(kind) = draw(s).map(|d| d.kind) else { return };
    let (at, anchored) = snap(s, kind, [d.x, d.y], tx.mods());
    if let Some(draw) = draw(s) {
        draw.cursor = Some((at, anchored));
    }
    match d.phase {
        Phase::Down => press(s, kind, at, tx),
        Phase::Up if !d.cancelled() && kind.corners() == Some(2) && d.dx.hypot(d.dy) > 4.0 && draw(s).is_some_and(|t| t.corners.len() == 1) => press(s, kind, at, tx),
        Phase::Up if !d.cancelled() && d.clicks >= 2 && kind == Kind::RuleArea => finish_polygon(s),
        Phase::Up if !d.cancelled() && d.clicks >= 2 && kind.chain().is_some() => {
            if let Some(draw) = draw(s) {
                draw.follow(at);
            }
            finish(s);
        }
        _ => {}
    }
}

fn press(s: &mut State, kind: Kind, at: V2, tx: &mut Tx) {
    if kind == Kind::RuleArea {
        if let Some(d) = draw(s)
            && d.corners.last() != Some(&at)
        {
            d.corners.push(at);
        }
        return;
    }
    if let Some(count) = kind.corners() {
        let Some(d) = draw(s) else { return };
        if d.corners.last() != Some(&at) {
            d.corners.push(at);
        }
        if d.corners.len() == count {
            finish_corners(s, tx);
        }
        return;
    }
    let Some((layer, _)) = kind.chain() else { return place(s, kind, at, tx) };
    let ends_here = draw(s).is_some_and(|d| d.drawing()) && terminal(s, layer, at);
    let Some(d) = draw(s) else { return };
    if d.drawing() && ends_here {
        if let Some(last) = d.segments.last_mut() {
            last.1 = at;
        }
        finish(s);
        return;
    }
    d.click(at);
    d.follow(at);
}

impl Draw {
    pub fn action(&self) -> Action {
        match &self.staged {
            Some(call) if call.command == "sheet.import" => Action::ImportSheet,
            _ if self.source.is_some() => Action::DrawSheetFromFile,
            _ => self.kind.action(),
        }
    }

    pub fn stages(&self) -> bool {
        matches!(self.kind, Kind::Text | Kind::Label | Kind::GlobalLabel | Kind::HierLabel | Kind::ClassLabel | Kind::Import | Kind::Image)
    }
}

pub fn stage(s: &mut State, call: Call) {
    remember(s, &call);
    if let Some(d) = draw(s) {
        d.staged = Some(call);
    }
    ghost(s);
}

pub(super) fn ask_sheet_file(s: &mut State, as_sheet: bool, tx: &mut Tx) {
    let directory = s.engine.as_ref().map(|engine| engine.design().dir.clone());
    let title = if as_sheet { "Draw Sheet from File" } else { "Import Sheet" };
    let options = rune::FileDialogOptions { title: title.into(), directory, ..Default::default() }.filter("KiCad schematic files", &["kicad_sch"]);
    tx.open_file(options, move |s: &mut State, result, _| match result {
        Ok(Some(path)) if as_sheet => sheet_source_chosen(s, path),
        Ok(Some(path)) => sheet_file_chosen(s, &path),
        Ok(None) => {}
        Err(error) => s.toast("No file dialog", error.to_string(), false),
    });
}

pub(super) fn sheet_source_chosen(s: &mut State, source: std::path::PathBuf) {
    start(s, Kind::Sheet);
    if let Some(d) = draw(s) {
        d.source = Some(source);
    }
}

pub(super) fn sheet_file_chosen(s: &mut State, file: &std::path::Path) {
    let Some(document) = sheet_of(s).0 else { return };
    let at = super::pointer_snapped(s).unwrap_or(V2::ZERO);
    stage_import(s, Call { command: "sheet.import".into(), args: json!({ "document": document, "file": file.to_string_lossy(), "at": nm(at) }) }, at);
}

pub(super) fn image_chosen(s: &mut State, file: &std::path::Path, at: V2) {
    let Some(document) = sheet_of(s).0 else { return };
    if let Some(d) = draw(s) {
        d.cursor = Some((at, false));
    }
    stage(s, Call { command: "image.add".into(), args: json!({ "document": document, "file": file.to_string_lossy(), "at": nm(at) }) });
}

pub fn stage_import(s: &mut State, call: Call, at: V2) {
    start(s, Kind::Import);
    if let Some(d) = draw(s) {
        d.cursor = Some((at, false));
        d.staged = Some(call);
    }
    ghost(s);
}

pub fn remember(s: &mut State, call: &Call) {
    let names: &[&str] = match call.command.as_str() {
        "text.add" => &["bold", "italic", "h_justify", "v_justify", "vertical"],
        "text_box.add" => &["bold", "italic", "box_h_justify", "box_v_justify", "box_vertical", "box_border", "box_border_width", "box_line_style", "box_filled"],
        _ => &["bold", "italic", "orientation", "auto_rotate"],
    };
    let last = &mut s.tools.last_text;
    let directive = call.args["kind"] == "netclass_flag";
    for &name in names {
        let argument = name.strip_prefix("box_").unwrap_or(name);
        match call.args.get(argument) {
            Some(value) if !(directive && matches!(name, "bold" | "italic")) => last.insert(name.to_owned(), value.clone()),
            None if !directive || !matches!(name, "bold" | "italic") => last.remove(name),
            _ => None,
        };
    }
    if call.command == "label.add" {
        let key = if directive { "shape_class" } else { "shape_global" };
        if matches!(call.args["kind"].as_str(), Some("global_label" | "hierarchical_label" | "netclass_flag")) {
            match call.args.get("shape") {
                Some(value) => last.insert(key.to_owned(), value.clone()),
                None => last.remove(key),
            };
        }
    }
}

fn recalled(s: &State, kind: Kind) -> serde_json::Map<String, serde_json::Value> {
    let skip: &[&str] = if kind == Kind::ClassLabel { &["bold", "italic", "shape_global"] } else { &["shape_class"] };
    let mut values = s.tools.last_text.clone();
    values.retain(|name, _| !skip.contains(&name.as_str()));
    if let Some(shape) = values.remove(if kind == Kind::ClassLabel { "shape_class" } else { "shape_global" }) {
        if matches!(kind, Kind::GlobalLabel | Kind::HierLabel | Kind::ClassLabel) {
            values.insert("shape".to_owned(), shape);
        }
    }
    if !matches!(kind, Kind::GlobalLabel | Kind::HierLabel) {
        values.remove("auto_rotate");
    }
    values.retain(|name, _| matches!(name.as_str(), "bold" | "italic" | "auto_rotate") || name.starts_with("box_") == (kind == Kind::TextBox));
    if kind == Kind::Text {
        values.remove("orientation");
    } else if kind != Kind::TextBox {
        for name in ["h_justify", "v_justify", "vertical"] {
            values.remove(name);
        }
    }
    values.into_iter().map(|(name, value)| (name.strip_prefix("box_").map_or(name.clone(), str::to_owned), value)).collect()
}

fn preset_recalled(form: &mut crate::shell::palette::form::Form, values: &serde_json::Map<String, serde_json::Value>) {
    for (name, value) in values {
        match value {
            serde_json::Value::Bool(on) => form.toggle(name, *on),
            serde_json::Value::String(text) => form.preset_choice(name, text),
            _ => {}
        }
    }
}

fn wire_name(s: &State, document: &str, at: V2) -> Option<String> {
    let reply = s.engine.as_ref()?.query("schematic.wire_label_name", &json!({ "document": document, "at": nm(at) })).ok()?;
    reply["name"].as_str().filter(|name| !name.is_empty()).map(str::to_owned)
}

fn staged_at(call: &Call, at: V2) -> Call {
    let mut call = call.clone();
    call.args["at"] = json!(nm(at));
    call
}

fn place(s: &mut State, kind: Kind, at: V2, tx: &mut Tx) {
    let Some(document) = sheet_of(s).0 else { return };
    if let Some(call) = draw(s).and_then(|d| d.staged.take()) {
        if kind == Kind::Import {
            s.tools.active = None;
            s.finish_sheet_import(staged_at(&call, at));
            return;
        }
        s.engine_call(staged_at(&call, at));
        super::super::sheet_sync::placed(s);
        return;
    }
    if matches!(kind, Kind::Symbol | Kind::Power) && draw(s).is_some_and(|d| d.placing.is_none() && d.staged.is_none()) {
        super::super::chooser::open(s, kind == Kind::Power);
        return;
    }
    if let Some(mut call) = place_call(s, at) {
        let placed = matches!(call.command.as_str(), "symbol.place" | "symbol.place_unit").then(Kiid::random);
        if let Some(id) = placed {
            call.args[if call.command == "symbol.place" { "id" } else { "new_id" }] = json!(id.to_string());
        }
        s.engine_call(call);
        after_placement(s, placed);
        return;
    }
    if kind == Kind::Text {
        let last = recalled(s, kind);
        s.open_symbol_form("text.add", tx);
        if let Some(form) = s.palette.form.as_mut() {
            preset_recalled(form, &last);
            form.preset_point("at", nm(at));
        }
        return;
    }
    if kind == Kind::SheetPin {
        sheet_pin(s, at);
        return;
    }
    if kind == Kind::Image {
        let directory = s.engine.as_ref().map(|engine| engine.design().dir.clone());
        let options = rune::FileDialogOptions { title: "Choose Image".into(), directory, ..Default::default() }.filter("PNG files", &["png"]);
        tx.open_file(options, move |s: &mut State, result, _| match result {
            Ok(Some(path)) => image_chosen(s, &path, at),
            Ok(None) => {}
            Err(error) => s.toast("No file dialog", error.to_string(), false),
        });
        return;
    }
    if kind == Kind::BusEntry {
        let direction = draw(s).map_or(ENTRIES[0], |d| ENTRIES[d.entry]);
        s.engine_call(Call { command: "bus_entry.add".into(), args: json!({ "document": document, "at": nm(at), "direction": direction }) });
        return;
    }
    if let Some(label) = kind.label() {
        let mut last = recalled(s, kind);
        if kind == Kind::HierLabel
            && let Some((_, name, shape)) = super::super::sheet_sync::template(s, false)
        {
            last.extend([("document".to_owned(), json!(document)), ("kind".to_owned(), json!(label)), ("text".to_owned(), json!(name)), ("shape".to_owned(), json!(shape)), ("at".to_owned(), json!(nm(at)))]);
            stage(s, Call { command: "label.add".into(), args: serde_json::Value::Object(last) });
            return;
        }
        if matches!(kind, Kind::Label | Kind::GlobalLabel)
            && let Some(name) = wire_name(s, &document, at)
        {
            last.extend([("document".to_owned(), json!(document)), ("kind".to_owned(), json!(label)), ("text".to_owned(), json!(name)), ("at".to_owned(), json!(nm(at)))]);
            stage(s, Call { command: "label.add".into(), args: serde_json::Value::Object(last) });
            return;
        }
        s.open_symbol_form("label.add", tx);
        if let Some(form) = s.palette.form.as_mut() {
            preset_recalled(form, &last);
            form.preset_choice("kind", label);
            form.preset_point("at", nm(at));
        }
        return;
    }
    let command = if kind == Kind::Junction { "junction.add" } else { "no_connect.add" };
    s.engine_call(Call { command: command.into(), args: json!({ "document": document, "at": nm(at) }) });
}

fn finish_corners(s: &mut State, tx: &mut Tx) {
    let Some(d) = draw(s) else { return };
    let (kind, corners) = (d.kind, std::mem::take(&mut d.corners));
    let Some(document) = sheet_of(s).0 else { return };
    if kind == Kind::Sheet {
        let [a, b] = [corners[0], corners[1]];
        let (lo, size) = (V2::new(a.x.min(b.x), a.y.min(b.y)), V2::new((a.x - b.x).abs(), (a.y - b.y).abs()));
        if size.x == 0 || size.y == 0 {
            return;
        }
        let color_text = |color: &kelvin_engine::settings::color4d::Color4d| crate::dialogs::sch::field_properties::color_text(kelvin_engine::sch::common::Color { r: color.r, g: color.g, b: color.b, a: color.a });
        let (border, background) = (color_text(&s.ui.eeschema.drawing_default_sheet_border_color), color_text(&s.ui.eeschema.drawing_default_sheet_background_color));
        let source = draw(s).and_then(|d| d.source.take());
        if let Some(source) = source {
            s.tools.active = None;
            s.engine_call(Call {
                command: "sheet.add_from_file".into(),
                args: json!({ "document": document, "source": source.to_string_lossy(), "at": nm(lo), "size": nm(size), "border_color": border, "background_color": background }),
            });
            return;
        }
        let block = draw(s).and_then(|d| d.block.take());
        if let Some(block) = block {
            s.tools.active = None;
            s.engine_call(Call {
                command: "design_block.place_as_sheet".into(),
                args: json!({ "block": block, "document": document, "at": nm(lo), "size": nm(size), "border_color": border, "background_color": background }),
            });
            return;
        }
        s.open_symbol_form("sheet.add", tx);
        let colors = [("border_color", s.ui.eeschema.drawing_default_sheet_border_color.clone()), ("background_color", s.ui.eeschema.drawing_default_sheet_background_color.clone())];
        let dir = s.engine.as_ref().map(|engine| engine.design().dir.clone()).unwrap_or_default();
        if let Some(form) = s.palette.form.as_mut() {
            form.preset_point("at", nm(lo));
            form.preset_point("size", nm(size));
            for (name, color) in colors {
                form.fill(name, &crate::dialogs::sch::field_properties::color_text(kelvin_engine::sch::common::Color { r: color.r, g: color.g, b: color.b, a: color.a }));
            }
            form.import = Some(Box::new(crate::shell::palette::form_import::ImportDraft::for_sheet_files(dir)));
        }
        return;
    }
    if kind == Kind::TextBox {
        let last = recalled(s, kind);
        s.open_symbol_form("text_box.add", tx);
        if let Some(form) = s.palette.form.as_mut() {
            preset_recalled(form, &last);
            form.preset_point("start", nm(corners[0]));
            form.preset_point("end", nm(corners[1]));
        }
        return;
    }
    if kind == Kind::Table {
        s.engine_call(Call { command: "table.add".into(), args: json!({ "document": document, "start": nm(corners[0]), "end": nm(corners[1]) }) });
        return;
    }
    commit_shape(s, kind, corners, &document);
}

fn commit_shape(s: &mut State, kind: Kind, corners: Vec<V2>, document: &str) {
    let name = match kind {
        Kind::Rectangle => "rectangle",
        Kind::Circle => "circle",
        Kind::Bezier => "bezier",
        _ => "arc",
    };
    let points: Vec<[i64; 2]> = corners.into_iter().map(nm).collect();
    s.engine_call(Call { command: "shape.add".into(), args: json!({ "document": document, "kind": name, "points": points }) });
}

struct SheetHit {
    id: Kiid,
    name: String,
    side: &'static str,
    offset: i64,
    at: V2,
}

fn sheet_edge(s: &State, at: V2) -> Option<SheetHit> {
    use kelvin_engine::sch::screen::SchItem;
    let design = s.engine.as_ref()?.design();
    let doc = design.document(&sheet_of(s).0?).ok()?;
    let margin = (8.0 * super::per_point(s)).round() as i64;
    design.screen(doc).items.iter().find_map(|item| {
        let SchItem::Sheet(sheet) = item else { return None };
        let (x, y) = (i64::from(at.x - sheet.position.x), i64::from(at.y - sheet.position.y));
        let (w, h) = (i64::from(sheet.size.x), i64::from(sheet.size.y));
        if x < -margin || y < -margin || x > w + margin || y > h + margin {
            return None;
        }
        let (down, across) = (y.clamp(0, h), x.clamp(0, w));
        let sides = [("left", x.abs(), down), ("right", (x - w).abs(), down), ("top", y.abs(), across), ("bottom", (y - h).abs(), across)];
        let (side, _, along) = sides.into_iter().min_by_key(|(_, gap, _)| *gap)?;
        let edge = match side {
            "left" => V2::new(sheet.position.x, sheet.position.y + along as i32),
            "right" => V2::new(sheet.position.x + sheet.size.x, sheet.position.y + along as i32),
            "top" => V2::new(sheet.position.x + along as i32, sheet.position.y),
            _ => V2::new(sheet.position.x + along as i32, sheet.position.y + sheet.size.y),
        };
        Some(SheetHit { id: sheet.uuid, name: sheet.name().to_owned(), side, offset: along * 100, at: edge })
    })
}

fn sheet_pin(s: &mut State, at: V2) {
    if let Some((sheet, name, shape)) = super::super::sheet_sync::template(s, true) {
        let Some(hit) = sheet_edge(s, at).filter(|hit| hit.id == sheet) else {
            s.toast("No sheet here", "Click over the sheet.", false);
            return;
        };
        s.engine_call(Call { command: "sheet_pin.add".into(), args: json!({ "sheet": sheet.to_string(), "name": name, "side": hit.side, "shape": shape, "offset": hit.offset }) });
        super::super::sheet_sync::placed(s);
        return;
    }
    let Some(hit) = sheet_edge(s, at) else {
        s.toast("No sheet here", "Click over a sheet.", false);
        return;
    };
    super::super::sheet_pin::open(s, hit.id, hit.name, hit.side, hit.offset);
}

const ENTRIES: [&str; 4] = ["down_right", "up_right", "up_left", "down_left"];

fn place_call(s: &mut State, at: V2) -> Option<Call> {
    let document = sheet_of(s).0?;
    let annotate = s.ui.eeschema.annotation_automatic;
    let power_symbols = s.ui.eeschema.drawing_new_power_symbols;
    let autoplace = s.ui.eeschema.autoplace_fields_enable;
    let placing = draw(s)?.placing.as_ref()?;
    if placing.linked {
        return Some(Call { command: "design_block.place_linked".into(), args: json!({ "group": placing.lib_id, "at": nm(at) }) });
    }
    if placing.block {
        return Some(Call { command: "design_block.place".into(), args: json!({ "block": placing.lib_id, "document": document, "at": nm(at) }) });
    }
    if let Some(id) = placing.unit_of {
        return Some(Call { command: "symbol.place_unit".into(), args: json!({ "id": id.to_string(), "at": nm(at), "unit": placing.unit }) });
    }
    Some(Call {
        command: "symbol.place".into(),
        args: json!({ "document": document, "lib_id": placing.lib_id, "at": nm(at), "unit": placing.unit.unwrap_or(1), "body_style": placing.body_style.unwrap_or(1), "angle": placing.angle, "mirror": placing.mirror, "annotate": annotate, "autoplace": autoplace, "power_symbols": power_symbols }),
    })
}

pub fn selected_symbol(s: &State) -> Option<(Kiid, String)> {
    use kelvin_engine::sch::screen::SchItem;
    let design = s.engine.as_ref()?.design();
    let doc = design.document(&sheet_of(s).0?).ok()?;
    let selected = s.shown_selection();
    let mut symbols = design.screen(doc).items.iter().filter_map(|item| match item {
        SchItem::Symbol(symbol) if selected.contains(&symbol.uuid) => Some((symbol.uuid, symbol.lib_id.format())),
        _ => None,
    });
    let first = symbols.next()?;
    (selected.len() == 1).then_some(first)
}

pub fn find_bus(s: &State) -> Option<(Kiid, V2)> {
    use kelvin_engine::sch::items::{Line, LineLayer};
    use kelvin_engine::sch::screen::SchItem;
    let design = s.engine.as_ref()?.design();
    let doc = design.document(&sheet_of(s).0?).ok()?;
    let buses: Vec<&Line> = design.screen(doc).items.iter().filter_map(|item| match item {
        SchItem::Line(line) if line.layer == LineLayer::Bus => Some(line),
        _ => None,
    }).collect();
    let selected = s.shown_selection();
    let pointer = s.ui.pointer.map(|point| world(s, point));
    let margin = (8.0 * super::per_point(s)).round() as i32;
    let chosen = match (selected.as_slice(), pointer) {
        ([only], _) if buses.iter().any(|line| line.uuid == *only) => buses.iter().find(|line| line.uuid == *only),
        (_, Some(at)) => buses.iter().find(|line| kelvin_engine::sch::wires::line_hit_test(line, at, margin)),
        _ => None,
    }?;
    Some((chosen.uuid, pointer.unwrap_or(chosen.start)))
}

pub fn start_unfold(s: &mut State, bus: Kiid, member: String, at: V2) {
    use kelvin_engine::geom::seg::Seg;
    use kelvin_engine::sch::items::LineLayer;
    use kelvin_engine::sch::screen::SchItem;
    if s.ui.view != View::Schematic || s.sheets.is_none() {
        return;
    }
    let origin = {
        let Some(engine) = s.engine.as_ref() else { return };
        let design = engine.design();
        let Some(doc) = sheet_of(s).0.and_then(|name| design.document(&name).ok()) else { return };
        let line = design.screen(doc).items.iter().find_map(|item| match item {
            SchItem::Line(line) if line.uuid == bus && line.layer == LineLayer::Bus => Some((line.start, line.end)),
            _ => None,
        });
        let Some((start, end)) = line else { return };
        Seg::new(start, end).nearest_point(at)
    };
    s.tools.select.cancel();
    let mut tool = Draw::new(Kind::Wire);
    tool.unfold = Some(Unfold { bus, member, at, origin });
    tool.cursor = Some((at, false));
    tool.track(at);
    s.tools.active = Some(Active::SheetDraw(tool));
}

pub fn start_block(s: &mut State, block: String, sheet: bool) {
    if sheet {
        start(s, Kind::Sheet);
        if let Some(d) = draw(s) {
            d.block = Some(block);
        }
        return;
    }
    if s.ui.view != View::Schematic || s.sheets.is_none() || s.engine.is_none() {
        return;
    }
    start_with(s, Kind::Symbol, Placing { block: true, ..Placing::plain(block) });
}

pub fn start_linked_block(s: &mut State, group: String) {
    if s.ui.view != View::Schematic || s.sheets.is_none() || s.engine.is_none() {
        return;
    }
    start_with(s, Kind::Symbol, Placing { block: true, linked: true, ..Placing::plain(group) });
}

pub fn start_next_unit(s: &mut State) {
    let Some((id, lib_id)) = selected_symbol(s) else { return };
    start_with(s, Kind::Symbol, Placing { unit_of: Some(id), ..Placing::plain(lib_id) });
}

pub fn start_unit_of(s: &mut State, id: Kiid, unit: i32) {
    let Some((_, lib_id)) = selected_symbol(s).filter(|(selected, _)| *selected == id) else { return };
    start_with(s, Kind::Symbol, Placing { unit_of: Some(id), unit: Some(unit), ..Placing::plain(lib_id) });
}

pub fn start_placing(s: &mut State, lib_id: String, power: bool) {
    start_placing_shape(s, lib_id, power, None, None);
}

pub fn start_placing_shape(s: &mut State, lib_id: String, power: bool, unit: Option<i32>, body_style: Option<i32>) {
    if s.ui.view != View::Schematic || s.sheets.is_none() || s.engine.is_none() {
        return;
    }
    start_with(s, if power { Kind::Power } else { Kind::Symbol }, Placing { unit, body_style, ..Placing::plain(lib_id) });
}

pub fn start_placing_chosen(s: &mut State, lib_id: String, power: bool, keep: bool, all_units: bool, unit: Option<i32>) {
    if s.ui.view != View::Schematic || s.sheets.is_none() || s.engine.is_none() {
        return;
    }
    start_with(s, if power { Kind::Power } else { Kind::Symbol }, Placing { keep, chain: all_units, unit, ..Placing::plain(lib_id) });
}

fn units_remain(s: &State, id: Kiid) -> bool {
    s.engine.as_ref().and_then(|engine| kelvin_engine::core::sch_symbol::unplaced_units_of_symbol(engine.design(), id)).is_some_and(|missing| !missing.is_empty())
}

fn after_placement(s: &mut State, placed: Option<Kiid>) {
    let Some(p) = draw(s).and_then(|d| d.placing.as_ref()) else { return };
    if p.block || (p.unit_of.is_some() && !p.chain) {
        cancel(s);
        return;
    }
    let (keep, chain) = (p.keep, p.chain);
    let next_unit = placed.filter(|&id| chain && units_remain(s, id));
    let Some(p) = draw(s).and_then(|d| d.placing.as_mut()) else { return };
    if next_unit.is_some() || keep {
        p.unit_of = next_unit;
        if chain {
            p.unit = None;
        }
        ghost(s);
        return;
    }
    if let Some(d) = draw(s) {
        d.placing = None;
    }
    s.rebuild_sheet();
}

fn start_with(s: &mut State, kind: Kind, placing: Placing) {
    s.tools.select.cancel();
    let mut tool = Draw::new(kind);
    tool.placing = Some(placing);
    if let Some(point) = s.ui.pointer.or(s.ui.pointer_held) {
        let at = world(s, point);
        tool.cursor = Some((at, false));
    }
    s.tools.active = Some(Active::SheetDraw(tool));
    ghost(s);
}

fn staged(s: &mut State, command: &str, args: serde_json::Value) {
    s.engine_call(Call { command: command.into(), args });
}

pub fn scene_unfold(s: &mut State, chain: bool, label: &str) {
    use kelvin_engine::sch::items::LineLayer;
    use kelvin_engine::sch::screen::SchItem;
    s.set_view(View::Schematic);
    let Some(document) = sheet_of(s).0 else { return };
    let (start, end) = (V2::new(1_270_000, 1_016_000), V2::new(2_540_000, 1_016_000));
    staged(s, "bus.add", json!({ "document": document, "points": [nm(start), nm(end)] }));
    staged(s, "label.add", json!({ "document": document, "text": label, "at": nm(start) }));
    let bus = {
        let Some(engine) = s.engine.as_ref() else { return };
        let design = engine.design();
        let Ok(doc) = design.document(&document) else { return };
        design.screen(doc).items.iter().find_map(|item| match item {
            SchItem::Line(line) if line.layer == LineLayer::Bus && line.start == start => Some(line.uuid),
            _ => None,
        })
    };
    let Some(bus) = bus else { return };
    s.set_selection([bus].into_iter().collect());
    s.ui.pointer = None;
    super::super::chooser::open_unfold(s);
    if !chain {
        return;
    }
    if let Some(chooser) = s.chooser.as_mut() {
        chooser.filter = rune::TextEdit::new("d3");
    }
    super::super::chooser::search_again(s);
    super::super::chooser::pick(s, None);
    if let Some(d) = draw(s) {
        let (first, cursor) = (V2::new(1_778_000, 762_000), V2::new(2_032_000, 508_000));
        d.cursor = Some((first, false));
        d.track(first);
        d.click(first);
        d.cursor = Some((cursor, false));
        d.track(cursor);
    }
}

pub fn scene_next_unit(s: &mut State) {
    use kelvin_engine::sch::screen::SchItem;
    s.set_view(View::Schematic);
    let Some(document) = sheet_of(s).0 else { return };
    let at = V2::new(1_270_000, 1_016_000);
    staged(s, "symbol.place", json!({ "document": document, "lib_id": "Amplifier_Operational:LM358", "at": nm(at), "annotate": true }));
    let placed = {
        let Some(engine) = s.engine.as_ref() else { return };
        let design = engine.design();
        let Ok(doc) = design.document(&document) else { return };
        design.screen(doc).items.iter().find_map(|item| match item {
            SchItem::Symbol(symbol) if symbol.position == at => Some(symbol.uuid),
            _ => None,
        })
    };
    let Some(placed) = placed else { return };
    s.set_selection([placed].into_iter().collect());
    s.ui.pointer = None;
    start_next_unit(s);
    put_cursor(s, V2::new(2_032_000, 1_016_000));
}

pub fn scene_drag(s: &mut State) {
    use kelvin_engine::sch::screen::SchItem;
    s.set_view(View::Schematic);
    let Some(document) = sheet_of(s).0 else { return };
    let symbol = {
        let Some(engine) = s.engine.as_ref() else { return };
        let design = engine.design();
        let Ok(doc) = design.document(&document) else { return };
        design.screen(doc).items.iter().find_map(|item| match item {
            SchItem::Symbol(symbol) => Some(symbol.uuid),
            _ => None,
        })
    };
    let Some(symbol) = symbol else { return };
    s.set_selection([symbol].into_iter().collect());
    s.ui.pointer = Some([700.0, 450.0]);
    s.run(Action::DragKeep);
    super::edit::moved(s, [700.0, 450.0], rune::Mods::default());
    super::edit::moved(s, [780.0, 500.0], rune::Mods::default());
}

pub fn scene_drag_collision(s: &mut State) {
    s.set_view(View::Schematic);
    let Some(stub) = Kiid::parse("3b4eed65-c7c5-4efe-babc-151ad52f99ad") else { return };
    s.set_selection([stub].into_iter().collect());
    s.canvases[SHEET].set_viewport([1440.0, 900.0]);
    s.canvases[SHEET].fit(V2::new(1_400_000, 1_100_000), V2::new(1_900_000, 1_400_000), Default::default());
    let start = screen(s, V2::new(1_524_000, 1_244_600));
    let end = screen(s, V2::new(1_689_100, 1_244_600));
    s.ui.pointer = Some(start);
    s.run(Action::DragKeep);
    super::edit::moved(s, start, rune::Mods::default());
    super::edit::moved(s, end, rune::Mods::default());
}

pub fn scene_sheet_import_staged(s: &mut State) {
    s.set_view(View::Schematic);
    let Some(file) = s.engine.as_ref().and_then(|engine| std::fs::read_dir(&engine.design().dir).ok()?.flatten().map(|entry| entry.path()).find(|path| path.extension().is_some_and(|ext| ext == "kicad_sch"))) else { return };
    s.ui.pointer = Some([420.0, 300.0]);
    sheet_file_chosen(s, &file);
    put_cursor(s, V2::new(500_000, 500_000));
}

pub fn scene_image_staged(s: &mut State) {
    s.set_view(View::Schematic);
    let Some(dir) = s.engine.as_ref().map(|engine| engine.design().dir.clone()) else { return };
    let side = 96u32;
    let pixels: Vec<u8> = (0..side * side).flat_map(|i| {
        let (x, y) = (i % side, i / side);
        let ring = ((x as f32 - 48.0).hypot(y as f32 - 48.0) as u32 / 8) % 2 == 0;
        if ring { [30, 120, 200, 255] } else { [235, 235, 235, 255] }
    }).collect();
    let file = dir.join("scene-image.png");
    if image::save_buffer(&file, &pixels, side, side, image::ColorType::Rgba8).is_err() {
        return;
    }
    start(s, Kind::Image);
    image_chosen(s, &file, V2::new(1_270_000, 1_143_000));
}

pub fn scene_label_staged(s: &mut State) {
    s.set_view(View::Schematic);
    start(s, Kind::Label);
    place(s, Kind::Label, V2::new(1_016_000, 1_016_000), &mut Tx::default());
    if let Some(form) = s.palette.form.as_mut() {
        form.fill("text", "VREF");
    }
    crate::shell::palette::form::apply(s);
    put_cursor(s, V2::new(1_270_000, 1_143_000));
}

pub fn scene_class_label_form(s: &mut State) {
    s.set_view(View::Schematic);
    start(s, Kind::ClassLabel);
    place(s, Kind::ClassLabel, V2::new(1_016_000, 1_016_000), &mut Tx::default());
    if let Some(form) = s.palette.form.as_mut() {
        form.fill("text", "Power");
        form.fill("component_class", "Analog");
    }
}

pub fn scene_sheet_pin_template(s: &mut State) {
    crate::shell::sheet_sync::scene(s);
    crate::shell::sheet_sync::toggle_pin(s, 0);
    crate::shell::sheet_sync::toggle_label(s, 1);
    crate::shell::sheet_sync::apply(s, crate::shell::sheet_sync::Change::AddSheetPins);
    if let Some(d) = draw(s) {
        d.cursor = Some((V2::new(127_004, 200_000), false));
    }
}

pub fn scene_sheet_from_file(s: &mut State) {
    s.set_view(View::Schematic);
    sheet_source_chosen(s, std::path::PathBuf::from("amp.kicad_sch"));
    if let Some(d) = draw(s) {
        d.corners = vec![V2::new(1_270_000, 1_016_000)];
        d.cursor = Some((V2::new(3_810_000, 2_540_000), false));
    }
}

pub fn scene_sheet_form(s: &mut State, browse: bool) {
    s.set_view(View::Schematic);
    start(s, Kind::Sheet);
    if let Some(d) = draw(s) {
        d.corners = vec![V2::new(1_270_000, 1_016_000), V2::new(3_810_000, 2_540_000)];
    }
    finish_corners(s, &mut Tx::default());
    if let Some(form) = s.palette.form.as_mut() {
        form.fill("name", "Power");
        form.fill("file", "power.kicad_sch");
        if browse {
            crate::shell::palette::form_import::show_browse(form);
        }
    }
    crate::shell::palette::form::check(s);
}

pub fn scene_sheet_pin(s: &mut State, labelled: bool, typed: &str) {
    use kelvin_engine::sch::screen::SchItem;
    s.set_view(View::Schematic);
    let Some(document) = sheet_of(s).0 else { return };
    if !labelled {
        let at = V2::new(1_270_000, 1_016_000);
        staged(s, "sheet.add", json!({ "document": document, "name": "Power", "file": "power.kicad_sch", "at": nm(at), "size": nm(V2::new(1_016_000, 762_000)) }));
        let hit = sheet_edge(s, V2::new(at.x, at.y + 254_000));
        if let Some(hit) = hit {
            super::super::sheet_pin::open(s, hit.id, hit.name, hit.side, hit.offset);
        }
        if let Some(prompt) = s.sheet_pin.as_mut() {
            prompt.filter = rune::TextEdit::new(typed);
        }
        return;
    }
    let found = {
        let Some(engine) = s.engine.as_ref() else { return };
        let design = engine.design();
        let Ok(doc) = design.document(&document) else { return };
        design.screen(doc).items.iter().find_map(|item| match item {
            SchItem::Sheet(sheet) if !sheet.pins.is_empty() => Some((sheet.uuid, sheet.name().to_owned(), sheet.pins.iter().take(3).map(|pin| pin.uuid.to_string()).collect::<Vec<_>>())),
            _ => None,
        })
    };
    let Some((id, name, pins)) = found else { return };
    staged(s, "item.delete", json!({ "ids": pins }));
    super::super::sheet_pin::open(s, id, name, "left", 25_400_000);
    if let Some(prompt) = s.sheet_pin.as_mut() {
        prompt.filter = rune::TextEdit::new(typed);
    }
}

pub fn put_cursor(s: &mut State, at: V2) {
    if let Some(d) = draw(s) {
        d.cursor = Some((at, false));
    }
    ghost(s);
}

fn ghost(s: &mut State) {
    let Some(cursor) = draw(s).and_then(|d| d.cursor).map(|(at, _)| at) else { return };
    if let Some(call) = draw(s).and_then(|d| d.staged.as_ref()).map(|call| staged_at(call, cursor)) {
        show_preview(s, call);
        return;
    }
    let Some(call) = place_call(s, cursor) else { return };
    show_preview(s, call);
}

pub(super) fn show_preview(s: &mut State, call: Call) {
    let colors = sheet_colors(s.ui.layer_colors, &s.theme.c, s.ui.user_theme.as_deref());
    let (Some(engine), Some(sheets)) = (s.engine.as_mut(), s.sheets.as_ref()) else { return };
    let built = engine.preview_batch_with(&[call], |design, diff| {
        let changed: HashSet<Kiid> = diff.added.iter().chain(&diff.modified).filter_map(|c| Kiid::parse(&c.id)).collect();
        design.schematic.as_ref().map(|schematic| (sheets.scene_of(schematic, colors, &s.ui.eeschema), changed))
    });
    let Ok((_, Some((mut built, changed)))) = built else { return };
    let marked: Vec<_> = built.items.iter().filter(|item| changed.contains(&item.uuid)).flat_map(|item| item.handles.iter().copied()).collect();
    for &handle in marked.iter().filter(|h| !built.backgrounds.contains(h)) {
        built.scene.set_emphasis(handle, Emphasis::Highlight);
    }
    s.canvases[SHEET].scene = built.scene;
}

fn finish(s: &mut State) {
    let Some(d) = draw(s) else { return };
    let (kind, mut points, quit, source_segment) = (d.kind, d.points(), d.quit_on_draw, d.source_segment.take());
    let start = d.segments.first().map(|segment| segment.0);
    d.segments.clear();
    if let Some(unfold) = d.unfold.take() {
        if points.first() == start.as_ref() {
            points.remove(0);
        }
        s.tools.active = None;
        if !points.is_empty() {
            let points: Vec<[i64; 2]> = points.into_iter().map(nm).collect();
            s.engine_call(Call { command: "bus.unfold".into(), args: json!({ "bus": unfold.bus.to_string(), "member": unfold.member, "at": nm(unfold.at), "points": points }) });
        }
        return;
    }
    let (Some((_, command)), Some(document)) = (kind.chain(), sheet_of(s).0) else { return };
    if points.len() < 2 {
        return;
    }
    let points: Vec<[i64; 2]> = points.into_iter().map(nm).collect();
    let mut args = json!({ "document": document, "points": points });
    if let Some(source) = source_segment {
        args["source"] = json!(source.to_string());
    }
    s.engine_call(Call { command: command.into(), args });
    if quit {
        s.tools.active = None;
    }
}

fn finish_polygon(s: &mut State) {
    let Some(d) = draw(s) else { return };
    let corners = std::mem::take(&mut d.corners);
    let Some(document) = sheet_of(s).0 else { return };
    if corners.len() < 3 {
        return;
    }
    let points: Vec<[i64; 2]> = corners.into_iter().map(nm).collect();
    s.engine_call(Call { command: "rule_area.add".into(), args: json!({ "document": document, "points": points }) });
}

pub fn on_key(s: &mut State, key: &Key) -> bool {
    let Some(d) = draw(s) else { return false };
    if d.kind == Kind::RuleArea && matches!(key, Key::Enter | Key::End) && d.drawing() {
        finish_polygon(s);
        return true;
    }
    if !matches!(key, Key::Enter | Key::End) || !d.drawing() {
        return false;
    }
    finish(s);
    true
}

pub fn cancel(s: &mut State) {
    match draw(s) {
        Some(d) if d.drawing() => {
            let staged = d.staged.take().is_some();
            let import = d.kind == Kind::Import;
            d.segments.clear();
            d.corners.clear();
            if import {
                s.tools.active = None;
            }
            if staged {
                s.rebuild_sheet();
            }
        }
        _ => {
            let placing = draw(s).is_some_and(|d| d.placing.is_some());
            s.tools.active = None;
            super::super::sheet_sync::end_placement(s);
            if placing {
                s.rebuild_sheet();
            }
        }
    }
}

pub fn action(s: &mut State, a: Action) -> bool {
    sync_line_mode(s);
    let Some(d) = draw(s) else { return false };
    if d.kind == Kind::BusEntry {
        match a {
            Action::Rotate => d.entry = (d.entry + 1) % 4,
            Action::RotateCw => d.entry = (d.entry + 3) % 4,
            Action::MirrorH => d.entry = [3, 2, 1, 0][d.entry],
            Action::MirrorV => d.entry = [1, 0, 3, 2][d.entry],
            _ => return false,
        }
        return true;
    }
    if let Some(placing) = d.placing.as_mut() {
        match a {
            Action::Rotate => placing.angle = (placing.angle + 90) % 360,
            Action::RotateCw => placing.angle = (placing.angle + 270) % 360,
            Action::MirrorH => placing.mirror = if placing.mirror == "y" { "none" } else { "y" },
            Action::MirrorV => placing.mirror = if placing.mirror == "x" { "none" } else { "x" },
            _ => return false,
        }
        ghost(s);
        return true;
    }
    if d.kind == Kind::RuleArea && d.drawing() {
        match a {
            Action::SheetUndoSegment | Action::SheetDeleteLastPoint | Action::Delete | Action::Undo => {
                d.corners.pop();
                return true;
            }
            Action::SheetCloseOutline => {
                finish_polygon(s);
                return true;
            }
            _ => {}
        }
    }
    match a {
        Action::SheetUndoSegment | Action::Delete if d.drawing() => {
            if !d.undo_last_segment() {
                d.segments.clear();
            }
        }
        Action::Undo if d.segments.len() > 2 => {
            d.undo_last_segment();
        }
        Action::SheetPosture if d.drawing() => d.switch_posture(),
        _ => return false,
    }
    true
}

fn preview(s: &State, d: &Draw, cursor: V2) -> Shape {
    let per_unit = super::canvas(s).points_per_nm;
    let color = s.theme.c.accent.alpha(0.8);
    let width = if d.kind == Kind::Bus { BUS_WIDTH } else { WIRE_WIDTH };
    let width = (width * per_unit).max(2.0) as f32;
    let mut shape = Shape::new();
    for &(a, b) in d.segments.iter().filter(|(a, b)| a != b) {
        shape = shape.line(screen(s, a), screen(s, b), width, LineCap::Round, color);
    }
    if let (Some(unfold), Some(&(start, _))) = (&d.unfold, d.segments.first()) {
        shape = shape.line(screen(s, unfold.origin), screen(s, start), width, LineCap::Round, color);
    }
    let p = screen(s, cursor);
    match d.kind {
        Kind::Junction => {
            let radius = (JUNCTION_DIAMETER / 2.0 * per_unit).max(3.0) as f32;
            let ring: Vec<[f32; 2]> = (0..32)
                .map(|k| {
                    let t = std::f32::consts::TAU * k as f32 / 32.0;
                    [p[0] + radius * t.cos(), p[1] + radius * t.sin()]
                })
                .collect();
            shape = shape.fill(ring, color);
        }
        Kind::NoConnect => {
            let half = (NO_CONNECT_SIZE / 2.0 * per_unit).max(5.0) as f32;
            shape = shape.line([p[0] - half, p[1] - half], [p[0] + half, p[1] + half], width, LineCap::Round, color);
            shape = shape.line([p[0] - half, p[1] + half], [p[0] + half, p[1] - half], width, LineCap::Round, color);
        }
        Kind::SheetPin => {
            if let Some(hit) = sheet_edge(s, cursor) {
                let q = screen(s, hit.at);
                let arm = 6.0;
                shape = shape.fill(vec![[q[0] - arm, q[1]], [q[0], q[1] - arm], [q[0] + arm, q[1]], [q[0], q[1] + arm]], color);
            }
        }
        Kind::BusEntry => {
            let (dx, dy) = [(1, 1), (1, -1), (-1, -1), (-1, 1)][d.entry];
            let end = screen(s, V2::new(cursor.x + dx * BUS_ENTRY, cursor.y + dy * BUS_ENTRY));
            shape = shape.line(p, end, width, LineCap::Round, color);
        }
        Kind::Bezier => {
            let mut controls: Vec<V2> = d.corners.clone();
            controls.push(cursor);
            shape = shape.stroke_with(controls.iter().map(|&q| screen(s, q)).collect::<Vec<_>>(), false, 1.0, LineCap::Round, s.theme.c.ink_muted);
            if let [a, b, c, e] = controls.as_slice() {
                let at = |t: f64| {
                    let u = 1.0 - t;
                    let mix = |f: fn(&V2) -> i32| u.powi(3) * f64::from(f(a)) + 3.0 * u * u * t * f64::from(f(b)) + 3.0 * u * t * t * f64::from(f(c)) + t.powi(3) * f64::from(f(e));
                    screen(s, V2::new(mix(|q| q.x).round() as i32, mix(|q| q.y).round() as i32))
                };
                shape = shape.stroke_with((0..=48).map(|k| at(f64::from(k) / 48.0)).collect::<Vec<_>>(), false, width, LineCap::Round, color);
            }
        }
        Kind::RuleArea => {
            let mut outline: Vec<V2> = d.corners.clone();
            outline.push(cursor);
            shape = shape.stroke_with(outline.iter().map(|&q| screen(s, q)).collect::<Vec<_>>(), outline.len() > 2, width, LineCap::Round, color);
        }
        Kind::Rectangle | Kind::Sheet | Kind::TextBox | Kind::Table => {
            if let [first] = d.corners.as_slice() {
                let corners = [*first, V2::new(cursor.x, first.y), cursor, V2::new(first.x, cursor.y)];
                shape = shape.stroke_with(corners.iter().map(|&q| screen(s, q)).collect::<Vec<_>>(), true, width, LineCap::Round, color);
            }
        }
        Kind::Circle => {
            if let [centre] = d.corners.as_slice() {
                let radius = f64::from(centre.x - cursor.x).hypot(f64::from(centre.y - cursor.y));
                let ring: Vec<[f32; 2]> = (0..=48)
                    .map(|k| {
                        let t = std::f64::consts::TAU * f64::from(k) / 48.0;
                        screen(s, V2::new((f64::from(centre.x) + radius * t.cos()).round() as i32, (f64::from(centre.y) + radius * t.sin()).round() as i32))
                    })
                    .collect();
                shape = shape.stroke_with(ring, false, width, LineCap::Round, color);
            }
        }
        Kind::Arc => match d.corners.as_slice() {
            [start, mid] => {
                let points = super::symbol_draw::arc(*start, *mid, cursor).into_iter().map(|q| screen(s, V2::new(q[0].round() as i32, q[1].round() as i32)));
                shape = shape.stroke_with(points.collect::<Vec<_>>(), false, width, LineCap::Round, color);
            }
            [start] => shape = shape.line(screen(s, *start), p, width, LineCap::Round, color),
            _ => {}
        },
        _ => {}
    }
    shape
}

pub fn overlay(s: &State, draw: &Draw) -> Vec<El> {
    let Some((cursor, anchored)) = draw.cursor else { return Vec::new() };
    let c = &s.theme.c;
    let p = screen(s, cursor);
    let arm = 9.0;
    let cross = Shape::new().line([p[0] - arm, p[1]], [p[0] + arm, p[1]], 1.0, LineCap::Butt, c.accent).line([p[0], p[1] - arm], [p[0], p[1] + arm], 1.0, LineCap::Butt, c.accent);
    let mut out = vec![canvas(preview(s, draw, cursor)).key("draw-preview").pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)), canvas(cross).key("draw-cursor").pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))];
    if anchored {
        out.push(grid::marker(s, Anchor { pos: cursor, types: PT_END }));
    }
    if let Some(first) = draw.first_point() {
        out.push(super::draw_marks::start_mark(s, screen(s, first)));
    }
    if let Some(unfold) = &draw.unfold {
        let at = if draw.segments.len() > 2 { draw.segments[0].1 } else { cursor };
        let q = screen(s, at);
        out.push(text(unfold.member.clone()).key("unfold-label").font(ty::LABEL).color(c.accent).pin(Some(q[0] + 2.0), Some(q[1] - 18.0), None, None));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(x: i32, y: i32) -> V2 {
        V2::new(x, y)
    }

    const PIC: &str = "D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro";

    fn schematic() -> Option<State> {
        let path = std::path::Path::new(PIC);
        if !path.is_file() {
            return None;
        }
        let mut s = State::blank();
        s.install(crate::shell::open::open(path, s.look(), None).unwrap());
        s.set_view(View::Schematic);
        Some(s)
    }

    fn items(s: &State) -> Vec<kelvin_engine::sch::screen::SchItem> {
        let engine = s.engine.as_ref().unwrap();
        let design = engine.design();
        let (document, _) = sheet_of(s);
        let doc = design.document(&document.unwrap()).unwrap();
        design.screen(doc).items.clone()
    }

    #[test]
    fn the_hotkey_of_the_wire_tool_starts_the_wire_at_the_pointer_unless_the_first_hotkey_only_selects_the_tool() {
        let Some(mut s) = schematic() else { return crate::test_skip::skipped() };
        s.keymap = crate::shell::keymap::Keymap::new(crate::shell::keymap::Preset::KiCad);
        s.ui.pointer = Some([700.0, 400.0]);
        let key = rune::KeyEvent { key: rune::Key::Text("W".to_owned()), mods: rune::Mods::default() };
        assert!(crate::shell::on_key(&mut s, &key, &mut Tx::default()));
        assert!(matches!(&s.tools.active, Some(Active::SheetDraw(d)) if d.drawing()), "the hotkey with the pointer on the canvas starts the wire");
        s.tools.active = None;
        s.ui.common.input_immediate_actions = false;
        assert!(crate::shell::on_key(&mut s, &key, &mut Tx::default()));
        assert!(matches!(&s.tools.active, Some(Active::SheetDraw(d)) if !d.drawing()), "with the first hotkey selecting the tool, the wire waits for a click");
    }

    #[test]
    fn the_hotkey_of_a_tool_that_asks_first_clicks_at_the_pointer_unless_the_first_hotkey_only_selects_the_tool() {
        let Some(mut s) = schematic() else { return crate::test_skip::skipped() };
        s.ui.pointer = Some([700.0, 400.0]);
        for kind in [Kind::Text, Kind::Label, Kind::GlobalLabel, Kind::HierLabel, Kind::ClassLabel, Kind::Sheet, Kind::TextBox, Kind::Table, Kind::RuleArea] {
            let asks = |s: &State| s.chooser.is_some() || s.palette.form.is_some() || matches!(&s.tools.active, Some(Active::SheetDraw(d)) if d.staged.is_some() || !d.corners.is_empty());
            for (immediate, expected) in [(true, true), (false, false)] {
                s.chooser = None;
                s.palette.form = None;
                s.tools.active = None;
                s.ui.common.input_immediate_actions = immediate;
                s.run(kind.action());
                let mut tx = Tx::default();
                crate::shell::tools::prime(&mut s, &mut tx);
                assert_eq!(asks(&s), expected, "{kind:?} with immediate actions {immediate}");
            }
        }
    }

    #[test]
    fn the_symbol_and_power_tools_open_the_chooser_at_once_unless_the_first_hotkey_only_selects_the_tool() {
        let Some(mut s) = schematic() else { return crate::test_skip::skipped() };
        for (action, kind) in [(Action::PlaceSymbol, Kind::Symbol), (Action::PlacePower, Kind::Power)] {
            s.chooser = None;
            s.tools.active = None;
            s.ui.common.input_immediate_actions = true;
            s.run(action);
            assert!(s.chooser.is_some(), "{action:?} opens the chooser at once");
            s.chooser = None;
            s.ui.common.input_immediate_actions = false;
            s.run(action);
            assert!(s.chooser.is_none() && matches!(&s.tools.active, Some(Active::SheetDraw(d)) if d.kind() == kind), "{action:?} waits for a click");
            press(&mut s, kind, v(50_800, 50_800), &mut Tx::default());
            assert!(s.chooser.is_some(), "the click opens the chooser");
        }
    }

    #[test]
    fn a_chain_becomes_one_wire_command_and_one_undo_step_and_its_end_is_a_terminal_point() {
        let Some(mut s) = schematic() else { return crate::test_skip::skipped() };
        let before = items(&s).len();
        s.run(Action::DrawWires);
        let Some(Active::SheetDraw(d)) = s.tools.active.as_mut() else { panic!("the wire tool runs") };
        d.click(v(50_800, 50_800));
        d.follow(v(76_200, 76_200));
        d.click(v(76_200, 76_200));
        finish(&mut s);
        assert_eq!(items(&s).len(), before + 2);
        assert!(terminal(&s, "wire", v(76_200, 76_200)) && terminal(&s, "wire", v(76_200, 50_800)));
        assert!(!terminal(&s, "wire", v(90_000, 90_000)) && !terminal(&s, "bus", v(76_200, 76_200)));
        s.history_apply(false).unwrap();
        assert_eq!(items(&s).len(), before);
    }

    #[test]
    fn the_chooser_finds_a_symbol_and_the_placement_tool_places_it_turned() {
        use kelvin_engine::sch::screen::SchItem;
        let Some(mut s) = schematic() else { return crate::test_skip::skipped() };
        let symbols = |s: &State| items(s).into_iter().filter_map(|item| match item {
            SchItem::Symbol(symbol) => Some(symbol),
            _ => None,
        }).collect::<Vec<_>>();
        let before = symbols(&s).len();
        crate::shell::chooser::open(&mut s, false);
        s.chooser.as_mut().unwrap().filter = rune::TextEdit::new("lm358");
        crate::shell::chooser::search_again(&mut s);
        let hit = s.chooser.as_ref().unwrap().hit().cloned().expect("LM358 is in the stock libraries");
        assert!(hit.name.starts_with("LM358"), "{}", hit.lib_id);
        assert!(s.chooser.as_ref().unwrap().drawn, "the row under the selection has a preview");
        s.chooser.as_mut().unwrap().filter = rune::TextEdit::new("stm32f407vg");
        crate::shell::chooser::search_again(&mut s);
        let chooser = s.chooser.as_ref().unwrap();
        assert!(chooser.drawn && chooser.footprint.starts_with("Package_QFP"), "{}", chooser.footprint);
        s.chooser.as_mut().unwrap().filter = rune::TextEdit::new("lm358");
        crate::shell::chooser::search_again(&mut s);
        crate::shell::chooser::pick(&mut s, None);
        assert!(s.chooser.is_none());
        s.run(Action::Rotate);
        let call = place_call(&mut s, v(50_800, 50_800)).expect("the tool places the picked symbol");
        s.engine_call(call);
        let after = symbols(&s);
        assert_eq!(after.len(), before + 1);
        let placed = after.iter().find(|symbol| symbol.position == v(50_800, 50_800)).expect("the symbol is at the click");
        assert_eq!(placed.lib_id.format(), hit.lib_id);
        assert_ne!(placed.transform, kelvin_engine::sch::symbol::Transform::IDENTITY);
    }

    #[test]
    fn a_rectangle_and_a_bus_entry_are_one_command_each() {
        let Some(mut s) = schematic() else { return crate::test_skip::skipped() };
        let before = items(&s).len();
        s.run(Action::SymbolRectangle);
        assert_eq!(draw(&mut s).map(|d| d.kind), Some(Kind::Rectangle));
        let document = sheet_of(&s).0.unwrap();
        commit_shape(&mut s, Kind::Rectangle, vec![v(50_800, 50_800), v(101_600, 76_200)], &document);
        assert_eq!(items(&s).len(), before + 1);
        s.run(Action::PlaceBusEntry);
        s.run(Action::Rotate);
        assert_eq!(draw(&mut s).map(|d| d.entry), Some(1));
        s.engine_call(Call { command: "bus_entry.add".into(), args: json!({ "document": document, "at": nm(v(152_400, 152_400)), "direction": ENTRIES[1] }) });
        assert_eq!(items(&s).len(), before + 2);
    }

    #[test]
    fn place_next_unit_places_the_lowest_missing_unit_once_and_the_tool_ends() {
        use kelvin_engine::sch::screen::SchItem;
        let Some(mut s) = schematic() else { return crate::test_skip::skipped() };
        let document = sheet_of(&s).0.unwrap();
        let symbols = |s: &State| items(s).into_iter().filter_map(|item| match item {
            SchItem::Symbol(symbol) => Some(symbol),
            _ => None,
        }).collect::<Vec<_>>();
        let before = symbols(&s).len();
        s.engine_call(Call { command: "symbol.place".into(), args: json!({ "document": document, "lib_id": "Amplifier_Operational:LM358", "at": nm(v(50_800, 50_800)), "annotate": true }) });
        let placed = symbols(&s).into_iter().find(|symbol| symbol.position == v(50_800, 50_800)).expect("the LM358 is placed");
        s.set_selection([placed.uuid].into_iter().collect());
        s.ui.pointer = Some([100.0, 100.0]);
        s.run(Action::PlaceNextUnit);
        assert!(draw(&mut s).is_some_and(|d| d.placing.is_some()));
        let call = place_call(&mut s, v(127_000, 50_800)).expect("the tool places the next unit");
        assert_eq!(call.command, "symbol.place_unit");
        place(&mut s, Kind::Symbol, v(127_000, 50_800), &mut rune::Tx::default());
        assert!(s.tools.active.is_none());
        let after = symbols(&s);
        assert_eq!(after.len(), before + 2);
        let next = after.iter().find(|symbol| symbol.position == v(127_000, 50_800)).expect("the unit is at the click");
        assert_ne!(next.unit, placed.unit);
    }

    #[test]
    fn the_symbol_chooser_places_all_units_in_turn_repeats_copies_when_asked_and_asks_again_otherwise() {
        use crate::shell::chooser;
        use kelvin_engine::sch::screen::SchItem;
        let Some(mut s) = schematic() else { return crate::test_skip::skipped() };
        let lm358 = |s: &State| items(s).into_iter().filter_map(|item| match item {
            SchItem::Symbol(symbol) if symbol.lib_id.format() == "Amplifier_Operational:LM358" => Some(symbol),
            _ => None,
        }).collect::<Vec<_>>();
        let choose = |s: &mut State| {
            chooser::scene(s, "LM358", false);
            let at = s.chooser.as_ref().unwrap().hits.iter().position(|hit| hit.lib_id == "Amplifier_Operational:LM358").expect("the search finds the LM358");
            chooser::pick(s, Some(at));
        };
        chooser::scene(&mut s, "", false);
        let fresh = s.chooser.as_ref().unwrap();
        assert!(!fresh.keep, "Place repeated copies starts unchecked");
        assert!(fresh.all_units, "Place all units starts checked");
        assert!(fresh.hits.iter().any(|hit| hit.name == "Already Placed"), "the symbols of the schematic are listed under their group");
        assert!(fresh.hit().is_some_and(|hit| !hit.lib_id.is_empty()), "the cursor starts on a symbol, not on a group heading");
        let unit_count = s.engine.as_ref().unwrap().libraries().symbol("Amplifier_Operational:LM358").unwrap().unit_count;
        assert!(unit_count > 1);
        let before = lm358(&s).len();
        choose(&mut s);
        assert_eq!(s.tools.symbol_history, ["Amplifier_Operational:LM358"]);
        for turn in 0..unit_count {
            assert!(draw(&mut s).is_some_and(|d| d.placing.is_some()), "unit {turn} waits for a click");
            place(&mut s, Kind::Symbol, v(50_800 + 254_000 * turn, 50_800), &mut rune::Tx::default());
        }
        let placed = lm358(&s);
        assert_eq!(placed.len(), before + unit_count as usize, "one symbol per unit");
        let mut units: Vec<i32> = placed.iter().filter(|symbol| symbol.position.y == 50_800).map(|symbol| symbol.unit).collect();
        units.sort_unstable();
        assert_eq!(units, (1..=unit_count).collect::<Vec<_>>(), "every unit is placed once");
        assert!(draw(&mut s).is_some_and(|d| d.placing.is_none() && d.hint() == "click to choose the next symbol"), "without repeated copies the tool waits for the next choice");
        place(&mut s, Kind::Symbol, v(50_800, 254_000), &mut rune::Tx::default());
        assert!(s.chooser.is_some(), "a click opens the chooser again");
        assert_eq!(lm358(&s).len(), placed.len(), "the click placed nothing");
        chooser::scene(&mut s, "", false);
        let again = s.chooser.as_ref().unwrap();
        assert_eq!(again.hits.first().map(|hit| hit.name.as_str()), Some("Recently Used"));
        assert_eq!(again.hit().map(|hit| hit.lib_id.as_str()), Some("Amplifier_Operational:LM358"), "the last choice is preselected");
        chooser::scene(&mut s, "LM358", false);
        chooser::flip(&mut s, true);
        chooser::flip(&mut s, false);
        let chosen = s.chooser.as_ref().unwrap();
        assert!(chosen.keep && !chosen.all_units);
        let at = chosen.hits.iter().position(|hit| hit.lib_id == "Amplifier_Operational:LM358").unwrap();
        chooser::pick(&mut s, Some(at));
        let base = lm358(&s).len();
        for turn in 0..3 {
            place(&mut s, Kind::Symbol, v(50_800 + 254_000 * turn, 508_000), &mut rune::Tx::default());
        }
        let copies = lm358(&s);
        assert_eq!(copies.len(), base + 3, "repeated copies keep the symbol on the cursor");
        assert!(copies.iter().filter(|symbol| symbol.position.y == 508_000).all(|symbol| symbol.unit == 1), "without all units each copy is unit 1");
        assert!(draw(&mut s).is_some_and(|d| d.placing.is_some()));
        chooser::scene(&mut s, "LM358", false);
        chooser::toggle_units(&mut s, "Amplifier_Operational:LM358");
        let rows: Vec<(String, i32)> = s.chooser.as_ref().unwrap().hits.iter().filter(|hit| hit.lib_id == "Amplifier_Operational:LM358").map(|hit| (hit.name.clone(), hit.unit)).collect();
        assert_eq!(rows[0], ("LM358".to_owned(), 0));
        assert_eq!(rows[1..].iter().map(|(_, unit)| *unit).collect::<Vec<_>>(), (1..=unit_count).collect::<Vec<_>>(), "each unit has its row under the symbol");
        assert_eq!(rows[1].0, "Unit A");
        let second = s.chooser.as_ref().unwrap().hits.iter().position(|hit| hit.unit == 2).unwrap();
        chooser::pick(&mut s, Some(second));
        assert_eq!(draw(&mut s).and_then(|d| d.placing.as_ref().map(|p| p.unit)), Some(Some(2)), "a unit row starts the placement with that unit");
        let row = 5;
        for turn in 0..unit_count {
            place(&mut s, Kind::Symbol, v(50_800 + 254_000 * turn, 762_000 * row), &mut rune::Tx::default());
        }
        let mut units: Vec<i32> = lm358(&s).iter().filter(|symbol| symbol.position.y == 762_000 * row).map(|symbol| symbol.unit).collect();
        assert_eq!(units.first(), Some(&2), "the chosen unit is placed first");
        units.sort_unstable();
        assert_eq!(units, (2..=unit_count).collect::<Vec<_>>(), "the later units follow in turn and the chain ends where the count wraps to unit 1");
        chooser::scene(&mut s, "", false);
        let library = s.chooser.as_ref().unwrap().hits.iter().position(|hit| hit.lib_id.is_empty() && hit.library == "Device").expect("the library tree lists the Device library");
        chooser::pick(&mut s, Some(library));
        assert!(s.chooser.as_ref().unwrap().hits.iter().any(|hit| hit.lib_id == "Device:R"), "a pick on a library opens it");
        let library = s.chooser.as_ref().unwrap().hits.iter().position(|hit| hit.lib_id.is_empty() && hit.library == "Device").unwrap();
        chooser::pick(&mut s, Some(library));
        assert!(!s.chooser.as_ref().unwrap().hits.iter().any(|hit| hit.lib_id == "Device:R"), "a second pick closes it");
    }

    #[test]
    fn the_second_corner_of_a_sheet_opens_the_form_with_a_file_chooser_and_a_page_number() {
        use kelvin_engine::sch::screen::SchItem;
        let dir = std::env::temp_dir().join(format!("kelvin-sheet-form-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("p.kicad_pro"), "{}\n").unwrap();
        let file = |uuid: &str| {
            format!("(kicad_sch (version 20260306) (generator \"eeschema\") (generator_version \"10.0\") (uuid \"{uuid}\") (paper \"A4\") (lib_symbols) (sheet_instances (path \"/\" (page \"1\"))) (embedded_fonts no))\n")
        };
        std::fs::write(dir.join("p.kicad_sch"), file("eeeeeeee-0000-4000-8000-0000000000ff")).unwrap();
        std::fs::write(dir.join("power.kicad_sch"), file("eeeeeeee-0000-4000-8000-0000000000fe")).unwrap();
        let mut s = State::blank();
        s.install(crate::shell::open::open(&dir.join("p.kicad_pro"), s.look(), None).unwrap());
        s.set_view(View::Schematic);
        s.ui.eeschema.drawing_default_sheet_border_color = kelvin_engine::settings::color4d::Color4d { r: 0.0, g: 1.0, b: 0.0, a: 1.0, m_text: None };
        start(&mut s, Kind::Sheet);
        draw(&mut s).unwrap().corners = vec![v(25_400, 25_400), v(76_200, 50_800)];
        finish_corners(&mut s, &mut rune::Tx::default());
        let form = s.palette.form.as_ref().expect("the corners open the sheet form");
        assert_eq!(form.name, "sheet.add");
        assert!(form.fields.iter().any(|field| field.def.name == "page"), "the form asks for the page number");
        let draft = form.import.as_ref().expect("the file field has a chooser");
        assert!(draft.lists(&dir.join("power.kicad_sch")) && !draft.lists(&dir.join("power.svg")));
        let form = s.palette.form.as_mut().unwrap();
        assert!(form.fill("name", "Power") && form.fill("file", "power.kicad_sch") && form.fill("page", "7A"));
        crate::shell::palette::form::apply(&mut s);
        assert!(s.palette.form.is_none(), "the form applied");
        let sheet = items(&s).into_iter().find_map(|item| if let SchItem::Sheet(sheet) = item { Some(sheet) } else { None }).expect("the sheet is drawn");
        assert_eq!((sheet.name(), sheet.file_name(), sheet.instances[0].page_number.as_str()), ("Power", "power.kicad_sch", "7A"));
        assert_eq!((sheet.border_color.g, sheet.border_color.a), (1.0, 1.0), "the border takes the colour of the editing options");
        assert_eq!(sheet.background_color, kelvin_engine::sch::common::Color::UNSPECIFIED, "the background stays the default");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_sheet_from_a_file_takes_the_colours_of_the_editing_options() {
        use kelvin_engine::sch::screen::SchItem;
        let dir = std::env::temp_dir().join(format!("kelvin-sheet-file-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("source")).unwrap();
        std::fs::write(dir.join("p.kicad_pro"), "{}
").unwrap();
        let file = |uuid: &str| format!("(kicad_sch (version 20260306) (generator \"eeschema\") (generator_version \"10.0\") (uuid \"{uuid}\") (paper \"A4\") (lib_symbols) (sheet_instances (path \"/\" (page \"1\"))))
");
        std::fs::write(dir.join("p.kicad_sch"), file("eeeeeeee-0000-4000-8000-0000000000ff")).unwrap();
        std::fs::write(dir.join("source").join("other.kicad_sch"), file("eeeeeeee-0000-4000-8000-0000000000fe")).unwrap();
        let mut s = State::blank();
        s.install(crate::shell::open::open(&dir.join("p.kicad_pro"), s.look(), None).unwrap());
        s.set_view(View::Schematic);
        s.ui.eeschema.drawing_default_sheet_border_color = kelvin_engine::settings::color4d::Color4d { r: 0.0, g: 1.0, b: 0.0, a: 1.0, m_text: None };
        s.ui.eeschema.drawing_default_sheet_background_color = kelvin_engine::settings::color4d::Color4d { r: 1.0, g: 0.0, b: 0.0, a: 0.5, m_text: None };
        start(&mut s, Kind::Sheet);
        draw(&mut s).unwrap().source = Some(dir.join("source").join("other.kicad_sch"));
        draw(&mut s).unwrap().corners = vec![v(25_400, 25_400), v(76_200, 50_800)];
        finish_corners(&mut s, &mut rune::Tx::default());
        let sheet = items(&s).into_iter().find_map(|item| if let SchItem::Sheet(sheet) = item { Some(sheet) } else { None }).expect("the sheet from the file is drawn");
        assert_eq!(sheet.file_name(), "other.kicad_sch");
        assert_eq!((sheet.border_color.g, sheet.border_color.a), (1.0, 1.0));
        assert_eq!((sheet.background_color.r, (sheet.background_color.a * 255.0).round()), (1.0, 128.0));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_click_on_a_sheet_finds_its_edge_and_the_prompt_adds_a_pin_there() {
        use kelvin_engine::sch::screen::SchItem;
        let Some(mut s) = schematic() else { return crate::test_skip::skipped() };
        let document = sheet_of(&s).0.unwrap();
        s.canvases[SHEET].points_per_nm = 0.01;
        s.engine_call(Call {
            command: "sheet.add".into(),
            args: json!({ "document": document, "name": "Power", "file": "power.kicad_sch", "at": nm(v(127_000, 127_000)), "size": nm(v(254_000, 254_000)) }),
        });
        let hit = sheet_edge(&s, v(127_004, 190_000)).expect("the click is on the left edge");
        assert_eq!((hit.side, hit.offset, hit.name.as_str()), ("left", 6_300_000, "Power"));
        assert_eq!(sheet_edge(&s, v(381_000, 200_000)).map(|hit| hit.side), Some("right"));
        assert_eq!(sheet_edge(&s, v(200_000, 127_000)).map(|hit| (hit.side, hit.offset)), Some(("top", 7_300_000)));
        let inside = sheet_edge(&s, v(150_000, 250_000)).expect("a click inside the sheet finds the nearest edge");
        assert_eq!((inside.side, inside.at), ("left", v(127_000, 250_000)));
        assert!(sheet_edge(&s, v(500_000, 500_000)).is_none());
        place(&mut s, Kind::SheetPin, v(127_004, 190_000), &mut rune::Tx::default());
        let prompt = s.sheet_pin.as_ref().expect("the click opens the pin prompt");
        assert!(prompt.labels.is_empty());
        s.sheet_pin.as_mut().unwrap().filter = rune::TextEdit::new("CLK");
        crate::shell::sheet_pin::pick(&mut s, None);
        assert!(s.sheet_pin.is_none());
        let pin = items(&s).into_iter().find_map(|item| match item {
            SchItem::Sheet(sheet) if sheet.name() == "Power" => sheet.pins.first().map(|pin| (pin.text.text.clone(), pin.text.pos)),
            _ => None,
        });
        assert_eq!(pin, Some(("CLK".to_owned(), v(127_000, 190_000))));
    }

    #[test]
    fn add_sheet_pins_of_the_sync_dialog_hides_it_and_places_one_pin_for_each_chosen_label_by_click() {
        use crate::shell::sheet_sync;
        use kelvin_engine::sch::screen::SchItem;
        let Some(mut s) = schematic() else { return crate::test_skip::skipped() };
        let document = sheet_of(&s).0.unwrap();
        s.canvases[SHEET].points_per_nm = 0.01;
        s.engine_call(Call {
            command: "sheet.add".into(),
            args: json!({ "document": document, "name": "Power", "file": "power.kicad_sch", "at": nm(v(127_000, 127_000)), "size": nm(v(254_000, 254_000)) }),
        });
        for (text, shape, y) in [("CLK", "input", 2_540_000), ("DATA", "output", 5_080_000)] {
            s.engine_call(Call { command: "label.add".into(), args: json!({ "document": "power.kicad_sch", "kind": "hierarchical_label", "text": text, "at": [2_540_000, y], "shape": shape }) });
        }
        let sheet = items(&s).into_iter().find_map(|item| if let SchItem::Sheet(sheet) = item { (sheet.name() == "Power").then_some(sheet.uuid) } else { None }).unwrap();
        let pins = |s: &State| -> Vec<(String, V2)> {
            items(s).into_iter().find_map(|item| if let SchItem::Sheet(sheet) = item { (sheet.name() == "Power").then(|| sheet.pins.iter().map(|pin| (pin.text.text.clone(), pin.text.pos)).collect()) } else { None }).unwrap()
        };
        sheet_sync::open(&mut s, &[sheet]);
        sheet_sync::toggle_label(&mut s, 0);
        sheet_sync::toggle_label(&mut s, 1);
        sheet_sync::apply(&mut s, sheet_sync::Change::AddSheetPins);
        assert!(pins(&s).is_empty(), "the pins wait for the clicks");
        assert!(sheet_sync::view(&s, 800.0).is_none(), "the dialog is hidden while the pins are placed");
        assert_eq!(sheet_sync::template(&s, true), Some((sheet, "CLK".to_owned(), "input".to_owned())));
        place(&mut s, Kind::SheetPin, v(500_000, 500_000), &mut rune::Tx::default());
        assert!(pins(&s).is_empty() && sheet_sync::template(&s, true).is_some(), "a click off the sheet places nothing");
        place(&mut s, Kind::SheetPin, v(127_004, 190_000), &mut rune::Tx::default());
        assert_eq!(pins(&s), vec![("CLK".to_owned(), v(127_000, 190_000))]);
        assert_eq!(sheet_sync::template(&s, true), Some((sheet, "DATA".to_owned(), "output".to_owned())));
        place(&mut s, Kind::SheetPin, v(381_000, 200_000), &mut rune::Tx::default());
        assert_eq!(pins(&s), vec![("CLK".to_owned(), v(127_000, 190_000)), ("DATA".to_owned(), v(381_000, 200_000))], "the side comes from the click");
        assert!(s.tools.active.is_none() && sheet_sync::view(&s, 800.0).is_some(), "the last pin ends the tool and shows the dialog again");
        let page = &s.sheet_sync.as_ref().unwrap().pages[0];
        assert_eq!((page.labels.len(), page.matched.len()), (0, 2));

        let placed: Vec<String> = items(&s).into_iter().find_map(|item| if let SchItem::Sheet(sheet) = item { (sheet.name() == "Power").then(|| sheet.pins.iter().map(|pin| pin.uuid.to_string()).collect()) } else { None }).unwrap();
        s.engine_call(Call { command: "item.delete".into(), args: json!({ "ids": placed }) });
        sheet_sync::open(&mut s, &[sheet]);
        sheet_sync::toggle_label(&mut s, 0);
        sheet_sync::apply(&mut s, sheet_sync::Change::AddSheetPins);
        assert!(sheet_sync::view(&s, 800.0).is_none());
        cancel(&mut s);
        assert!(pins(&s).is_empty() && s.tools.active.is_none() && sheet_sync::view(&s, 800.0).is_some(), "Esc ends the placement and shows the dialog with the label still unplaced");
    }

    #[test]
    fn add_hierarchical_labels_of_the_sync_dialog_enters_the_sheet_and_places_one_label_for_each_chosen_pin_by_two_clicks() {
        use crate::shell::sheet_sync;
        use kelvin_engine::sch::screen::SchItem;
        let Some(mut s) = schematic() else { return crate::test_skip::skipped() };
        let document = sheet_of(&s).0.unwrap();
        s.canvases[SHEET].points_per_nm = 0.01;
        s.engine_call(Call {
            command: "sheet.add".into(),
            args: json!({ "document": document, "name": "Power", "file": "power.kicad_sch", "at": nm(v(127_000, 127_000)), "size": nm(v(254_000, 254_000)) }),
        });
        let sheet = items(&s).into_iter().find_map(|item| if let SchItem::Sheet(sheet) = item { (sheet.name() == "Power").then_some(sheet.uuid) } else { None }).unwrap();
        for (name, shape, side) in [("IN", "input", "left"), ("OUT", "output", "right")] {
            s.engine_call(Call { command: "sheet_pin.add".into(), args: json!({ "sheet": sheet.to_string(), "name": name, "side": side, "shape": shape }) });
        }
        let labels = |s: &State| -> Vec<(String, V2)> {
            let design = s.engine.as_ref().unwrap().design();
            let doc = design.document("power.kicad_sch").unwrap();
            design.screen(doc).items.iter().filter_map(|item| if let SchItem::Label(label) = item { Some((label.text.text.clone(), label.text.pos)) } else { None }).collect()
        };
        sheet_sync::open(&mut s, &[sheet]);
        sheet_sync::toggle_pin(&mut s, 0);
        sheet_sync::toggle_pin(&mut s, 1);
        sheet_sync::apply(&mut s, sheet_sync::Change::AddLabels);
        assert!(labels(&s).is_empty(), "the labels wait for the clicks");
        assert!(sheet_sync::view(&s, 800.0).is_none(), "the dialog is hidden while the labels are placed");
        assert!(s.sheets.as_ref().is_some_and(|sheets| sheets.entries[sheets.current].path.ends_with(&format!("/{sheet}"))), "the sheet of the pins is open");
        assert_eq!(sheet_sync::template(&s, false), Some((sheet, "IN".to_owned(), "input".to_owned())));
        assert!(sheet_sync::template(&s, true).is_none());
        place(&mut s, Kind::HierLabel, v(100_000, 100_000), &mut rune::Tx::default());
        assert!(labels(&s).is_empty() && draw(&mut s).is_some_and(|d| d.staged.is_some()), "the first click makes the label follow the cursor");
        place(&mut s, Kind::HierLabel, v(120_000, 100_000), &mut rune::Tx::default());
        assert_eq!(labels(&s), vec![("IN".to_owned(), v(120_000, 100_000))]);
        assert_eq!(sheet_sync::template(&s, false), Some((sheet, "OUT".to_owned(), "output".to_owned())));
        place(&mut s, Kind::HierLabel, v(100_000, 200_000), &mut rune::Tx::default());
        place(&mut s, Kind::HierLabel, v(140_000, 200_000), &mut rune::Tx::default());
        assert_eq!(labels(&s).len(), 2);
        assert!(s.tools.active.is_none() && sheet_sync::view(&s, 800.0).is_some(), "the last label ends the tool and shows the dialog again");
        let page = &s.sheet_sync.as_ref().unwrap().pages[0];
        assert_eq!((page.pins.len(), page.matched.len()), (0, 2));
    }

    #[test]
    fn unfold_lists_the_bus_members_and_the_chain_becomes_one_bus_unfold_command() {
        use kelvin_engine::sch::screen::SchItem;
        let Some(mut s) = schematic() else { return crate::test_skip::skipped() };
        let document = sheet_of(&s).0.unwrap();
        s.canvases[SHEET].points_per_nm = 0.01;
        s.engine_call(Call { command: "bus.add".into(), args: json!({ "document": document, "points": [nm(v(600_000, 600_000)), nm(v(900_000, 600_000))] }) });
        s.engine_call(Call { command: "label.add".into(), args: json!({ "document": document, "text": "D[0..3]", "at": nm(v(600_000, 600_000)) }) });
        let bus = items(&s).into_iter().find_map(|item| match item {
            SchItem::Line(line) if line.layer == kelvin_engine::sch::items::LineLayer::Bus && line.start == v(600_000, 600_000) => Some(line.uuid),
            _ => None,
        }).expect("the bus is placed");
        s.set_selection([bus].into_iter().collect());
        s.run(Action::UnfoldBus);
        let names: Vec<String> = s.chooser.as_ref().expect("the member menu opens").hits.iter().map(|hit| hit.name.clone()).collect();
        assert_eq!(names, ["D0", "D1", "D2", "D3"]);
        s.chooser.as_mut().unwrap().filter = rune::TextEdit::new("d2");
        crate::shell::chooser::search_again(&mut s);
        crate::shell::chooser::pick(&mut s, None);
        assert!(s.chooser.is_none() && draw(&mut s).is_some_and(|d| d.unfold.is_some()));
        let d = draw(&mut s).unwrap();
        d.track(v(700_000, 500_000));
        d.click(v(700_000, 500_000));
        d.track(v(700_000, 450_000));
        let Some(Active::SheetDraw(d)) = &s.tools.active else { panic!("the wire tool runs") };
        assert_eq!(overlay(&s, d).len(), 4, "the start mark and the ghost label of the member follow the wire");
        let before = items(&s).len();
        finish(&mut s);
        assert!(s.tools.active.is_none());
        let after = items(&s);
        assert!(after.len() >= before + 3);
        assert!(after.iter().any(|item| matches!(item, SchItem::Label(label) if label.text.text == "D2")));
        assert!(after.iter().any(|item| matches!(item, SchItem::BusEntry(_))));
        s.history_apply(false).unwrap();
        assert_eq!(items(&s).len(), before);
    }

    #[test]
    fn a_rule_area_a_bezier_and_a_table_are_one_item_each_and_the_text_box_and_flag_tools_open_their_forms() {
        use kelvin_engine::sch::screen::SchItem;
        let Some(mut s) = schematic() else { return crate::test_skip::skipped() };
        let document = sheet_of(&s).0.unwrap();
        let kinds = |s: &State| {
            let mut found = (0, 0, 0);
            for item in items(s) {
                match item {
                    SchItem::RuleArea(_) => found.0 += 1,
                    SchItem::Table(_) => found.1 += 1,
                    SchItem::Shape(shape) if shape.kind == kelvin_engine::sch::shape::ShapeKind::Bezier => found.2 += 1,
                    _ => {}
                }
            }
            found
        };
        let before = kinds(&s);
        s.run(Action::DrawRuleArea);
        assert_eq!(draw(&mut s).map(|d| d.kind), Some(Kind::RuleArea));
        draw(&mut s).unwrap().corners = vec![v(600_000, 600_000), v(800_000, 600_000), v(800_000, 800_000)];
        finish_polygon(&mut s);
        s.run(Action::DrawBezier);
        commit_shape(&mut s, Kind::Bezier, vec![v(100_000, 900_000), v(150_000, 800_000), v(200_000, 1_000_000), v(250_000, 900_000)], &document);
        s.run(Action::DrawTable);
        draw(&mut s).unwrap().corners = vec![v(1_000_000, 100_000), v(1_300_000, 160_000)];
        finish_corners(&mut s, &mut rune::Tx::default());
        let after = kinds(&s);
        assert_eq!((after.0 - before.0, after.1 - before.1, after.2 - before.2), (1, 1, 1));
        for kind in [Kind::TextBox, Kind::ClassLabel] {
            s.palette.form = None;
            s.run(kind.action());
            if kind == Kind::TextBox {
                draw(&mut s).unwrap().corners = vec![v(100_000, 100_000), v(200_000, 150_000)];
                finish_corners(&mut s, &mut rune::Tx::default());
            } else {
                place(&mut s, kind, v(300_000, 300_000), &mut rune::Tx::default());
            }
            assert!(s.palette.form.is_some(), "{kind:?} opens its form");
        }
    }

    #[test]
    fn a_chosen_schematic_file_follows_the_pointer_and_one_click_imports_its_items() {
        let Some(mut s) = schematic() else { return crate::test_skip::skipped() };
        let dir = std::env::temp_dir().join(format!("kelvin-sheet-import-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("part.kicad_sch");
        std::fs::write(&file, "(kicad_sch (version 20260306) (generator \"eeschema\") (generator_version \"10.0\") (uuid \"dddddddd-0000-4000-8000-0000000000aa\") (paper \"A4\") (lib_symbols) (wire (pts (xy 20 20) (xy 40 20)) (stroke (width 0) (type default)) (uuid \"dddddddd-0000-4000-8000-0000000000ab\")) (sheet_instances (path \"/\" (page \"1\"))) (embedded_fonts no))
").unwrap();
        let lines = |s: &State| items(s).iter().filter(|item| matches!(item, kelvin_engine::sch::screen::SchItem::Line(_))).count();
        let before = lines(&s);
        s.run(Action::ImportSheet);
        assert!(take_sheet_file_requested(&mut s), "the action asks for a file");
        s.run(Action::DrawSheetFromFile);
        assert_eq!(s.tools.sheet_file_requested, Some(true), "Draw Sheet from File asks for a file too");
        s.tools.sheet_file_requested = None;
        sheet_file_chosen(&mut s, &file);
        assert_eq!(lines(&s), before, "the items are a preview until the click");
        assert!(draw(&mut s).is_some_and(|d| d.staged.is_some()), "the chosen file follows the pointer");
        place(&mut s, Kind::Import, V2::new(500_000, 400_000), &mut rune::Tx::default());
        assert_eq!(lines(&s), before + 1, "the click imports the wire once");
        s.engine.as_mut().unwrap().undo().unwrap();
        assert_eq!(lines(&s), before, "one undo takes the import back");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_sheet_drawn_from_a_chosen_file_takes_its_two_corners_and_copies_the_file_next_to_the_schematic() {
        use kelvin_engine::sch::screen::SchItem;
        let dir = std::env::temp_dir().join(format!("kelvin-sheet-from-file-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let project = dir.join("project");
        std::fs::create_dir_all(&project).unwrap();
        let sch = "(kicad_sch (version 20260306) (generator \"eeschema\") (generator_version \"10.0\") (uuid \"dddddddd-0000-4000-8000-0000000000ff\") (paper \"A4\") (lib_symbols) (sheet_instances (path \"/\" (page \"1\"))) (embedded_fonts no))
";
        std::fs::write(project.join("p.kicad_pro"), "{}
").unwrap();
        std::fs::write(project.join("p.kicad_sch"), sch).unwrap();
        std::fs::write(project.join("p.kicad_pcb"), kelvin_engine::pcb::write_board(&kelvin_engine::pcb::board::Board::default())).unwrap();
        let source = dir.join("amp.kicad_sch");
        std::fs::write(&source, sch).unwrap();
        let mut s = State::blank();
        s.install(crate::shell::open::open(&project.join("p.kicad_pro"), s.look(), None).unwrap());
        s.set_view(View::Schematic);
        let sheets = |s: &State| items(s).iter().filter(|item| matches!(item, SchItem::Sheet(_))).count();
        let before = sheets(&s);
        sheet_source_chosen(&mut s, source);
        assert!(draw(&mut s).is_some_and(|d| d.kind() == Kind::Sheet && d.hint().contains("first corner")), "the sheet tool waits for the first corner");
        draw(&mut s).unwrap().corners = vec![v(100_000, 100_000), v(400_000, 300_000)];
        finish_corners(&mut s, &mut rune::Tx::default());
        assert_eq!(sheets(&s), before + 1, "the two corners draw one sheet");
        assert!(s.palette.form.is_none() && s.tools.active.is_none(), "no form asks for the name and the file");
        assert!(items(&s).iter().any(|item| matches!(item, SchItem::Sheet(sheet) if sheet.file_name().ends_with("amp.kicad_sch"))), "the sheet takes the file of the source");
        s.engine.as_mut().unwrap().undo().unwrap();
        assert_eq!(sheets(&s), before);
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn take_sheet_file_requested(s: &mut State) -> bool {
        std::mem::take(&mut s.tools.sheet_file_requested).is_some()
    }

    const DOT_PNG: [u8; 70] = [0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 0x0D, 0x49, 0x48, 0x44, 0x52, 0, 0, 0, 1, 0, 0, 0, 1, 8, 6, 0, 0, 0, 0x1F, 0x15, 0xC4, 0x89, 0, 0, 0, 0x0D, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9C, 0x63, 0xF8, 0xCF, 0xC0, 0xF0, 0x1F, 0, 5, 0, 1, 0xFF, 0x89, 0x99, 0x3D, 0x1D, 0, 0, 0, 0, 0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82];

    fn staged_command(s: &mut State) -> Option<String> {
        draw(s).and_then(|d| d.staged.as_ref().map(|call| call.command.clone()))
    }

    #[test]
    fn a_dropped_image_or_schematic_stages_its_import_and_a_file_of_another_kind_is_ignored() {
        let Some(mut s) = schematic() else { return crate::test_skip::skipped() };
        let dir = std::env::temp_dir().join(format!("kelvin-sheet-drop-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let png = dir.join("dot.png");
        std::fs::write(&png, DOT_PNG).unwrap();
        let sheet = dir.join("part.kicad_sch");
        std::fs::write(&sheet, "(kicad_sch (version 20260306) (generator \"eeschema\") (generator_version \"10.0\") (uuid \"dddddddd-0000-4000-8000-0000000000fe\") (paper \"A4\") (lib_symbols) (sheet_instances (path \"/\" (page \"1\"))) (embedded_fonts no))\n").unwrap();

        s.dropped_file(&png);
        assert_eq!(staged_command(&mut s).as_deref(), Some("image.add"), "ddAddImage: the image follows the pointer");
        cancel(&mut s);
        s.dropped_file(&sheet);
        assert_eq!(staged_command(&mut s).as_deref(), Some("sheet.import"), "ddAppendFile: the sheet import follows the pointer");
        cancel(&mut s);

        s.dropped_file(&dir.join("dot.PNG"));
        s.dropped_file(&dir.join("notes.txt"));
        assert_eq!(staged_command(&mut s), None, "an extension that the editor does not accept does nothing");
        s.set_view(View::Board);
        s.dropped_file(&png);
        s.dropped_file(&sheet);
        assert_eq!(staged_command(&mut s), None, "the board editor accepts neither");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_chosen_image_follows_the_pointer_one_click_places_it_and_escape_drops_it() {
        let Some(mut s) = schematic() else { return crate::test_skip::skipped() };
        let dir = std::env::temp_dir().join(format!("kelvin-sheet-image-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let png = dir.join("dot.png");
        std::fs::write(&png, DOT_PNG).unwrap();
        let images = |s: &State| {
            let design = s.engine.as_ref().unwrap().design();
            design.screen(design.documents()[0]).items.iter().filter(|item| matches!(item, kelvin_engine::sch::screen::SchItem::Bitmap(_))).count()
        };
        let before = images(&s);
        s.run(Action::PlaceImage);
        image_chosen(&mut s, &png, V2::new(300_000, 300_000));
        assert_eq!(images(&s), before, "the image is a preview until the click");
        assert!(draw(&mut s).is_some_and(|d| d.staged.is_some()), "the chosen image follows the pointer");
        place(&mut s, Kind::Image, V2::new(500_000, 400_000), &mut rune::Tx::default());
        assert_eq!(images(&s), before + 1, "the click places the image once");
        image_chosen(&mut s, &png, V2::new(300_000, 300_000));
        cancel(&mut s);
        assert_eq!(images(&s), before + 1, "Esc drops the staged image");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_design_block_is_chosen_with_a_preview_placed_once_and_drawn_as_a_sheet() {
        use kelvin_engine::sch::screen::SchItem;
        let dir = std::env::temp_dir().join(format!("kelvin-sheet-draw-a_design_block_is_chosen-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("p.kicad_pro"), "{}
").unwrap();
        std::fs::write(
            dir.join("p.kicad_sch"),
            "(kicad_sch (version 20260306) (generator \"eeschema\") (generator_version \"10.0\") (uuid \"dddddddd-0000-4000-8000-0000000000ff\") (paper \"A4\") (lib_symbols) (sheet_instances (path \"/\" (page \"1\"))) (embedded_fonts no))
",
        )
        .unwrap();
        std::fs::write(dir.join("p.kicad_pcb"), kelvin_engine::pcb::write_board(&kelvin_engine::pcb::board::Board::default())).unwrap();
        let mut s = State::blank();
        s.install(crate::shell::open::open(&dir.join("p.kicad_pro"), s.look(), None).unwrap());
        s.set_view(View::Schematic);
        let document = sheet_of(&s).0.unwrap();
        staged(&mut s, "symbol.place", json!({ "document": document, "lib_id": "Device:R", "at": nm(v(500_000, 500_000)), "annotate": true }));
        staged(&mut s, "design_block.create_library", json!({ "path": "Blocks.kicad_blocks", "description": "test" }));
        let root = s.engine.as_ref().unwrap().design().schematic().hierarchy[0].path.as_string();
        staged(&mut s, "design_block.save_sheet", json!({ "sheet": root, "library": "Blocks", "name": "Amp", "description": "An amplifier", "keywords": "gain" }));
        let counts = |s: &State| {
            let all = items(s);
            let sheets = all.iter().filter(|item| matches!(item, SchItem::Sheet(_))).count();
            (all.iter().filter(|item| matches!(item, SchItem::Symbol(_))).count(), sheets)
        };
        let before = counts(&s);
        s.run(Action::PlaceDesignBlock);
        let chooser = s.chooser.as_ref().expect("the block chooser opens");
        assert_eq!(chooser.hits.iter().map(|hit| hit.name.as_str()).collect::<Vec<_>>(), ["Amp"]);
        assert!(chooser.drawn, "the block has a preview");
        crate::shell::chooser::pick(&mut s, None);
        assert_eq!(place_call(&mut s, v(900_000, 900_000)).map(|call| call.command), Some("design_block.place".to_owned()));
        place(&mut s, Kind::Symbol, v(900_000, 900_000), &mut rune::Tx::default());
        assert!(s.tools.active.is_none());
        assert_eq!(counts(&s).0, before.0 + 1);
        s.run(Action::DrawSheetFromBlock);
        crate::shell::chooser::pick(&mut s, None);
        draw(&mut s).unwrap().corners = vec![v(1_500_000, 500_000), v(2_000_000, 900_000)];
        finish_corners(&mut s, &mut rune::Tx::default());
        assert_eq!(counts(&s).1, before.1 + 1);
        assert!(s.tools.active.is_none());
        let group = items(&s).into_iter().find_map(|item| match item {
            SchItem::Group(group) if group.design_block.is_some() => Some(group.uuid),
            _ => None,
        });
        s.set_selection([group.expect("the placed block sits in a linked group")].into_iter().collect());
        let symbols = counts(&s).0;
        crate::shell::design_blocks::place_linked(&mut s);
        assert_eq!(place_call(&mut s, v(1_200_000, 1_200_000)).map(|call| call.command), Some("design_block.place_linked".to_owned()));
        place(&mut s, Kind::Symbol, v(1_200_000, 1_200_000), &mut rune::Tx::default());
        assert!(s.tools.active.is_none());
        assert_eq!(counts(&s).0, symbols + 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn drag_moves_the_selected_symbol_with_its_wires_and_undo_puts_them_back() {
        use kelvin_engine::sch::screen::SchItem;
        let Some(mut s) = schematic() else { return crate::test_skip::skipped() };
        let wires = |s: &State| items(s).into_iter().filter_map(|item| match item {
            SchItem::Line(line) => Some((line.start, line.end)),
            _ => None,
        }).collect::<Vec<_>>();
        let symbol = items(&s).into_iter().find_map(|item| match item {
            SchItem::Symbol(symbol) => Some(symbol),
            _ => None,
        });
        let Some(symbol) = symbol else { return crate::test_skip::skipped() };
        let (before, wires_before) = (symbol.position, wires(&s));
        s.set_selection([symbol.uuid].into_iter().collect());
        s.ui.pointer = Some([100.0, 100.0]);
        let primitives = s.canvases[SHEET].scene.primitive_count();
        s.run(Action::DragKeep);
        assert!(matches!(&s.tools.active, Some(Active::Move(_))));
        assert_eq!(crate::shell::tools::status(&s).as_deref(), Some("Drag"));
        crate::shell::tools::edit::moved(&mut s, [100.0, 100.0], rune::Mods::default());
        crate::shell::tools::edit::moved(&mut s, [101.0, 100.0], rune::Mods::default());
        assert_eq!(wires(&s), wires_before, "the preview does not change the design");
        crate::shell::tools::edit::cancel(&mut s);
        assert_eq!(s.canvases[SHEET].scene.primitive_count(), primitives, "cancel puts the scene back");
        s.run(Action::DragKeep);
        crate::shell::tools::edit::moved(&mut s, [100.0, 100.0], rune::Mods::default());
        crate::shell::tools::edit::moved(&mut s, [101.0, 100.0], rune::Mods::default());
        crate::shell::tools::edit::commit(&mut s);
        let moved = items(&s).into_iter().find_map(|item| match item {
            SchItem::Symbol(other) if other.uuid == symbol.uuid => Some(other.position),
            _ => None,
        });
        assert_ne!(moved, Some(before));
        assert_ne!(wires(&s), wires_before);
        s.history_apply(false).unwrap();
        assert_eq!(wires(&s), wires_before);
    }

    #[test]
    fn the_other_of_move_and_drag_restarts_a_running_move_in_its_mode_and_drops_the_preview() {
        use kelvin_engine::sch::screen::SchItem;
        let Some(mut s) = schematic() else { return crate::test_skip::skipped() };
        let Some(id) = items(&s).into_iter().find_map(|item| match item {
            SchItem::Symbol(symbol) => Some(symbol.uuid),
            _ => None,
        }) else { return crate::test_skip::skipped() };
        let wires = |s: &State| items(s).into_iter().filter_map(|item| match item {
            SchItem::Line(line) => Some((line.start, line.end)),
            _ => None,
        }).collect::<Vec<_>>();
        let wires_before = wires(&s);
        s.set_selection([id].into_iter().collect());
        s.ui.pointer = Some([100.0, 100.0]);
        s.run(Action::DragKeep);
        crate::shell::tools::edit::moved(&mut s, [100.0, 100.0], rune::Mods::default());
        crate::shell::tools::edit::moved(&mut s, [140.0, 100.0], rune::Mods::default());
        assert_eq!(crate::shell::tools::status(&s).as_deref(), Some("Drag"));
        s.run(Action::Move);
        assert_eq!(crate::shell::tools::status(&s).as_deref(), Some("Move"), "the move key restarts the drag as a move");
        assert_eq!(wires(&s), wires_before, "the restart drops what the drag changed");
        s.run(Action::DragKeep);
        assert_eq!(crate::shell::tools::status(&s).as_deref(), Some("Drag"), "the drag key restarts the move as a drag");
        crate::shell::tools::edit::cancel(&mut s);
    }

    #[test]
    fn an_arrow_key_in_a_move_locks_the_axis_until_the_opposite_arrow_key_frees_it() {
        use kelvin_engine::sch::screen::SchItem;
        let Some(mut s) = schematic() else { return crate::test_skip::skipped() };
        let Some(id) = items(&s).into_iter().find_map(|item| match item {
            SchItem::Symbol(symbol) => Some(symbol.uuid),
            _ => None,
        }) else { return crate::test_skip::skipped() };
        let place = |s: &State| items(s).into_iter().find_map(|item| match item {
            SchItem::Symbol(symbol) if symbol.uuid == id => Some(symbol.position),
            _ => None,
        }).unwrap();
        let before = place(&s);
        let shown = |s: &State| crate::shell::tools::edit::shown(s);
        s.set_selection([id].into_iter().collect());
        s.ui.pointer = Some([100.0, 100.0]);
        s.run(Action::Move);
        crate::shell::tools::edit::moved(&mut s, [100.0, 100.0], rune::Mods::default());
        s.run(Action::CursorStep(1, 0, false));
        let locked = shown(&s);
        assert_ne!(locked.x, 0, "the arrow key moves along x");
        let [x, y] = s.ui.pointer.unwrap();
        crate::shell::tools::edit::moved(&mut s, [x + 40.0, y + 200.0], rune::Mods::default());
        assert_eq!(shown(&s).y, locked.y, "the horizontal lock keeps y");
        s.run(Action::CursorStep(-1, 0, false));
        let [x, y] = s.ui.pointer.unwrap();
        crate::shell::tools::edit::moved(&mut s, [x, y + 200.0], rune::Mods::default());
        assert_ne!(shown(&s).y, locked.y, "the opposite arrow key frees the axis");
        crate::shell::tools::edit::cancel(&mut s);
        assert_eq!(place(&s), before);
    }

    #[test]
    fn move_carries_the_selected_symbol_alone_and_undo_puts_it_back() {
        use kelvin_engine::sch::screen::SchItem;
        let Some(mut s) = schematic() else { return crate::test_skip::skipped() };
        let wires = |s: &State| items(s).into_iter().filter_map(|item| match item {
            SchItem::Line(line) => Some((line.start, line.end)),
            _ => None,
        }).collect::<Vec<_>>();
        let place = |s: &State, id| items(s).into_iter().find_map(|item| match item {
            SchItem::Symbol(symbol) if symbol.uuid == id => Some(symbol.position),
            _ => None,
        });
        let Some(id) = items(&s).into_iter().find_map(|item| match item {
            SchItem::Symbol(symbol) => Some(symbol.uuid),
            _ => None,
        }) else { return crate::test_skip::skipped() };
        let (before, wires_before) = (place(&s, id), wires(&s));
        s.set_selection([id].into_iter().collect());
        s.ui.pointer = Some([100.0, 100.0]);
        s.run(Action::Move);
        assert!(matches!(&s.tools.active, Some(Active::Move(_))));
        crate::shell::tools::edit::moved(&mut s, [100.0, 100.0], rune::Mods::default());
        crate::shell::tools::edit::moved(&mut s, [140.0, 100.0], rune::Mods::default());
        crate::shell::tools::edit::commit(&mut s);
        let after = place(&s, id).unwrap();
        let before_at = before.unwrap();
        assert_ne!(after, before_at);
        assert!((after.x - before_at.x) % 12_700 == 0 && (after.y - before_at.y) % 12_700 == 0, "the move is a whole number of grid steps");
        assert_eq!(wires(&s), wires_before, "Move leaves the wires where they were");
        s.history_apply(false).unwrap();
        assert_eq!(place(&s, id), before);
    }

    #[test]
    fn rotate_turns_the_selected_symbol_and_undo_turns_it_back() {
        use kelvin_engine::sch::screen::SchItem;
        let Some(mut s) = schematic() else { return crate::test_skip::skipped() };
        let symbol = items(&s).into_iter().find_map(|item| match item {
            SchItem::Symbol(symbol) => Some(symbol.uuid),
            _ => None,
        });
        let Some(id) = symbol else { return crate::test_skip::skipped() };
        let shown = |s: &State| items(s).into_iter().find_map(|item| match item {
            SchItem::Symbol(symbol) if symbol.uuid == id => Some(format!("{:?}", symbol.transform)),
            _ => None,
        });
        let before = shown(&s);
        s.set_selection([id].into_iter().collect());
        s.run(Action::Rotate);
        assert_ne!(shown(&s), before);
        s.history_apply(false).unwrap();
        assert_eq!(shown(&s), before);
    }

    #[test]
    fn the_first_corner_follows_the_longer_leg_then_keeps_its_posture() {
        let mut d = Draw::new(Kind::Wire);
        d.click(v(0, 0));
        d.follow(v(100, 40));
        assert_eq!(d.segments, vec![(v(0, 0), v(100, 0)), (v(100, 0), v(100, 40))]);
        d.follow(v(60, 90));
        assert_eq!(d.segments, vec![(v(0, 0), v(60, 0)), (v(60, 0), v(60, 90))]);
        d.follow(v(30, 0));
        assert_eq!(d.points(), vec![v(0, 0), v(30, 0)]);
    }

    #[test]
    fn a_wire_from_a_sheet_pin_leaves_horizontally_and_steps_off_the_edge() {
        let mut d = Draw::new(Kind::Wire);
        d.pins = vec![(v(0, 0), false)];
        d.grid = 10;
        d.click(v(0, 0));
        d.follow(v(0, 50));
        assert_eq!(d.points(), vec![v(0, 0), v(10, 0), v(10, 50)]);
        let mut left = Draw::new(Kind::Wire);
        left.pins = vec![(v(0, 0), true)];
        left.grid = 10;
        left.click(v(0, 0));
        left.follow(v(0, 50));
        assert_eq!(left.points(), vec![v(0, 0), v(-10, 0), v(-10, 50)]);
    }

    #[test]
    fn a_rule_area_drops_its_last_corner_and_closes_on_the_action() {
        let Some(mut s) = schematic() else { return crate::test_skip::skipped() };
        s.run(Action::DrawRuleArea);
        for corner in [v(0, 0), v(100_000, 0), v(100_000, 100_000)] {
            draw(&mut s).unwrap().corners.push(corner);
        }
        s.run(Action::SheetDeleteLastPoint);
        assert_eq!(draw(&mut s).unwrap().corners.len(), 2);
        draw(&mut s).unwrap().corners.push(v(100_000, 100_000));
        draw(&mut s).unwrap().corners.push(v(0, 100_000));
        let before = items(&s).len();
        s.run(Action::SheetCloseOutline);
        assert_eq!(items(&s).len(), before + 1);
    }

    #[test]
    fn annotate_automatically_toggles_the_number_that_a_placed_symbol_gets() {
        let Some(mut s) = schematic() else { return crate::test_skip::skipped() };
        assert_eq!(s.checked(Action::AnnotateAuto), Some(true));
        s.run(Action::AnnotateAuto);
        assert_eq!(s.checked(Action::AnnotateAuto), Some(false));
        assert!(!s.ui.eeschema.annotation_automatic, "the toggle is the setting `annotation.automatic` of the schematic editor");
        s.run(Action::AnnotateAuto);
        assert_eq!(s.checked(Action::AnnotateAuto), Some(true));
    }

    #[test]
    fn free_mode_draws_one_diagonal_segment_per_click() {
        let mut d = Draw::new(Kind::Wire);
        d.mode = LINE_MODE_FREE;
        d.click(v(0, 0));
        d.follow(v(100, 40));
        assert_eq!(d.points(), vec![v(0, 0), v(100, 40)]);
        d.click(v(100, 40));
        d.follow(v(150, 90));
        assert_eq!(d.points(), vec![v(0, 0), v(100, 40), v(150, 90)]);
        assert!(d.undo_last_segment());
        assert_eq!(d.points(), vec![v(0, 0), v(100, 40)]);
    }

    #[test]
    fn forty_five_mode_bends_at_forty_five_degrees_and_places_both_segments_at_a_click() {
        let mut d = Draw::new(Kind::Wire);
        d.mode = LINE_MODE_45;
        d.click(v(0, 0));
        d.follow(v(100, 40));
        assert_eq!(d.points(), vec![v(0, 0), v(60, 0), v(100, 40)]);
        d.posture = true;
        d.follow(v(100, 40));
        assert_eq!(d.points(), vec![v(0, 0), v(40, 40), v(100, 40)]);
        d.click(v(100, 40));
        assert_eq!(d.segments.len(), 4);
        d.follow(v(100, 90));
        assert_eq!(d.points().first(), Some(&v(0, 0)));
        assert_eq!(d.points().last(), Some(&v(100, 90)));
    }

    #[test]
    fn the_line_mode_actions_set_the_setting_and_next_goes_round() {
        let Some(mut s) = schematic() else { return crate::test_skip::skipped() };
        s.run(Action::LineModeFree);
        assert_eq!(s.ui.eeschema.drawing_line_mode, 0);
        s.run(Action::LineModeNext);
        assert_eq!(s.ui.eeschema.drawing_line_mode, 1);
        s.run(Action::LineMode45);
        assert_eq!(s.checked(Action::LineMode45), Some(true));
        s.run(Action::LineModeNext);
        assert_eq!(s.ui.eeschema.drawing_line_mode, 0);
    }

    #[test]
    fn a_click_keeps_the_corner_and_the_posture_key_turns_it() {
        let mut d = Draw::new(Kind::Wire);
        d.click(v(0, 0));
        d.follow(v(100, 40));
        d.click(v(100, 40));
        d.follow(v(100, 90));
        assert_eq!(d.points(), vec![v(0, 0), v(100, 0), v(100, 90)]);
        let mut d = Draw::new(Kind::Wire);
        d.click(v(0, 0));
        d.follow(v(100, 40));
        d.switch_posture();
        assert_eq!(d.segments, vec![(v(0, 0), v(0, 40)), (v(0, 40), v(100, 40))]);
    }

    #[test]
    fn undo_last_segment_drops_the_pending_segment_and_keeps_the_stretched_one_and_stops_at_two() {
        let mut d = Draw::new(Kind::Wire);
        d.click(v(0, 0));
        d.follow(v(100, 40));
        d.click(v(100, 40));
        d.follow(v(100, 90));
        assert!(d.undo_last_segment());
        assert_eq!(d.points(), vec![v(0, 0), v(100, 0), v(100, 90)]);
        assert!(!d.undo_last_segment());
    }

    #[test]
    fn imported_graphics_follow_the_cursor_a_click_places_them_in_one_step_and_escape_drops_them() {
        use kelvin_engine::sch::screen::SchItem;
        let Some(mut s) = schematic() else { return crate::test_skip::skipped() };
        let dir = std::env::temp_dir().join(format!("kelvin-import-follow-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let svg = dir.join("box.svg");
        std::fs::write(&svg, r#"<svg xmlns="http://www.w3.org/2000/svg" width="20mm" height="10mm" viewBox="0 0 20 10"><rect x="0" y="0" width="20" height="10" fill="none" stroke="black" stroke-width="0.1"/><circle cx="10" cy="5" r="3" fill="none" stroke="black" stroke-width="0.1"/></svg>"#).unwrap();
        let shapes = |s: &State| items(s).iter().filter(|item| matches!(item, SchItem::Shape(_))).count();
        let before = shapes(&s);
        let start = |s: &mut State| {
            s.run(Action::ImportSheetGraphics);
            s.palette.form.as_mut().expect("the import dialog opens").fill("file", &svg.to_string_lossy());
            crate::shell::palette::form::apply(s);
            assert!(s.palette.form.is_none(), "{:?}", s.ui.toasts.last().map(|t| t.detail.clone()));
        };
        start(&mut s);
        assert!(draw(&mut s).is_some_and(|d| d.kind() == Kind::Import && d.drawing() && d.hint().contains("Esc")), "the items wait for the click");
        assert_eq!(shapes(&s), before, "nothing is in the schematic yet");
        put_cursor(&mut s, v(300_000, 200_000));
        place(&mut s, Kind::Import, v(500_000, 400_000), &mut rune::Tx::default());
        assert_eq!(shapes(&s), before + 2, "the rectangle and the circle");
        assert!(s.tools.active.is_none(), "one click ends the tool");
        assert_eq!(s.selected.len(), 2, "the imported items stay selected");
        let moved = items(&s).into_iter().filter_map(|item| if let SchItem::Shape(shape) = item { Some(kelvin_engine::sch::bbox::shape_bbox(&shape)) } else { None }).any(|bounds| bounds.x() >= 500_000 && bounds.y() >= 400_000);
        assert!(moved, "the items sit at the place of the click");
        s.engine.as_mut().unwrap().undo().unwrap();
        assert_eq!(shapes(&s), before, "one undo step takes them away");
        start(&mut s);
        cancel(&mut s);
        assert!(s.tools.active.is_none() && shapes(&s) == before, "Esc drops the staged items and ends the tool");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_label_follows_the_cursor_after_its_form_and_the_second_click_places_it() {
        use kelvin_engine::sch::screen::SchItem;
        let Some(mut s) = schematic() else { return crate::test_skip::skipped() };
        let labels = |s: &State| items(s).iter().filter_map(|item| if let SchItem::Label(label) = item { Some((label.text.text.clone(), label.text.pos)) } else { None }).collect::<Vec<_>>();
        let before = labels(&s).len();
        s.run(Kind::Label.action());
        place(&mut s, Kind::Label, v(300_000, 300_000), &mut rune::Tx::default());
        s.palette.form.as_mut().expect("the first click opens the form").fill("text", "STAGED");
        crate::shell::palette::form::apply(&mut s);
        assert!(s.palette.form.is_none());
        assert_eq!(labels(&s).len(), before, "the label is not in the schematic yet");
        assert!(draw(&mut s).is_some_and(|d| d.drawing() && d.hint().contains("Esc")), "the label waits for the second click");
        place(&mut s, Kind::Label, v(500_000, 400_000), &mut rune::Tx::default());
        let after = labels(&s);
        assert_eq!(after.len(), before + 1);
        assert_eq!(after.last().map(|(text, at)| (text.as_str(), *at)), Some(("STAGED", v(500_000, 400_000))), "the second click sets the place");
        assert!(draw(&mut s).is_some_and(|d| !d.drawing()), "the tool is ready for the next label");
        place(&mut s, Kind::Label, v(300_000, 300_000), &mut rune::Tx::default());
        s.palette.form.as_mut().unwrap().fill("text", "DROPPED");
        crate::shell::palette::form::apply(&mut s);
        cancel(&mut s);
        assert_eq!(labels(&s).len(), before + 1, "Esc drops the staged label");
        assert!(draw(&mut s).is_some(), "the tool stays");
    }

    #[test]
    fn the_next_label_keeps_the_bold_italic_orientation_and_shape_of_the_last_one() {
        let Some(mut s) = schematic() else { return crate::test_skip::skipped() };
        s.run(Kind::GlobalLabel.action());
        place(&mut s, Kind::GlobalLabel, v(100_000, 100_000), &mut rune::Tx::default());
        let form = s.palette.form.as_mut().expect("the first click opens the form");
        form.fill("text", "ONE");
        form.preset_choice("orientation", "up");
        form.preset_choice("shape", "output");
        form.toggle("bold", true);
        form.toggle("auto_rotate", true);
        crate::shell::palette::form::apply(&mut s);
        place(&mut s, Kind::GlobalLabel, v(150_000, 150_000), &mut rune::Tx::default());
        place(&mut s, Kind::GlobalLabel, v(200_000, 200_000), &mut rune::Tx::default());
        let args = s.palette.form.as_ref().expect("the second label opens the form again").call().args;
        assert_eq!((args["orientation"].as_str(), args["shape"].as_str(), args["bold"].as_bool(), args["auto_rotate"].as_bool()), (Some("up"), Some("output"), Some(true), Some(true)));
        crate::shell::palette::form::apply(&mut s);
        cancel(&mut s);
        s.run(Kind::ClassLabel.action());
        place(&mut s, Kind::ClassLabel, v(300_000, 300_000), &mut rune::Tx::default());
        let args = s.palette.form.as_ref().unwrap().call().args;
        assert_eq!((args["orientation"].as_str(), args["shape"].as_str(), args.get("bold").and_then(|b| b.as_bool())), (Some("up"), None, Some(false)), "a directive label shares the orientation only and keeps no bold");
        assert_ne!(args["auto_rotate"].as_bool(), Some(true), "a directive label has no auto-rotate memory");
    }

    #[test]
    fn a_label_placed_on_a_wire_takes_the_net_name_of_the_label_that_drives_it_without_a_form() {
        use kelvin_engine::sch::screen::SchItem;
        let Some(mut s) = schematic() else { return crate::test_skip::skipped() };
        let (document, _) = sheet_of(&s);
        let document = document.unwrap();
        s.engine_call(Call { command: "wire.add".into(), args: json!({ "document": document, "points": [[90_000_000, 90_000_000], [110_000_000, 90_000_000]] }) });
        s.engine_call(Call { command: "label.add".into(), args: json!({ "document": document, "text": "WIRED", "at": [90_000_000, 90_000_000] }) });
        let count = |s: &State| items(s).iter().filter(|item| matches!(item, SchItem::Label(label) if label.text.text == "WIRED")).count();
        s.run(Kind::Label.action());
        place(&mut s, Kind::Label, v(950_000, 900_000), &mut rune::Tx::default());
        assert!(s.palette.form.is_none(), "no form: the wire gives the name");
        assert!(draw(&mut s).is_some_and(|d| d.drawing()), "the label follows the cursor");
        place(&mut s, Kind::Label, v(1_000_000, 900_000), &mut rune::Tx::default());
        assert_eq!(count(&s), 2);
    }

    #[test]
    fn the_next_text_box_keeps_the_justification_border_and_fill_of_the_last_one() {
        let Some(mut s) = schematic() else { return crate::test_skip::skipped() };
        s.run(Kind::TextBox.action());
        draw(&mut s).unwrap().corners = vec![v(100_000, 100_000), v(200_000, 150_000)];
        finish_corners(&mut s, &mut rune::Tx::default());
        let form = s.palette.form.as_mut().expect("the second corner opens the form");
        form.fill("text", "BOX");
        form.preset_choice("h_justify", "right");
        form.preset_choice("v_justify", "bottom");
        form.toggle("filled", true);
        form.toggle("italic", true);
        crate::shell::palette::form::apply(&mut s);
        s.run(Kind::TextBox.action());
        draw(&mut s).unwrap().corners = vec![v(300_000, 300_000), v(400_000, 350_000)];
        finish_corners(&mut s, &mut rune::Tx::default());
        let args = s.palette.form.as_ref().expect("the next box opens its form").call().args;
        assert_eq!((args["h_justify"].as_str(), args["v_justify"].as_str(), args["filled"].as_bool(), args["italic"].as_bool()), (Some("right"), Some("bottom"), Some(true), Some(true)));
    }

    #[test]
    fn the_unfold_menu_of_a_group_bus_names_the_submenu_path_of_each_member() {
        use kelvin_engine::sch::screen::SchItem;
        let Some(mut s) = schematic() else { return crate::test_skip::skipped() };
        let document = sheet_of(&s).0.unwrap();
        s.engine_call(Call { command: "bus.add".into(), args: json!({ "document": document, "points": [nm(v(600_000, 600_000)), nm(v(900_000, 600_000))] }) });
        s.engine_call(Call { command: "label.add".into(), args: json!({ "document": document, "text": "G{A[0..1] CLK}", "at": nm(v(600_000, 600_000)) }) });
        let bus = items(&s).into_iter().find_map(|item| match item {
            SchItem::Line(line) if line.layer == kelvin_engine::sch::items::LineLayer::Bus && line.start == v(600_000, 600_000) => Some(line.uuid),
            _ => None,
        }).expect("the bus is placed");
        s.set_selection([bus].into_iter().collect());
        s.run(Action::UnfoldBus);
        let hits: Vec<(String, String)> = s.chooser.as_ref().expect("the member menu opens").hits.iter().map(|hit| (hit.library.clone(), hit.name.clone())).collect();
        assert_eq!(hits, [("G.A[0..1]".to_owned(), "G.A0".to_owned()), ("G.A[0..1]".to_owned(), "G.A1".to_owned()), (String::new(), "G.CLK".to_owned())]);
    }
}
