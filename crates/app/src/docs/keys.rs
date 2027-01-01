use kelvin_engine::project::book_reorder::Shift;
use rune::{Key, KeyEvent, Tx};

use crate::shell::State;
use crate::shell::keymap::{Action, Area};

fn stays(action: Action) -> bool {
    matches!(
        action,
        Action::Palette
            | Action::ToggleDocs
            | Action::ToggleBom
            | Action::OpenPreferences
            | Action::Hotkeys
            | Action::QuitEditor
            | Action::NewTab
            | Action::NextTab
            | Action::PreviousTab
            | Action::AgentWorkspace
            | Action::ToggleLeftDock
            | Action::ProjectFiles
            | Action::AgentBar
            | Action::AgentMode
            | Action::StopAgent
            | Action::AcceptProposal
            | Action::RejectProposal
    )
}

fn leaves_by_key(action: Action) -> bool {
    matches!(
        action,
        Action::ViewSchematic | Action::ViewBoard | Action::View3d | Action::ViewGerber | Action::FootprintEditor | Action::SymbolEditor | Action::ProjectManager | Action::CloseProject | Action::RunDrc | Action::RunErc | Action::ToggleChecks
    )
}

fn of_the_canvas(action: Action) -> bool {
    matches!(action, Action::Delete | Action::Cut | Action::Copy | Action::Rotate | Action::Find)
}

pub fn takes(s: &mut State, action: Action) -> bool {
    match action {
        Action::Save => {
            s.docs_save();
            true
        }
        Action::Undo | Action::Redo => {
            s.docs_undo(action == Action::Redo);
            true
        }
        _ if stays(action) => false,
        _ if of_the_canvas(action) => true,
        _ => !s.close_docs(),
    }
}

pub fn on_key(s: &mut State, ev: &KeyEvent, tx: &mut Tx) -> bool {
    if ev.key == Key::Tab && !ev.mods.ctrl && !ev.mods.alt && !ev.mods.cmd {
        return false;
    }
    if ev.key == Key::Command('e') && !ev.mods.shift {
        s.docs_toggle_edit(tx);
        return true;
    }
    if ev.key == Key::Left && (ev.mods.cmd || ev.mods.alt) && !ev.mods.shift && s.docs.as_ref().is_some_and(|d| d.naming.is_none() && d.draft.is_none()) {
        s.docs_back(tx);
        return true;
    }
    if let Some(shift) = match (&ev.key, ev.mods.shift) {
        (Key::Up, false) => Some(Shift::Up),
        (Key::Down, false) => Some(Shift::Down),
        (Key::Right, true) => Some(Shift::In),
        (Key::Left, true) => Some(Shift::Out),
        _ => None,
    }
    .filter(|_| ev.mods.alt && !ev.mods.cmd && s.docs.as_ref().is_some_and(|d| d.naming.is_none() && d.renaming.is_none() && d.draft.is_none()))
    {
        s.docs_move_open(shift);
        return true;
    }
    let areas = [s.area(), Area::Schematic, Area::Board];
    let Some(action) = areas.into_iter().flat_map(|area| s.keymap.actions(ev, tx, area)).find(|action| *action == Action::Save || stays(*action) || leaves_by_key(*action)) else { return false };
    tx.instant();
    s.run_deferred(action);
    true
}
