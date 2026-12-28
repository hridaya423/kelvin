use super::{HELP, Item::*, Menu, menu_rows};
use crate::shell::State;
use crate::shell::palette::menu::{Pick, Row};

const MANAGER: &[Menu] = &[
    Menu(
        "File",
        &[A("kicad.Control.newProject"), A("kicad.Control.openProject"), A("kicad.Control.closeProject")],
    ),
    HELP,
];

pub(in crate::shell) fn titles() -> impl Iterator<Item = &'static str> {
    MANAGER.iter().map(|menu| menu.0)
}

pub(in crate::shell) fn manager_rows(s: &State) -> Vec<Row> {
    let mut rows: Vec<Row> = MANAGER
        .iter()
        .map(|menu| Row::Submenu { title: menu.0, rows: menu_rows(s, menu.1) })
        .filter(|row| !matches!(row, Row::Submenu { rows, .. } if rows.is_empty()))
        .collect();
    let recent: Vec<Row> = if s.manager.recent.is_empty() {
        vec![Row::Item { label: "No Recent Projects".to_owned(), keys: Vec::new(), pick: Pick::OpenRecent(std::path::PathBuf::new()), disabled: Some("No recent projects"), checked: None }]
    } else {
        s.manager
            .recent
            .iter()
            .map(|recent| Row::Item {
                label: recent.name.clone(),
                keys: Vec::new(),
                pick: Pick::OpenRecent(recent.file.clone()),
                disabled: (!recent.exists).then_some("The file is not there anymore"),
                checked: None,
            })
            .collect()
    };
    if let Some(Row::Submenu { rows: file, .. }) = rows.iter_mut().find(|row| matches!(row, Row::Submenu { title: "File", .. })) {
        let at = 2.min(file.len());
        file.insert(at, Row::Submenu { title: "Open Recent", rows: recent });
    }
    rows
}
