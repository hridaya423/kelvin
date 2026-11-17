use rune::TextStyle;
use rune_kit::{Kit, Motion, PaletteFocus, PaletteSeed, Radius, Type};

use super::colors::Colors;
use super::{motion, radius, text};

pub fn kit(c: &Colors) -> Kit {
    let mut k = Kit::from_palette_focus(PaletteSeed { bg: c.panel, fg: c.ink, accent: c.accent }, PaletteFocus::Accent);
    k.c.page = c.ground;
    k.c.bg_base = c.panel;
    k.c.layer_01 = c.raised;
    k.c.layer_02 = c.overlay;
    k.c.text_base = c.ink;
    k.c.text_muted = c.ink_muted;
    k.c.icon_base = c.ink;
    k.c.icon_muted = c.ink_muted;
    k.c.text_accent = c.accent;
    k.c.icon_accent = c.accent;
    k.c.bg_accent = c.accent;
    k.c.submit_fg = c.accent_ink;
    k.c.submit_icon = c.accent_ink;
    k.c.border_focus = c.accent;
    k.c.hover = c.hover;
    k.c.pressed = c.active;
    k.c.border_base = c.edge;
    k.c.border_muted = c.rule;
    k.ty = Type {
        ui: text::BODY,
        ui_medium: TextStyle { weight: 500.0, ..text::BODY },
        ui_compact: text::BODY.lh(16.0),
        small: text::LABEL,
        small_medium: text::LABEL_STRONG,
        body: text::BODY,
        body_medium: TextStyle { weight: 500.0, ..text::BODY },
        text_small: text::BODY,
        text_small_medium: TextStyle { weight: 500.0, ..text::BODY },
        text_xsmall: text::LABEL,
        text_xsmall_medium: text::LABEL_STRONG,
        mono: text::MONO,
    };
    k.radius = Radius { xs: radius::KEYCAP, sm: radius::TIP, md: radius::ROW, lg: radius::PANEL, xl: radius::SHEET };
    k.motion = Motion { control: motion::FAST, overlay: motion::FAST, disclosure: motion::MODERATE };
    k
}
