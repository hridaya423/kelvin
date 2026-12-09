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
    fn names_are_unique_and_well_formed() {
        let mut seen = HashSet::new();
        for action in ACTIONS {
            assert!(seen.insert(action.name), "{} appears twice", action.name);
            action.get_tool_name();
        }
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

}
