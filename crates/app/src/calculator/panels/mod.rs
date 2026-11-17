pub mod via_size;

use super::form::Panel;

pub static PANELS: &[&Panel] = &[&via_size::PANEL];

pub static GROUPS: &[(&str, &[&Panel])] = &[("Power, current and isolation", &[&via_size::PANEL])];
