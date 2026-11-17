// Port of KiCad 10.0.8 pcb_calculator/common_data.cpp.

pub struct StandardMaterial {
    pub value: f64,
    pub name: &'static str,
}

const fn material(value: f64, name: &'static str) -> StandardMaterial {
    StandardMaterial { value, name }
}

pub const RELATIVE_DIELECTRIC_CONSTANTS: [StandardMaterial; 17] = [
    material(4.5, "FR4"),
    material(3.67, "Isola FR408"),
    material(4.04, "Isola 370HR"),
    material(3.55, "Rogers RO4003C"),
    material(3.66, "Rogers R4350B"),
    material(9.8, "alumina (Al2O3)"),
    material(3.78, "fused quartz"),
    material(3.38, "RO4003"),
    material(2.2, "RT/duroid 5880"),
    material(10.2, "RT/duroid 6010LM"),
    material(2.1, "teflon (PTFE)"),
    material(4.0, "PVC"),
    material(2.3, "PE"),
    material(6.6, "beryllia (BeO)"),
    material(8.7, "aluminum nitride"),
    material(11.9, "silicon"),
    material(12.9, "GaAs"),
];

pub const LOSS_TANGENTS: [StandardMaterial; 18] = [
    material(0.02, "FR4 @ 1GHz"),
    material(0.012, "Isola FR408 @ 2 GHz"),
    material(0.021, "Isola 370HR @ 2 GHz"),
    material(0.0027, "Rogers RO4003C @ 10 GHz"),
    material(0.0021, "Rogers RO4003C @ 2.5 GHz"),
    material(0.0037, "Rogers RO4350B @ 10 GHz"),
    material(0.0031, "Rogers RO4350B @ 2.5 GHz"),
    material(3e-4, "beryllia @ 10GHz"),
    material(2e-4, "aluminia (Al2O3) @ 10GHz"),
    material(1e-4, "fused quartz @ 10GHz"),
    material(0.002, "RO4003 @ 10GHz"),
    material(9e-4, "RT/duroid 5880 @ 10GHz"),
    material(2e-4, "teflon (PTFE) @ 1MHz"),
    material(0.05, "PVC @ 1MHz"),
    material(2e-4, "PE @ 1MHz"),
    material(0.001, "aluminum nitride @ 10GHz"),
    material(0.015, "silicon @ 10GHz"),
    material(0.002, "GaAs @ 10GHz"),
];

pub const RESISTIVITIES_OHM_M: [StandardMaterial; 10] = [
    material(2.4e-8, "gold"),
    material(1.72e-8, "copper"),
    material(1.62e-8, "silver"),
    material(12.4e-8, "tin"),
    material(10.5e-8, "platinum"),
    material(2.62e-8, "aluminum"),
    material(6.9e-8, "nickel"),
    material(3.9e-8, "brass (66Cu 34Zn)"),
    material(9.71e-8, "iron"),
    material(6.0e-8, "zinc"),
];

pub const CABLE_CONDUCTOR_RESISTIVITIES_OHM_M: [StandardMaterial; 5] = [
    material(1.72e-8, "Cu, Copper"),
    material(2.62e-8, "Al, Aluminum"),
    material(100e-8, "NiCr, Nichrome"),
    material(9.71e-8, "Fe, Iron"),
    material(5.6e-8, "W, Tungsten"),
];

pub const CABLE_TEMPERATURE_COEFFICIENTS_PER_C: [StandardMaterial; 5] = [
    material(3.93e-3, "Cu, Copper"),
    material(4.29e-3, "Al, Aluminum"),
    material(0.4e-3, "NiCr, Nichrome"),
    material(5e-3, "Fe, Iron"),
    material(4.5e-3, "W, Tungsten"),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copper_resistivity_matches_crc_handbook_and_kicad_cable_default() {
        assert_eq!(RESISTIVITIES_OHM_M[1].value, 1.72e-8);
        assert_eq!(CABLE_CONDUCTOR_RESISTIVITIES_OHM_M[0].value, 1.72e-8);
        assert_eq!(CABLE_TEMPERATURE_COEFFICIENTS_PER_C[0].value, 3.93e-3);
    }

    #[test]
    fn cable_lists_are_lined_up_by_material() {
        for (rho, alpha) in CABLE_CONDUCTOR_RESISTIVITIES_OHM_M
            .iter()
            .zip(&CABLE_TEMPERATURE_COEFFICIENTS_PER_C)
        {
            assert_eq!(rho.name, alpha.name);
        }
    }

    #[test]
    fn fr4_defaults_agree_with_the_transmission_line_defaults() {
        assert_eq!(RELATIVE_DIELECTRIC_CONSTANTS[0].value, 4.5);
        assert_eq!(LOSS_TANGENTS[0].value, 0.02);
        assert!(RELATIVE_DIELECTRIC_CONSTANTS.iter().all(|m| m.value >= 1.0));
    }
}
