use rune::{El, Icon, el, row};

use super::chrome::{action_button, pill, toolbar_button};
use super::keymap::Action;
use super::palette::{Target, disabled, menubar};
use super::toolbar_config::{self, Slot, ToolbarEditor};
use super::State;
use crate::theme::space;

pub type Group = &'static [Action];

pub fn buttons(s: &State, key: &'static str, editor: ToolbarEditor, glyph: &dyn Fn(Action) -> Option<&'static Icon>, running: &dyn Fn(Action) -> bool) -> Vec<El> {
    let c = &s.theme.c;
    let size = toolbar_button(s);
    let mut items = Vec::new();
    for (i, slot) in toolbar_config::slots(s, editor).into_iter().enumerate() {
        match slot {
            Slot::Gap => items.push(el().key(format!("{key}-gap-{i}")).w(1.0).h(16.0).mx(3.0).fill(c.edge)),
            Slot::Spacer(width) => items.push(el().key(format!("{key}-space-{i}")).w(width.max(0) as f32).h(1.0)),
            Slot::Action(action) => {
                let binding = s.keymap.binding(action);
                let name = binding.name.clone();
                let off = disabled(s, &Target::Command(action));
                let mut button = action_button(c, format!("{key}-{}", binding.id), glyph(action), &name, size, running(action)).label(name.clone());
                button = match off {
                    Some(reason) => button.disabled(true).help(reason).opacity(0.4),
                    None => button.help(name).help_keys(s.keymap.caps(action)).on_press(move |s: &mut State| s.run(action)),
                };
                items.push(button);
            }
        }
    }
    items
}

pub fn strip(s: &State, key: &'static str, editor: ToolbarEditor, glyph: fn(Action) -> Option<&'static Icon>) -> El {
    let items = buttons(s, key, editor, &glyph, &|action| menubar::checked(s, action) == Some(true));
    pill(&s.theme.c).key(key).px(4.0).gap(2.0).children(items)
}

pub fn row_of(s: &State, key: &'static str, editor: ToolbarEditor, glyph: fn(Action) -> Option<&'static Icon>) -> El {
    row().key(format!("{key}-row")).pin(Some(0.0), Some(space::TOOL_STRIP_TOP), Some(0.0), None).justify_center().child(strip(s, key, editor, glyph))
}
