use std::collections::BTreeMap;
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
