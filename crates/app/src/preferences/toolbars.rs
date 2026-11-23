// Port of KiCad 10.0.8 common/dialogs/panel_toolbar_customization.cpp (the page that edits the toolbar of an editor: the item list, Insert Separator, Insert Spacer, the action filter and Reset to defaults).

use kelvin_engine::settings::toolbar_settings::{ToolbarConfiguration, ToolbarItem};
use rune::TextEdit;

use super::{Preferences, panel};
use crate::shell::State;
use crate::shell::keymap::Scope;
use crate::shell::toolbar_config::{EDITOR_COUNT, EDITORS, ToolbarEditor, Toolbars, default_config};

pub const SPACER_SIZE: i32 = 12;
pub const HITS: usize = 8;

pub struct Toolbar {
    pub draft: Toolbars,
    pub defaults: Vec<ToolbarConfiguration>,
    pub catalog: Vec<(&'static str, String, Scope)>,
    pub changed: [bool; EDITOR_COUNT],
    pub selected: Option<usize>,
    pub filter: TextEdit,
}

impl Toolbar {
    pub fn of(s: &State) -> Toolbar {
        let mut seen: Vec<&'static str> = Vec::new();
        let mut catalog = Vec::new();
        for bind in &s.keymap.binds {
            if !seen.contains(&bind.id) && !bind.name.is_empty() {
                seen.push(bind.id);
                catalog.push((bind.id, s.action_name(bind.action), bind.scope));
            }
        }
        Toolbar { draft: (*s.ui.toolbars).clone(), defaults: EDITORS.iter().map(|&editor| default_config(s, editor)).collect(), catalog, changed: [false; EDITOR_COUNT], selected: None, filter: TextEdit::new("") }
    }

    pub fn working(&self, editor: ToolbarEditor) -> ToolbarConfiguration {
        self.draft.stored(editor).cloned().unwrap_or_else(|| self.defaults[editor as usize].clone())
    }

    pub fn name_of(&self, id: &str) -> String {
        self.catalog.iter().find(|(known, _, _)| *known == id).map_or_else(|| id.to_owned(), |(_, name, _)| name.clone())
    }

    pub fn label_of(&self, item: &ToolbarItem) -> String {
        match item {
            ToolbarItem::Tool(id) => self.name_of(id),
            ToolbarItem::Separator => "Separator".to_owned(),
            ToolbarItem::Spacer(size) => format!("Spacer ({size})"),
            ToolbarItem::Control(name) => format!("Control: {name}"),
            ToolbarItem::Group { name, items } => format!("Group: {name} ({} items)", items.len()),
        }
    }

    pub fn hits(&self, editor: ToolbarEditor) -> Vec<(&'static str, &str)> {
        let query = self.filter.text.trim().to_lowercase();
        let area = editor.area();
        self.catalog.iter().filter(|(_, name, scope)| scope.applies(area) && (query.is_empty() || name.to_lowercase().contains(&query))).take(HITS).map(|(id, name, _)| (*id, name.as_str())).collect()
    }

    fn change(&mut self, editor: ToolbarEditor, edit: impl FnOnce(&mut Vec<ToolbarItem>, &mut Option<usize>)) {
        let mut config = self.working(editor);
        edit(&mut config.items, &mut self.selected);
        self.draft.set_stored(editor, Some(config));
        self.changed[editor as usize] = true;
    }
}

pub fn toolbar_filter_of(s: &mut State) -> &mut TextEdit {
    &mut panel(s).toolbar.filter
}

impl Preferences {
    pub fn toolbar_items(&self, editor: ToolbarEditor) -> Vec<String> {
        self.toolbar.working(editor).items.iter().map(|item| self.toolbar.label_of(item)).collect()
    }
}

fn insert_at(items: &mut Vec<ToolbarItem>, selected: &mut Option<usize>, item: ToolbarItem) {
    let at = selected.map_or(items.len(), |index| (index + 1).min(items.len()));
    items.insert(at, item);
    *selected = Some(at);
}

impl State {
    pub fn preferences_toolbar_select(&mut self, index: usize) {
        panel(self).toolbar.selected = Some(index);
    }

    pub fn preferences_toolbar_add(&mut self, editor: ToolbarEditor, id: &'static str) {
        panel(self).toolbar.change(editor, |items, selected| insert_at(items, selected, ToolbarItem::Tool(id.to_owned())));
    }

    pub fn preferences_toolbar_separator(&mut self, editor: ToolbarEditor) {
        panel(self).toolbar.change(editor, |items, selected| insert_at(items, selected, ToolbarItem::Separator));
    }

    pub fn preferences_toolbar_spacer(&mut self, editor: ToolbarEditor) {
        panel(self).toolbar.change(editor, |items, selected| insert_at(items, selected, ToolbarItem::Spacer(SPACER_SIZE)));
    }

    pub fn preferences_toolbar_delete(&mut self, editor: ToolbarEditor) {
        let Some(index) = panel(self).toolbar.selected.filter(|&index| index < panel(self).toolbar.working(editor).items.len()) else { return };
        panel(self).toolbar.change(editor, |items, selected| {
            items.remove(index);
            *selected = (!items.is_empty()).then(|| index.min(items.len() - 1));
        });
    }

    pub fn preferences_toolbar_move(&mut self, editor: ToolbarEditor, up: bool) {
        let length = panel(self).toolbar.working(editor).items.len();
        let Some(index) = panel(self).toolbar.selected.filter(|&index| index < length) else { return };
        let target = if up { index.checked_sub(1) } else { (index + 1 < length).then_some(index + 1) };
        let Some(target) = target else { return };
        panel(self).toolbar.change(editor, |items, selected| {
            items.swap(index, target);
            *selected = Some(target);
        });
    }

    pub fn preferences_toolbar_reset(&mut self, editor: ToolbarEditor) {
        let toolbar = &mut panel(self).toolbar;
        toolbar.draft.set_stored(editor, None);
        toolbar.changed[editor as usize] = true;
        toolbar.selected = None;
    }

    pub fn apply_toolbar_preferences(&mut self, preferences: &Preferences) {
        for editor in EDITORS {
            let file = super::pages::File::of_toolbar(editor);
            if preferences.touched[file as usize] {
                self.ui.toolbars.set_custom(editor, preferences.number_of(file, "appearance.custom_toolbars") != 0);
            }
            if preferences.toolbar.changed[editor as usize] {
                self.ui.toolbars.set_stored(editor, preferences.toolbar.draft.stored(editor).cloned());
            }
            if preferences.toolbar.changed[editor as usize] || preferences.touched[file as usize] {
                self.ui.toolbars.save(editor);
            }
        }
    }
}
