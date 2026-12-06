use rune::{Color, oklch, oklcha};

const HUE: f32 = 258.0;
const PORCELAIN_HUE: f32 = 85.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum Appearance {
    #[default]
    Porcelain,
    Cold,
}

impl Appearance {
    pub const ALL: [Appearance; 2] = [Appearance::Porcelain, Appearance::Cold];

    pub fn name(self) -> &'static str {
        match self {
            Appearance::Porcelain => "Light",
            Appearance::Cold => "Dark",
        }
    }

    pub fn colors(self) -> Colors {
        match self {
            Appearance::Porcelain => Colors::porcelain(),
            Appearance::Cold => Colors::cold(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Hash)]
pub struct Colors {
    pub appearance: Appearance,
    pub ground: Color,
    pub substrate: Color,
    pub panel: Color,
    pub raised: Color,
    pub overlay: Color,
    pub edge: Color,
    pub rule: Color,
    pub hover: Color,
    pub active: Color,
    pub pressed: Color,
    pub well: Color,
    pub ink: Color,
    pub ink_muted: Color,
    pub accent: Color,
    pub accent_ink: Color,
    pub accent_wash: Color,
    pub primary: Color,
    pub primary_ink: Color,
    pub error: Color,
    pub warning: Color,
    pub guide: Color,
    pub guide_ink: Color,
    pub wire: Color,
    pub bus: Color,
    pub shadow: Color,
    pub scrim: Color,
    pub axes: [[u8; 3]; 3],
}

impl Colors {
    pub fn cold() -> Colors {
        let ink = oklch(0.935, 0.006, HUE);
        Colors {
            appearance: Appearance::Cold,
            ground: oklch(0.16, 0.013, HUE),
            substrate: oklch(0.185, 0.011, HUE),
            panel: oklch(0.215, 0.014, HUE),
            raised: oklch(0.25, 0.015, HUE),
            overlay: oklch(0.29, 0.016, HUE),
            edge: ink.alpha(0.085),
            rule: ink.alpha(0.06),
            hover: ink.alpha(0.06),
            active: ink.alpha(0.1),
            pressed: ink.alpha(0.115),
            well: oklch(0.185, 0.013, HUE),
            ink,
            ink_muted: oklch(0.756, 0.014, HUE),
            accent: oklch(0.82, 0.085, 232.0),
            accent_ink: oklch(0.21, 0.035, 232.0),
            accent_wash: oklcha(0.82, 0.085, 232.0, 0.14),
            primary: oklch(0.82, 0.085, 232.0),
            primary_ink: oklch(0.21, 0.035, 232.0),
            error: oklch(0.7, 0.16, 22.0),
            warning: oklch(0.82, 0.13, 82.0),
            guide: oklch(0.76, 0.22, 345.0),
            guide_ink: oklch(0.18, 0.05, 345.0),
            wire: oklch(0.78, 0.1, 160.0),
            bus: oklch(0.72, 0.11, 262.0),
            shadow: oklcha(0.08, 0.02, HUE, 0.42),
            scrim: oklcha(0.1, 0.015, HUE, 0.5),
            axes: [[224, 107, 97], [115, 194, 133], [115, 158, 242]],
        }
    }

    pub fn porcelain() -> Colors {
        let ink = oklch(0.215, 0.006, PORCELAIN_HUE);
        Colors {
            appearance: Appearance::Porcelain,
            ground: oklch(0.972, 0.004, PORCELAIN_HUE),
            substrate: oklch(0.958, 0.005, PORCELAIN_HUE),
            panel: oklch(0.985, 0.003, PORCELAIN_HUE),
            raised: oklch(0.995, 0.002, PORCELAIN_HUE),
            overlay: oklch(1.0, 0.0, PORCELAIN_HUE),
            edge: ink.alpha(0.11),
            rule: ink.alpha(0.075),
            hover: ink.alpha(0.04),
            active: ink.alpha(0.07),
            pressed: ink.alpha(0.09),
            well: oklch(0.948, 0.006, PORCELAIN_HUE),
            ink,
            ink_muted: oklch(0.52, 0.008, PORCELAIN_HUE),
            accent: oklch(0.62, 0.135, 48.0),
            accent_ink: oklch(0.99, 0.004, PORCELAIN_HUE),
            accent_wash: ink.alpha(0.07),
            primary: ink,
            primary_ink: oklch(0.99, 0.004, PORCELAIN_HUE),
            error: oklch(0.55, 0.19, 25.0),
            warning: oklch(0.62, 0.13, 70.0),
            guide: oklch(0.55, 0.25, 350.0),
            guide_ink: oklch(0.99, 0.004, 350.0),
            wire: oklch(0.52, 0.12, 155.0),
            bus: oklch(0.5, 0.13, 262.0),
            shadow: oklcha(0.3, 0.02, PORCELAIN_HUE, 0.16),
            scrim: oklcha(0.3, 0.01, PORCELAIN_HUE, 0.28),
            axes: [[189, 77, 56], [56, 138, 87], [56, 107, 184]],
        }
    }
}
