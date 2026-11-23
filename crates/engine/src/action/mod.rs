pub mod action_manager;
pub mod construction_manager;
pub mod grid_helper;
pub mod hotkey_store;
pub mod hotkeys_basic;
pub mod pcb_grid_helper;
pub mod snap_line_manager;
pub mod table;
pub mod tool_action;
pub mod tool_dispatcher;

use std::collections::HashMap;
use std::sync::LazyLock;

pub use table::ACTIONS;
pub use tool_action::{Action, ActionFlags, ActionScope, ActionSource, BoundAction, ToolbarState};

static BY_NAME: LazyLock<HashMap<&'static str, &'static Action>> =
    LazyLock::new(|| ACTIONS.iter().map(|action| (action.name, action)).collect());

pub fn find_action(name: &str) -> Option<&'static Action> {
    BY_NAME.get(name).copied()
}

pub fn default_bindings() -> Vec<BoundAction<'static>> {
    ACTIONS.iter().map(BoundAction::new).collect()
}

pub fn find_by_hot_key<'a, 'b>(
    bindings: &'b [BoundAction<'a>],
    scope: ActionScope,
    hot_key: i32,
) -> impl Iterator<Item = &'b BoundAction<'a>> {
    bindings.iter().filter(move |bound| {
        bound.action.scope == scope && hot_key != 0 && (bound.hot_key == hot_key || bound.hot_key_alt == hot_key)
    })
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::hotkeys_basic::{MD_CTRL, WXK_F3};
    use super::*;

    #[test]
    fn counts_per_source_file() {
        let count = |source| ACTIONS.iter().filter(|action| action.source == source).count();

        assert_eq!(count(ActionSource::Pcbnew), 366);
        assert_eq!(count(ActionSource::Eeschema), 226);
        assert_eq!(count(ActionSource::Common), 189);
        assert_eq!(count(ActionSource::GerbView), 32);
        assert_eq!(count(ActionSource::PlEditor), 10);
        assert_eq!(count(ActionSource::KicadManager), 26);
        assert_eq!(count(ActionSource::Viewer3d), 41);
        assert_eq!(count(ActionSource::Cvpcb), 16);
        assert_eq!(ACTIONS.len(), 906);
    }

    #[test]
    fn names_are_unique_and_well_formed() {
        let mut seen = HashSet::new();
        for action in ACTIONS {
            assert!(seen.insert(action.name), "{} appears twice", action.name);
            action.get_tool_name();
        }
    }

    #[test]
    fn lookup_by_name() {
        let save = find_action("common.Control.save").unwrap();
        assert_eq!(save.default_hotkey, MD_CTRL + 'S' as i32);
        assert_eq!(save.get_friendly_name(), "Save");
        assert!(find_action("common.Control.nothing").is_none());
    }

    #[test]
    fn lookup_by_key_within_a_scope() {
        let bindings = default_bindings();
        let global: Vec<&str> =
            find_by_hot_key(&bindings, ActionScope::Global, MD_CTRL + 'S' as i32).map(|b| b.action.name).collect();
        assert!(global.contains(&"common.Control.save"));
        assert!(find_by_hot_key(&bindings, ActionScope::Active, MD_CTRL + 'S' as i32).next().is_none());
        assert!(find_by_hot_key(&bindings, ActionScope::Global, WXK_F3).count() >= 1);
        assert_eq!(find_by_hot_key(&bindings, ActionScope::Global, 0).count(), 0);
    }

    #[test]
    fn platform_branches_keep_both_values() {
        let redo = find_action("common.Interactive.redo").unwrap();
        assert_eq!(redo.default_hotkey, MD_CTRL + 'Y' as i32);
        assert_eq!(redo.default_hotkey_mac, Some(MD_CTRL + super::hotkeys_basic::MD_SHIFT + 'Z' as i32));

        let reveal = find_action("kicad.Control.OpenProjectDirectory").unwrap();
        assert_eq!(reveal.friendly_name, "Browse Project Files");
        assert_eq!(reveal.friendly_name_mac, Some("Reveal Project in Finder"));
        assert_eq!(reveal.tooltip_mac, Some("Open project folder in Finder"));
    }

    #[test]
    fn rows_without_a_label_are_internal_events() {
        let without_label = ACTIONS.iter().filter(|action| action.friendly_name.is_empty()).count();
        assert_eq!(without_label, 63);
    }
}
