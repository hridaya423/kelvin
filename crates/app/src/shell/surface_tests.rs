use std::collections::HashSet;

use rune::{Key, KeyEvent, Mods};
use serde_json::Value;

use super::focus_tests::{focused, frames};
use super::right_drag_tests::board;
use super::{State, View};

fn press(rt: &mut rune::Runtime<State>, key: Key, shift: bool) {
    rt.key(KeyEvent { key, mods: Mods { shift, ..Mods::default() } });
    frames(rt, 2);
}

fn view_with(selected: bool, view: View) -> rune::Runtime<State> {
    let (mut rt, _) = board();
    rt.update(|s: &mut State, _| {
        s.set_view(view);
        if selected {
            let footprint = s.engine.as_ref().unwrap().design().pcb().footprints[0].uuid;
            s.set_selection(HashSet::from([footprint]));
        }
    });
    frames(&mut rt, 30);
    rt
}

fn configurations() -> Vec<(&'static str, bool, View)> {
    vec![("board", false, View::Board), ("board with a part selected", true, View::Board), ("schematic", false, View::Schematic)]
}

fn nodes_that_take_focus(node: &Value, found: &mut Vec<Value>) {
    let takes_focus = node["actions"].as_array().is_some_and(|actions| actions.iter().any(|action| action == "focus"));
    if takes_focus && node["bounds"][2].as_f64().unwrap_or(0.0) > 0.5 && node["bounds"][3].as_f64().unwrap_or(0.0) > 0.5 {
        found.push(node.clone());
    }
    for child in node["children"].as_array().into_iter().flatten() {
        nodes_that_take_focus(child, found);
    }
}

const NAMED_BY_ROLE: [&str; 11] = ["button", "switch", "checkbox", "radio", "tab", "menuitem", "link", "slider", "combobox", "spinbutton", "textbox"];

#[test]
fn every_control_that_takes_focus_on_the_board_and_the_schematic_has_a_name() {
    let mut nameless = Vec::new();
    for (what, selected, view) in configurations() {
        let rt = view_with(selected, view);
        let mut found = Vec::new();
        nodes_that_take_focus(&rt.accessibility_json(), &mut found);
        assert!(found.len() > 10, "{what}: only {} controls take focus", found.len());
        for node in found {
            let named = node["name"].as_str().is_some_and(|name| !name.trim().is_empty());
            let role = node["role"].as_str().unwrap_or_default();
            if !named && NAMED_BY_ROLE.contains(&role) {
                nameless.push(format!("{what}: {role} {}", node["key"].as_str().unwrap_or("(no key)")));
            }
        }
    }
    nameless.sort();
    nameless.dedup();
    assert!(nameless.is_empty(), "controls that a screen reader can only call by their role:\n{}", nameless.join("\n"));
}

fn focus_stops(rt: &rune::Runtime<State>) -> Vec<(String, Option<String>, [f32; 4])> {
    rt.elements().into_iter().filter(|e| e.focusable && !e.inert && !e.exiting && e.opacity > 0.01 && e.visible[2] > 0.5 && e.visible[3] > 0.5 && !e.virtual_extent).map(|e| (e.path, e.label, e.rect)).collect()
}

fn walk(rt: &mut rune::Runtime<State>, shift: bool) -> Vec<String> {
    let mut seen: Vec<String> = Vec::new();
    for _ in 0..400 {
        press(rt, Key::Tab, shift);
        let Some(path) = focused(rt) else { continue };
        let path = path.strip_suffix("/inspector-field").map_or(path.clone(), str::to_owned);
        if seen.first() == Some(&path) {
            return seen;
        }
        seen.push(path);
    }
    panic!("Tab does not come back to its first stop within 400 presses: {:?}", &seen[..seen.len().min(30)]);
}

fn parent_of(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(parent, _)| parent)
}

#[test]
fn tab_and_shift_tab_cycle_through_every_surface_of_the_board_and_the_schematic() {
    let mut faults = Vec::new();
    for (what, selected, view) in configurations() {
        let mut rt = view_with(selected, view);
        let stops = focus_stops(&rt);
        let forward = walk(&mut rt, false);
        let backward = walk(&mut rt, true);
        let reached: HashSet<&str> = forward.iter().map(String::as_str).collect();
        let roving: HashSet<&str> = forward.iter().map(|path| parent_of(path)).collect();
        for (path, label, _) in &stops {
            if !reached.contains(path.as_str()) && !roving.contains(parent_of(path)) {
                faults.push(format!("{what}: Tab never reaches {path} ({})", label.as_deref().unwrap_or("no name")));
            }
        }
        for (direction, walked) in [("Tab", &forward), ("Shift+Tab", &backward)] {
            let once: HashSet<&String> = walked.iter().collect();
            if once.len() != walked.len() {
                let twice: Vec<&String> = walked.iter().filter(|path| walked.iter().filter(|other| other == path).count() > 1).collect();
                faults.push(format!("{what}: {direction} stops twice at {twice:?}"));
            }
        }
        let (mut a, mut b) = (forward.clone(), backward.clone());
        a.sort();
        b.sort();
        if a != b {
            let only = |from: &[String], other: &[String]| from.iter().filter(|path| !other.contains(path)).cloned().collect::<Vec<_>>();
            faults.push(format!("{what}: Shift+Tab visits {} stops and Tab {}; only Tab: {:?}; only Shift+Tab: {:?}", backward.len(), forward.len(), only(&forward, &backward), only(&backward, &forward)));
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

#[test]
fn tab_leaves_the_inspector_at_its_last_row_and_shift_tab_at_its_first() {
    let mut rt = view_with(true, View::Board);
    let mut inspector_rows = Vec::new();
    rt.update(|s: &mut State, _| inspector_rows = s.editable());
    assert!(inspector_rows.len() >= 3, "a footprint has editable properties: {inspector_rows:?}");
    let first = super::inspector::cell_key(&inspector_rows[0]);
    let last = super::inspector::cell_key(inspector_rows.last().unwrap());
    let in_the_inspector = |rt: &rune::Runtime<State>| focused(rt).is_some_and(|path| path.contains("inspector"));

    rt.update(|_: &mut State, tx| tx.focus(first.clone(), true));
    frames(&mut rt, 3);
    assert!(in_the_inspector(&rt), "the first row has the focus: {:?}", focused(&rt));
    let mut left = false;
    for _ in 0..inspector_rows.len() + 40 {
        press(&mut rt, Key::Tab, false);
        if !in_the_inspector(&rt) {
            left = true;
            break;
        }
    }
    assert!(left, "Tab walks the rows of the inspector and then on to the next surface; it stayed inside: {:?}", focused(&rt));

    rt.update(|_: &mut State, tx| tx.focus(first.clone(), true));
    frames(&mut rt, 3);
    let mut left = false;
    for _ in 0..4 {
        press(&mut rt, Key::Tab, true);
        if !in_the_inspector(&rt) {
            left = true;
            break;
        }
    }
    assert!(left, "Shift+Tab on the first row goes back past the controls of the inspector header to the surface before it: {:?}", focused(&rt));

    rt.update(|_: &mut State, tx| tx.focus(last.clone(), true));
    frames(&mut rt, 3);
    let mut left = false;
    for _ in 0..4 {
        press(&mut rt, Key::Tab, false);
        assert!(focused(&rt).is_some_and(|path| !path.contains("inspector-rows")), "Tab on the last row stays among the rows: {:?}", focused(&rt));
        if !in_the_inspector(&rt) {
            left = true;
            break;
        }
    }
    assert!(left, "Tab on the last row goes past the buttons under the rows to the next surface: {:?}", focused(&rt));
}
