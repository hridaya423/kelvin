use rune::{El, Icon, col, el, row};

use super::tools::{self, SheetDrawKind as DrawKind};
use super::chrome::{action_button, pill, tool_button};
use super::icons;
use super::keymap::Action;
use super::toolbar_config::{self, Slot, ToolbarEditor};
use super::{State, View};
use crate::theme::space;

const LEFT_PANEL: f32 = 264.0;
const RIGHT_PANEL: f32 = 320.0;

fn right_panel(s: &State) -> f32 {
    if s.simulator.as_ref().is_some_and(|simulator| !simulator.expanded) { crate::simulator::DOCK_W } else { RIGHT_PANEL }
}
const FULL_WIDTH: f32 = 916.0;
const STEPS: [(Action, &Icon); 3] = [(Action::Annotate, &icons::ANNOTATE), (Action::RunErc, &icons::CHECKS), (Action::AssignFootprints, &icons::ASSIGN_FOOTPRINTS)];
const MORE: &str = "sch-tool-more";

pub(super) const SHEET_FLYOUT: [(&str, &[&str]); 9] = [
    (
        "File",
        &["common.Control.new", "common.Control.open", "common.Control.save", "eeschema.EditorControl.schematicSetup", "common.Control.pageSettings", "common.Control.print", "common.Control.plot"],
    ),
    ("Edit", &["common.Interactive.paste", "common.Interactive.undo", "common.Interactive.redo", "common.Interactive.find", "common.Interactive.findAndReplace"]),
    ("Zoom", &["common.Control.zoomRedraw", "common.Control.zoomInCenter", "common.Control.zoomOutCenter", "common.Control.zoomFitScreen", "common.Control.zoomFitObjects", "common.Control.zoomTool"]),
    ("Navigate", &["eeschema.NavigateTool.back", "eeschema.NavigateTool.up", "eeschema.NavigateTool.forward", "eeschema.EditorTool.showHierarchy"]),
    (
        "Transform",
        &["eeschema.InteractiveEdit.rotateCCW", "eeschema.InteractiveEdit.rotateCW", "eeschema.InteractiveEdit.mirrorV", "eeschema.InteractiveEdit.mirrorH", "common.Interactive.group", "common.Interactive.ungroup"],
    ),
    (
        "Place",
        &["eeschema.InteractiveDrawing.syncAllSheetsPins", "eeschema.EditorControl.highlightNetTool", "common.Interactive.deleteTool", "common.Interactive.selectSetRect", "common.Interactive.selectSetLasso"],
    ),
    (
        "Grid",
        &[
            "common.Control.toggleGrid",
            "common.Control.editGrids",
            "common.Control.toggleGridOverrides",
            "common.Control.metricUnits",
            "common.Control.imperialUnits",
            "common.Control.mils",
            "common.Control.cursorSmallCrosshairs",
            "common.Control.cursorFullCrosshairs",
            "common.Control.cursor45Crosshairs",
            "eeschema.EditorControl.lineModeFree",
            "eeschema.EditorControl.lineModeOrthonal",
            "eeschema.EditorControl.lineMode45",
        ],
    ),
    ("Display", &["eeschema.EditorControl.showHiddenPins", "common.Control.showProperties", "common.Control.toggleBoundingBoxes"]),
    (
        "Editors",
        &[
            "eeschema.EditorControl.annotateAutomatically",
            "eeschema.EditorControl.annotate",
            "eeschema.InspectionTool.runERC",
            "eeschema.EditorControl.showSimulator",
            "eeschema.EditorControl.assignFootprints",
            "eeschema.EditorControl.editSymbolFields",
            "eeschema.EditorControl.generateBOM",
            "common.Control.showSymbolEditor",
            "common.Control.showSymbolBrowser",
            "common.Control.showFootprintEditor",
            "eeschema.EditorControl.showPcbNew",
        ],
    ),
];

pub(super) const GROUPS: [&[DrawKind]; 4] = [
    &[DrawKind::Symbol, DrawKind::Power],
    &[DrawKind::Wire, DrawKind::Bus, DrawKind::BusEntry, DrawKind::Junction, DrawKind::NoConnect],
    &[DrawKind::Label, DrawKind::GlobalLabel, DrawKind::HierLabel, DrawKind::ClassLabel, DrawKind::Text, DrawKind::TextBox, DrawKind::Table, DrawKind::Sheet, DrawKind::SheetPin],
    &[DrawKind::Line, DrawKind::Rectangle, DrawKind::Circle, DrawKind::Arc, DrawKind::Bezier, DrawKind::RuleArea, DrawKind::Image],
];

fn glyph(kind: DrawKind) -> &'static Icon {
    match kind {
        DrawKind::Text => &icons::TEXT,
        DrawKind::Sheet => &icons::SHEET,
        DrawKind::SheetPin => &icons::SHEET_PIN,
        DrawKind::Bezier => &icons::BEZIER,
        DrawKind::TextBox => &icons::TEXT_BOX,
        DrawKind::Table => &icons::TABLE,
        DrawKind::RuleArea => &icons::RULE_AREA,
        DrawKind::Image => &icons::IMAGE,
        DrawKind::ClassLabel => &icons::CLASS_LABEL,
        DrawKind::Import => &icons::IMAGE,
        DrawKind::BusEntry => &icons::BUS_ENTRY,
        DrawKind::Rectangle => &icons::RECTANGLE,
        DrawKind::Circle => &icons::CIRCLE,
        DrawKind::Arc => &icons::ARC,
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

fn strip(s: &State, window_w: f32) -> Option<El> {
    let size = super::chrome::toolbar_button(s);
    if s.ui.view != View::Schematic || s.sheets.is_none() {
        return None;
    }
    let c = &s.theme.c;
    let running = tools::sheet_drawing_kind(s);
    let select = tool_button(c, "sch-tool-select".into(), &icons::POINTER, size, running.is_none())
        .label("Select")
        .help("Select")
        .help_keys(s.keymap.caps(Action::ClearSelection))
        .on_press(|s: &mut State| tools::selection_tool(s));
    let button = |action: Action| {
        let kind = GROUPS.iter().flat_map(|group| group.iter()).copied().find(|kind| kind.action() == action);
        let name = s.keymap.binding(action).name.clone();
        let shown = s.action_name(action);
        action_button(c, format!("sch-tool-{name}"), kind.map(glyph), &shown, size, kind.is_some() && running == kind)
            .label(shown.clone())
            .help(shown)
            .help_keys(s.keymap.caps(action))
            .on_press(move |s: &mut State| s.run(action))
    };
    let mut items = vec![(false, select)];
    for (i, slot) in toolbar_config::slots(s, ToolbarEditor::Schematic).into_iter().enumerate() {
        items.push(match slot {
            Slot::Gap => (true, el().key(format!("sch-tools-gap-{i}")).w(1.0).h(16.0).mx(3.0).fill(c.edge)),
            Slot::Spacer(width) => (false, el().key(format!("sch-tools-space-{i}")).w(width.max(0) as f32).h(1.0)),
            Slot::Action(action) => (false, button(action)),
        });
    }
    items.push((true, el().key("sch-tools-gap-steps").w(1.0).h(16.0).mx(3.0).fill(c.edge)));
    for (action, glyph) in STEPS {
        let shown = s.action_name(action);
        let key = format!("sch-step-{}", s.keymap.binding(action).name);
        items.push((false, action_button(c, key, Some(glyph), &shown, size, false).label(shown.clone()).help(shown).help_keys(s.keymap.caps(action)).on_press(move |s: &mut State| s.run(action))));
    }
    let open = s.palette.menu.as_ref().is_some_and(|menu| menu.anchor == Some(MORE));
    items.push((true, el().key("sch-tools-gap-more").w(1.0).h(16.0).mx(3.0).fill(c.edge)));
    items.push((
        false,
        tool_button(c, MORE.into(), &icons::MORE, size, open)
            .label("More tools")
            .help("More tools")
            .on_press(|s: &mut State| super::palette::menu::toggle_flyout(s, MORE, &SHEET_FLYOUT[..]))
            .on_secondary_press(|s: &mut State, _, _| super::palette::menu::toggle_flyout(s, MORE, &SHEET_FLYOUT[..])),
    ));
    let room = window_w - LEFT_PANEL - right_panel(s);
    if room >= FULL_WIDTH * size / 28.0 {
        return Some(pill(c).key("sch-tools").px(4.0).gap(2.0).children(items.into_iter().map(|(_, item)| item)));
    }
    let per_row = (((room - 8.0) / (size + 2.0)).floor() as usize).max(4);
    let mut rows: Vec<Vec<El>> = vec![Vec::new()];
    for (gap, item) in items {
        let last = rows.last_mut().expect("one row exists");
        if last.len() == per_row {
            rows.push(if gap { Vec::new() } else { vec![item] });
        } else if !(gap && last.is_empty()) {
            last.push(item);
        }
    }
    Some(col().key("sch-tools").gap(4.0).items_center().children(rows.into_iter().enumerate().map(|(i, items)| pill(c).key(format!("sch-tools-{i}")).px(4.0).gap(2.0).children(items))))
}

pub fn row_of(s: &State, window_w: f32) -> Option<El> {
    let full = window_w - LEFT_PANEL - right_panel(s) >= FULL_WIDTH * super::chrome::toolbar_button(s) / 28.0;
    let at = row().key("sch-tools-row").justify_center();
    strip(s, window_w).map(|strip| if full { at.pin(Some(0.0), Some(space::TOOL_STRIP_TOP), Some(0.0), None).child(strip) } else { at.pin(Some(LEFT_PANEL), Some(space::TOOL_STRIP_TOP), Some(right_panel(s)), None).child(strip) })
}
