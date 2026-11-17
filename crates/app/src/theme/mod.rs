mod colors;
mod kit;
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
    pub const CONTROL: f32 = 36.0;
    pub const ROW_H: f32 = 28.0;
    pub const ROW_PAD: f32 = 8.0;
    pub const STATUS_H: f32 = 28.0;
}

pub struct Theme {
    pub c: Colors,
    pub kit: rune_kit::Kit,
}

impl Theme {
    pub fn cold() -> Theme {
        let c = Colors::cold();
        Theme { kit: kit::kit(&c), c }
    }
}
