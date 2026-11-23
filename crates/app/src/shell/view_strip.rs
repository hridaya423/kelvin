use rune::{El, Icon, el, row};

use super::chrome::{pill, tool_button, toolbar_button};
use super::keymap::Action;
use super::palette::{Target, disabled, menubar};
use super::State;
use crate::theme::space;

pub type Group = &'static [Action];

pub fn strip(s: &State, key: &'static str, groups: &[Group], glyph: fn(Action) -> &'static Icon) -> El {
    let c = &s.theme.c;
    let size = toolbar_button(s);
    let mut items = Vec::new();
    for (i, group) in groups.iter().enumerate() {
        if i > 0 {
            items.push(el().key(format!("{key}-gap-{i}")).w(1.0).h(16.0).mx(3.0).fill(c.edge));
        }
        for &action in *group {
            let binding = s.keymap.binding(action);
            let name = binding.name.clone();
            let off = disabled(s, &Target::Command(action));
            let on = menubar::checked(s, action) == Some(true);
            let mut button = tool_button(c, format!("{key}-{}", binding.id), glyph(action), size, on).label(name.clone());
            button = match off {
                Some(reason) => button.disabled(true).help(reason).opacity(0.4),
                None => button.help(name).help_keys(s.keymap.caps(action)).on_press(move |s: &mut State| s.run(action)),
            };
            items.push(button);
        }
    }
    pill(c).key(key).px(4.0).gap(2.0).children(items)
}

pub fn row_of(s: &State, key: &'static str, groups: &[Group], glyph: fn(Action) -> &'static Icon) -> El {
    row().key(format!("{key}-row")).pin(Some(0.0), Some(space::TOOL_STRIP_TOP), Some(0.0), None).justify_center().child(strip(s, key, groups, glyph))
}
