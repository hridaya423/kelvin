pub type List = &'static [&'static str];

pub const DIELECTRIC_CONSTANTS: List = &[
    "4.5 \tFR4",
    "3.67 \tIsola FR408",
    "4.04 \tIsola 370HR",
    "3.55 \tRogers RO4003C",
    "3.66 \tRogers R4350B",
    "9.8 \talumina (Al2O3)",
    "3.78 \tfused quartz",
    "3.38 \tRO4003",
    "2.2 \tRT/duroid 5880",
    "10.2 \tRT/duroid 6010LM",
    "2.1 \tteflon (PTFE)",
    "4.0 \tPVC",
    "2.3 \tPE",
    "6.6 \tberyllia (BeO)",
    "8.7 \taluminum nitride",
    "11.9 \tsilicon",
    "12.9 \tGaAs",
];

pub const LOSS_TANGENTS: List = &[
    "0.02 \tFR4 @ 1GHz",
    "0.012 \tIsola FR408 @ 2 GHz",
    "0.021 \tIsola 370HR @ 2 GHz",
    "0.0027 \tRogers RO4003C @ 10 GHz",
    "0.0021 \tRogers RO4003C @ 2.5 GHz",
    "0.0037 \tRogers RO4350B @ 10 GHz",
    "0.0031 \tRogers RO4350B @ 2.5 GHz",
    "3e-4 \tberyllia @ 10GHz",
    "2e-4 \taluminia (Al2O3) @ 10GHz",
    "1e-4 \tfused quartz @ 10GHz",
    "0.002 \tRO4003 @ 10GHz",
    "9e-4 \tRT/duroid 5880 @ 10GHz",
    "2e-4 \tteflon (PTFE) @ 1MHz",
    "0.05 \tPVC @ 1MHz",
    "2e-4 \tPE @ 1MHz",
    "0.001 \taluminum nitride @ 10GHz",
    "0.015 \tsilicon @ 10GHz",
    "0.002 \tGaAs @ 10GHz",
];

pub const RESISTIVITIES: List = &[
    "2.4e-8 \tgold",
    "1.72e-8 \tcopper",
    "1.62e-8 \tsilver",
    "12.4e-8 \ttin",
    "10.5e-8 \tplatinum",
    "2.62e-8 \taluminum",
    "6.9e-8 \tnickel",
    "3.9e-8 \tbrass (66Cu 34Zn)",
    "9.71e-8 \tiron",
    "6.0e-8 \tzinc",
];

pub const CABLE_CONDUCTORS: List = &["1.72e-8 \tCu, Copper", "2.62e-8 \tAl, Aluminum", "100e-8 \tNiCr, Nichrome", "9.71e-8 \tFe, Iron", "5.6e-8 \tW, Tungsten"];

pub const CABLE_TEMPERATURE_COEFFICIENTS: List = &["3.93e-3 \tCu, Copper", "4.29e-3 \tAl, Aluminum", "0.4e-3 \tNiCr, Nichrome", "5e-3 \tFe, Iron", "4.5e-3 \tW, Tungsten"];

pub fn value_of(entry: &str) -> &str {
    entry.split(' ').next().unwrap_or_default()
}

