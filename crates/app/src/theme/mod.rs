use rune_kit::{Kit, PaletteFocus, PaletteSeed};

mod colors;
mod layers;
pub mod motion;
pub mod schematic;
pub mod text;

pub use colors::Colors;
pub use layers::LayerPalette;

pub mod radius {
    pub const INSET: f32 = 4.0;
    pub const PANEL: f32 = 12.0;
    pub const ROW: f32 = PANEL - INSET;
    pub const SHEET: f32 = 14.0;
    pub const SHEET_INSET: f32 = 6.0;
    pub const SHEET_ROW: f32 = SHEET - SHEET_INSET;
    pub const TIP: f32 = 6.0;
    pub const KEYCAP: f32 = 4.0;
}

pub mod space {
    pub const EDGE: f32 = 12.0;
    pub const TOOL_STRIP_TOP: f32 = EDGE + 46.0;
    pub const CONTROL: f32 = 36.0;
    pub const ROW_H: f32 = 28.0;
    pub const ROW_PAD: f32 = 8.0;
    pub const STATUS_H: f32 = 28.0;
}

pub struct Theme {
    pub c: Colors,
}

impl Theme {
    pub fn cold() -> Theme {
        Theme { c: Colors::cold() }
    }
}

pub fn kit(c: &Colors) -> Kit {
    let mut kit = Kit::from_palette_focus(PaletteSeed { bg: c.raised, fg: c.ink, accent: c.accent }, PaletteFocus::Accent);
    kit.c.submit_fg = c.accent_ink;
    kit.c.submit_icon = c.accent_ink;
    kit.c.text_muted = c.ink_muted;
    kit.c.icon_muted = c.ink_muted;
    kit.radius = rune_kit::Radius { xs: radius::KEYCAP, sm: radius::TIP, md: radius::ROW, lg: radius::PANEL, xl: radius::SHEET };
    kit.motion = rune_kit::Motion { control: motion::FAST, overlay: motion::MODERATE, disclosure: motion::MODERATE };
    kit.ty.ui = text::BODY;
    kit.ty.ui_medium = text::BODY_STRONG;
    kit.ty.ui_compact = text::BODY;
    kit.ty.small = text::MICRO;
    kit.ty.small_medium = text::MICRO;
    kit.ty.text_small = text::LABEL;
    kit.ty.text_small_medium = text::LABEL_STRONG;
    kit.ty.mono = text::MONO;
    kit
}
