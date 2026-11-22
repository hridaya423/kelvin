// Port of KiCad 10.0.8 common/tool/conditional_menu.cpp, with the entries of the board and schematic canvas menus
// from pcbnew/tools/pcb_selection_tool.cpp, pcbnew/tools/edit_tool.cpp, eeschema/tools/sch_selection_tool.cpp,
// eeschema/tools/sch_edit_tool.cpp, common/tool/grid_menu.cpp and EDA_DRAW_FRAME::AddStandardSubMenus.

use kelvin_engine::action::find_action;
use kelvin_engine::core::{COMMANDS, DocId};
use kelvin_engine::libeval::units::{EdaDataType, EdaUnits, PCB_IU_SCALE, SCH_IU_SCALE};
use kelvin_engine::properties::units::message_text_from_value;
use rune::{Color, Cursor, El, col, el, icon, row, spacer, text};

use super::super::chrome::caps;
use super::super::keymap::{Action, Scope, command_scope};
use super::super::tools;
use super::super::model::Units;
use super::super::{BOARD, SHEET, State, View, icons};
use super::{Target, disabled, open_form};
use crate::theme::{motion, radius, space, text as ty};

const WIDTH: f32 = 280.0;
const WIDEST: f32 = 440.0;
const CHAR_W: f32 = 7.4;
const ROW_H: f32 = space::ROW_H;
const RULE_H: f32 = 9.0;

mod edit;
mod board_tools;
mod sch_tools;

type Condition = fn(&State) -> bool;

#[derive(Clone, Copy)]
enum Kind {
    Action(&'static str),
    Grid,
    Separator,
    CancelTool,
    CornerModes,
    SizeCard,
    Submenu(&'static str, &'static [&'static str]),
    Menu(&'static str, fn() -> Vec<Entry>),
}

#[derive(Clone, Copy)]
struct Entry {
    kind: Kind,
    condition: Condition,
    order: i32,
}

fn add_entry(entries: &mut Vec<Entry>, mut entry: Entry) {
    if entry.order < 0 {
        entry.order = entries.len() as i32;
    }
    let at = entries.iter().position(|e| e.order > entry.order).unwrap_or(entries.len());
    entries.insert(at, entry);
}

fn always(_: &State) -> bool {
    true
}

fn not_empty(s: &State) -> bool {
    !s.shown_selection().is_empty()
}

fn more_than_one(s: &State) -> bool {
    s.shown_selection().len() > 1
}

fn have_highlight(s: &State) -> bool {
    s.net.is_some()
}

fn board_has_items(s: &State) -> bool {
    s.engine.as_ref().and_then(|e| e.design().board.as_ref()).is_some_and(|(_, b)| {
        !(b.footprints.is_empty() && b.drawings.is_empty() && b.tracks.is_empty() && b.zones.is_empty() && b.points.is_empty())
    })
}

fn board_properties(s: &State) -> bool {
    let shown = s.shown_selection();
    let Some(design) = s.engine.as_ref().map(|e| e.design()) else { return false };
    shown.len() == 1
        || (!shown.is_empty()
            && shown.iter().all(|&id| design.locate(DocId::Board, id).is_some_and(|slot| matches!(design.get(DocId::Board, slot).kind(), "segment" | "arc" | "via"))))
}

fn add(entries: &mut Vec<Entry>, kind: Kind, condition: Condition, order: i32) {
    add_entry(entries, Entry { kind, condition, order });
}

fn has_other_end(s: &State) -> bool {
    tools::route_has_other_end(s)
}

fn not_routing(s: &State) -> bool {
    !tools::routing_now(s)
}

fn draw_can_close(s: &State) -> bool {
    tools::draw_tool(s).is_some_and(|d| d.can_close_outline())
}

fn draw_can_undo_point(s: &State) -> bool {
    tools::draw_tool(s).is_some_and(|d| d.can_undo_point())
}

fn draw_arc(s: &State) -> bool {
    tools::draw_tool(s).is_some_and(|d| d.is_arc())
}

fn draw_dimension(s: &State) -> bool {
    tools::draw_tool(s).is_some_and(|d| d.is_dimension())
}

fn draw_menu() -> Vec<Entry> {
    use Kind::*;
    let mut e = Vec::new();
    add(&mut e, CancelTool, always, 1);
    add(&mut e, Separator, always, 1);
    add(&mut e, Action("pcbnew.EditorControl.clearHighlight"), have_highlight, 2);
    add(&mut e, Separator, have_highlight, 2);
    add(&mut e, Action("pcbnew.InteractiveDrawing.closeOutline"), draw_can_close, 200);
    add(&mut e, Action("pcbnew.InteractiveDrawing.deleteLastPoint"), draw_can_undo_point, 200);
    add(&mut e, Action("pcbnew.InteractiveDrawing.arcPosture"), draw_arc, 200);
    add(&mut e, Action("pcbnew.InteractiveDrawing.changeDimensionArrows"), draw_dimension, 200);
    add(&mut e, Separator, always, 500);
    add(&mut e, Grid, always, 1000);
    e
}

fn router_menu() -> Vec<Entry> {
    use Kind::*;
    let mut e = Vec::new();
    add(&mut e, CancelTool, always, -1);
    add(&mut e, Separator, always, -1);
    add(&mut e, Action("pcbnew.EditorControl.clearHighlight"), have_highlight, -1);
    add(&mut e, Separator, have_highlight, -1);
    for (name, condition) in [
        ("pcbnew.InteractiveRouter.SingleTrack", not_routing as Condition),
        ("common.Interactive.finish", always),
        ("pcbnew.InteractiveRouter.UndoLastSegment", always),
        ("pcbnew.InteractiveRouter.ContinueFromEnd", has_other_end),
        ("pcbnew.InteractiveRouter.AttemptFinish", has_other_end),
        ("pcbnew.InteractiveRouter.BreakTrack", not_routing),
        ("pcbnew.InteractiveRouter.Drag45Degree", not_routing),
        ("pcbnew.InteractiveRouter.DragFreeAngle", not_routing),
        ("pcbnew.InteractiveRouter.PlaceVia", always),
        ("pcbnew.InteractiveRouter.PlaceBlindVia", always),
        ("pcbnew.InteractiveRouter.PlaceMicroVia", always),
        ("pcbnew.InteractiveRouter.SelLayerAndPlaceVia", always),
        ("pcbnew.InteractiveRouter.SelLayerAndPlaceBlindVia", always),
        ("pcbnew.InteractiveRouter.SelLayerAndPlaceMicroVia", always),
        ("pcbnew.InteractiveRouter.SwitchPosture", always),
    ] {
        add(&mut e, Action(name), condition, -1);
    }
    add(&mut e, CornerModes, always, -1);
    add(&mut e, Separator, always, -1);
    add(&mut e, SizeCard, always, -1);
    add(&mut e, Separator, always, -1);
    add(&mut e, Grid, always, -1);
    e
}

const SELECT_MENU: [&str; 8] = [
    "pcbnew.InteractiveSelection.FilterSelection",
    "",
    "pcbnew.InteractiveSelection.SelectConnection",
    "pcbnew.InteractiveSelection.SelectNet",
    "pcbnew.InteractiveSelection.SelectSameSheet",
    "pcbnew.InteractiveSelection.SelectOnSchematic",
    "pcbnew.InteractiveSelection.SelectUnconnected",
    "pcbnew.InteractiveSelection.GrabUnconnected",
];

fn tool_active(s: &State) -> bool {
    tools::any_active(s)
}

fn board_menu() -> Vec<Entry> {
    let mut e = Vec::new();
    for entries in [
        board_tools::selection_tool_entries(),
        edit::tool_entries(),
        board_tools::pad_tool_entries(),
        board_tools::point_editor_entries(),
        board_tools::board_editor_control_entries(),
        board_tools::inspection_entries(),
        board_tools::align_entries(),
        board_tools::convert_entries(),
        board_tools::generator_entries(),
    ] {
        for entry in entries {
            add_entry(&mut e, entry);
        }
    }
    e
}

fn schematic_menu() -> Vec<Entry> {
    let mut e = Vec::new();
    for entries in [
        sch_tools::selection_tool_entries(),
        sch_tools::bus_unfold_entries(),
        sch_tools::move_entries(),
        sch_tools::align_entries(),
        sch_tools::edit_entries(),
        sch_tools::table_entries(),
        sch_tools::inspection_entries(),
        sch_tools::point_editor_entries(),
    ] {
        for entry in entries {
            add_entry(&mut e, entry);
        }
    }
    e
}

pub(crate) fn is_connected_item(s: &State, id: kelvin_engine::kiid::Kiid) -> bool {
    use kelvin_engine::sch::items::LineLayer;
    use kelvin_engine::sch::screen::SchItem;
    let Some(design) = s.engine.as_ref().map(|engine| engine.design()) else { return false };
    design.documents().into_iter().filter(|doc| matches!(doc, kelvin_engine::core::DocId::Screen(_))).any(|doc| {
        design.screen(doc).items.iter().any(|item| match item {
            SchItem::Symbol(symbol) => symbol.pins.iter().any(|pin| pin.uuid == id),
            SchItem::Sheet(sheet) => sheet.pins.iter().any(|pin| pin.uuid == id),
            SchItem::Line(line) => item.uuid() == id && matches!(line.layer, LineLayer::Wire | LineLayer::Bus),
            SchItem::BusEntry(_) | SchItem::Label(_) | SchItem::Junction(_) => item.uuid() == id,
            _ => false,
        })
    })
}

fn below_root_sheet(s: &State) -> bool {
    s.sheets.as_ref().and_then(|x| x.parent()).is_some()
}

#[derive(Clone, Debug, PartialEq)]
pub enum Pick {
    Run(Target),
    Grid(usize),
    Tree(crate::project_manager::files::TreePick),
    Simulator(crate::simulator::menu::SimPick),
    Check(crate::shell::checks::CheckPick),
    CancelTool,
    Layer(crate::shell::layers_panel::layer_menu::LayerPick),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Row {
    Item { label: String, keys: Vec<String>, pick: Pick, disabled: Option<&'static str>, checked: Option<bool> },
    Separator,
    Submenu { title: &'static str, rows: Vec<Row> },
}

pub struct Menu {
    pub at: [f32; 2],
    pub rows: Vec<Row>,
    pub open: Option<usize>,
    pub open_sub: Option<usize>,
    pub clear: Option<[f32; 4]>,
}

pub(super) fn target_of(s: &State, name: &str) -> Option<Target> {
    let in_view = |scope: Scope| scope.applies(s.area());
    let mut binds = s.keymap.binds.iter().filter(|b| b.id == name);
    if let Some(b) = binds.clone().find(|b| in_view(b.scope)) {
        return Some(Target::Command(b.action));
    }
    let engine = COMMANDS.iter().find(|def| def.kicad_actions.contains(&name) && in_view(command_scope(def))).map(|def| Target::Engine(def.name));
    engine.or_else(|| binds.next().map(|b| Target::Command(b.action)))
}

fn grid_label(s: &State, nm: i64) -> String {
    let (scale, value) = match s.ui.view {
        View::Board | View::Board3d | View::Gerber | View::Footprint => (&PCB_IU_SCALE, nm as f64),
        View::Schematic | View::Symbol => (&SCH_IU_SCALE, nm as f64 / 100.0),
    };
    let (primary, secondary) = match s.doc.cursor.units {
        Units::Mm => (EdaUnits::Mm, EdaUnits::Mils),
        Units::Mil => (EdaUnits::Mils, EdaUnits::Mm),
        Units::Inch => (EdaUnits::Inch, EdaUnits::Mm),
    };
    let text = |units| message_text_from_value(scale, units, value, true, EdaDataType::Distance);
    format!("{} ({})", text(primary), text(secondary))
}

fn grid_rows(s: &State) -> Vec<Row> {
    let view = if s.ui.view == View::Board { BOARD } else { SHEET };
    let current = s.ui.grid[view];
    s.ui.grids[view]
        .iter()
        .enumerate()
        .map(|(i, &nm)| Row::Item { label: grid_label(s, nm), keys: Vec::new(), pick: Pick::Grid(i), disabled: None, checked: Some(i == current) })
        .collect()
}

fn action_item(s: &State, name: &str, checked: Option<bool>) -> Option<Row> {
    let (target, action) = (target_of(s, name)?, find_action(name)?);
    let keys = match target {
        Target::Command(a) => s.keymap.caps(a),
        _ => Vec::new(),
    };
    Some(Row::Item { label: action.get_menu_label().to_owned(), keys, disabled: disabled(s, &target), pick: Pick::Run(target), checked })
}

fn evaluate(s: &State, entries: &[Entry]) -> Vec<Row> {
    let mut rows = Vec::new();
    let mut count = 0;
    for entry in entries {
        if !(entry.condition)(s) {
            continue;
        }
        match entry.kind {
            Kind::Action(name) => {
                let Some(item) = action_item(s, name, None) else { continue };
                rows.push(item);
                count += 1;
            }
            Kind::CancelTool => {
                rows.push(Row::Item { label: "Cancel".to_owned(), keys: s.keymap.caps(Action::ClearSelection), pick: Pick::CancelTool, disabled: None, checked: None });
                count += 1;
            }
            Kind::CornerModes => {
                let current = tools::route_corner_mode(s);
                let mut sub: Vec<Row> = Vec::new();
                sub.extend(action_item(s, "pcbnew.InteractiveRouter.SwitchRoundingToNext", None));
                sub.push(Row::Separator);
                for (name, mode) in [
                    ("pcbnew.InteractiveRouter.SwitchRounding45", "mitered_45"),
                    ("pcbnew.InteractiveRouter.SwitchRoundingArc45", "rounded_45"),
                    ("pcbnew.InteractiveRouter.SwitchRounding90", "mitered_90"),
                    ("pcbnew.InteractiveRouter.SwitchRoundingArc90", "rounded_90"),
                ] {
                    sub.extend(action_item(s, name, Some(current.as_deref() == Some(mode))));
                }
                rows.push(Row::Submenu { title: "Track Corner Mode", rows: sub });
                count += 1;
            }
            Kind::SizeCard => {
                let keys = s.keymap.caps(Action::RouteCustomSize);
                rows.push(Row::Item { label: "Track and Via Sizes...".to_owned(), keys, pick: Pick::Run(Target::Command(Action::RouteCustomSize)), disabled: None, checked: None });
                count += 1;
            }
            Kind::Submenu(title, names) => {
                let rows_of: Vec<Row> = names.iter().filter_map(|name| if name.is_empty() { Some(Row::Separator) } else { action_item(s, name, None) }).collect();
                rows.push(Row::Submenu { title, rows: rows_of });
                count += 1;
            }
            Kind::Menu(title, entries) => {
                let mut resolved = Vec::new();
                for entry in entries() {
                    add_entry(&mut resolved, entry);
                }
                let rows_of = evaluate(s, &resolved);
                if rows_of.is_empty() {
                    continue;
                }
                rows.push(Row::Submenu { title, rows: rows_of });
                count += 1;
            }
            Kind::Grid => {
                rows.push(Row::Submenu { title: "Grid", rows: grid_rows(s) });
                count += 1;
            }
            Kind::Separator => {
                if count > 0 {
                    rows.push(Row::Separator);
                }
                count = 0;
            }
        }
    }
    while rows.last() == Some(&Row::Separator) {
        rows.pop();
    }
    rows
}

#[cfg(test)]
fn action_names(entries: &[Entry]) -> Vec<&'static str> {
    entries
        .iter()
        .flat_map(|entry| match entry.kind {
            Kind::Action(name) => vec![name],
            Kind::Submenu(_, names) => names.iter().copied().filter(|name| !name.is_empty()).collect(),
            Kind::Menu(_, entries) => action_names(&entries()),
            _ => Vec::new(),
        })
        .collect()
}

#[cfg(test)]
pub(crate) fn declared(s: &State, entries: &[Entry]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut count = 0;
    for entry in entries.iter().filter(|entry| (entry.condition)(s)) {
        match entry.kind {
            Kind::Action(name) => {
                out.push(name.rsplit('.').next().unwrap().to_owned());
                count += 1;
            }
            Kind::Menu(title, builder) => {
                let mut resolved = Vec::new();
                for entry in builder() {
                    add_entry(&mut resolved, entry);
                }
                let inner = declared(s, &resolved);
                if !inner.is_empty() {
                    out.push(format!("{title}[{}]", inner.join(" ")));
                    count += 1;
                }
            }
            Kind::Submenu(title, names) => {
                let inner: Vec<String> = names.iter().map(|name| if name.is_empty() { "-".to_owned() } else { name.rsplit('.').next().unwrap().to_owned() }).collect();
                out.push(format!("{title}[{}]", inner.join(" ")));
                count += 1;
            }
            Kind::CancelTool => {
                out.push("cancel".to_owned());
                count += 1;
            }
            Kind::Grid => {
                out.push("Grid".to_owned());
                count += 1;
            }
            Kind::Separator => {
                if count > 0 {
                    out.push("-".to_owned());
                }
                count = 0;
            }
            _ => {}
        }
    }
    while out.last().is_some_and(|last| last == "-") {
        out.pop();
    }
    out
}

#[cfg(test)]
pub(crate) fn context_menu_actions(s: &State, schematic: bool) -> Vec<&'static str> {
    let sets = if schematic { vec![schematic_menu()] } else { vec![board_menu(), router_menu(), draw_menu()] };
    sets.iter().flat_map(|entries| action_names(entries)).filter(|name| target_of(s, name).is_some()).collect()
}

pub fn rows(s: &State) -> Vec<Row> {
    let entries = match s.ui.view {
        View::Schematic => schematic_menu(),
        View::Board if tools::routing_tool(s) => router_menu(),
        View::Board if tools::drawing_tool(s) => draw_menu(),
        _ => board_menu(),
    };
    evaluate(s, &entries)
}

pub fn open(s: &mut State, at: [f32; 2]) {
    let rows = rows(s);
    s.palette.menu = (!rows.is_empty()).then_some(Menu { at, rows, open: None, open_sub: None, clear: None });
}

fn pick(s: &mut State, choice: &Pick, tx: &mut rune::Tx) {
    s.palette.menu = None;
    match choice {
        Pick::Run(Target::Command(a)) => s.run(*a),
        Pick::Run(Target::Engine(name)) => {
            s.ui.palette_open = true;
            open_form(s, name);
            if let Some(key) = s.palette.form.as_ref().and_then(super::form::Form::first_focus) {
                tx.focus_when_shown(key, false);
            }
        }
        Pick::Run(_) => {}
        Pick::Grid(i) => {
            let view = if s.ui.view == View::Board { BOARD } else { SHEET };
            s.ui.grid[view] = *i;
        }
        Pick::Tree(choice) => crate::project_manager::files::pick(s, choice),
        Pick::Simulator(choice) => s.simulator_pick(choice, tx),
        Pick::Check(choice) => crate::shell::checks::pick(s, choice, tx),
        Pick::CancelTool => tools::cancel(s),
        Pick::Layer(choice) => crate::shell::layers_panel::layer_menu::pick(s, *choice),
    }
}

fn width(rows: &[Row]) -> f32 {
    let wanted = rows.iter().map(|r| match r {
        Row::Item { label, keys, .. } => label.chars().count() as f32 * CHAR_W + 52.0 + keys.iter().map(|k| k.chars().count() as f32 * CHAR_W + 14.0).sum::<f32>(),
        _ => 0.0,
    });
    wanted.fold(WIDTH, f32::max).min(WIDEST)
}

fn height(rows: &[Row]) -> f32 {
    rows.iter().map(|r| if *r == Row::Separator { RULE_H } else { ROW_H }).sum::<f32>() + 2.0 * radius::SHEET_INSET
}

fn sheet(s: &State, key: String, rows: &[Row], path: Option<usize>, level: u8) -> El {
    let c = &s.theme.c;
    let sheet_width = width(rows);
    let items = rows.iter().enumerate().map(|(i, r)| match r {
        Row::Separator => el().h(RULE_H).py(4.0).px(6.0).child(el().h(0.5).w_full().fill(c.rule)),
        Row::Item { label, keys, pick: choice, disabled, checked } => {
            let off = disabled.is_some();
            let choice = choice.clone();
            let mark = el().w(16.0).children(checked.filter(|on| *on).map(|_| icon(&rune_kit::glyphs::CHECK, 14.0).color(c.ink)));
            let mut item = row().key(format!("{key}-{i}"))
                .h(ROW_H)
                .px(8.0)
                .gap(8.0)
                .items_center()
                .radius(radius::SHEET_ROW)
                .role("menuitem")
                .label(label.clone())
                .disabled(off)
                .child(mark)
                .child(text(label.clone()).font(ty::BODY).color(if off { c.ink_muted } else { c.ink }).max_lines(1).truncate().grow(1.0).min_w(0.0))
                .child(caps(c, keys));
            if let Some(reason) = disabled {
                item = item.help(*reason);
            } else {
                item = item.hover(c.hover).press(c.active).cursor(Cursor::Pointer).on_press_tx(move |s: &mut State, tx| pick(s, &choice, tx));
            }
            item
        }
        Row::Submenu { title, .. } => {
            let open = path == Some(i);
            row().key(format!("{key}-{i}"))
                .h(ROW_H)
                .px(8.0)
                .gap(8.0)
                .items_center()
                .radius(radius::SHEET_ROW)
                .role("menuitem")
                .label(*title)
                .fill(if open { c.active } else { Color::TRANSPARENT })
                .hover(c.hover)
                .cursor(Cursor::Pointer)
                .on_press(move |s: &mut State| {
                    if let Some(menu) = s.palette.menu.as_mut() {
                        if level == 0 {
                            menu.open = if menu.open == Some(i) { None } else { Some(i) };
                            menu.open_sub = None;
                        } else {
                            menu.open_sub = if menu.open_sub == Some(i) { None } else { Some(i) };
                        }
                    }
                })
                .child(el().w(16.0))
                .child(text(*title).font(ty::BODY).color(c.ink))
                .child(spacer())
                .child(icon(&icons::FORWARD, 14.0).color(c.ink_muted))
        }
    }).collect::<Vec<_>>();
    col().key(key)
        .w(sheet_width)
        .padding(radius::SHEET_INSET)
        .fill(c.raised)
        .radius(radius::SHEET)
        .border(0.5, c.edge)
        .shadow(12.0, 32.0, c.shadow)
        .role("menu")
        .transition(motion::fade(motion::FAST, motion::FAST_EXIT))
        .children(items)
}

fn placement(menu: &Menu, window: [f32; 2], w: f32, h: f32) -> [f32; 2] {
    const GAP: f32 = 6.0;
    let Some([left, top, right, bottom]) = menu.clear else { return menu.at };
    let fits_right = right + GAP + w <= window[0] - space::EDGE;
    let fits_left = left - GAP - w >= space::EDGE;
    if fits_right || fits_left {
        return [if fits_right { right + GAP } else { left - GAP - w }, top];
    }
    let below = bottom + GAP;
    [menu.at[0], if below + h <= window[1] - space::EDGE { below } else { top - GAP - h }]
}

pub fn view(s: &State, window: [f32; 2]) -> Option<El> {
    let menu = s.palette.menu.as_ref()?;
    let h = height(&menu.rows);
    let menu_width = width(&menu.rows);
    let at = placement(menu, window, menu_width, h);
    let x = at[0].min(window[0] - menu_width - space::EDGE).max(space::EDGE);
    let y = at[1].min(window[1] - h - space::EDGE).max(space::EDGE);
    let main = sheet(s, "context-menu".into(), &menu.rows, menu.open, 0).pin(Some(x), Some(y), None, None);
    let mut sub = Vec::new();
    if let Some((i, Row::Submenu { rows, .. })) = menu.open.map(|i| (i, &menu.rows[i])) {
        let top = y + radius::SHEET_INSET + height(&menu.rows[..i]) - 2.0 * radius::SHEET_INSET;
        let sub_h = height(rows);
        let sub_width = width(rows);
        let right = x + menu_width - 4.0;
        let left = if right + sub_width > window[0] - space::EDGE { x - sub_width + 4.0 } else { right };
        let top = top.min(window[1] - sub_h - space::EDGE).max(space::EDGE);
        sub.push(sheet(s, "context-submenu".into(), rows, menu.open_sub, 1).pin(Some(left), Some(top), None, None));
        if let Some((j, Row::Submenu { rows: nested, .. })) = menu.open_sub.and_then(|j| rows.get(j).map(|row| (j, row))) {
            let nested_top = top + radius::SHEET_INSET + height(&rows[..j]) - 2.0 * radius::SHEET_INSET;
            let nested_h = height(nested);
            let nested_width = width(nested);
            let nested_right = left + sub_width - 4.0;
            let nested_left = if nested_right + nested_width > window[0] - space::EDGE { left - nested_width + 4.0 } else { nested_right };
            sub.push(sheet(s, "context-subsubmenu".into(), nested, None, 2).pin(Some(nested_left), Some(nested_top.min(window[1] - nested_h - space::EDGE).max(space::EDGE)), None, None));
        }
    }
    Some(
        el().key("context-scrim")
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .fill(Color::TRANSPARENT)
            .modal(true, |s: &mut State| s.palette.menu = None)
            .on_secondary_press(|s: &mut State, _, _| s.palette.menu = None)
            .child(main)
            .children(sub),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_select_menu_of_the_board_is_the_select_menu_of_kicad() {
        use crate::shell::kicad_menu_source;
        if !kicad_menu_source::available() {
            return;
        }
        let kicad: Vec<String> = kicad_menu_source::class_menu("pcbnew/tools/pcb_selection_tool.cpp", "class SELECT_MENU");
        let kelvin: Vec<String> = SELECT_MENU.iter().map(|name| (*name).to_owned()).collect();
        assert_eq!(kelvin, kicad);

        let path = "D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro";
        if !std::path::Path::new(path).is_file() {
            return;
        }
        let mut s = State::blank();
        s.install(crate::shell::open::open(std::path::Path::new(path), s.look(), None).unwrap());
        s.set_view(View::Board);
        assert!(rows(&s).iter().all(|row| !matches!(row, Row::Submenu { title: "Select", .. })), "nothing is selected: no Select menu");
        let id = s.engine.as_ref().unwrap().design().pcb().tracks[0].uuid();
        s.set_selection([id].into_iter().collect());
        let Some(Row::Submenu { rows: select, .. }) = rows(&s).into_iter().find(|row| matches!(row, Row::Submenu { title: "Select", .. })) else { panic!("a selected track shows the Select menu") };
        let labels: Vec<String> = select.iter().map(|row| match row { Row::Item { label, .. } => label.clone(), _ => String::new() }).collect();
        let expected: Vec<String> = SELECT_MENU.iter().map(|name| if name.is_empty() { String::new() } else { find_action(name).unwrap().get_menu_label().to_owned() }).collect();
        assert_eq!(labels, expected, "every entry of the menu runs a command");
    }

    fn tokens(entries: &[Entry]) -> Vec<String> {
        entries
            .iter()
            .map(|entry| match entry.kind {
                Kind::Action(name) => format!("{name}@{}", entry.order),
                Kind::Separator => format!("-@{}", entry.order),
                Kind::Menu(title, _) | Kind::Submenu(title, _) => format!("menu:{title}@{}", entry.order),
                Kind::CancelTool => format!("common.Interactive.cancel@{}", entry.order),
                Kind::Grid => format!("menu:Grid@{}", entry.order),
                _ => panic!("an entry of the board menu is an action, a separator or a submenu"),
            })
            .collect()
    }

    #[test]
    fn the_entries_of_the_edit_menu_of_the_board_are_the_entries_of_edit_tool_cpp_in_its_order() {
        use crate::shell::kicad_menu_source::{available, conditional_menu};
        if !available() {
            return;
        }
        let file = "pcbnew/tools/edit_tool.cpp";
        let menus = [("gateSwapSubMenu", "Swap Gate Nets..."), ("fpAttributesMenu", "Attributes"), ("shapeModificationSubMenu", "Shape Modification"), ("positioningToolsSubMenu", "Position")];
        let menu = conditional_menu(file, "CONDITIONAL_MENU& menu = m_selectionTool->GetToolMenu().GetMenu();", "// clang-format on", "menu.", &menus);
        assert_eq!(tokens(&edit::tool_entries()), menu);
        let position = conditional_menu(file, "makePositioningToolsMenu( TOOL_INTERACTIVE* aTool )", "return menu;", "menu->", &menus);
        let shape = conditional_menu(file, "makeShapeModificationMenu( TOOL_INTERACTIVE* aTool )", "return menu;", "menu->", &menus);
        let attributes = conditional_menu(file, "fpAttributesMenu->SetUntranslatedTitle", "auto positioningToolsCondition", "fpAttributesMenu->", &menus);
        let nested = |title: &str| edit::tool_entries().into_iter().find_map(|entry| match entry.kind {
            Kind::Menu(name, entries) if name == title => Some(tokens(&entries())),
            _ => None,
        });
        assert_eq!(nested("Position").unwrap(), position);
        assert_eq!(nested("Shape Modification").unwrap(), shape);
        assert_eq!(nested("Attributes").unwrap(), attributes);
    }

    fn find_menu(entries: &[Entry], title: &str) -> Option<Vec<Entry>> {
        entries.iter().find_map(|entry| match entry.kind {
            Kind::Menu(name, builder) if name == title => Some(builder()),
            Kind::Menu(_, builder) => find_menu(&builder(), title),
            _ => None,
        })
    }

    fn class_tokens(file: &str, class: &str, titles: &[(&str, &str)]) -> Vec<String> {
        crate::shell::kicad_menu_source::class_menu(file, class)
            .into_iter()
            .map(|id| match id.strip_prefix("menu:") {
                Some(name) => format!("menu:{}@-1", titles.iter().find(|(class, _)| *class == name).unwrap().1),
                None if id.is_empty() => "-@-1".to_owned(),
                None => format!("{id}@-1"),
            })
            .collect()
    }

    #[test]
    fn the_whole_context_menu_of_the_board_is_what_the_tools_of_kicad_add_to_the_selection_tool_in_their_order() {
        use crate::shell::kicad_menu_source::{available, conditional_menu};
        if !available() {
            return;
        }
        let selection = conditional_menu("pcbnew/tools/pcb_selection_tool.cpp", "bool PCB_SELECTION_TOOL::Init()", "void PCB_SELECTION_TOOL::Reset", "menu.", &[("selectMenu", "Select")]);
        let standard = conditional_menu("common/eda_draw_frame.cpp", "void EDA_DRAW_FRAME::AddStandardSubMenus", "void EDA_DRAW_FRAME::DisplayToolMsg", "aMenu.", &[("zoomMenu", "Zoom"), ("gridMenu", "Grid")]);
        let mut kicad: Vec<String> = selection;
        kicad.extend(standard);
        assert_eq!(tokens(&board_tools::selection_tool_entries()), kicad, "selection tool");

        let pad = conditional_menu("pcbnew/tools/pad_tool.cpp", "menu.AddSeparator( 400 )", "auto& ctxMenu = m_menu->GetMenu();", "menu.", &[]);
        assert_eq!(tokens(&board_tools::pad_tool_entries()), pad, "pad tool");
        let point = conditional_menu("pcbnew/tools/pcb_point_editor.cpp", "bool PCB_POINT_EDITOR::Init()", "std::shared_ptr<EDIT_POINTS> PCB_POINT_EDITOR::makePoints", "menu.", &[]);
        assert_eq!(tokens(&board_tools::point_editor_entries()), point, "point editor");
        let control = conditional_menu("pcbnew/tools/board_editor_control.cpp", "// Add \"Get and Place Footprint\" when Selection tool", "DRAWING_TOOL* drawingTool", "menu.", &[("lockMenu", "Locking"), ("zoneMenu", "Zones")]);
        assert_eq!(tokens(&board_tools::board_editor_control_entries()), control, "board editor control");
        let inspection = conditional_menu("pcbnew/tools/board_inspection_tool.cpp", "CONDITIONAL_MENU& menu = selectionTool->GetToolMenu().GetMenu();", "return true;", "menu.", &[("netSubMenu", "Net Inspection Tools")]);
        assert_eq!(tokens(&board_tools::inspection_entries()), inspection, "inspection");
        let align = conditional_menu("pcbnew/tools/align_distribute_tool.cpp", "CONDITIONAL_MENU& selToolMenu", "return true;", "selToolMenu.", &[("m_placementMenu", "Align/Distribute")]);
        assert_eq!(tokens(&board_tools::align_entries()), align, "align");
        let convert = conditional_menu("pcbnew/tools/convert_tool.cpp", "CONDITIONAL_MENU& selToolMenu", "return true;", "selToolMenu.", &[("m_menu", "Create from Selection")]);
        assert_eq!(tokens(&board_tools::convert_entries()), convert, "convert");
        let generator = conditional_menu("pcbnew/tools/generator_tool.cpp", "CONDITIONAL_MENU& menu = toolMenu.GetMenu();", "ROUTER_TOOL* routerTool", "menu.", &[]);
        assert_eq!(tokens(&board_tools::generator_entries()), generator, "generator");

        let all = board_menu();
        let titles = [("ZONE_PRIORITY_CONTEXT_MENU", "Zone Priority")];
        let files = "pcbnew/tools/board_editor_control.cpp";
        let locking = conditional_menu(files, "class LOCK_CONTEXT_MENU", "ACTION_MENU* create() const override", "", &[]);
        assert_eq!(tokens(&find_menu(&all, "Locking").unwrap()), locking, "locking submenu");
        assert_eq!(tokens(&find_menu(&all, "Zones").unwrap()), class_tokens(files, "class ZONE_CONTEXT_MENU", &titles), "zones submenu");
        assert_eq!(tokens(&find_menu(&all, "Zone Priority").unwrap()), class_tokens(files, "class ZONE_PRIORITY_CONTEXT_MENU", &titles), "zone priority submenu");
        assert_eq!(tokens(&find_menu(&all, "Net Inspection Tools").unwrap()), class_tokens("pcbnew/tools/board_inspection_tool.cpp", "class NET_CONTEXT_MENU", &titles), "net submenu");
        let placement = conditional_menu("pcbnew/tools/align_distribute_tool.cpp", "m_placementMenu = new CONDITIONAL_MENU", "CONDITIONAL_MENU& selToolMenu", "m_placementMenu->", &[]);
        assert_eq!(tokens(&find_menu(&all, "Align/Distribute").unwrap()), placement, "align submenu");
        let create = conditional_menu("pcbnew/tools/convert_tool.cpp", "m_menu->AddItem( PCB_ACTIONS::convertToPoly", "CONDITIONAL_MENU& selToolMenu", "m_menu->", &[]);
        assert_eq!(tokens(&find_menu(&all, "Create from Selection").unwrap()), create, "convert submenu");
    }

    #[test]
    fn the_whole_context_menu_of_the_schematic_is_what_the_tools_of_kicad_add_to_the_selection_tool_in_their_order() {
        use crate::shell::kicad_menu_source::{available, conditional_menu};
        if !available() {
            return;
        }
        let selection = conditional_menu("eeschema/tools/sch_selection_tool.cpp", "auto& menu = m_menu->GetMenu();", "m_disambiguateTimer.SetOwner", "menu.", &[]);
        let standard = conditional_menu("common/eda_draw_frame.cpp", "void EDA_DRAW_FRAME::AddStandardSubMenus", "void EDA_DRAW_FRAME::DisplayToolMsg", "aMenu.", &[("zoomMenu", "Zoom"), ("gridMenu", "Grid")]);
        let mut kicad = selection;
        kicad.extend(standard);
        assert_eq!(tokens(&sch_tools::selection_tool_entries()), kicad, "selection tool");

        let unfold = conditional_menu("eeschema/tools/sch_line_wire_bus_tool.cpp", "CONDITIONAL_MENU& selToolMenu", "return true;", "selToolMenu.", &[("selBusUnfoldMenu", "Unfold from Bus")]);
        assert_eq!(tokens(&sch_tools::bus_unfold_entries()), unfold, "bus unfold");
        let movement = conditional_menu("eeschema/tools/sch_move_tool.cpp", "CONDITIONAL_MENU& selToolMenu", "return true;", "selToolMenu.", &[]);
        assert_eq!(tokens(&sch_tools::move_entries()), movement, "move");
        let align = conditional_menu("eeschema/tools/sch_align_tool.cpp", "CONDITIONAL_MENU& selToolMenu", "return true;", "selToolMenu.", &[("m_alignMenu", "Align")]);
        assert_eq!(tokens(&sch_tools::align_entries()), align, "align");
        let edit_titles = [
            ("makeSymbolUnitMenu( m_selectionTool )", "Symbol Unit"),
            ("makeBodyStyleMenu( m_selectionTool )", "Body Style"),
            ("makePinFunctionMenu( m_selectionTool )", "Pin Function"),
            ("makePinTricksMenu( m_selectionTool )", "Pin Helpers"),
            ("makeTransformMenu()", "Transform Selection"),
            ("makeAttributesMenu()", "Attributes"),
            ("makeEditFieldsMenu()", "Edit Main Fields"),
            ("makeConvertToMenu()", "Change To"),
        ];
        let edit = conditional_menu("eeschema/tools/sch_edit_tool.cpp", "selToolMenu.AddMenu( makeSymbolUnitMenu( m_selectionTool )", "return true;", "selToolMenu.", &edit_titles);
        assert_eq!(tokens(&sch_tools::edit_entries()), edit, "edit");
        let inspection = conditional_menu("eeschema/tools/sch_inspection_tool.cpp", "CONDITIONAL_MENU& selToolMenu", "return true;", "selToolMenu.", &[]);
        assert_eq!(tokens(&sch_tools::inspection_entries()), inspection, "inspection");
        let point = conditional_menu("eeschema/tools/sch_point_editor.cpp", "auto& menu = m_selectionTool->GetToolMenu().GetMenu();", "return true;", "menu.", &[]);
        assert_eq!(tokens(&sch_tools::point_editor_entries()), point, "point editor");
        let table = conditional_menu("include/tool/edit_table_tool_base.h", "void addMenus( CONDITIONAL_MENU& selToolMenu )", "
    }", "selToolMenu.", &[]);
        assert_eq!(tokens(&sch_tools::table_entries()), table, "table");

        let all = schematic_menu();
        let transform = conditional_menu("eeschema/tools/sch_edit_tool.cpp", "menu->SetUntranslatedTitle( _HKI( \"Transform Selection\" ) );", "return menu;", "menu->", &[]);
        assert_eq!(tokens(&find_menu(&all, "Transform Selection").unwrap()), transform, "transform submenu");
        let attributes = conditional_menu("eeschema/tools/sch_edit_tool.cpp", "menu->SetUntranslatedTitle( _HKI( \"Attributes\" ) );", "return menu;", "menu->", &[]);
        assert_eq!(tokens(&find_menu(&all, "Attributes").unwrap()), attributes, "attributes submenu");
        let fields = conditional_menu("eeschema/tools/sch_edit_tool.cpp", "menu->SetUntranslatedTitle( _HKI( \"Edit Main Fields\" ) );", "return menu;", "menu->", &[]);
        assert_eq!(tokens(&find_menu(&all, "Edit Main Fields").unwrap()), fields, "edit fields submenu");
        let change = conditional_menu("eeschema/tools/sch_edit_tool.cpp", "menu->SetUntranslatedTitle( _HKI( \"Change To\" ) );", "return menu;", "menu->", &[]);
        assert_eq!(tokens(&find_menu(&all, "Change To").unwrap()), change, "change to submenu");
        let placement = conditional_menu("eeschema/tools/sch_align_tool.cpp", "m_alignMenu = new CONDITIONAL_MENU", "CONDITIONAL_MENU& selToolMenu", "m_alignMenu->", &[]);
        assert_eq!(tokens(&find_menu(&all, "Align").unwrap()), placement, "align submenu");
    }

    #[test]
    fn entries_keep_kicads_order() {
        let mut entries = Vec::new();
        for order in [1000, 1, -1, 1, -1, 150] {
            add(&mut entries, Kind::Separator, always, order);
        }
        let orders: Vec<i32> = entries.iter().map(|e| e.order).collect();
        assert_eq!(orders, vec![1, 1, 2, 4, 150, 1000]);
    }

    #[test]
    fn a_menu_that_acts_on_an_item_opens_beside_it_or_else_above_or_below() {
        let menu = |clear: [f32; 4]| Menu { at: [clear[0], clear[3]], rows: Vec::new(), open: None, open_sub: None, clear: Some(clear) };
        let row = [1130.0, 170.0, 1426.0, 194.0];
        assert_eq!(placement(&menu(row), [1440.0, 900.0], 240.0, 300.0), [1130.0 - 6.0 - 240.0, 170.0]);
        let left = [20.0, 170.0, 316.0, 194.0];
        assert_eq!(placement(&menu(left), [1440.0, 900.0], 240.0, 300.0), [316.0 + 6.0, 170.0]);
        let narrow = [4.0, 600.0, 300.0, 624.0];
        assert_eq!(placement(&menu(narrow), [320.0, 900.0], 240.0, 300.0), [4.0, 600.0 - 6.0 - 300.0]);
        let plain = Menu { at: [10.0, 20.0], rows: Vec::new(), open: None, open_sub: None, clear: None };
        assert_eq!(placement(&plain, [1440.0, 900.0], 240.0, 300.0), [10.0, 20.0]);
    }

    #[test]
    fn the_microwave_entries_of_the_board_menu_open_the_form_of_their_command_and_adding_places_a_footprint() {
        let path = std::path::Path::new("D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro");
        if !path.is_file() {
            return;
        }
        let mut s = State::blank();
        s.install(crate::shell::open::open(path, s.look(), None).unwrap());
        s.set_view(View::Board);
        let footprints = |s: &State| s.engine.as_ref().unwrap().design().pcb().footprints.len();
        let entries = [
            ("pcbnew.MicrowaveTool.createGap", "board.add_microwave_gap", "size"),
            ("pcbnew.MicrowaveTool.createStub", "board.add_microwave_stub", "size"),
            ("pcbnew.MicrowaveTool.createStubArc", "board.add_microwave_stub_arc", "angle"),
            ("pcbnew.MicrowaveTool.createFunctionShape", "board.add_microwave_polygon", "file"),
            ("pcbnew.MicrowaveTool.createLine", "board.add_microwave_inductor", "length"),
        ];
        for (action, command, field) in entries {
            let Some(Target::Engine(name)) = target_of(&s, action) else { panic!("{action} has no command in the board editor") };
            assert_eq!(name, command);
            pick(&mut s, &Pick::Run(Target::Engine(name)), &mut rune::Tx::default());
            let form = s.palette.form.as_ref().unwrap_or_else(|| panic!("{action} opens a form"));
            assert!(form.fields.iter().any(|f| f.def.name == field), "{command} asks for {field}");
        }
        let before = footprints(&s);
        pick(&mut s, &Pick::Run(Target::Engine("board.add_microwave_gap")), &mut rune::Tx::default());
        let form = s.palette.form.as_mut().expect("the form of the gap");
        form.fill("at", "10, 10");
        form.fill("size", "300000");
        crate::shell::palette::form::check(&mut s);
        let outcome = match &s.palette.form.as_ref().unwrap().outcome {
            crate::shell::palette::form::Outcome::Missing(names) => format!("missing {names:?}"),
            crate::shell::palette::form::Outcome::Preview(_) => "preview".to_owned(),
            crate::shell::palette::form::Outcome::Ready(text) => format!("ready {text}"),
            crate::shell::palette::form::Outcome::Invalid => format!("invalid {:?}", s.palette.form.as_ref().unwrap().fields.iter().map(|f| (f.def.name, f.error.clone())).collect::<Vec<_>>()),
            crate::shell::palette::form::Outcome::Failed(text) => format!("failed {text}"),
        };
        assert_eq!(outcome, "preview");
        crate::shell::palette::form::apply(&mut s);
        assert_eq!(footprints(&s), before + 1, "the form adds the gap");
    }
}
