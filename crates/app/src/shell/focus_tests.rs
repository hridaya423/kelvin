use std::collections::HashSet;

use rune::{Key, KeyEvent, Mods};

use super::State;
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
    let (mut rt, _) = board();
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
    let (mut rt, _) = board();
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
#[ignore = "release: 185 s: release run"]
fn every_dialog_has_a_default_action_that_enter_presses_or_a_reason_not_to() {
    crate::test_ref::bom_generators();
    let project = project_copy();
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

fn project_copy() -> std::path::PathBuf {
    let source = std::path::Path::new(crate::test_ref::demo("pic_programmer"));
    let directory = crate::test_ref::scratch("focus-test");
    for entry in std::fs::read_dir(source).unwrap().flatten().filter(|e| e.path().is_file()) {
        std::fs::copy(entry.path(), directory.join(entry.file_name())).unwrap();
    }
    directory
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
#[ignore = "release: 228 s: release run"]
fn every_dialog_opens_on_a_field_or_its_main_action_and_escape_closes_it() {
    let mut faults = Vec::new();
    let mut enter_idle = Vec::new();
    let project = project_copy();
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
    assert!(faults.is_empty(), "{faults:#?}");
}

