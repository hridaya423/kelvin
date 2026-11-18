use kelvin_engine::calc::units::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Units {
    Fixed,
    Length,
    Thickness,
    Frequency,
    Angle,
    Resistor,
    LinearResistance,
    CableLength,
    Voltage,
    Power,
    Speed,
    Time,
}

impl Units {
    pub fn labels(self) -> &'static [&'static str] {
        match self {
            Units::Fixed => &[],
            Units::Length => &["mm", "um", "cm", "mil", "inch"],
            Units::Thickness => &["mm", "\u{b5}m", "cm", "mil", "inch", "oz/ft\u{b2}"],
            Units::Frequency => &["GHz", "MHz", "kHz", "Hz"],
            Units::Angle => &["rad", "deg"],
            Units::Resistor => &["\u{3a9}", "k\u{3a9}"],
            Units::LinearResistance => &["\u{3a9}/m", "\u{3a9}/km", "\u{3a9}/ft", "\u{3a9}/1000ft"],
            Units::CableLength => &["cm", "m", "km", "inch", "feet"],
            Units::Voltage => &["mV", "V"],
            Units::Power => &["mW", "W"],
            Units::Speed => &["m/s", "ft/s", "km/h", "mi/h"],
            Units::Time => &["ns", "ps"],
        }
    }

    pub fn scale(self, index: usize) -> f64 {
        let scales: &[f64] = match self {
            Units::Fixed => &[1.0],
            Units::Length => &[UNIT_MM, UNIT_MICRON, UNIT_CM, UNIT_MIL, UNIT_INCH],
            Units::Thickness => &[UNIT_MM, UNIT_MICRON, UNIT_CM, UNIT_MIL, UNIT_INCH, UNIT_OZSQFT],
            Units::Frequency => &[UNIT_GHZ, UNIT_MHZ, UNIT_KHZ, 1.0],
            Units::Angle => &[UNIT_RADIAN, UNIT_DEGREE],
            Units::Resistor => &[UNIT_OHM, UNIT_KOHM],
            Units::LinearResistance => &[UNIT_OHM_PER_METER, UNIT_OHM_PER_KILOMETER, UNIT_OHM_PER_FEET, UNIT_OHM_PER_1000FEET],
            Units::CableLength => &[UNIT_CM, UNIT_M, UNIT_KM, UNIT_INCH, UNIT_FEET],
            Units::Voltage => &[UNIT_MILLIVOLT, UNIT_VOLT],
            Units::Power => &[UNIT_MILLIWATT, UNIT_WATT],
            Units::Speed => &[UNIT_METER_PER_SECOND, UNIT_FEET_PER_SECOND, UNIT_KILOMETER_PER_HOUR, UNIT_MILES_PER_HOUR],
            Units::Time => &[UNIT_NSECOND, UNIT_PSECOND],
        };
        scales.get(index).copied().unwrap_or(1.0)
    }

    /// The scale of voltage and power is the number of displayed units in one base unit; every other scale is the
    /// number of base units in one displayed unit (`unit_selector.cpp`).
    fn inverted(self) -> bool {
        matches!(self, Units::Voltage | Units::Power)
    }

    pub fn to_si(self, value: f64, index: usize) -> f64 {
        if self.inverted() { value / self.scale(index) } else { value * self.scale(index) }
    }

    pub fn from_si(self, value: f64, index: usize) -> f64 {
        if self.inverted() { value * self.scale(index) } else { value / self.scale(index) }
    }
}

#[cfg(test)]
mod tests {
    use super::Units;

    #[test]
    fn voltage_and_power_scale_the_other_way() {
        assert_eq!(Units::Voltage.to_si(500.0, 0), 0.5);
        assert_eq!(Units::Voltage.from_si(0.5, 0), 500.0);
        assert_eq!(Units::Length.to_si(2.0, 0), 0.002);
        assert!((Units::Thickness.from_si(35e-6, 1) - 35.0).abs() < 1e-9);
    }
}
