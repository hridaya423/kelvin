pub mod board_class;
pub mod cable_size;
pub mod color_code;
pub mod electrical_spacing_iec60664;
pub mod electrical_spacing_ipc2221;
pub mod eseries_display;
pub mod fusing_current;
pub mod galvanic_corrosion;
pub mod regulators;
pub mod resistor_calculator;
pub mod rf_attenuators;
pub mod track_width;
pub mod transline;
pub mod transline_models;
pub mod via_size;
pub mod wavelength;

use super::form::Panel;

pub static GROUPS: &[(&str, &[&Panel])] = &[
    ("General system design", &[&regulators::PANEL, &resistor_calculator::PANEL]),
    (
        "Power, current and isolation",
        &[&electrical_spacing_ipc2221::PANEL, &electrical_spacing_iec60664::PANEL, &via_size::PANEL, &track_width::PANEL, &fusing_current::PANEL, &cable_size::PANEL],
    ),
    ("High speed", &[&wavelength::PANEL, &rf_attenuators::PANEL]),
    ("Transmission lines", transline_models::PANELS),
    ("Memo", &[&eseries_display::PANEL, &color_code::PANEL, &board_class::PANEL, &galvanic_corrosion::PANEL]),
];

pub fn all() -> impl Iterator<Item = &'static Panel> {
    GROUPS.iter().flat_map(|(_, panels)| panels.iter().copied())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_slug_is_unique() {
        let mut slugs: Vec<&str> = all().map(|p| p.slug).collect();
        let count = slugs.len();
        slugs.sort_unstable();
        slugs.dedup();
        assert_eq!(slugs.len(), count);
    }
}
