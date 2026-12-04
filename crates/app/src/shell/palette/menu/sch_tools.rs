// Port of KiCad 10.0.8 eeschema/tools/sch_selection_tool.cpp (SCH_SELECTION_TOOL::Init), sch_move_tool.cpp, sch_align_tool.cpp, sch_edit_tool.cpp (SCH_EDIT_TOOL::Init), sch_line_wire_bus_tool.cpp, sch_inspection_tool.cpp, sch_point_editor.cpp and include/tool/edit_table_tool_base.h (EDIT_TABLE_TOOL_BASE::addMenus): the entries that each tool adds to the context menu of the selection tool of the schematic editor.

use std::collections::HashSet;

use kelvin_engine::geom::V2;
use kelvin_engine::kiid::Kiid;
use kelvin_engine::sch::items::LineLayer;
use kelvin_engine::sch::label::LabelKind;
use kelvin_engine::sch::lib_symbol::PowerKind;
use kelvin_engine::sch::screen::SchItem;
use kelvin_engine::sch::shape::ShapeKind;
use kelvin_engine::sch::symbol_editor::pin_table::{get_body_style_description, get_unit_display_name};

use super::{Condition, Entry, Kind, Pick, Row, always, below_root_sheet, more_than_one, not_empty, tool_active};
use crate::shell::confirm;
use crate::shell::tools::{self, SheetDrawKind};
use crate::shell::{State, View};

#[derive(Clone, Copy, PartialEq, Eq)]
enum St {
    Symbol,
    SymbolPin,
    SheetPin,
    Wire,
    Bus,
    GraphicLine,
    Junction,
    BusEntry,
    Label,
    GlobalLabel,
    HierLabel,
    Directive,
    Text,
    TextBox,
    Table,
    TableCell,
    Sheet,
    Group,
    Shape,
    Bitmap,
    NoConnect,
    RuleArea,
}

#[derive(Clone, Copy)]
struct Part {
    ty: St,
    power: bool,
    multi_unit: bool,
    multi_body: bool,
}

#[derive(Clone, Copy)]
enum Pat {
    Ty(St),
    AnyLine,
    PowerSymbol,
    AnyLabel,
}

impl Pat {
    fn matches(self, part: &Part) -> bool {
        match self {
            Pat::Ty(ty) => part.ty == ty,
            Pat::AnyLine => matches!(part.ty, St::Wire | St::Bus | St::GraphicLine),
            Pat::PowerSymbol => part.ty == St::Symbol && part.power,
            Pat::AnyLabel => matches!(part.ty, St::Label | St::GlobalLabel | St::HierLabel | St::Directive),
        }
    }
}

use Pat::{AnyLabel, AnyLine, PowerSymbol, Ty};

const WIRE_OR_BUS: [Pat; 2] = [Ty(St::Wire), Ty(St::Bus)];
const CONNECTED: [Pat; 10] = [
    PowerSymbol,
    Ty(St::Wire),
    Ty(St::Bus),
    Ty(St::BusEntry),
    Ty(St::Label),
    Ty(St::HierLabel),
    Ty(St::GlobalLabel),
    Ty(St::SheetPin),
    Ty(St::Directive),
    Ty(St::Junction),
];
const EXPANDABLE: [Pat; 12] = [
    Ty(St::NoConnect),
    Ty(St::Symbol),
    Ty(St::Wire),
    Ty(St::Bus),
    Ty(St::BusEntry),
    Ty(St::Label),
    Ty(St::HierLabel),
    Ty(St::GlobalLabel),
    Ty(St::SheetPin),
    Ty(St::Directive),
    Ty(St::Junction),
    Ty(St::GraphicLine),
];
const ATTRIBUTE_TYPES: [Pat; 3] = [Ty(St::Symbol), Ty(St::Sheet), Ty(St::RuleArea)];
const SWAPPABLE: [Pat; 11] = [
    Ty(St::Shape),
    Ty(St::RuleArea),
    Ty(St::Text),
    Ty(St::TextBox),
    AnyLabel,
    Ty(St::SheetPin),
    Ty(St::Symbol),
    Ty(St::Sheet),
    Ty(St::Bitmap),
    Ty(St::Junction),
    Ty(St::NoConnect),
];
const ALL_TEXT: [Pat; 6] = [Ty(St::Label), Ty(St::Directive), Ty(St::GlobalLabel), Ty(St::HierLabel), Ty(St::Text), Ty(St::TextBox)];
const CAN_COPY_TEXT: [Pat; 6] = [Ty(St::Text), Ty(St::TextBox), AnyLabel, Ty(St::SheetPin), Ty(St::Table), Ty(St::TableCell)];

fn parts(s: &State) -> Vec<Part> {
    if s.ui.view != View::Schematic {
        return Vec::new();
    }
    let (Some(sheets), Some(schematic)) = (s.sheets.as_ref(), s.engine.as_ref().and_then(|engine| engine.design().schematic.as_ref())) else { return Vec::new() };
    let screen = sheets.screen(schematic);
    let wanted: HashSet<Kiid> = s.shown_selection().into_iter().collect();
    let mut found = Vec::new();
    let plain = |ty| Part { ty, power: false, multi_unit: false, multi_body: false };
    for item in &screen.items {
        if let SchItem::Symbol(symbol) = item {
            found.extend(symbol.pins.iter().filter(|pin| wanted.contains(&pin.uuid)).map(|_| plain(St::SymbolPin)));
        }
        match item {
            SchItem::Sheet(sheet) => {
                if wanted.contains(&sheet.uuid) {
                    found.push(plain(St::Sheet));
                }
                found.extend(sheet.pins.iter().filter(|pin| wanted.contains(&pin.uuid)).map(|_| plain(St::SheetPin)));
            }
            SchItem::Table(table) => {
                if wanted.contains(&item.uuid()) {
                    found.push(plain(St::Table));
                }
                found.extend(table.cells.iter().filter(|cell| wanted.contains(&cell.uuid)).map(|_| plain(St::TableCell)));
            }
            _ if !wanted.contains(&item.uuid()) => {}
            SchItem::Symbol(symbol) => {
                let lib = screen.lib_symbols.get(&symbol.sch_symbol_library_name());
                found.push(Part {
                    ty: St::Symbol,
                    power: lib.is_some_and(|lib| lib.power != PowerKind::Normal),
                    multi_unit: lib.is_some_and(|lib| lib.unit_count >= 2),
                    multi_body: lib.is_some_and(|lib| lib.is_multi_body_style()),
                });
            }
            SchItem::Line(line) => found.push(plain(match line.layer {
                LineLayer::Wire => St::Wire,
                LineLayer::Bus => St::Bus,
                LineLayer::Notes => St::GraphicLine,
            })),
            SchItem::Label(label) => found.push(plain(match label.kind {
                LabelKind::Local => St::Label,
                LabelKind::Global => St::GlobalLabel,
                LabelKind::Hierarchical => St::HierLabel,
                LabelKind::Directive => St::Directive,
            })),
            SchItem::Junction(_) => found.push(plain(St::Junction)),
            SchItem::BusEntry(_) => found.push(plain(St::BusEntry)),
            SchItem::Text(_) => found.push(plain(St::Text)),
            SchItem::TextBox(_) => found.push(plain(St::TextBox)),
            SchItem::Group(_) => found.push(plain(St::Group)),
            SchItem::Shape(_) => found.push(plain(St::Shape)),
            SchItem::Bitmap(_) => found.push(plain(St::Bitmap)),
            SchItem::NoConnect(_) => found.push(plain(St::NoConnect)),
            SchItem::RuleArea(_) => found.push(plain(St::RuleArea)),
        }
    }
    found
}

fn only(s: &State, types: &[Pat]) -> bool {
    let found = parts(s);
    !found.is_empty() && found.len() == s.shown_selection().len() && found.iter().all(|part| types.iter().any(|pat| pat.matches(part)))
}

fn has(s: &State, types: &[Pat]) -> bool {
    parts(s).iter().any(|part| types.iter().any(|pat| pat.matches(part)))
}

fn count(s: &State, n: usize) -> bool {
    s.shown_selection().len() == n
}

fn idle(s: &State) -> bool {
    !tool_active(s)
}

fn never(_: &State) -> bool {
    false
}

fn empty_selection(s: &State) -> bool {
    s.shown_selection().is_empty()
}

fn idle_selection(s: &State) -> bool {
    not_empty(s) && idle(s)
}

fn group_enter(s: &State) -> bool {
    s.selected_group().is_some()
}

fn in_group(s: &State) -> bool {
    s.entered_group().is_some()
}

fn have_highlight_idle(s: &State) -> bool {
    s.sheets.as_ref().is_some_and(|sheets| !sheets.highlighted.is_empty()) && idle(s)
}

fn expandable_idle(s: &State) -> bool {
    not_empty(s) && has(s, &EXPANDABLE) && idle(s)
}

fn table_cell_selection(s: &State) -> bool {
    only(s, &[Ty(St::TableCell)])
}

fn selected_table_cells(s: &State) -> Vec<(i32, i32, i32, i32)> {
    let selected = s.shown_selection();
    let (Some(sheets), Some(schematic)) = (s.sheets.as_ref(), s.engine.as_ref().and_then(|engine| engine.design().schematic.as_ref())) else { return Vec::new() };
    let mut cells = Vec::new();
    for item in &sheets.screen(schematic).items {
        let SchItem::Table(table) = item else { continue };
        for (index, cell) in table.cells.iter().enumerate().filter(|(_, cell)| selected.contains(&cell.uuid)) {
            let (column_span, row_span) = cell.span.unwrap_or((1, 1));
            cells.push((index as i32 % table.column_count.max(1), index as i32 / table.column_count.max(1), column_span, row_span));
        }
    }
    cells
}

fn cell_block_selection(s: &State) -> bool {
    let cells = selected_table_cells(s);
    if cells.len() < 2 {
        return false;
    }
    let column_min = cells.iter().map(|cell| cell.0).min().unwrap_or(0);
    let column_max = cells.iter().map(|cell| cell.0 + cell.2).max().unwrap_or(0);
    let row_min = cells.iter().map(|cell| cell.1).min().unwrap_or(0);
    let row_max = cells.iter().map(|cell| cell.1 + cell.3).max().unwrap_or(0);
    cells.iter().map(|cell| cell.2 * cell.3).sum::<i32>() == (column_max - column_min) * (row_max - row_min)
}

fn table_cell_block(s: &State) -> bool {
    table_cell_selection(s) && cell_block_selection(s)
}

fn table_cell_merged(s: &State) -> bool {
    table_cell_selection(s) && selected_table_cells(s).iter().any(|cell| cell.2 > 1 || cell.3 > 1)
}

fn table_cell_idle(s: &State) -> bool {
    table_cell_selection(s) && idle(s)
}

fn editing_schematic(s: &State) -> bool {
    s.ui.view == View::Schematic
}

fn draw_wire(s: &State) -> bool {
    editing_schematic(s) && empty_selection(s)
}

fn sheet_selection(s: &State) -> bool {
    count(s, 1) && only(s, &[Ty(St::Sheet)])
}

fn sheet_idle(s: &State) -> bool {
    sheet_selection(s) && idle(s)
}

fn sheet_has_undefined_pins(s: &State) -> bool {
    let (Some(design), Some(sheets)) = (s.engine.as_ref().map(|engine| engine.design()), s.sheets.as_ref()) else { return false };
    let selection = s.shown_selection();
    let (Some(schematic), [id]) = (design.schematic.as_ref(), selection.as_slice()) else { return false };
    crate::shell::sheets::sheet_has_undefined_pins(schematic, sheets, *id)
}

fn cross_probing_idle(s: &State) -> bool {
    not_empty(s) && has(s, &[Ty(St::Symbol), Ty(St::Sheet)]) && editing_schematic(s) && idle(s)
}

fn wire_or_bus_idle(s: &State) -> bool {
    count(s, 1) && only(s, &WIRE_OR_BUS) && idle(s)
}

fn lines_idle(s: &State) -> bool {
    not_empty(s) && only(s, &[AnyLine]) && idle(s)
}

fn connected_idle(s: &State) -> bool {
    not_empty(s) && only(s, &CONNECTED) && idle(s)
}

fn edit_page_number(s: &State) -> bool {
    editing_schematic(s) && count(s, 1) && only(s, &[Ty(St::Sheet)])
}

fn bus_selection_idle(s: &State) -> bool {
    not_empty(s) && only(s, &[Ty(St::Bus)]) && idle(s)
}

fn move_condition(s: &State) -> bool {
    not_empty(s)
}

fn can_align(s: &State) -> bool {
    more_than_one(s)
}

fn orient(s: &State) -> bool {
    not_empty(s)
}

fn attribute_types(s: &State) -> bool {
    has(s, &ATTRIBUTE_TYPES)
}

fn with_position_files(s: &State) -> bool {
    has(s, &[Ty(St::Symbol)])
}

fn swap_selection(s: &State) -> bool {
    only(s, &SWAPPABLE) && more_than_one(s)
}

fn properties(s: &State) -> bool {
    let found = parts(s);
    let Some(first) = found.first() else { return false };
    match first.ty {
        St::Symbol | St::Sheet | St::SheetPin | St::Text | St::TextBox | St::Table | St::TableCell | St::Label | St::GlobalLabel | St::HierLabel | St::Directive | St::RuleArea | St::Shape | St::Bitmap | St::Group => count(s, 1),
        St::Wire | St::Bus | St::GraphicLine | St::BusEntry | St::Junction => found.iter().all(|part| part.ty == St::GraphicLine) || found.iter().all(|part| part.ty == St::Junction) || found.iter().all(|part| matches!(part.ty, St::Wire | St::Bus | St::BusEntry | St::Junction)),
        St::NoConnect | St::SymbolPin => false,
    }
}

const PINS: [Pat; 1] = [Ty(St::SymbolPin)];
const PINS_OR_SHEET_PINS: [Pat; 2] = [Ty(St::SymbolPin), Ty(St::SheetPin)];

fn multiple_pins_idle(s: &State) -> bool {
    more_than_one(s) && only(s, &PINS) && editing_schematic(s) && idle(s)
}

fn swap_pins_allowed(s: &State) -> bool {
    multiple_pins_idle(s) && s.ui.eeschema.input_allow_unconstrained_pin_swaps
}

fn all_pins_or_sheet_pins(s: &State) -> bool {
    only(s, &PINS_OR_SHEET_PINS)
}

fn selected_symbol_pin(s: &State) -> Option<(&kelvin_engine::sch::symbol::Symbol, &kelvin_engine::sch::symbol::SymbolPin, &kelvin_engine::sch::lib_symbol::Pin)> {
    use kelvin_engine::sch::lib_symbol::LibItem;
    let [id] = s.shown_selection()[..] else { return None };
    let schematic = s.engine.as_ref()?.design().schematic.as_ref()?;
    let screen = s.sheets.as_ref()?.screen(schematic);
    screen.items.iter().find_map(|item| {
        let SchItem::Symbol(symbol) = item else { return None };
        let pin = symbol.pins.iter().find(|pin| pin.uuid == id)?;
        let lib = screen.lib_symbols.get(&symbol.sch_symbol_library_name())?;
        match lib.items.get(pin.lib_pin?)? {
            LibItem::Pin(lib_pin) => Some((symbol, pin, lib_pin)),
            _ => None,
        }
    })
}

fn single_multi_function_pin(s: &State) -> bool {
    selected_symbol_pin(s).is_some_and(|(_, _, lib_pin)| !lib_pin.alternates.is_empty())
}

fn pin_function_rows(s: &State) -> Vec<Row> {
    let Some((symbol, pin, lib_pin)) = selected_symbol_pin(s) else { return Vec::new() };
    let id = symbol.uuid;
    let on_default = pin.alt.is_empty() || pin.alt == lib_pin.name;
    let mut rows = vec![choice(lib_pin.name.clone(), Pick::PinAlt(id, pin.number.clone(), lib_pin.name.clone()), Some(on_default))];
    for name in lib_pin.alternates.keys().filter(|name| **name != lib_pin.name) {
        rows.push(choice(name.clone(), Pick::PinAlt(id, pin.number.clone(), name.clone()), Some(*name == pin.alt)));
    }
    rows
}

fn pin_helper_rows(_: &State) -> Vec<Row> {
    [("Wire", "wire"), ("No Connect", "no_connect"), ("Net Label", "label"), ("Hierarchical Label", "hierarchical_label"), ("Global Label", "global_label")]
        .into_iter()
        .map(|(label, kind)| choice(label.to_string(), Pick::PinHelper(kind), None))
        .collect()
}

fn single_symbol(s: &State) -> bool {
    count(s, 1) && parts(s).first().is_some_and(|part| part.ty == St::Symbol && !part.power)
}

fn single_symbol_or_power(s: &State) -> bool {
    count(s, 1) && has(s, &[Ty(St::Symbol)])
}

fn single_symbol_idle(s: &State) -> bool {
    single_symbol_or_power(s) && idle(s)
}

fn multiple_symbols(s: &State) -> bool {
    more_than_one(s) && only(s, &[Ty(St::Symbol)])
}

fn single_multi_unit(s: &State) -> bool {
    count(s, 1) && parts(s).first().is_some_and(|part| part.multi_unit)
}

fn single_multi_body(s: &State) -> bool {
    count(s, 1) && parts(s).first().is_some_and(|part| part.multi_body)
}

fn autoplace(s: &State) -> bool {
    has(s, &[Ty(St::Symbol), Ty(St::Sheet), AnyLabel])
}

fn text_change_one(types: &'static [Pat]) -> impl Fn(&State) -> bool {
    move |s| (count(s, 1) && only(s, types)) || (more_than_one(s) && only(s, &ALL_TEXT))
}

fn to_change(s: &State) -> bool {
    only(s, &ALL_TEXT)
}

fn to_label(s: &State) -> bool {
    text_change_one(&[Ty(St::Directive), Ty(St::GlobalLabel), Ty(St::HierLabel), Ty(St::Text), Ty(St::TextBox)])(s)
}

fn to_class_label(s: &State) -> bool {
    text_change_one(&[Ty(St::Label), Ty(St::HierLabel), Ty(St::GlobalLabel), Ty(St::Text), Ty(St::TextBox)])(s)
}

fn to_hier_label(s: &State) -> bool {
    text_change_one(&[Ty(St::Label), Ty(St::Directive), Ty(St::GlobalLabel), Ty(St::Text), Ty(St::TextBox)])(s)
}

fn to_global_label(s: &State) -> bool {
    text_change_one(&[Ty(St::Label), Ty(St::Directive), Ty(St::HierLabel), Ty(St::Text), Ty(St::TextBox)])(s)
}

fn to_text(s: &State) -> bool {
    text_change_one(&[Ty(St::Label), Ty(St::Directive), Ty(St::GlobalLabel), Ty(St::HierLabel), Ty(St::TextBox)])(s)
}

fn to_text_box(s: &State) -> bool {
    text_change_one(&[Ty(St::Label), Ty(St::Directive), Ty(St::GlobalLabel), Ty(St::HierLabel), Ty(St::Text)])(s)
}

fn can_copy_text(s: &State) -> bool {
    only(s, &CAN_COPY_TEXT) && idle(s) && not_empty(s)
}

fn paste_idle(s: &State) -> bool {
    idle(s)
}

fn push(entries: &mut Vec<Entry>, kind: Kind, condition: Condition, order: i32) {
    entries.push(Entry { kind, condition, order });
}

pub(super) fn selection_tool_entries() -> Vec<Entry> {
    use Kind::*;
    let mut e = Vec::new();
    push(&mut e, Action("common.Interactive.groupEnter"), group_enter, 1);
    push(&mut e, Action("common.Interactive.groupLeave"), in_group, 1);
    push(&mut e, Action("eeschema.InteractiveDrawing.placeLinkedDesignBlock"), group_enter, 1);
    push(&mut e, Action("eeschema.InteractiveDrawing.saveToLinkedDesignBlock"), group_enter, 1);
    push(&mut e, Action("eeschema.EditorControl.clearHighlight"), have_highlight_idle, 1);
    push(&mut e, Separator, have_highlight_idle, 1);
    push(&mut e, Action("eeschema.InteractiveSelection.SelectConnection"), expandable_idle, 2);
    push(&mut e, Action("common.InteractiveSelection.SelectColumns"), table_cell_idle, 2);
    push(&mut e, Action("common.InteractiveSelection.Rows"), table_cell_idle, 2);
    push(&mut e, Action("common.InteractiveSelection.SelectTable"), table_cell_idle, 2);
    push(&mut e, Separator, always, 100);
    push(&mut e, Action("eeschema.InteractiveDrawingLineWireBus.drawWires"), draw_wire, 100);
    push(&mut e, Action("eeschema.InteractiveDrawingLineWireBus.drawBuses"), draw_wire, 100);
    push(&mut e, Separator, always, 100);
    push(&mut e, Action("common.Interactive.finish"), never, 100);
    push(&mut e, Action("eeschema.NavigateTool.enterSheet"), sheet_idle, 150);
    push(&mut e, Action("eeschema.EditorControl.selectOnPCB"), cross_probing_idle, 150);
    push(&mut e, Action("eeschema.NavigateTool.leaveSheet"), below_root_sheet, 150);
    push(&mut e, Separator, always, 200);
    for (name, condition) in [
        ("eeschema.InteractiveDrawing.placeJunction", wire_or_bus_idle as Condition),
        ("eeschema.InteractiveDrawing.placeLabel", wire_or_bus_idle),
        ("eeschema.InteractiveDrawing.placeClassLabel", wire_or_bus_idle),
        ("eeschema.InteractiveDrawing.placeGlobalLabel", wire_or_bus_idle),
        ("eeschema.InteractiveDrawing.placeHierarchicalLabel", wire_or_bus_idle),
        ("eeschema.InteractiveEdit.breakWire", lines_idle),
        ("eeschema.InteractiveEdit.slice", lines_idle),
        ("eeschema.InteractiveDrawing.placeSheetPin", sheet_idle),
        ("eeschema.InteractiveDrawing.autoplaceAllSheetPins", sheet_idle),
        ("eeschema.InteractiveDrawing.syncSheetPins", sheet_idle),
        ("eeschema.InteractiveEdit.swapPinLabels", multiple_pins_idle),
        ("eeschema.InteractiveEdit.swapUnitLabels", multiple_units_idle),
        ("eeschema.InteractiveEdit.swapPins", swap_pins_allowed),
        ("eeschema.InteractiveEdit.assignNetclass", connected_idle),
        ("eeschema.InteractiveEdit.findNetInInspector", connected_idle),
        ("eeschema.EditorControl.editPageNumber", edit_page_number),
    ] {
        push(&mut e, Action(name), condition, 250);
    }
    push(&mut e, Separator, always, 400);
    push(&mut e, Action("eeschema.InteractiveEdit.symbolProperties"), never, 400);
    push(&mut e, Action("eeschema.InteractiveEdit.pinTable"), never, 400);
    push(&mut e, Separator, always, 1000);
    push(&mut e, Separator, always, 1000);
    push(&mut e, Zoom, always, 1000);
    push(&mut e, Grid, always, 1000);
    e
}

fn wire_tool_kind(s: &State) -> Option<SheetDrawKind> {
    tools::sheet_drawing_kind(s).filter(|kind| matches!(kind, SheetDrawKind::Wire | SheetDrawKind::Bus | SheetDrawKind::Line))
}

fn wire_tool_idle(s: &State) -> bool {
    !tools::sheet_drawing(s)
}

fn wire_or_bus_tool_idle(s: &State) -> bool {
    matches!(wire_tool_kind(s), Some(SheetDrawKind::Wire | SheetDrawKind::Bus)) && wire_tool_idle(s)
}

fn line_tool_idle(s: &State) -> bool {
    wire_tool_kind(s) == Some(SheetDrawKind::Line) && wire_tool_idle(s)
}

fn wire_or_line_tool_idle(s: &State) -> bool {
    wire_tool_kind(s).is_some() && wire_tool_idle(s)
}

fn drawing_line_wire_or_bus(s: &State) -> bool {
    wire_tool_kind(s).is_some() && tools::sheet_drawing(s)
}

fn wire_tool_highlight(s: &State) -> bool {
    s.sheets.as_ref().is_some_and(|sheets| !sheets.highlighted.is_empty()) && wire_tool_idle(s)
}

pub(in crate::shell) fn is_wire_tool(s: &State) -> bool {
    wire_tool_kind(s).is_some()
}

pub(in crate::shell) fn is_sheet_tool(s: &State) -> bool {
    tools::sheet_drawing_kind(s).is_some()
}

pub(in crate::shell) fn is_other_tool(s: &State) -> bool {
    matches!(s.tools.active, Some(tools::Active::Move(_) | tools::Active::Delete | tools::Active::Probe | tools::Active::HighlightNets | tools::Active::InspectPick(_)))
}

fn finishing(s: &State) -> bool {
    tools::finishing_tool(s)
}

pub(super) fn tool_base_entries() -> Vec<Entry> {
    use Kind::*;
    let mut e = Vec::new();
    push(&mut e, CancelTool, always, 1);
    push(&mut e, Separator, always, 1);
    push(&mut e, Separator, always, 1000);
    push(&mut e, Zoom, always, 1000);
    push(&mut e, Grid, always, 1000);
    e
}

pub(super) fn symbol_tool_entries() -> Vec<Entry> {
    let mut e = Vec::new();
    push(&mut e, Kind::Action("common.Interactive.finish"), finishing, 2);
    e
}

fn rule_area_tool(s: &State) -> bool {
    tools::sheet_drawing_kind(s) == Some(SheetDrawKind::RuleArea)
}

pub(super) fn drawing_tool_entries() -> Vec<Entry> {
    use Kind::*;
    let mut e = Vec::new();
    push(&mut e, Action("eeschema.NavigateTool.leaveSheet"), below_root_sheet, 150);
    push(&mut e, Action("eeschema.InteractiveDrawing.closeOutline"), rule_area_tool, 200);
    push(&mut e, Action("eeschema.InteractiveDrawing.deleteLastPoint"), rule_area_tool, 200);
    e
}

pub(super) fn wire_tool_entries() -> Vec<Entry> {
    use Kind::*;
    let mut e = Vec::new();
    push(&mut e, Action("eeschema.EditorControl.clearHighlight"), wire_tool_highlight, 1);
    push(&mut e, Separator, wire_tool_highlight, 1);
    push(&mut e, Separator, always, 10);
    push(&mut e, Action("eeschema.InteractiveDrawingLineWireBus.drawWires"), wire_or_bus_tool_idle, 10);
    push(&mut e, Action("eeschema.InteractiveDrawingLineWireBus.drawBuses"), wire_or_bus_tool_idle, 10);
    push(&mut e, Action("eeschema.InteractiveDrawingLineWireBus.drawLines"), line_tool_idle, 10);
    push(&mut e, Action("eeschema.InteractiveDrawingLineWireBus.undoLastSegment"), always, 10);
    push(&mut e, Action("eeschema.InteractiveDrawingLineWireBus.switchPosture"), always, 10);
    push(&mut e, Action("common.Interactive.finish"), drawing_line_wire_or_bus, 10);
    push(&mut e, Listed("Unfold from Bus", |_| Vec::new()), wire_tool_idle, 10);
    push(&mut e, Separator, always, 100);
    for name in [
        "eeschema.InteractiveDrawing.placeJunction",
        "eeschema.InteractiveDrawing.placeLabel",
        "eeschema.InteractiveDrawing.placeClassLabel",
        "eeschema.InteractiveDrawing.placeGlobalLabel",
        "eeschema.InteractiveDrawing.placeHierarchicalLabel",
        "eeschema.InteractiveEdit.breakWire",
    ] {
        push(&mut e, Action(name), wire_or_bus_tool_idle, 100);
    }
    push(&mut e, Action("eeschema.InteractiveEdit.slice"), wire_or_line_tool_idle, 100);
    push(&mut e, Action("eeschema.NavigateTool.leaveSheet"), below_root_sheet, 150);
    push(&mut e, Separator, always, 200);
    push(&mut e, Action("eeschema.InteractiveSelection.SelectNode"), wire_or_bus_tool_idle, 200);
    push(&mut e, Action("eeschema.InteractiveSelection.SelectConnection"), wire_or_bus_tool_idle, 200);
    e
}

pub(super) fn bus_unfold_entries() -> Vec<Entry> {
    vec![Entry { kind: Kind::Submenu("Unfold from Bus", Vec::new), condition: bus_selection_idle, order: 100 }]
}

pub(super) fn move_entries() -> Vec<Entry> {
    use Kind::*;
    let mut e = Vec::new();
    for name in ["eeschema.InteractiveMove.move", "eeschema.InteractiveMove.drag", "eeschema.AlignToGrid"] {
        push(&mut e, Action(name), move_condition, 150);
    }
    e
}

fn align_menu_entries() -> Vec<Entry> {
    use Kind::*;
    let mut e = Vec::new();
    for name in ["eeschema.Align.alignLeft", "eeschema.Align.alignCenterX", "eeschema.Align.alignRight"] {
        push(&mut e, Action(name), can_align, -1);
    }
    push(&mut e, Separator, can_align, -1);
    for name in ["eeschema.Align.alignTop", "eeschema.Align.alignCenterY", "eeschema.Align.alignBottom"] {
        push(&mut e, Action(name), can_align, -1);
    }
    e
}

pub(super) fn align_entries() -> Vec<Entry> {
    vec![Entry { kind: Kind::Submenu("Align", align_menu_entries), condition: more_than_one, order: 100 }]
}

fn transform_entries() -> Vec<Entry> {
    let mut e = Vec::new();
    for name in ["eeschema.InteractiveEdit.rotateCCW", "eeschema.InteractiveEdit.rotateCW", "eeschema.InteractiveEdit.mirrorV", "eeschema.InteractiveEdit.mirrorH"] {
        push(&mut e, Kind::Action(name), orient, -1);
    }
    e
}

fn attribute_entries() -> Vec<Entry> {
    use Kind::*;
    let mut e = Vec::new();
    push(&mut e, Action("eeschema.EditorControl.setExcludeFromSimulation"), always, -1);
    push(&mut e, Action("eeschema.EditorControl.setExcludeFromBOM"), always, -1);
    push(&mut e, Action("eeschema.EditorControl.setExcludeFromBoard"), always, -1);
    push(&mut e, Action("eeschema.EditorControl.setExcludeFromPosFiles"), with_position_files, -1);
    push(&mut e, Action("eeschema.EditorControl.setDNP"), always, -1);
    e
}

fn main_field_entries() -> Vec<Entry> {
    let mut e = Vec::new();
    for name in ["eeschema.InteractiveEdit.editReference", "eeschema.InteractiveEdit.editValue", "eeschema.InteractiveEdit.editFootprint"] {
        push(&mut e, Kind::Action(name), single_symbol, 200);
    }
    e
}

fn change_to_entries() -> Vec<Entry> {
    let mut e = Vec::new();
    for (name, condition) in [
        ("eeschema.InteractiveEdit.toLabel", to_label as Condition),
        ("eeschema.InteractiveEdit.toCLabel", to_class_label),
        ("eeschema.InteractiveEdit.toHLabel", to_hier_label),
        ("eeschema.InteractiveEdit.toGLabel", to_global_label),
        ("eeschema.InteractiveEdit.toText", to_text),
        ("eeschema.InteractiveEdit.toTextBox", to_text_box),
    ] {
        push(&mut e, Kind::Action(name), condition, -1);
    }
    e
}

pub(in crate::shell) fn same_symbol_multi_unit_selection(s: &State) -> Vec<Kiid> {
    let selected = s.shown_selection();
    let (Some(sheets), Some(schematic)) = (s.sheets.as_ref(), s.engine.as_ref().and_then(|engine| engine.design().schematic.as_ref())) else { return Vec::new() };
    if s.ui.view != View::Schematic || selected.len() < 2 {
        return Vec::new();
    }
    let screen = sheets.screen(schematic);
    let path = &schematic.hierarchy[sheets.current].path;
    let mut units: Vec<(i32, Kiid)> = Vec::new();
    let mut first: Option<(String, &kelvin_engine::sch::common::LibId, usize)> = None;
    for id in &selected {
        let Some(SchItem::Symbol(symbol)) = screen.items.iter().find(|item| item.uuid() == *id) else { return Vec::new() };
        if screen.lib_symbols.get(&symbol.sch_symbol_library_name()).is_none_or(|lib| lib.unit_count < 2) {
            return Vec::new();
        }
        let identity = (kelvin_engine::sch::annotate::symbol_ref(symbol, path), &symbol.lib_id, symbol.pins.len());
        if first.as_ref().is_some_and(|first| *first != identity) {
            return Vec::new();
        }
        first = Some(identity);
        units.push((symbol.unit, *id));
    }
    units.sort();
    units.into_iter().map(|(_, id)| id).collect()
}

fn multiple_units_idle(s: &State) -> bool {
    !same_symbol_multi_unit_selection(s).is_empty() && editing_schematic(s) && idle(s)
}

fn selected_placed_symbol(s: &State) -> Option<(Kiid, &kelvin_engine::sch::symbol::Symbol, &kelvin_engine::sch::lib_symbol::LibSymbol)> {
    let (id, _) = crate::shell::tools::selected_symbol(s)?;
    let design = s.engine.as_ref()?.design();
    let schematic = design.schematic.as_ref()?;
    let screen = s.sheets.as_ref()?.screen(schematic);
    screen.items.iter().find_map(|item| match item {
        SchItem::Symbol(symbol) if symbol.uuid == id => Some((id, symbol, screen.lib_symbols.get(&symbol.sch_symbol_library_name())?)),
        _ => None,
    })
}

fn choice(label: String, pick: Pick, checked: Option<bool>) -> Row {
    Row::Item { label, keys: Vec::new(), pick, disabled: None, checked }
}

fn unit_rows(s: &State) -> Vec<Row> {
    let Some((id, symbol, lib)) = selected_placed_symbol(s) else { return Vec::new() };
    let missing = s.engine.as_ref().and_then(|engine| kelvin_engine::core::sch_symbol::unplaced_units_of_symbol(engine.design(), id)).unwrap_or_default();
    let mut rows: Vec<Row> = (1..=lib.unit_count)
        .map(|unit| {
            let mut label = get_unit_display_name(lib, unit, false);
            if !missing.contains(&unit) {
                label.push_str(" (already placed)");
            }
            choice(label, Pick::SymbolUnit(id, unit), Some(symbol.unit == unit))
        })
        .collect();
    if !missing.is_empty() {
        rows.push(Row::Separator);
        rows.extend(missing.iter().map(|&unit| choice(format!("Place unit {}", get_unit_display_name(lib, unit, false)), Pick::PlaceUnit(id, unit), None)));
    }
    rows
}

pub(super) fn select_unit(s: &mut State, id: Kiid, unit: i32) {
    let set_unit = move |s: &mut State, swap: bool| {
        s.engine_call(kelvin_engine::core::Call { command: "symbol.set_unit".into(), args: serde_json::json!({ "id": id.to_string(), "unit": unit, "swap": swap }) })
    };
    let other_sheet = s.engine.as_ref().and_then(|engine| kelvin_engine::core::sch_symbol::sheet_of_other_unit(engine.design(), id, unit));
    let (Some(other_sheet), Some((_, symbol, lib))) = (other_sheet, selected_placed_symbol(s)) else { return set_unit(s, false) };
    let target = get_unit_display_name(lib, unit, false);
    let current = get_unit_display_name(lib, symbol.unit, false);
    let message = format!("Symbol unit '{target}' is already placed (on sheet '{other_sheet}')");
    let dialog = confirm::Dialog::of_kind(confirm::Icon::Warning, &message, "Unit Already Placed", move |s, answer| match answer.reply {
        confirm::Reply::Yes => set_unit(s, true),
        confirm::Reply::No => set_unit(s, false),
        _ => {}
    })
    .buttons(&[(confirm::Reply::Yes, &format!("Swap '{target}' and '{current}'")), (confirm::Reply::No, &format!("Duplicate '{target}'")), (confirm::Reply::Cancel, "Cancel")], None);
    confirm::show(s, dialog);
}

fn body_style_rows(s: &State) -> Vec<Row> {
    let Some((id, symbol, lib)) = selected_placed_symbol(s) else { return Vec::new() };
    let styles: Vec<(i32, bool)> = if lib.demorgan {
        vec![(1, symbol.body_style == 1), (2, symbol.body_style != 1)]
    } else if lib.is_multi_body_style() {
        (1..=lib.body_style_count()).map(|style| (style, symbol.body_style == style)).collect()
    } else {
        Vec::new()
    };
    styles.into_iter().map(|(style, on)| choice(get_body_style_description(lib, style), Pick::SymbolBodyStyle(id, style), Some(on))).collect()
}

pub(super) fn edit_entries() -> Vec<Entry> {
    use Kind::*;
    let mut e = Vec::new();
    push(&mut e, Listed("Symbol Unit", unit_rows), single_multi_unit, 1);
    push(&mut e, Listed("Body Style", body_style_rows), single_multi_body, 1);
    push(&mut e, Listed("Pin Function", pin_function_rows), single_multi_function_pin, 1);
    push(&mut e, Listed("Pin Helpers", pin_helper_rows), all_pins_or_sheet_pins, 1);
    push(&mut e, Submenu("Transform Selection", transform_entries), orient, 200);
    push(&mut e, Submenu("Attributes", attribute_entries), attribute_types, 200);
    push(&mut e, Action("eeschema.InteractiveEdit.swap"), swap_selection, 200);
    push(&mut e, Action("eeschema.InteractiveEdit.properties"), properties, 200);
    push(&mut e, Submenu("Edit Main Fields", main_field_entries), single_symbol, 200);
    push(&mut e, Action("eeschema.InteractiveEdit.autoplaceFields"), autoplace, 200);
    push(&mut e, Action("eeschema.EditorControl.editWithSymbolEditor"), single_symbol_idle, 200);
    push(&mut e, Action("eeschema.InteractiveEdit.changeSymbol"), single_symbol_or_power, 200);
    push(&mut e, Action("eeschema.InteractiveEdit.updateSymbol"), single_symbol_or_power, 200);
    push(&mut e, Action("eeschema.InteractiveEdit.changeSymbols"), multiple_symbols, 200);
    push(&mut e, Action("eeschema.InteractiveEdit.updateSymbols"), multiple_symbols, 200);
    push(&mut e, Submenu("Change To", change_to_entries), to_change, 200);
    push(&mut e, Action("eeschema.InteractiveEdit.cleanupSheetPins"), sheet_has_undefined_pins, 250);
    push(&mut e, Separator, always, 300);
    push(&mut e, Action("common.Interactive.cut"), idle_selection, 300);
    push(&mut e, Action("common.Interactive.copy"), idle_selection, 300);
    push(&mut e, Action("common.Interactive.copyAsText"), can_copy_text, 300);
    push(&mut e, Action("common.Interactive.paste"), paste_idle, 300);
    push(&mut e, Action("common.Interactive.pasteSpecial"), paste_idle, 300);
    push(&mut e, Action("common.Interactive.delete"), not_empty, 300);
    push(&mut e, Action("common.Interactive.duplicate"), always, 300);
    push(&mut e, Separator, always, 400);
    push(&mut e, Action("common.Interactive.selectAll"), always, 400);
    push(&mut e, Action("common.Interactive.unselectAll"), always, 400);
    e
}

pub(super) fn inspection_entries() -> Vec<Entry> {
    vec![
        Entry { kind: Kind::Action("common.Checker.excludeMarker"), condition: never, order: 100 },
        Entry { kind: Kind::Action("common.Control.showDatasheet"), condition: single_symbol_idle_not_power, order: 220 },
    ]
}

fn single_symbol_idle_not_power(s: &State) -> bool {
    single_symbol(s) && idle(s)
}

pub(super) fn point_editor_entries() -> Vec<Entry> {
    vec![
        Entry { kind: Kind::Action("eeschema.PointEditor.addCorner"), condition: add_corner, order: -1 },
        Entry { kind: Kind::Action("eeschema.PointEditor.removeCorner"), condition: remove_corner, order: -1 },
        Entry { kind: Kind::Action("common.Interactive.cycleArcEditMode"), condition: arc_is_edited, order: -1 },
    ]
}

fn add_corner(s: &State) -> bool {
    count(s, 1) && s.shown_selection().first().is_some_and(|id| shape_of(s, *id).is_some_and(|kind| matches!(kind, ShapeKind::Poly)))
}

fn remove_corner(s: &State) -> bool {
    count(s, 1) && s.shown_selection().first().is_some_and(|id| polyline_corners(s, *id).is_some_and(|corners| corners > 2)) && tools::corner_under_pointer(s).is_some()
}

fn polyline_corners(s: &State, id: Kiid) -> Option<usize> {
    let schematic = s.engine.as_ref()?.design().schematic.as_ref()?;
    s.sheets.as_ref()?.screen(schematic).items.iter().find_map(|item| match item {
        SchItem::Shape(shape) if shape.uuid == id && shape.kind == ShapeKind::Poly => Some(shape.points.len()),
        _ => None,
    })
}

fn arc_is_edited(s: &State) -> bool {
    count(s, 1) && s.shown_selection().first().is_some_and(|id| shape_of(s, *id).is_some_and(|kind| matches!(kind, ShapeKind::Arc)))
}

fn shape_of(s: &State, id: Kiid) -> Option<ShapeKind> {
    let schematic = s.engine.as_ref()?.design().schematic.as_ref()?;
    let screen = s.sheets.as_ref()?.screen(schematic);
    screen.items.iter().find_map(|item| match item {
        SchItem::Shape(shape) if shape.uuid == id => Some(shape.kind),
        _ => None,
    })
}

pub(super) fn table_entries() -> Vec<Entry> {
    use Kind::*;
    let mut e = Vec::new();
    push(&mut e, Separator, always, 100);
    for name in ["common.TableEditor.addRowAbove", "common.TableEditor.addRowBelow", "common.TableEditor.addColBefore", "common.TableEditor.addColAfter"] {
        push(&mut e, Action(name), table_cell_idle, 100);
    }
    push(&mut e, Separator, always, 100);
    for name in ["common.TableEditor.deleteRows", "common.TableEditor.deleteColumns"] {
        push(&mut e, Action(name), table_cell_idle, 100);
    }
    push(&mut e, Separator, always, 100);
    push(&mut e, Action("common.TableEditor.mergeCells"), table_cell_block, 100);
    push(&mut e, Action("common.TableEditor.unmergeCell"), table_cell_merged, 100);
    push(&mut e, Separator, always, 100);
    push(&mut e, Action("pcbnew.TableEditor.editTable"), table_cell_idle, 100);
    push(&mut e, Separator, always, 100);
    push(&mut e, Action("common.TableEditor.exportTableCSV"), table_cell_idle, 100);
    push(&mut e, Separator, always, 100);
    e
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use kelvin_engine::sch::screen::Screen;

    use super::super::{declared, schematic_menu};
    use super::*;

    fn symbol(screen: &Screen, power: bool, units: bool) -> Option<Kiid> {
        screen.items.iter().find_map(|item| {
            let SchItem::Symbol(symbol) = item else { return None };
            let lib = screen.lib_symbols.get(&symbol.sch_symbol_library_name())?;
            ((lib.power != PowerKind::Normal) == power && (lib.unit_count >= 2) == units).then_some(symbol.uuid)
        })
    }

    fn line(screen: &Screen, layer: LineLayer) -> Option<Kiid> {
        screen.items.iter().find_map(|item| matches!(item, SchItem::Line(line) if line.layer == layer).then(|| item.uuid()))
    }

    fn label(screen: &Screen, kind: LabelKind) -> Option<Kiid> {
        screen.items.iter().find_map(|item| matches!(item, SchItem::Label(label) if label.kind == kind).then(|| item.uuid()))
    }

    fn junction(screen: &Screen) -> Option<Kiid> {
        screen.items.iter().find_map(|item| matches!(item, SchItem::Junction(_)).then(|| item.uuid()))
    }

    fn sheet(screen: &Screen) -> Option<Kiid> {
        screen.items.iter().find_map(|item| matches!(item, SchItem::Sheet(sheet) if !sheet.pins.is_empty()).then(|| item.uuid()))
    }

    fn sheet_pin(screen: &Screen) -> Option<Kiid> {
        screen.items.iter().find_map(|item| match item {
            SchItem::Sheet(sheet) => sheet.pins.first().map(|pin| pin.uuid),
            _ => None,
        })
    }

    fn pick(s: &mut State, picker: &dyn Fn(&Screen) -> Option<Kiid>) -> Option<Kiid> {
        let count = s.engine.as_ref().unwrap().design().schematic.as_ref().unwrap().hierarchy.len();
        for index in 0..count {
            s.go_to_sheet(index);
            let schematic = s.engine.as_ref().unwrap().design().schematic.as_ref().unwrap();
            if let Some(id) = picker(s.sheets.as_ref().unwrap().screen(schematic)) {
                return Some(id);
            }
        }
        None
    }

    const PROJECTS: [&str; 3] = [
        "D:/kelvin/shell/projects/complex_hierarchy/complex_hierarchy.kicad_pro",
        "D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro",
        "D:/kelvin/ref/kicad/demos/interf_u/interf_u.kicad_pro",
    ];

    const TRANSFORM: &str = "Transform Selection[rotateCCW rotateCW mirrorV mirrorH]";
    const ATTRIBUTES: &str = "Attributes[setExcludeFromSimulation setExcludeFromBOM setExcludeFromBoard setExcludeFromPosFiles setDNP]";
    const LINE_PLACING: &str = "placeJunction placeLabel placeClassLabel placeGlobalLabel placeHierarchicalLabel breakWire slice assignNetclass findNetInInspector";

    fn whole(middle: &str, copy_as_text: bool) -> String {
        let text = if copy_as_text { " copyAsText" } else { "" };
        format!("{middle} - cut copy{text} paste pasteSpecial delete duplicate - selectAll unselectAll - Zoom Grid")
    }

    #[test]
    fn the_menu_of_the_wire_tool_lists_the_entries_of_its_init_for_the_idle_tool_and_while_a_segment_is_drawn() {
        let Some(project) = PROJECTS.iter().find(|project| Path::new(project).is_file()) else { return crate::test_skip::skipped() };
        let mut s = State::blank();
        s.install(crate::shell::open::open(Path::new(project), s.look(), None).unwrap());
        s.set_view(View::Schematic);
        tools::start_sheet_draw(&mut s, SheetDrawKind::Wire);
        assert!(is_wire_tool(&s));
        let names = |s: &State| declared(s, &super::super::wire_tool_menu()).join(" ");
        assert_eq!(names(&s), "cancel - drawWires drawBuses undoLastSegment switchPosture - placeJunction placeLabel placeClassLabel placeGlobalLabel placeHierarchicalLabel breakWire slice - SelectNode SelectConnection - Zoom Grid", "the idle wire tool");
        tools::sheet_draw_scene(&mut s, SheetDrawKind::Wire, &[(0, 0)], (1_000_000, 0), true);
        assert_eq!(names(&s), "cancel - undoLastSegment switchPosture finish - Zoom Grid", "while a segment is drawn only Cancel, the always entries, Finish, Zoom and Grid stay");
        let rows = super::super::rows(&s);
        assert_eq!(rows.len(), 8, "the menu that a right click opens has the same rows: {rows:?}", rows = rows.len());
    }

    #[test]
    fn the_menu_of_the_other_drawing_tools_holds_leave_sheet_and_the_outline_entries_of_the_rule_area_tool() {
        let Some(project) = PROJECTS.iter().find(|project| Path::new(project).is_file()) else { return crate::test_skip::skipped() };
        let mut s = State::blank();
        s.install(crate::shell::open::open(Path::new(project), s.look(), None).unwrap());
        s.set_view(View::Schematic);
        let names = |s: &State| declared(s, &super::super::drawing_tool_menu()).join(" ");
        tools::start_sheet_draw(&mut s, SheetDrawKind::Label);
        assert!(is_sheet_tool(&s) && !is_wire_tool(&s));
        assert_eq!(names(&s), "cancel - Zoom Grid", "on the root sheet a label tool has the basic menu of every schematic tool");
        tools::start_sheet_draw(&mut s, SheetDrawKind::RuleArea);
        assert_eq!(names(&s), "cancel - closeOutline deleteLastPoint - Zoom Grid");
        s.go_to_sheet(1);
        assert_eq!(names(&s), "cancel - leaveSheet closeOutline deleteLastPoint - Zoom Grid", "below the root sheet Leave Sheet comes first");
    }

    #[test]
    fn the_tools_outside_the_drawing_tools_open_the_basic_menu_of_a_schematic_tool_and_the_symbol_editor_tools_add_finish() {
        let Some(project) = PROJECTS.iter().find(|project| Path::new(project).is_file()) else { return crate::test_skip::skipped() };
        let mut s = State::blank();
        s.install(crate::shell::open::open(Path::new(project), s.look(), None).unwrap());
        s.set_view(View::Schematic);
        assert!(!is_other_tool(&s));
        s.tools.active = Some(tools::Active::Delete);
        assert!(is_other_tool(&s));
        let rows = super::super::rows(&s);
        let labels: Vec<&str> = rows
            .iter()
            .map(|row| match row {
                Row::Item { label, .. } => label.as_str(),
                Row::Submenu { title, .. } => title,
                _ => "-",
            })
            .collect();
        assert_eq!(labels, ["Cancel", "-", "Zoom", "Grid"], "the basic menu of SCH_TOOL_BASE: Cancel, a separator, Zoom and Grid");
        s.tools.active = None;
        s.set_view(View::Symbol);
        let names = |s: &State| declared(s, &super::super::symbol_tool_menu()).join(" ");
        tools::start_symbol_draw(&mut s, tools::SymbolDrawKind::Rectangle);
        assert_eq!(names(&s), "cancel - Zoom Grid", "a new shape has not started: no Finish");
        tools::symbol_draw_scene(&mut s, tools::SymbolDrawKind::Polyline, &[(0, 0), (1_000_000, 0)], (2_000_000, 0));
        assert_eq!(names(&s), "cancel - finish - Zoom Grid", "a polyline with points can finish");
    }

    #[test]
    fn swap_unit_labels_shows_for_two_units_of_one_symbol_and_not_for_one_unit_or_two_symbols() {
        let mut ran = false;
        for project in PROJECTS.iter().filter(|project| Path::new(project).is_file()) {
            let mut s = State::blank();
            s.install(crate::shell::open::open(Path::new(project), s.look(), None).unwrap());
            s.set_view(View::Schematic);
            let Some(first) = pick(&mut s, &|screen| symbol(screen, false, true)) else { continue };
            let schematic = s.engine.as_ref().unwrap().design().schematic.as_ref().unwrap();
            let screen = s.sheets.as_ref().unwrap().screen(schematic);
            let path = &schematic.hierarchy[s.sheets.as_ref().unwrap().current].path;
            let reference_of = |id: Kiid| screen.items.iter().find_map(|item| match item {
                SchItem::Symbol(symbol) if symbol.uuid == id => Some((kelvin_engine::sch::annotate::symbol_ref(symbol, path), symbol.unit)),
                _ => None,
            });
            let (reference, unit) = reference_of(first).unwrap();
            let sibling = screen.items.iter().find_map(|item| match item {
                SchItem::Symbol(symbol) if symbol.uuid != first && reference_of(symbol.uuid) == Some((reference.clone(), symbol.unit)) && symbol.unit != unit => Some(symbol.uuid),
                _ => None,
            });
            let other = screen.items.iter().find_map(|item| match item {
                SchItem::Symbol(symbol) if kelvin_engine::sch::annotate::symbol_ref(symbol, path) != reference => Some(symbol.uuid),
                _ => None,
            });
            let Some(sibling) = sibling else { continue };
            let names = |s: &State| declared(s, &schematic_menu()).join(" ");
            s.set_selection([first, sibling].into_iter().collect());
            assert!(names(&s).contains("swapUnitLabels"), "two units of {reference} in {project}: {}", names(&s));
            s.set_selection([first].into_iter().collect());
            assert!(!names(&s).contains("swapUnitLabels"), "one unit");
            s.set_selection([first, other.unwrap()].into_iter().collect());
            assert!(!names(&s).contains("swapUnitLabels"), "two symbols with two references");
            ran = true;
            break;
        }
        assert!(ran || !PROJECTS.iter().any(|project| Path::new(project).is_file()));
    }

    #[test]
    fn a_polyline_offers_remove_corner_only_with_the_pointer_on_a_corner_and_the_action_removes_that_corner() {
        let shape = Kiid::parse("dddddddd-0000-4000-8000-000000000001").unwrap();
        let directory = std::env::temp_dir().join(format!("kelvin-corner-menu-{}", std::process::id()));
        std::fs::create_dir_all(&directory).unwrap();
        let path = directory.join("t.kicad_sch");
        std::fs::write(
            &path,
            "(kicad_sch (version 20260306) (generator \"eeschema\") (generator_version \"10.0\") (uuid \"dddddddd-0000-4000-8000-0000000000ff\") (paper \"A4\") (lib_symbols)              (polyline (pts (xy 0 0) (xy 30 0) (xy 30 20) (xy 0 20)) (stroke (width 0) (type default)) (fill (type none)) (uuid \"dddddddd-0000-4000-8000-000000000001\")) (embedded_fonts no))
",
        )
        .unwrap();
        let mut s = State::blank();
        s.install(crate::shell::open::open(&path, s.look(), None).unwrap());
        s.set_view(View::Schematic);
        s.set_selection([shape].into_iter().collect());
        s.canvases[crate::shell::SHEET].jump_to(([150_000.0, 100_000.0], 1.0e-4));
        let names = |s: &State| declared(s, &schematic_menu()).join(" ");
        s.ui.pointer = Some(tools::screen(&s, V2::new(150_000, 100_000)));
        assert!(names(&s).contains("addCorner") && !names(&s).contains("removeCorner"), "pointer between corners: {}", names(&s));
        s.ui.pointer = Some(tools::screen(&s, V2::new(300_000, 200_000)));
        assert!(names(&s).contains("removeCorner"), "pointer on a corner: {}", names(&s));
        s.run_kicad_action("eeschema.PointEditor.removeCorner");
        let schematic = s.engine.as_ref().unwrap().design().schematic.as_ref().unwrap();
        let left = s.sheets.as_ref().unwrap().screen(schematic).items.iter().find_map(|item| match item {
            SchItem::Shape(found) if found.uuid == shape => Some(found.points.clone()),
            _ => None,
        });
        assert_eq!(left, Some(vec![V2::new(0, 0), V2::new(300_000, 0), V2::new(0, 200_000)]));
    }

    #[test]
    fn a_selected_group_offers_enter_group_and_the_entered_group_offers_leave_group() {
        let path = Path::new("D:/kelvin/ref/kicad/qa/data/eeschema/nested_groups.kicad_sch");
        if !path.is_file() {
            return crate::test_skip::skipped();
        }
        let mut s = State::blank();
        s.install(crate::shell::open::open(path, s.look(), None).unwrap());
        s.set_view(View::Schematic);
        let schematic = s.engine.as_ref().unwrap().design().schematic.as_ref().unwrap();
        let group = s.sheets.as_ref().unwrap().screen(schematic).items.iter().find_map(|item| match item {
            SchItem::Group(group) => Some(group.uuid),
            _ => None,
        });
        let group = group.expect("the file holds groups");
        let names = |s: &State| declared(s, &schematic_menu()).join(" ");
        assert!(!names(&s).contains("groupEnter") && !names(&s).contains("groupLeave"), "nothing selected: {}", names(&s));
        s.set_selection([group].into_iter().collect());
        assert!(names(&s).contains("groupEnter") && !names(&s).contains("groupLeave"), "a selected group: {}", names(&s));
        s.enter_group();
        assert_eq!(s.entered_group(), Some(group));
        assert!(names(&s).contains("groupLeave"), "inside a group: {}", names(&s));
    }

    #[test]
    fn merge_cells_shows_for_a_full_block_of_cells_and_unmerge_cells_for_a_merged_cell() {
        let project = "D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro";
        if !Path::new(project).is_file() {
            return crate::test_skip::skipped();
        }
        let mut s = State::blank();
        s.install(crate::shell::open::open(Path::new(project), s.look(), None).unwrap());
        s.set_view(View::Schematic);
        s.canvases[crate::shell::SHEET].points_per_nm = 0.01;
        let document = {
            let schematic = s.engine.as_ref().unwrap().design().schematic();
            schematic.screens[schematic.hierarchy[0].screen].file.file_name().unwrap().to_string_lossy().into_owned()
        };
        s.engine_call(kelvin_engine::core::Call { command: "table.add".into(), args: serde_json::json!({ "document": document, "start": [20_000_000, 20_000_000], "end": [140_000_000, 60_000_000], "cells": (0..40).map(|k| format!("c{k}")).collect::<Vec<_>>() }) });
        let cells = |s: &State| -> (i32, Vec<Kiid>) {
            let schematic = s.engine.as_ref().unwrap().design().schematic.as_ref().unwrap();
            s.sheets.as_ref().unwrap().screen(schematic).items.iter().find_map(|item| match item {
                SchItem::Table(table) => Some((table.column_count, table.cells.iter().map(|cell| cell.uuid).collect())),
                _ => None,
            }).expect("the table was added")
        };
        let (columns, ids) = cells(&s);
        assert!(columns >= 3 && ids.len() as i32 >= 2 * columns, "the table has three columns and two rows at least");
        let columns = columns as usize;
        let names = |s: &State| declared(s, &schematic_menu()).join(" ");
        s.set_selection([ids[0], ids[1], ids[columns], ids[columns + 1]].into_iter().collect());
        assert_eq!(s.shown_selection().len(), 4, "the four cells are selected: {:?} of {}", s.shown_selection(), s.sheets.as_ref().unwrap().subs.len());
        assert!(names(&s).contains("mergeCells") && !names(&s).contains("unmergeCell"), "a block of four cells: {}", names(&s));
        s.set_selection([ids[0], ids[2]].into_iter().collect());
        assert!(!names(&s).contains("mergeCells"), "two cells with a gap are no block");
        s.set_selection([ids[0]].into_iter().collect());
        assert!(!names(&s).contains("mergeCells") && !names(&s).contains("unmergeCell"), "one separate cell");
        let block: Vec<String> = [ids[0], ids[1], ids[columns], ids[columns + 1]].iter().map(ToString::to_string).collect();
        s.engine_call(kelvin_engine::core::Call { command: "table.merge_cells".into(), args: serde_json::json!({ "ids": block }) });
        s.set_selection([ids[0]].into_iter().collect());
        assert!(names(&s).contains("unmergeCell"), "the merged cell offers Unmerge Cells: {}", names(&s));
    }

    #[test]
    fn the_menu_of_a_selected_cell_offers_the_row_column_edit_and_export_entries_in_order_and_edit_table_opens_the_properties() {
        let project = "D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro";
        if !Path::new(project).is_file() {
            return crate::test_skip::skipped();
        }
        let mut s = State::blank();
        s.install(crate::shell::open::open(Path::new(project), s.look(), None).unwrap());
        s.set_view(View::Schematic);
        let names = |s: &State| declared(s, &schematic_menu());
        assert!(!names(&s).iter().any(|name| name.contains("addRowAbove")), "no cell is selected");
        crate::shell::palette::scenes::context_table_cell(&mut s);
        s.palette.menu = None;
        let shown = names(&s).join(" ");
        let order: Vec<usize> = ["addRowAbove", "addRowBelow", "addColBefore", "addColAfter", "deleteRows", "deleteColumns", "mergeCells", "editTable", "exportTableCSV"]
            .iter()
            .map(|name| shown.find(name).unwrap_or_else(|| panic!("{name} is offered: {shown}")))
            .collect();
        assert!(order.windows(2).all(|pair| pair[0] < pair[1]), "KiCad's order: {shown}");
        assert!(!shown.contains("unmergeCell"), "no merged cell is selected");
        assert!(crate::shell::kicad_action::disabled(&s, "pcbnew.TableEditor.editTable").is_none());
        s.run_kicad_action("pcbnew.TableEditor.editTable");
        assert_eq!(s.palette.form.as_ref().and_then(|form| form.dialog.map(|dialog| dialog.title)), Some("Table Properties"));
    }

    #[test]
    fn the_symbol_unit_submenu_lists_the_units_of_the_selected_symbol_and_a_pick_changes_the_unit() {
        let mut ran = false;
        for project in PROJECTS.iter().filter(|project| Path::new(project).is_file()) {
            let mut s = State::blank();
            s.install(crate::shell::open::open(Path::new(project), s.look(), None).unwrap());
            s.set_view(View::Schematic);
            let Some(id) = pick(&mut s, &|screen| symbol(screen, false, true)) else { continue };
            s.set_selection([id].into_iter().collect());
            let rows = unit_rows(&s);
            let (_, symbol, lib) = selected_placed_symbol(&s).unwrap();
            let unit = symbol.unit;
            let Some(Row::Item { label, .. }) = rows.iter().find(|row| matches!(row, Row::Item { checked: Some(true), .. })) else { panic!("the current unit is checked in {project}: {rows:?}") };
            assert_eq!(label.chars().next(), Some(char::from(b'A' + (unit - 1) as u8)), "units are named by their letter: {label}");
            assert!(label.ends_with("(already placed)"), "the symbol holds its own unit, as in KiCad");
            assert_eq!(rows.iter().filter(|row| matches!(row, Row::Item { pick: Pick::SymbolUnit(..), .. })).count() as i32, lib.unit_count);
            let target = (1..=lib.unit_count).find(|candidate| *candidate != unit).unwrap();
            super::super::pick(&mut s, &Pick::SymbolUnit(id, target), &mut rune::Tx::default());
            if s.confirm.is_open() {
                crate::shell::confirm::answer(&mut s, crate::shell::confirm::Reply::No);
            }
            let (_, symbol, _) = selected_placed_symbol(&s).unwrap();
            assert_eq!(symbol.unit, target, "the pick changes the unit of the symbol in {project}");
            ran = true;
            break;
        }
        assert!(ran || !PROJECTS.iter().any(|project| Path::new(project).is_file()));
    }

    fn placed_units(s: &State, reference: &str) -> Vec<i32> {
        let design = s.engine.as_ref().unwrap().design();
        let path = design.schematic.as_ref().unwrap().hierarchy[0].path.clone();
        let mut units: Vec<i32> = design
            .documents()
            .into_iter()
            .filter(|doc| matches!(doc, kelvin_engine::core::DocId::Screen(_)))
            .flat_map(|doc| design.screen(doc).items.iter())
            .filter_map(|item| match item {
                SchItem::Symbol(symbol) if kelvin_engine::sch::annotate::symbol_ref(symbol, &path) == reference => Some(symbol.unit),
                _ => None,
            })
            .collect();
        units.sort();
        units
    }

    fn unit_held_elsewhere(s: &mut State) -> Option<(Kiid, i32, String)> {
        let count = s.engine.as_ref().unwrap().design().schematic.as_ref().unwrap().hierarchy.len();
        for index in 0..count {
            s.go_to_sheet(index);
            let design = s.engine.as_ref().unwrap().design();
            let screen = s.sheets.as_ref().unwrap().screen(design.schematic.as_ref().unwrap());
            for item in &screen.items {
                let SchItem::Symbol(symbol) = item else { continue };
                let Some(lib) = screen.lib_symbols.get(&symbol.sch_symbol_library_name()) else { continue };
                for unit in (1..=lib.unit_count).filter(|unit| *unit != symbol.unit) {
                    if let Some(sheet) = kelvin_engine::core::sch_symbol::sheet_of_other_unit(design, symbol.uuid, unit) {
                        return Some((symbol.uuid, unit, sheet));
                    }
                }
            }
        }
        None
    }

    #[test]
    fn choosing_a_unit_that_is_placed_already_asks_to_swap_or_duplicate_and_the_answer_decides_the_other_unit() {
        let mut ran = false;
        for project in PROJECTS.iter().filter(|project| Path::new(project).is_file()) {
            let mut s = open(project);
            let Some((id, target, sheet)) = unit_held_elsewhere(&mut s) else { continue };
            let reference = |s: &State| {
                let design = s.engine.as_ref().unwrap().design();
                let path = design.schematic.as_ref().unwrap().hierarchy[0].path.clone();
                let (_, symbol, _) = (|| {
                    let screen = s.sheets.as_ref()?.screen(design.schematic.as_ref()?);
                    screen.items.iter().find_map(|item| match item {
                        SchItem::Symbol(symbol) if symbol.uuid == id => Some((id, symbol, ())),
                        _ => None,
                    })
                })()
                .unwrap();
                kelvin_engine::sch::annotate::symbol_ref(symbol, &path)
            };
            let reference = reference(&s);
            let before = placed_units(&s, &reference);
            s.set_selection([id].into_iter().collect());
            super::select_unit(&mut s, id, target);
            assert!(s.confirm.is_open(), "{project}: unit {target} is held on sheet {sheet}");
            assert_eq!(placed_units(&s, &reference), before, "nothing changes before the answer");
            crate::shell::confirm::answer(&mut s, crate::shell::confirm::Reply::Cancel);
            assert_eq!(placed_units(&s, &reference), before, "Cancel changes nothing");
            super::select_unit(&mut s, id, target);
            crate::shell::confirm::answer(&mut s, crate::shell::confirm::Reply::Yes);
            assert_eq!(placed_units(&s, &reference), before, "Swap keeps each unit placed once");
            let (_, symbol, _) = selected_placed_symbol(&s).unwrap();
            assert_eq!(symbol.unit, target);
            let mut s = open(project);
            let (id, target, _) = unit_held_elsewhere(&mut s).unwrap();
            s.set_selection([id].into_iter().collect());
            super::select_unit(&mut s, id, target);
            crate::shell::confirm::answer(&mut s, crate::shell::confirm::Reply::No);
            let after = placed_units(&s, &reference);
            assert_eq!(after.iter().filter(|unit| **unit == target).count(), 2, "Duplicate puts the unit on two symbols: {after:?}");
            ran = true;
            break;
        }
        assert!(ran || !PROJECTS.iter().any(|project| Path::new(project).is_file()), "no sample project holds a unit twice");
    }

    #[test]
    fn the_context_menu_of_the_schematic_shows_for_each_kind_of_item_the_entries_of_kicad_in_its_order() {
        let cases: Vec<(&str, Box<dyn Fn(&Screen) -> Option<Kiid>>, String)> = vec![
            ("wire", Box::new(|screen| line(screen, LineLayer::Wire)), whole(&format!("SelectConnection - move drag AlignToGrid - {TRANSFORM} properties {LINE_PLACING}"), false)),
            ("junction", Box::new(junction), whole(&format!("SelectConnection - move drag AlignToGrid - {TRANSFORM} properties assignNetclass findNetInInspector"), false)),
            ("bus", Box::new(|screen| line(screen, LineLayer::Bus)), whole(&format!("SelectConnection - move drag AlignToGrid - {TRANSFORM} properties {LINE_PLACING}"), false)),
            (
                "symbol",
                Box::new(|screen| symbol(screen, false, false)),
                whole(&format!("SelectConnection - selectOnPCB move drag AlignToGrid - {TRANSFORM} {ATTRIBUTES} properties Edit Main Fields[editReference editValue editFootprint] autoplaceFields editWithSymbolEditor changeSymbol updateSymbol showDatasheet"), false),
            ),
            (
                "power symbol",
                Box::new(|screen| symbol(screen, true, false)),
                whole(&format!("SelectConnection - selectOnPCB move drag AlignToGrid - {TRANSFORM} {ATTRIBUTES} properties autoplaceFields editWithSymbolEditor changeSymbol updateSymbol assignNetclass findNetInInspector"), false),
            ),
            (
                "label",
                Box::new(|screen| label(screen, LabelKind::Local)),
                whole(&format!("SelectConnection - move drag AlignToGrid - {TRANSFORM} properties autoplaceFields Change To[toCLabel toHLabel toGLabel toText toTextBox] assignNetclass findNetInInspector"), true),
            ),
            (
                "hierarchical label",
                Box::new(|screen| label(screen, LabelKind::Hierarchical)),
                whole(&format!("SelectConnection - move drag AlignToGrid - {TRANSFORM} properties autoplaceFields Change To[toLabel toCLabel toGLabel toText toTextBox] assignNetclass findNetInInspector"), true),
            ),
            (
                "sheet",
                Box::new(sheet),
                whole("enterSheet selectOnPCB move drag AlignToGrid - Transform Selection[rotateCCW rotateCW mirrorV mirrorH] Attributes[setExcludeFromSimulation setExcludeFromBOM setExcludeFromBoard setDNP] properties autoplaceFields placeSheetPin autoplaceAllSheetPins syncSheetPins editPageNumber", false),
            ),
            ("sheet pin", Box::new(sheet_pin), whole(&format!("SelectConnection - move drag AlignToGrid - {TRANSFORM} properties assignNetclass findNetInInspector"), true)),
        ];
        let mut seen = Vec::new();
        for project in PROJECTS.iter().filter(|project| Path::new(project).is_file()) {
            let mut s = State::blank();
            s.install(crate::shell::open::open(Path::new(project), s.look(), None).unwrap());
            s.set_view(View::Schematic);
            assert_eq!(declared(&s, &schematic_menu()).join(" "), "drawWires drawBuses - paste pasteSpecial duplicate - selectAll unselectAll - Zoom Grid", "nothing selected in {project}");
            for (name, picker, expected) in &cases {
                if seen.contains(name) {
                    continue;
                }
                let Some(id) = pick(&mut s, picker.as_ref()) else { continue };
                s.set_selection([id].into_iter().collect());
                let shown = declared(&s, &schematic_menu()).join(" ");
                assert_eq!(&shown.replace("leaveSheet ", ""), expected, "{name} in {project}");
                seen.push(*name);
            }
        }
        if PROJECTS.iter().all(|project| Path::new(project).is_file()) {
            assert_eq!(seen.len(), cases.len(), "every kind of item was found in the projects");
        }
    }

    fn symbol_with_pins(screen: &Screen, count: usize) -> Option<(Kiid, Vec<Kiid>)> {
        screen.items.iter().find_map(|item| {
            let SchItem::Symbol(symbol) = item else { return None };
            let lib = screen.lib_symbols.get(&symbol.sch_symbol_library_name())?;
            let placed = kelvin_engine::sch::wires::symbol_pins(symbol, Some(lib));
            (lib.power == PowerKind::Normal && placed.len() >= count).then(|| (symbol.uuid, placed.iter().take(count).map(|pin| pin.uuid).collect()))
        })
    }

    fn open(project: &str) -> State {
        let mut s = State::blank();
        s.install(crate::shell::open::open(Path::new(project), s.look(), None).unwrap());
        s.set_view(View::Schematic);
        s
    }

    #[test]
    fn pins_in_the_selection_show_the_swap_entries_the_pin_helpers_and_nothing_else_of_the_symbol() {
        let mut ran = false;
        for project in PROJECTS.iter().filter(|project| Path::new(project).is_file()) {
            let mut s = open(project);
            let Some((symbol, pins)) = pick(&mut s, &|screen| symbol_with_pins(screen, 2).map(|(symbol, _)| symbol)).and_then(|_| {
                let count = s.engine.as_ref().unwrap().design().schematic.as_ref().unwrap().hierarchy.len();
                (0..count).find_map(|index| {
                    s.go_to_sheet(index);
                    let schematic = s.engine.as_ref().unwrap().design().schematic.as_ref().unwrap();
                    symbol_with_pins(s.sheets.as_ref().unwrap().screen(schematic), 2)
                })
            }) else { continue };
            s.set_selection(pins.iter().copied().collect());
            assert_eq!(s.shown_selection().len(), 2, "both pins are part of the selection that the editor shows in {project}");
            assert!(multiple_pins_idle(&s) && all_pins_or_sheet_pins(&s));
            assert!(!swap_pins_allowed(&s), "Swap Pins needs the preference Allow unconstrained pin swaps");
            s.ui.eeschema.input_allow_unconstrained_pin_swaps = true;
            assert!(swap_pins_allowed(&s));
            assert!(!single_multi_function_pin(&s) && !single_symbol(&s));
            s.set_selection([pins[0]].into_iter().collect());
            assert!(!multiple_pins_idle(&s) && all_pins_or_sheet_pins(&s), "one pin: the helpers, no swap");
            s.set_selection([pins[0], symbol].into_iter().collect());
            assert!(!all_pins_or_sheet_pins(&s) && !multiple_pins_idle(&s), "a pin with its symbol is neither");
            ran = true;
            break;
        }
        assert!(ran || !PROJECTS.iter().any(|project| Path::new(project).is_file()));
    }

    #[test]
    fn the_pin_helpers_put_a_wire_stub_a_no_connect_or_a_label_on_each_selected_pin_and_select_what_they_made() {
        let mut ran = false;
        for project in PROJECTS.iter().filter(|project| Path::new(project).is_file()) {
            let mut s = open(project);
            let count = s.engine.as_ref().unwrap().design().schematic.as_ref().unwrap().hierarchy.len();
            let Some(pins) = (0..count).find_map(|index| {
                s.go_to_sheet(index);
                let schematic = s.engine.as_ref().unwrap().design().schematic.as_ref().unwrap();
                let screen = s.sheets.as_ref().unwrap().screen(schematic);
                let free: Vec<Kiid> = screen
                    .items
                    .iter()
                    .filter_map(|item| match item {
                        SchItem::Symbol(symbol) => screen.lib_symbols.get(&symbol.sch_symbol_library_name()).map(|lib| (symbol, lib)),
                        _ => None,
                    })
                    .flat_map(|(symbol, lib)| kelvin_engine::sch::wires::symbol_pins(symbol, Some(lib)))
                    .filter(|pin| !screen.items.iter().any(|item| match item { SchItem::Line(line) => line.start == pin.position || line.end == pin.position, SchItem::NoConnect(flag) => flag.position == pin.position, SchItem::Label(label) => label.text.pos == pin.position, _ => false }))
                    .map(|pin| pin.uuid)
                    .take(2)
                    .collect();
                (free.len() == 2).then_some(free)
            }) else { continue };
            let items = |s: &State| {
                let schematic = s.engine.as_ref().unwrap().design().schematic.as_ref().unwrap();
                let screen = s.sheets.as_ref().unwrap().screen(schematic);
                (screen.items.iter().filter(|item| matches!(item, SchItem::NoConnect(_))).count(), screen.items.iter().filter(|item| matches!(item, SchItem::Line(_))).count(), screen.items.iter().filter(|item| matches!(item, SchItem::Label(_))).count())
            };
            let before = items(&s);
            s.set_selection(pins.iter().copied().collect());
            super::super::pick(&mut s, &Pick::PinHelper("no_connect"), &mut rune::Tx::default());
            assert_eq!(items(&s), (before.0 + 2, before.1, before.2), "a no-connect flag on each pin in {project}: {:?}", s.ui.toasts.last());
            assert!(s.shown_selection().is_empty(), "No Connect clears the selection");
            s.set_selection(pins.iter().copied().collect());
            super::super::pick(&mut s, &Pick::PinHelper("wire"), &mut rune::Tx::default());
            assert_eq!(items(&s), (before.0 + 2, before.1 + 2, before.2), "a wire stub on each pin: {:?}", s.ui.toasts.last().map(|t| format!("{t:?}")));
            assert_eq!(s.shown_selection().len(), 2, "the new wires are selected");
            assert!(matches!(&s.tools.active, Some(crate::shell::tools::Active::Move(m)) if m.pin_wiring()), "Wire starts the drag of the new wire ends");
            s.tools.active = None;
            s.set_selection(pins.iter().copied().collect());
            super::super::pick(&mut s, &Pick::PinHelper("global_label"), &mut rune::Tx::default());
            assert_eq!(items(&s), (before.0 + 2, before.1 + 2, before.2 + 2), "a label on each pin");
            let schematic = s.engine.as_ref().unwrap().design().schematic.as_ref().unwrap();
            let screen = s.sheets.as_ref().unwrap().screen(schematic);
            let made: Vec<&kelvin_engine::sch::label::Label> = screen.items.iter().filter_map(|item| match item { SchItem::Label(label) if s.selected.contains(&label.uuid) => Some(label), _ => None }).collect();
            assert_eq!(made.len(), 2, "the new labels are selected");
            assert!(made.iter().all(|label| label.kind == LabelKind::Global && !label.text.text.is_empty()));
            ran = true;
            break;
        }
        assert!(ran || !PROJECTS.iter().any(|project| Path::new(project).is_file()));
    }

    #[test]
    fn the_pin_function_submenu_lists_the_alternates_of_the_selected_pin_and_a_pick_sets_the_function() {
        let project = "D:/kelvin/ref/kicad/demos/cm5_minima/CM5_MINIMA_3.kicad_pro";
        if !Path::new(project).is_file() {
            return crate::test_skip::skipped();
        }
        let mut s = open(project);
        let count = s.engine.as_ref().unwrap().design().schematic.as_ref().unwrap().hierarchy.len();
        let mut found = None;
        for index in 0..count {
            s.go_to_sheet(index);
            let schematic = s.engine.as_ref().unwrap().design().schematic.as_ref().unwrap();
            let screen = s.sheets.as_ref().unwrap().screen(schematic);
            found = screen.items.iter().find_map(|item| {
                let SchItem::Symbol(symbol) = item else { return None };
                let lib = screen.lib_symbols.get(&symbol.sch_symbol_library_name())?;
                symbol.pins.iter().find_map(|pin| match lib.items.get(pin.lib_pin?)? {
                    kelvin_engine::sch::lib_symbol::LibItem::Pin(lib_pin) if lib_pin.alternates.len() >= 2 => Some((pin.uuid, symbol.uuid, pin.number.clone())),
                    _ => None,
                })
            });
            if found.is_some() {
                break;
            }
        }
        let (pin, symbol, number) = found.expect("the project has a pin with alternate functions");
        s.set_selection([pin].into_iter().collect());
        assert!(single_multi_function_pin(&s));
        let rows = pin_function_rows(&s);
        let (_, _, lib_pin) = selected_symbol_pin(&s).unwrap();
        assert_eq!(rows.len(), 1 + lib_pin.alternates.keys().filter(|name| **name != lib_pin.name).count());
        let Some(Row::Item { label, pick: Pick::PinAlt(..), checked: Some(true), .. }) = rows.first() else { panic!("the base function is checked first: {rows:?}") };
        assert_eq!(label, &lib_pin.name);
        let Some(Row::Item { label: alternate, pick, .. }) = rows.get(1) else { panic!("an alternate follows") };
        let alternate = alternate.clone();
        super::super::pick(&mut s, pick, &mut rune::Tx::default());
        let (_, placed, _) = selected_symbol_pin(&s).unwrap();
        assert_eq!((placed.alt.as_str(), placed.number.as_str(), s.shown_selection().len()), (alternate.as_str(), number.as_str(), 1), "the pick sets the alternate of pin {number} of {symbol}");
        let rows = pin_function_rows(&s);
        assert!(matches!(&rows[1], Row::Item { checked: Some(true), .. }) && matches!(&rows[0], Row::Item { checked: Some(false), .. }));
    }

    #[test]
    fn the_swap_pins_action_exchanges_the_positions_of_two_selected_pins_only_with_the_preference_on_and_swap_pin_labels_reports_a_pin_without_a_label() {
        use crate::shell::keymap::Action;
        let positions = |s: &State, symbol: Kiid, pins: &[Kiid]| -> Vec<V2> {
            let schematic = s.engine.as_ref().unwrap().design().schematic.as_ref().unwrap();
            let screen = s.sheets.as_ref().unwrap().screen(schematic);
            let SchItem::Symbol(symbol) = screen.items.iter().find(|item| item.uuid() == symbol).unwrap() else { unreachable!() };
            let lib = screen.lib_symbols.get(&symbol.sch_symbol_library_name());
            let placed = kelvin_engine::sch::wires::symbol_pins(symbol, lib);
            pins.iter().map(|id| placed.iter().find(|pin| pin.uuid == *id).unwrap().position).collect()
        };
        let mut ran = false;
        for project in PROJECTS.iter().filter(|project| Path::new(project).is_file()) {
            let mut s = open(project);
            let count = s.engine.as_ref().unwrap().design().schematic.as_ref().unwrap().hierarchy.len();
            let Some((symbol, pins)) = (0..count).find_map(|index| {
                s.go_to_sheet(index);
                let schematic = s.engine.as_ref().unwrap().design().schematic.as_ref().unwrap();
                symbol_with_pins(s.sheets.as_ref().unwrap().screen(schematic), 2)
            }) else { continue };
            let before = positions(&s, symbol, &pins);
            s.set_selection(pins.iter().copied().collect());
            s.run(Action::Command("eeschema.InteractiveEdit.swapPins"));
            assert_eq!(positions(&s, symbol, &pins), before, "nothing moves while the preference is off in {project}");
            s.ui.eeschema.input_allow_unconstrained_pin_swaps = true;
            s.run(Action::Command("eeschema.InteractiveEdit.swapPins"));
            let after = positions(&s, symbol, &pins);
            if before[0] == before[1] {
                continue;
            }
            assert_eq!(after, vec![before[1], before[0]], "the two pins exchange their positions in {project}: {:?}", s.ui.toasts.last());
            s.set_selection(pins.iter().copied().collect());
            s.run(Action::Command("eeschema.InteractiveEdit.swapPinLabels"));
            assert!(s.ui.toasts.last().is_some_and(|toast| toast.title == "Not done"), "pins without labels are refused: {:?}", s.ui.toasts.last());
            ran = true;
            break;
        }
        assert!(ran || !PROJECTS.iter().any(|project| Path::new(project).is_file()));
    }
}
