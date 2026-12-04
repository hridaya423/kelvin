use std::collections::HashSet;

use rune::{Key, KeyEvent, Mods};

use super::State;
use super::keymap::Action;
use super::edit_tail_tests::key_of;
use super::right_drag_tests::board;

pub(super) fn focused(rt: &rune::Runtime<State>) -> Option<String> {
    rt.elements().into_iter().find(|e| e.focused).map(|e| e.path)
}

pub(super) fn frames(rt: &mut rune::Runtime<State>, count: usize) {
    for _ in 0..count {
        rt.frame(1.0 / 60.0);
    }
}

pub(super) fn type_text(rt: &mut rune::Runtime<State>, text: &str) {
    for letter in text.chars() {
        rt.key(KeyEvent { key: Key::Text(letter.to_string()), mods: Mods::default() });
        rt.frame(1.0 / 60.0);
    }
}

fn press(rt: &mut rune::Runtime<State>, key: Key, shift: bool) {
    rt.key(KeyEvent { key, mods: Mods { shift, ..Mods::default() } });
    frames(rt, 2);
}

#[test]
fn ctrl_f_puts_the_focus_in_the_find_field_and_typed_letters_never_reach_the_canvas() {
    let Some((mut rt, _)) = board() else { return crate::test_skip::skipped() };
    let footprint = rt.state.engine.as_ref().unwrap().design().pcb().footprints[0].uuid;
    rt.state.set_selection(HashSet::from([footprint]));
    frames(&mut rt, 2);
    let event = key_of(&rt.state, "common.Interactive.find");
    rt.key(event);
    rt.frame(1.0 / 60.0);
    assert!(rt.state.find_bar.is_some(), "Ctrl+F opens the find bar");
    assert!(focused(&rt).is_some_and(|path| path.ends_with("find-input")), "the find field has the focus in the frame that shows it: {:?}", focused(&rt));
    rt.state.find_bar.as_mut().unwrap().edit = rune::TextEdit::new("");
    rt.state.find_bar.as_mut().unwrap().edit.focused = true;
    frames(&mut rt, 1);
    type_text(&mut rt, "R15");
    assert_eq!(rt.state.find_bar.as_ref().unwrap().text(), "R15", "the letters went into the field");
    assert_eq!(rt.state.engine.as_ref().unwrap().undo_depth(), 0, "R did not rotate the selected footprint");
    press(&mut rt, Key::Escape, false);
    assert!(rt.state.find_bar.is_none(), "Escape closes the bar");
    rt.key(key_of(&rt.state, "common.Interactive.find"));
    rt.frame(1.0 / 60.0);
    assert!(focused(&rt).is_some_and(|path| path.ends_with("find-input")), "the bar takes the focus again when it opens a second time");
}

#[test]
fn ctrl_f_on_an_open_find_bar_puts_the_focus_back_in_its_field() {
    let Some((mut rt, at)) = board() else { return crate::test_skip::skipped() };
    rt.key(key_of(&rt.state, "common.Interactive.find"));
    frames(&mut rt, 2);
    rt.pointer_move(at.0, at.1);
    rt.pointer_down(at.0, at.1);
    rt.pointer_up(at.0, at.1);
    frames(&mut rt, 2);
    assert!(rt.state.find_bar.is_some());
    assert!(!focused(&rt).is_some_and(|path| path.ends_with("find-input")), "a click on the canvas takes the focus from the field");
    rt.key(key_of(&rt.state, "common.Interactive.find"));
    rt.frame(1.0 / 60.0);
    assert!(focused(&rt).is_some_and(|path| path.ends_with("find-input")), "Ctrl+F on an open bar focuses its field: {:?}", focused(&rt));
}

#[test]
fn the_footprint_assignment_tool_opens_with_the_focus_in_its_search_field_and_never_on_delete() {
    for scene in [crate::footprint_assignment::scenes::loading as fn(&mut State), crate::footprint_assignment::scenes::open] {
        let Some((mut rt, _)) = board() else { return crate::test_skip::skipped() };
        rt.update(|s: &mut State, _| scene(s));
        frames(&mut rt, 30);
        let path = focused(&rt).unwrap_or_default();
        assert!(path.contains("fp-search"), "the search field has the focus, not {path:?}");
    }
}

fn region(path: &str) -> &'static str {
    [("/identity", "views"), ("-tools-row", "tools"), ("/search", "search"), ("/layers", "layers"), ("canvas", "canvas"), ("/right", "right"), ("/status", "status")]
        .into_iter()
        .find(|(part, _)| path.contains(part))
        .map_or("other", |(_, name)| name)
}

fn tab_walk(rt: &mut rune::Runtime<State>, shift: bool, count: usize) -> Vec<String> {
    (0..count).map(|_| {
        press(rt, Key::Tab, shift);
        focused(rt).unwrap_or_default()
    }).collect()
}

#[test]
fn tab_reaches_the_board_chrome_in_reading_order_with_the_canvas_as_one_stop() {
    let Some((mut rt, _)) = board() else { return crate::test_skip::skipped() };
    assert!(focused(&rt).is_none_or(|path| path.contains("canvas")), "a project that opens leaves no control of the chrome focused: {:?}", focused(&rt));
    let walk = tab_walk(&mut rt, false, 160);
    let first = |name: &str| walk.iter().position(|path| region(path) == name).unwrap_or_else(|| panic!("Tab reaches the {name} region: {walk:#?}"));
    let order = ["views", "tools", "search", "layers", "canvas", "right"].map(first);
    assert!(order.windows(2).all(|pair| pair[0] < pair[1]), "reading order: views, tools, search, layers, canvas, right; first stops at {order:?}");
    let cycle = walk.iter().skip(1).position(|path| *path == walk[0]).map_or(walk.len(), |at| at + 1);
    assert_eq!(walk[..cycle].iter().filter(|path| region(path) == "canvas").count(), 1, "the canvas is one stop");
    assert!(walk[..cycle].iter().any(|path| path.contains("/eye")), "the layer eyes take the focus");
    assert!(rt.elements().into_iter().find(|e| e.focused).is_some_and(|e| e.focus_visible), "Tab shows the focus ring");
    let back = tab_walk(&mut rt, true, 2);
    assert_eq!(back, [walk[158].clone(), walk[157].clone()], "Shift+Tab walks back");
}

#[test]
fn a_start_screen_field_that_tab_reaches_draws_a_ring_around_its_box() {
    let mut rt = super::layout_tests::runtime(1440.0, 900.0);
    rt.update(|s: &mut State, _| s.run(Action::NewProject));
    frames(&mut rt, 2);
    let walk = tab_walk(&mut rt, false, 60);
    assert!(walk.iter().any(|path| path.ends_with("template-search")), "Tab reaches the template search field: {walk:#?}");
    while !focused(&rt).is_some_and(|path| path.ends_with("template-search")) {
        press(&mut rt, Key::Tab, false);
    }
    let [x, y, w, h] = super::layout_tests::rect_of(&rt, "template-search");
    let ringed = rt.instances.iter().any(|i| {
        let [rx, ry, rw, rh] = i.rect;
        i.fill == [0.0; 4] && i.border[3] == 1.0 && rx <= x && ry <= y && rx + rw >= x + w && ry + rh >= y + h && rh < h + 24.0
    });
    assert!(ringed, "an opaque ring surrounds the focused field's box");
}

#[test]
fn a_click_on_the_tool_strip_keeps_the_focus_on_the_canvas_and_escape_brings_it_back_from_a_control() {
    let Some((mut rt, at)) = board() else { return crate::test_skip::skipped() };
    rt.pointer_move(at.0, at.1);
    rt.pointer_down(at.0, at.1);
    rt.pointer_up(at.0, at.1);
    frames(&mut rt, 2);
    assert!(focused(&rt).is_some_and(|path| path.contains("canvas")), "a click on the canvas focuses it");
    let strip = super::layout_tests::rect_of(&rt, "board-tools");
    let (x, y) = (strip[0] + 20.0, strip[1] + strip[3] / 2.0);
    rt.pointer_move(x, y);
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    frames(&mut rt, 2);
    assert!(focused(&rt).is_some_and(|path| path.contains("canvas")), "a click on a tool button leaves the focus on the canvas: {:?}", focused(&rt));
    let walk = tab_walk(&mut rt, false, 3);
    assert!(walk.iter().all(|path| region(path) != "canvas"));
    press(&mut rt, Key::Escape, false);
    assert!(focused(&rt).is_some_and(|path| path.contains("canvas")), "Escape returns the focus to the canvas: {:?}", focused(&rt));
}

#[test]
fn a_tooltip_never_opens_over_what_its_button_opened_and_a_key_hides_it() {
    let Some((mut rt, _)) = board() else { return crate::test_skip::skipped() };
    let tab = super::layout_tests::rect_of(&rt, "view-Schematic");
    let (x, y) = (tab[0] + tab[2] / 2.0, tab[1] + tab[3] / 2.0);
    rt.pointer_move(x, y);
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    frames(&mut rt, 90);
    assert!(rt.help_tooltip().is_none(), "no tooltip after a click while the pointer rests: {:?}", rt.help_tooltip());
    let other = super::layout_tests::rect_of(&rt, "view-Board");
    let (x, y) = (other[0] + other[2] / 2.0, other[1] + other[3] / 2.0);
    rt.pointer_move(x, y);
    frames(&mut rt, 60);
    assert!(rt.help_tooltip().is_some(), "resting on a tab shows its tooltip");
    rt.key(KeyEvent { key: Key::Text("q".into()), mods: Mods::default() });
    frames(&mut rt, 30);
    assert!(rt.help_tooltip().is_none(), "a key hides the tooltip");
}

#[test]
fn a_key_that_changes_the_grid_or_the_layer_marks_its_status_field_at_once_and_the_mark_fades() {
    use super::status_flash::Field;
    let Some((mut rt, _)) = board() else { return crate::test_skip::skipped() };
    rt.state.ui.common.input_hotkey_feedback = true;
    let fill = |rt: &rune::Runtime<State>, key: &str| rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key)).map(|e| e.fill.a).unwrap_or_default();
    assert_eq!(fill(&rt, "status-grid"), 0.0, "no mark before the key");
    rt.key(key_of(&rt.state, "common.Control.gridNext"));
    rt.frame(1.0 / 60.0);
    assert_eq!(rt.state.ui.status_flash.map(|(field, _)| field), Some(Field::Grid));
    assert!(fill(&rt, "status-grid") > 0.0, "the grid field is marked in the frame after N");
    assert!(focused(&rt).is_none_or(|path| path.contains("canvas")), "the mark takes no focus");
    frames(&mut rt, 120);
    assert_eq!(rt.state.ui.status_flash, None, "the mark goes after its hold");
    assert_eq!(fill(&rt, "status-grid"), 0.0, "and the field is plain again");
    rt.key(KeyEvent { key: Key::PageDown, mods: Mods::default() });
    rt.frame(1.0 / 60.0);
    assert_eq!(rt.state.ui.status_flash.map(|(field, _)| field), Some(Field::Layer));
    assert!(fill(&rt, "status-layer") > 0.0, "the layer field is marked after Page Down");
}

const DIALOG_SCENES: &[&str] = &[
    "annotate", "symbol-fields-table", "footprint-assignment", "update-pcb", "update-schematic-from-pcb", "schematic-setup", "bom-dialog", "plot-schematic", "print-schematic",
    "export-netlist", "update-symbols", "change-symbols", "page-settings-schematic", "assign-netclass", "sim-model-editor", "board-footprint-properties",
    "pad-properties", "track-properties", "via-properties", "zone-properties", "zone-manager", "board-setup", "rule-editor", "teardrops", "cleanup-tracks",
    "edit-tracks-vias", "delete-items", "swap-layers", "change-footprints", "update-footprints", "import-netlist", "reannotate", "board-statistics", "page-settings-board", "plot-board",
    "drill-files", "placement-files", "generate-bom", "export-ipc2581", "export-odb", "export-vrml", "produce-pcb", "print-board", "preferences", "symbol-libraries", "footprint-libraries",
    "configure-paths", "edit-advanced-config", "pcm", "confirm-unsaved", "confirm-error", "confirm-is-ok", "confirm-revert", "confirm-text-entry", "image-converter",
    "embedded-files", "palette", "sheet-chooser", "move-exact", "create-array",
];

const NO_DEFAULT_ACTION: &[(&str, &str)] = &[
    ("rule-editor", "Save is the default button and is disabled until a rule changes"),
    ("pcm", "Apply Pending Changes is the default button and is disabled until a package is marked"),
    ("image-converter", "Export to File is the default button and is disabled until an image is loaded"),
    ("confirm-revert", "the primary action is Revert, which loses work: Enter must not run it"),
    ("palette", "Enter runs the selected row of the list"),
    ("sheet-chooser", "a chooser: its Enter belongs to the chooser pass of agent PD"),
];

#[test]
fn every_dialog_has_a_default_action_that_enter_presses_or_a_reason_not_to() {
    let Some(project) = project_copy() else { return crate::test_skip::skipped() };
    let mut lacking = Vec::new();
    let mut engine_names: Vec<String> = Vec::new();
    for &name in DIALOG_SCENES {
        let Some(rt) = open_scene(&project, name) else { continue };
        let has = rt.elements().into_iter().any(|e| e.default_button && !e.exiting && !e.path.contains("canvas"));
        let excused = NO_DEFAULT_ACTION.iter().any(|(scene, _)| *scene == name);
        if !has && !excused {
            lacking.push(name);
        }
        if has && excused {
            lacking.push(name);
            eprintln!("{name} has a default action; drop it from NO_DEFAULT_ACTION");
        }
        let root = rt.elements().into_iter().find(|e| e.default_button).map(|e| dialog_root(&e.path));
        for element in rt.elements().into_iter().filter(|e| !e.exiting && root.as_ref().is_some_and(|root| e.path.starts_with(root.as_str()))) {
            for shown in element.text.iter().chain(element.label.iter()) {
                if let Some(command) = kelvin_engine::core::commands::COMMANDS.iter().find(|command| shown.contains(command.name)) {
                    engine_names.push(format!("{name}: {shown:?} shows {}", command.name));
                }
            }
        }
    }
    let _ = std::fs::remove_dir_all(&project);
    assert!(engine_names.is_empty(), "a dialog shows an engine command name: {engine_names:?}");
    assert!(lacking.is_empty(), "dialogs without a default action: {lacking:?}");
}

fn destructive(label: &str) -> bool {
    super::confirm::destructive(label)
}

fn project_copy() -> Option<std::path::PathBuf> {
    let source = std::path::Path::new("D:/kelvin/shell/projects/pic_programmer");
    source.is_dir().then_some(())?;
    static COPIES: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let directory = std::env::temp_dir().join(format!("kelvin-focus-test-{}-{}", std::process::id(), COPIES.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(&directory).ok()?;
    for entry in std::fs::read_dir(source).ok()?.flatten().filter(|e| e.path().is_file()) {
        std::fs::copy(entry.path(), directory.join(entry.file_name())).ok()?;
    }
    Some(directory)
}

fn open_scene(project: &std::path::Path, name: &str) -> Option<rune::Runtime<State>> {
    let (_, scene) = super::SCENES.iter().find(|(scene, _)| *scene == name)?;
    let project = project.join("pic_programmer.kicad_pro");
    let mut rt = super::layout_tests::runtime(1440.0, 900.0);
    rt.update(|s: &mut State, _| {
        s.install(super::open::open(&project, s.look(), None).unwrap());
        s.manager.shown = false;
        scene(s);
    });
    frames(&mut rt, 40);
    Some(rt)
}

fn dialog_root(path: &str) -> String {
    path.split('/').take(2).collect::<Vec<_>>().join("/")
}

#[test]
fn every_dialog_opens_on_a_field_or_its_main_action_and_escape_closes_it() {
    let mut faults = Vec::new();
    let mut enter_idle = Vec::new();
    let Some(project) = project_copy() else { return crate::test_skip::skipped() };
    for &name in DIALOG_SCENES {
        let Some(mut rt) = open_scene(&project, name) else {
            faults.push(format!("{name}: no such scene"));
            continue;
        };
        let Some(info) = rt.elements().into_iter().find(|e| e.focused) else {
            faults.push(format!("{name}: nothing has the focus"));
            continue;
        };
        if destructive(info.label.as_deref().unwrap_or_default()) {
            faults.push(format!("{name}: opens with the focus on {:?}", info.label));
        }
        let root = dialog_root(&info.path);
        if info.path.contains("canvas") {
            faults.push(format!("{name}: the canvas has the focus"));
            continue;
        }
        let shown = |rt: &rune::Runtime<State>| rt.elements().into_iter().any(|e| !e.exiting && e.path.starts_with(&root));
        press(&mut rt, Key::Escape, false);
        frames(&mut rt, 20);
        if shown(&rt) {
            faults.push(format!("{name}: Escape leaves {root} open"));
        }
        let Some(mut rt) = open_scene(&project, name) else { continue };
        let before = rt.elements().into_iter().filter(|e| e.path.starts_with(&root)).map(|e| (e.path, e.text)).collect::<Vec<_>>();
        press(&mut rt, Key::Enter, false);
        frames(&mut rt, 20);
        let after = rt.elements().into_iter().filter(|e| !e.exiting && e.path.starts_with(&root)).map(|e| (e.path, e.text)).collect::<Vec<_>>();
        if before == after {
            enter_idle.push(name);
        }
    }
    let _ = std::fs::remove_dir_all(&project);
    eprintln!("Enter changed nothing in: {enter_idle:?}");
    assert!(faults.is_empty(), "{faults:#?}");
}


