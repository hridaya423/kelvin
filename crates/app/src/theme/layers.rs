use kelvin_render::pcb::Palette;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LayerPalette {
    Kelvin,
    KiCad,
    KiCadClassic,
    User,
}

impl LayerPalette {
    pub const ALL: [LayerPalette; 3] = [LayerPalette::Kelvin, LayerPalette::KiCad, LayerPalette::KiCadClassic];

    pub fn name(self) -> &'static str {
        match self {
            LayerPalette::Kelvin => "Kelvin",
            LayerPalette::KiCad => "KiCad",
            LayerPalette::KiCadClassic => "KiCad Classic",
            LayerPalette::User => "User",
        }
    }

    pub fn board(self) -> Palette {
        match self {
            LayerPalette::Kelvin => Palette::Kelvin,
            LayerPalette::KiCad | LayerPalette::User => Palette::KiCad,
            LayerPalette::KiCadClassic => Palette::KiCadClassic,
        }
    }
}
