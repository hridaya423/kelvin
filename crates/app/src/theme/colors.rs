use rune::{Color, oklch, oklcha};

const HUE: f32 = 258.0;

#[derive(Clone, Copy, Debug, PartialEq, Hash)]
pub struct Colors {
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
    pub error: Color,
    pub warning: Color,
    pub wire: Color,
    pub bus: Color,
    pub shadow: Color,
    pub scrim: Color,
}

impl Colors {
    pub fn cold() -> Colors {
        let ink = oklch(0.935, 0.006, HUE);
        Colors {
            ground: oklch(0.16, 0.013, HUE),
            substrate: oklch(0.185, 0.011, HUE),
            panel: oklch(0.215, 0.014, HUE),
            raised: oklch(0.25, 0.015, HUE),
            overlay: oklch(0.29, 0.016, HUE),
            edge: ink.alpha(0.085),
            rule: ink.alpha(0.06),
            hover: ink.alpha(0.06),
            active: ink.alpha(0.1),
            pressed: ink.alpha(0.1),
            well: oklch(0.185, 0.013, HUE),
            ink,
            ink_muted: oklch(0.715, 0.014, HUE),
            accent: oklch(0.82, 0.085, 232.0),
            accent_ink: oklch(0.21, 0.035, 232.0),
            accent_wash: oklcha(0.82, 0.085, 232.0, 0.14),
            error: oklch(0.7, 0.16, 22.0),
            warning: oklch(0.82, 0.13, 82.0),
            wire: oklch(0.78, 0.1, 160.0),
            bus: oklch(0.72, 0.11, 262.0),
            shadow: oklcha(0.08, 0.02, HUE, 0.42),
            scrim: oklcha(0.1, 0.015, HUE, 0.5),
        }
    }
}
