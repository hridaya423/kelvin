use std::collections::BTreeSet;
use std::path::Path;

use rune::Tx;

use kelvin_engine::action::find_action;

use super::board_strip::{BOARD_FLYOUT, GROUPS};
use super::keymap::Action;
use super::layout_tests::{rect_of, runtime};
use super::palette::menu::{Pick, Row, flyout_rows, pick};
use super::palette::Target;
use super::{State, View, open};

const PIC: &str = "D:/kelvin/shell/projects/pic_programmer/pic_programmer.kicad_pro";

const KICAD_TOOLBAR: [&str; 104] = [
    "pcbnew.InteractiveRouter.SelectLayerPair",
    "common.Control.toggleGrid",
    "common.Control.editGrids",
    "common.Control.editGridOrigin",
    "common.Control.toggleGridOverrides",
    "common.Control.metricUnits",
    "common.Control.imperialUnits",
    "common.Control.mils",
    "common.Control.cursorSmallCrosshairs",
    "common.Control.cursorFullCrosshairs",
    "common.Control.cursor45Crosshairs",
    "pcbnew.EditorControl.lineModeFree",
    "pcbnew.EditorControl.lineModeOrthonal",
    "pcbnew.EditorControl.lineMode45",
    "pcbnew.Control.showRatsnest",
    "pcbnew.Control.ratsnestLineMode",
    "common.Control.highContrastMode",
    "pcbnew.EditorControl.toggleNetHighlight",
    "pcbnew.Control.zoneDisplayEnable",
    "pcbnew.Control.zoneDisplayDisable",
    "pcbnew.Control.zoneDisplayOutlines",
    "pcbnew.Control.zoneDisplayTesselation",
    "pcbnew.Control.padDisplayMode",
    "pcbnew.Control.viaDisplayMode",
    "pcbnew.Control.trackDisplayMode",
    "common.Control.toggleBoundingBoxes",
    "pcbnew.Control.showLayersManager",
    "common.Control.showProperties",
    "common.Interactive.selectSetRect",
    "common.Interactive.selectSetLasso",
    "pcbnew.Control.localRatsnestTool",
    "pcbnew.EditorControl.placeFootprint",
    "pcbnew.InteractiveRouter.SingleTrack",
    "pcbnew.InteractiveRouter.DiffPair",
    "pcbnew.InteractiveRouter.HighlightMode",
    "pcbnew.InteractiveRouter.ShoveMode",
    "pcbnew.InteractiveRouter.WalkaroundMode",
    "pcbnew.InteractiveRouter.SettingsDialog",
    "pcbnew.LengthTuner.TuneSingleTrack",
    "pcbnew.LengthTuner.TuneDiffPair",
    "pcbnew.LengthTuner.TuneDiffPairSkew",
    "pcbnew.InteractiveDrawing.via",
    "pcbnew.InteractiveDrawing.zone",
    "pcbnew.ZoneFiller.zoneFillAll",
    "pcbnew.ZoneFiller.zoneUnfillAll",
    "pcbnew.Control.zonesManager",
    "pcbnew.InteractiveDrawing.ruleArea",
    "pcbnew.InteractiveDrawing.line",
    "pcbnew.InteractiveDrawing.arc",
    "pcbnew.PointEditor.arcKeepCenter",
    "pcbnew.PointEditor.arcKeepEndpoint",
    "pcbnew.PointEditor.arcKeepRadius",
    "pcbnew.InteractiveDrawing.rectangle",
    "pcbnew.InteractiveDrawing.circle",
    "pcbnew.InteractiveDrawing.graphicPolygon",
    "pcbnew.InteractiveDrawing.bezier",
    "pcbnew.InteractiveDrawing.placeReferenceImage",
    "pcbnew.InteractiveDrawing.text",
    "pcbnew.InteractiveDrawing.textbox",
    "pcbnew.InteractiveDrawing.drawTable",
    "pcbnew.InteractiveDrawing.orthogonalDimension",
    "pcbnew.InteractiveDrawing.alignedDimension",
    "pcbnew.InteractiveDrawing.centerDimension",
    "pcbnew.InteractiveDrawing.radialDimension",
    "pcbnew.InteractiveDrawing.leader",
    "pcbnew.InteractiveDrawing.barcode",
    "common.Interactive.deleteTool",
    "common.Control.gridSetOrigin",
    "pcbnew.EditorControl.drillOrigin",
    "pcbnew.InteractiveDrawing.placePoint",
    "common.Interactive.measureTool",
    "common.Control.new",
    "common.Control.open",
    "common.Control.save",
    "pcbnew.EditorControl.boardSetup",
    "common.Control.pageSettings",
    "common.Control.print",
    "common.Control.plot",
    "common.Interactive.undo",
    "common.Interactive.redo",
    "common.Interactive.find",
    "common.Control.zoomRedraw",
    "common.Control.zoomInCenter",
    "common.Control.zoomOutCenter",
    "common.Control.zoomFitScreen",
    "common.Control.zoomFitObjects",
    "common.Control.zoomTool",
    "pcbnew.InteractiveEdit.rotateCcw",
    "pcbnew.InteractiveEdit.rotateCw",
    "pcbnew.InteractiveEdit.mirrorVertically",
    "pcbnew.InteractiveEdit.mirrorHoriontally",
    "common.Interactive.group",
    "common.Interactive.ungroup",
    "pcbnew.EditorControl.lock",
    "pcbnew.EditorControl.unlock",
    "common.Control.showFootprintEditor",
    "common.Control.showFootprintBrowser",
    "common.Control.show3DViewer",
    "common.Control.updatePcbFromSchematic",
    "pcbnew.EditorControl.importNetlist",
    "pcbnew.DRCTool.runDRC",
    "pcbnew.EditorControl.showEeschema",
    "pcbnew.EditorControl.autoTrackWidth",
    "pcbnew.Control.showPythonConsole",
];

const NOT_IN_KELVIN: [&str; 5] = [
    "pcbnew.Control.zoneDisplayOutlines",
    "pcbnew.Control.zoneDisplayTesselation",
    "common.Control.toggleBoundingBoxes",
    "common.Control.new",
    "common.Control.open",
];

fn loaded() -> Option<State> {
    let path = Path::new(PIC);
    if !path.is_file() {
        return None;
    }
    let mut s = State::blank();
    s.install(open::open(path, s.look(), None).unwrap());
    s.set_view(View::Board);
    Some(s)
}

fn items(rows: &[Row]) -> Vec<(&str, &Pick, Option<&'static str>)> {
    rows.iter()
        .flat_map(|row| match row {
            Row::Item { label, pick, disabled, .. } => vec![(label.as_str(), pick, *disabled)],
            Row::Submenu { rows, .. } => items(rows),
            Row::Separator => Vec::new(),
        })
        .collect()
}

#[test]
fn every_toolbar_action_of_the_board_editor_has_a_button_in_the_strip_or_an_entry_in_its_flyout() {
    let Some(s) = loaded() else { return crate::test_skip::skipped() };
    let strip: BTreeSet<&str> = GROUPS.iter().flat_map(|group| group.iter().map(|action| s.keymap.binding(*action).id)).chain([s.keymap.binding(Action::ClearSelection).id]).collect();
    let rows = flyout_rows(&s, &BOARD_FLYOUT);
    let flyout: BTreeSet<&str> = items(&rows).into_iter().map(|(label, _, _)| label).collect();
    let mut lacking = Vec::new();
    for id in KICAD_TOOLBAR {
        let Some(action) = find_action(id) else { continue };
        if !strip.contains(id) && !flyout.contains(action.get_menu_label()) {
            lacking.push(id);
        }
    }
    super::gap_list::check("NOT_IN_KELVIN (shell/board_toolbar_tests.rs)", &NOT_IN_KELVIN, &lacking);
    for (label, pick, _) in items(&rows) {
        assert!(matches!(pick, Pick::Run(Target::Command(_) | Target::Engine(_))), "{label} runs a command");
    }
}

fn choose(s: &mut State, id: &str) {
    let label = find_action(id).expect("KiCad has the action").get_menu_label();
    let rows = flyout_rows(s, &BOARD_FLYOUT);
    let (_, chosen, disabled) = items(&rows).into_iter().find(|(shown, _, _)| *shown == label).unwrap_or_else(|| panic!("{label} is in the flyout"));
    assert!(disabled.is_none(), "{label} is off: {disabled:?}");
    let chosen = chosen.clone();
    pick(s, &chosen, &mut Tx::default());
}

#[test]
fn the_entries_of_the_board_flyout_run_their_action() {
    let Some(mut s) = loaded() else { return crate::test_skip::skipped() };
    let footprint = s.engine.as_ref().unwrap().design().board.as_ref().unwrap().1.footprints[0].uuid;
    let orientation = |s: &State| s.engine.as_ref().unwrap().design().board.as_ref().unwrap().1.footprints.iter().find(|f| f.uuid == footprint).unwrap().orient.degrees();
    s.set_selection([footprint].into_iter().collect());
    let before = orientation(&s);
    choose(&mut s, "pcbnew.InteractiveEdit.rotateCcw");
    assert_ne!(orientation(&s), before, "Rotate Counterclockwise turns the selected footprint");
    choose(&mut s, "common.Interactive.undo");
    assert_eq!(orientation(&s), before, "Undo takes the turn back");
    let layers = s.ui.layers_open;
    choose(&mut s, "pcbnew.Control.showLayersManager");
    assert_ne!(s.ui.layers_open, layers, "Show Layers Manager toggles the panel");
    choose(&mut s, "common.Interactive.deleteTool");
    assert!(s.tools.active.is_some(), "the Delete tool starts");
    super::tools::cancel(&mut s);
    choose(&mut s, "pcbnew.InteractiveDrawing.via");
    assert!(s.tools.active.is_some(), "the Via tool starts");
}

#[test]
fn the_more_button_of_the_board_strip_opens_the_flyout_under_it_and_a_second_press_closes_it() {
    let path = Path::new(PIC);
    if !path.is_file() {
        return crate::test_skip::skipped();
    }
    let mut rt = runtime(1440.0, 900.0);
    rt.update(|s: &mut State, _| {
        s.install(open::open(path, s.look(), None).unwrap());
        s.manager.shown = false;
        s.set_view(View::Board);
    });
    for _ in 0..60 {
        rt.frame(1.0 / 60.0);
    }
    let [x, y, w, h] = rect_of(&rt, "board-tool-more");
    let centre = (x + w / 2.0, y + h / 2.0);
    rt.pointer_down(centre.0, centre.1);
    rt.pointer_up(centre.0, centre.1);
    for _ in 0..30 {
        rt.frame(1.0 / 60.0);
    }
    let [menu_x, menu_y, menu_w, _] = rect_of(&rt, "context-menu");
    assert!(menu_y >= y + h, "the flyout starts at {menu_y}, under the button that ends at {}", y + h);
    assert!((menu_x + menu_w - (x + w)).abs() < 1.0, "the flyout ends at {}, where the button ends: {}", menu_x + menu_w, x + w);
    rt.pointer_down(centre.0, centre.1);
    rt.pointer_up(centre.0, centre.1);
    for _ in 0..30 {
        rt.frame(1.0 / 60.0);
    }
    let mut open = false;
    rt.update(|s: &mut State, _| open = s.palette.menu.is_some());
    assert!(!open, "a second press on the button closes the flyout");
}

#[test]
fn the_extra_zone_display_modes_are_in_the_board_flyout_only_with_the_advanced_setting() {
    let labels = |s: &State| {
        let rows = flyout_rows(s, &BOARD_FLYOUT);
        items(&rows).into_iter().map(|(label, _, _)| label.to_owned()).collect::<Vec<_>>()
    };
    let extra = ["pcbnew.Control.zoneDisplayOutlines", "pcbnew.Control.zoneDisplayTesselation"].map(|id| find_action(id).unwrap().get_menu_label());
    let mut s = State::blank();
    s.set_view(View::Board);
    assert!(labels(&s).iter().all(|label| !extra.contains(&label.as_str())));
    s.ui.advanced = kelvin_engine::project::advanced_config::AdvancedConfig::parse("ExtraZoneDisplayModes=1");
    assert!(extra.iter().all(|wanted| labels(&s).iter().any(|label| label == wanted)));
}

#[test]
fn the_arc_keep_entries_of_the_flyout_set_the_arc_editing_mode_and_show_it_checked() {
    let mut s = State::blank();
    s.set_view(View::Board);
    let checks = |s: &State| {
        let rows = flyout_rows(s, &BOARD_FLYOUT);
        ["pcbnew.PointEditor.arcKeepCenter", "pcbnew.PointEditor.arcKeepEndpoint", "pcbnew.PointEditor.arcKeepRadius"].map(|id| {
            let label = find_action(id).unwrap().get_menu_label();
            let found = items(&rows).into_iter().find(|(shown, _, _)| *shown == label).unwrap_or_else(|| panic!("{label} is in the flyout"));
            super::palette::menubar::checked(s, match id {
                "pcbnew.PointEditor.arcKeepCenter" => Action::ArcKeepCenter,
                "pcbnew.PointEditor.arcKeepEndpoint" => Action::ArcKeepEndpoint,
                _ => Action::ArcKeepRadius,
            })
            .filter(|_| found.2.is_none())
        })
    };
    assert_eq!(checks(&s), [Some(true), Some(false), Some(false)]);
    s.run(Action::ArcKeepEndpoint);
    assert_eq!((s.ui.pcbnew.editing_arc_edit_mode, checks(&s)), (1, [Some(false), Some(true), Some(false)]));
    s.run(Action::ArcKeepRadius);
    assert_eq!(s.ui.pcbnew.editing_arc_edit_mode, 2);
    s.run(Action::ArcKeepCenter);
    assert_eq!(s.ui.pcbnew.editing_arc_edit_mode, 0);
}

#[test]
fn the_toolbar_icon_size_of_the_common_settings_sets_the_size_of_the_buttons_of_the_board_strip() {
    let path = Path::new(PIC);
    if !path.is_file() {
        return crate::test_skip::skipped();
    }
    let mut rt = runtime(1440.0, 900.0);
    rt.update(|s: &mut State, _| {
        s.install(open::open(path, s.look(), None).unwrap());
        s.manager.shown = false;
        s.set_view(View::Board);
    });
    let mut side = |size: i32| {
        rt.update(|s: &mut State, _| s.ui.common.appearance_toolbar_icon_size = size);
        for _ in 0..10 {
            rt.frame(1.0 / 60.0);
        }
        rect_of(&rt, "board-tool-more")[2]
    };
    assert_eq!((side(16), side(24), side(32)), (20.0, 28.0, 36.0), "the button is the icon size and 4 px");
}

#[test]
fn the_plugins_that_ask_for_a_toolbar_button_get_one_after_the_tools_and_the_others_get_none() {
    let path = Path::new(PIC);
    if !path.is_file() {
        return crate::test_skip::skipped();
    }
    let mut rt = runtime(1440.0, 900.0);
    rt.update(|s: &mut State, _| {
        s.install(open::open(path, s.look(), None).unwrap());
        s.manager.shown = false;
        s.set_view(View::Board);
        let entry = |index: usize, name: &str, shown: bool| super::plugin_runner::Entry { index, name: name.to_owned(), category: String::new(), class_name: String::new(), description: String::new(), path: name.to_owned(), show_toolbar_button: shown };
        s.plugins.entries = vec![entry(0, "Shown", true), entry(1, "Hidden", false)];
    });
    for _ in 0..10 {
        rt.frame(1.0 / 60.0);
    }
    let [x, _, _, _] = rect_of(&rt, "board-plugin-0");
    let [more_x, _, _, _] = rect_of(&rt, "board-tool-more");
    assert!(x < more_x, "the plugin button stands before the More button");
    assert!(!rt.elements().iter().any(|e| e.key.as_deref() == Some("board-plugin-1")), "a plugin that asks for no button has none");
}

#[test]
fn a_plugin_with_an_icon_file_shows_the_picture_on_its_toolbar_button() {
    let path = Path::new(PIC);
    if !path.is_file() {
        return crate::test_skip::skipped();
    }
    let directory = std::env::temp_dir().join(format!("kelvin-plugin-icon-{}", std::process::id()));
    std::fs::create_dir_all(&directory).unwrap();
    let file = directory.join("icon.png");
    image::RgbaImage::from_pixel(24, 24, image::Rgba([200, 40, 40, 255])).save(&file).unwrap();
    let text = format!("[{{\"index\": 0, \"name\": \"Picture\", \"path\": \"{}\", \"icon\": \"icon.png\", \"show_toolbar_button\": true}}]", directory.join("plugin.py").to_string_lossy().replace('\\', "/"));
    let icons = super::plugin_runner::parse_icons(&text);
    assert_eq!(icons.len(), 1, "a relative icon name is taken from the folder of the plugin");
    assert!(icons[0].1.ends_with("icon.png"));
    let mut rt = runtime(1440.0, 900.0);
    rt.update(|s: &mut State, _| {
        s.install(open::open(path, s.look(), None).unwrap());
        s.manager.shown = false;
        s.set_view(View::Board);
        s.plugins.entries = super::plugin_runner::parse_entries(&text);
        s.plugins.set_icons(icons);
    });
    for _ in 0..10 {
        rt.frame(1.0 / 60.0);
    }
    rect_of(&rt, "board-plugin-0");
    rt.update(|s: &mut State, _| assert!(s.plugins.icon(&s.plugins.entries[0].path).is_some(), "the picture of the file is decoded for the button"));
    let _ = std::fs::remove_dir_all(&directory);
}
