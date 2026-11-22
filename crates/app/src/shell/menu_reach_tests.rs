use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use super::palette::{Target, menubar};
use super::{State, View};

const EDITORS: [View; 4] = [View::Board, View::Schematic, View::Symbol, View::Footprint];

const EXCEPTIONS: [(&str, &str); 1] = [("pcbnew.EditorControl.rescueAutosave", "KiCad binds the action to no handler: the entry of the File menu does nothing there too")];

pub(super) fn ledger_status() -> BTreeMap<String, String> {
    let directory = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../docs/parity");
    let mut status = BTreeMap::new();
    for number in ["02", "03", "04", "05"] {
        let file = std::fs::read_dir(&directory).expect("the ledger folder exists").flatten().map(|entry| entry.path()).find(|path| path.file_name().is_some_and(|name| name.to_string_lossy().starts_with(&format!("{number}-"))));
        let text = std::fs::read_to_string(file.expect("the ledger file exists")).expect("the ledger file reads");
        for line in text.lines().filter(|line| line.starts_with("| ")) {
            let cells: Vec<&str> = line.trim_end().trim_end_matches('|').split('|').skip(1).map(str::trim).collect();
            let Some(first) = cells.first() else { continue };
            if cells.len() < 8 {
                continue;
            }
            for name in first.split('`').skip(1).step_by(2).filter(|name| name.contains('.')) {
                status.insert(name.to_owned(), cells[6].to_owned());
            }
        }
    }
    status
}

#[test]
fn a_done_row_of_the_action_ledger_has_no_inert_entry_in_the_menu_bar_of_an_editor() {
    let status = ledger_status();
    assert!(status.len() > 800, "the ledger names {} actions", status.len());
    let mut s = State::blank();
    let mut inert = Vec::new();
    for view in EDITORS {
        s.set_view(view);
        for group in menubar::groups(&s, "") {
            for hit in group.hits {
                if let Target::Menu(name) = hit.target
                    && status.get(name).is_some_and(|status| status == "done")
                    && !EXCEPTIONS.iter().any(|(excepted, _)| *excepted == name)
                {
                    inert.push(format!("{view:?}/{}: {name}", group.title));
                }
            }
        }
    }
    assert!(inert.is_empty(), "rows that are `done` while their menu entry does nothing:\n{}", inert.join("\n"));
}

fn ids_of(s: &State, target: &Target) -> Vec<String> {
    match target {
        Target::Command(action) => {
            let mut of_action = s.keymap.binds.iter().filter(|bind| bind.action == *action);
            let in_view: Vec<String> = of_action.clone().filter(|bind| bind.scope.applies(s.area())).map(|bind| bind.id.to_owned()).collect();
            if in_view.is_empty() { of_action.next().map(|bind| bind.id.to_owned()).into_iter().collect() } else { in_view }
        }
        Target::Engine(name) => kelvin_engine::core::COMMANDS.iter().find(|def| def.name == *name).map(|def| def.kicad_actions.iter().map(|id| (*id).to_owned()).collect()).unwrap_or_default(),
        _ => Vec::new(),
    }
}

pub(super) const REACH_EDITORS: [(&str, View); 6] = [("board", View::Board), ("schematic", View::Schematic), ("symbol", View::Symbol), ("footprint", View::Footprint), ("gerber", View::Gerber), ("3d", View::Board3d)];

pub(super) fn kelvin_reach() -> BTreeMap<(&'static str, &'static str), BTreeSet<String>> {
    use super::tools::SheetDrawKind;
    let mut reach: BTreeMap<(&'static str, &'static str), BTreeSet<String>> = BTreeMap::new();
    let mut s = State::blank();
    for (editor, view) in REACH_EDITORS {
        s.set_view(view);
        let area = s.area();
        let mut menu_bar = BTreeSet::new();
        let mut inert = BTreeSet::new();
        for group in menubar::groups(&s, "") {
            for hit in group.hits {
                match &hit.target {
                    Target::Menu(name) => {
                        inert.insert((*name).to_owned());
                    }
                    target => menu_bar.extend(ids_of(&s, target)),
                }
            }
        }
        let context: BTreeSet<String> = match view {
            View::Board => super::palette::menu::context_menu_actions(&s, false).into_iter().map(str::to_owned).collect(),
            View::Schematic => super::palette::menu::context_menu_actions(&s, true).into_iter().map(str::to_owned).collect(),
            _ => BTreeSet::new(),
        };
        let hotkey: BTreeSet<String> = s.keymap.binds.iter().filter(|bind| bind.scope.applies(area) && !s.keymap.caps(bind.action).is_empty()).map(|bind| bind.id.to_owned()).collect();
        let mut palette: BTreeSet<String> = s.keymap.binds.iter().filter(|bind| bind.scope.applies(area)).map(|bind| bind.id.to_owned()).collect();
        palette.extend(kelvin_engine::core::COMMANDS.iter().flat_map(|def| def.kicad_actions.iter().map(|id| (*id).to_owned())));
        let id_of = |action| s.keymap.binding(action).id.to_owned();
        let toolbar: BTreeSet<String> = match view {
            View::Board => super::board_strip::GROUPS.iter().flat_map(|group| group.iter().map(|action| id_of(*action))).chain([id_of(super::keymap::Action::ClearSelection)]).collect(),
            View::Footprint => super::board_strip::FOOTPRINT_GROUPS.iter().flat_map(|group| group.iter().map(|action| id_of(*action))).chain(super::board_strip::FLYOUT.iter().flat_map(|(_, ids)| ids.iter().map(|id| (*id).to_owned()))).chain([id_of(super::keymap::Action::ClearSelection)]).collect(),
            View::Schematic => super::sheet_strip::GROUPS.iter().flat_map(|group| group.iter().map(|kind: &SheetDrawKind| id_of(kind.action()))).chain([id_of(super::keymap::Action::ClearSelection)]).collect(),
            View::Symbol => super::symbol_editor::strip::KINDS.iter().map(|kind| id_of(kind.action())).chain([id_of(super::keymap::Action::ClearSelection)]).collect(),
            _ => BTreeSet::new(),
        };
        for (way, ids) in [("menu bar", menu_bar), ("menu bar, inert", inert), ("context menu", context), ("hotkey", hotkey), ("palette", palette), ("toolbar", toolbar)] {
            reach.insert((editor, way), ids);
        }
    }
    reach
}

#[test]
#[ignore]
fn write_the_reach_of_kelvin_to_a_file() {
    let mut json = String::from("{\n");
    let reach = kelvin_reach();
    for (index, ((editor, way), ids)) in reach.iter().enumerate() {
        let list = ids.iter().map(|id| format!("\"{id}\"")).collect::<Vec<_>>().join(", ");
        json.push_str(&format!("  \"{editor}|{way}\": [{list}]{}\n", if index + 1 == reach.len() { "" } else { "," }));
    }
    json.push('}');
    std::fs::write("D:/kelvin/output-hold/kelvin-reach.json", json).expect("write the reach file");
}

const RATCHET_WAYS: [&str; 2] = ["menu bar", "hotkey"];

fn baseline_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../docs/parity/reach-open.txt")
}

fn lacking_ways() -> BTreeMap<String, String> {
    let directory = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../docs/parity");
    let kicad: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(directory.join("kicad-reach.json")).expect("the KiCad reach file exists")).expect("the KiCad reach file is JSON");
    let status = ledger_status();
    let reach = kelvin_reach();
    let mut lacking = BTreeMap::new();
    for (id, per_editor) in kicad.as_object().expect("an object of action ids") {
        if status.get(id).is_none_or(|status| status != "done") || EXCEPTIONS.iter().any(|(excepted, _)| excepted == id) {
            continue;
        }
        for (editor, _) in REACH_EDITORS {
            for way in RATCHET_WAYS {
                let Some(source) = per_editor.get(editor).and_then(|ways| ways.get(way)).and_then(|source| source.as_str()) else { continue };
                if !reach.get(&(editor, way)).is_some_and(|ids| ids.contains(id)) {
                    lacking.insert(format!("{editor}|{way}|{id}"), source.to_owned());
                }
            }
        }
    }
    lacking
}

#[test]
fn the_ways_that_kicad_gives_a_done_row_and_kelvin_lacks_are_the_ones_listed_in_the_baseline() {
    let baseline: BTreeSet<String> = std::fs::read_to_string(baseline_path()).expect("the baseline exists").lines().filter_map(|line| line.split('\t').next()).map(str::to_owned).filter(|line| !line.is_empty()).collect();
    let lacking = lacking_ways();
    let found: BTreeSet<String> = lacking.keys().cloned().collect();
    let new: Vec<String> = found.difference(&baseline).map(|key| format!("{key} ({})", lacking[key])).collect();
    let closed: Vec<&String> = baseline.difference(&found).collect();
    assert!(new.is_empty(), "a row is `done` while Kelvin lacks the way that KiCad gives it: add the way, or set the row back to `partial` (editor|way|action, KiCad source):\n{}", new.join("\n"));
    for key in closed {
        super::gap_list::stale("docs/parity/reach-open.txt (run the ignored test write_the_reach_baseline)", key);
    }
}

#[test]
#[ignore]
fn write_the_reach_baseline() {
    let text: String = lacking_ways().iter().map(|(key, source)| format!("{key}\t{source}\n")).collect();
    std::fs::write(baseline_path(), text).expect("write the baseline");
}
