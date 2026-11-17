// Port of KiCad 10.0.8 pcb_calculator/transline_ident.cpp.

use super::transline::{Check, Fm, Line, NONE, Spec, fm, line, load, microns, on, save};
use crate::calculator::form::{Body, ChoiceSpec, FieldSpec, Panel, Row};
use crate::calculator::lists::{DIELECTRIC_CONSTANTS, LOSS_TANGENTS, RESISTIVITIES};
use crate::calculator::units::Units;

const ER: FieldSpec = FieldSpec::input("\u{3b5}r:", "Substrate relative permittivity (dielectric constant)", Units::Fixed, "4.5");
const TAND: FieldSpec = FieldSpec::input("tan \u{3b4}:", "Dielectric loss (dissipation factor)", Units::Fixed, "0.02");
const RHO: FieldSpec = FieldSpec::input("\u{3c1}:", "Electrical resistivity or specific electrical resistance of conductor (ohm*meter)", Units::Fixed, "1.72e-08").suffix("\u{3a9}\u{b7}m");
const FREQUENCY: FieldSpec = FieldSpec::input("Frequency:", "Frequency of the input signal", Units::Frequency, "1");
const ER_FM: Fm = fm("Er", "epsilon_r").check(Check::NonPositive);
const TAND_FM: Fm = fm("TanD", "tan_delta").check(Check::Negative);
const TAND_UNUSED: Fm = fm("TanD", "").check(Check::Negative);
const RHO_FM: Fm = fm("Rho", "rho_ohm_m").check(Check::Negative);
const FREQUENCY_FM: Fm = fm("Frequency", "frequency_hz").check(Check::NonPositive);
const SOLVE: usize = 0;
const COMMON: [Row; 4] = [Row::Pick { field: 0, list: DIELECTRIC_CONSTANTS, title: "Relative Dielectric Constants" }, Row::Pick { field: 1, list: LOSS_TANGENTS, title: "Dielectric Loss Factor" }, Row::Pick { field: 2, list: RESISTIVITIES, title: "Specific Resistance" }, Row::Gap];

const fn length(label: &'static str, tip: &'static str, default: &'static str) -> FieldSpec {
    FieldSpec::input(label, tip, Units::Length, default)
}

const fn plain(label: &'static str, tip: &'static str, default: &'static str) -> FieldSpec {
    FieldSpec::input(label, tip, Units::Fixed, default)
}

const fn impedance(label: &'static str, tip: &'static str) -> FieldSpec {
    FieldSpec::input(label, tip, Units::Resistor, "50")
}

const Z0: FieldSpec = impedance("Z0:", "Characteristic impedance");
const ANGLE: FieldSpec = FieldSpec::input("Ang_l:", "Electrical length", Units::Angle, "0");
const fn result(label: &'static str) -> FieldSpec {
    FieldSpec::output(label, "", Units::Fixed)
}

const SELECT_WIDTH_GAP: &[ChoiceSpec] = &[ChoiceSpec { label: "Solve for", tip: "", options: &["W", "S"], default: 0 }];
const SELECT_DIAMETER: &[ChoiceSpec] = &[ChoiceSpec { label: "Solve for", tip: "", options: &["Din", "Dout"], default: 0 }];
const SELECT_WAVEGUIDE: &[ChoiceSpec] = &[ChoiceSpec { label: "Solve for", tip: "", options: &["a", "b"], default: 0 }];

const MURC_TIP: &str = "Relative permeability (mu) of conductor";

const fn halves(rows: &'static [Row]) -> [&'static [Row]; 2] {
    let mut at = 0;
    while at < rows.len() {
        let electrical = match rows[at] {
            Row::Section(name) => name.as_bytes()[0] == b'E',
            _ => false,
        };
        if electrical {
            break;
        }
        at += 1;
    }
    let (left, right) = rows.split_at(at);
    [left, right]
}

mod microstrip {
    use super::*;

    pub const FIELDS: &[FieldSpec] = &[
        ER,
        TAND,
        RHO,
        FREQUENCY,
        length("H:", "Height of substrate", "0.2"),
        length("H(top):", "Height of box top", "1e+20"),
        length("T:", "Strip thickness", "0.035"),
        length("Roughness:", "Conductor roughness", "0"),
        plain("\u{3bc}r (substrate):", "Relative permeability (mu) of substrate", "1"),
        plain("\u{3bc}r (conductor):", MURC_TIP, "1"),
        length("W:", "Line width", "0.2"),
        length("L:", "Line length", "50"),
        Z0,
        ANGLE,
        result("Effective \u{3b5}r:"),
        result("Unit propagation delay:"),
        result("Conductor losses:"),
        result("Dielectric losses:"),
        result("Skin depth:"),
    ];

    pub const ROWS: &[Row] = &[
        Row::Section("Substrate Parameters"),
        COMMON[0],
        COMMON[1],
        COMMON[2],
        Row::Field(4),
        Row::Field(5),
        Row::Field(6),
        Row::Field(7),
        Row::Field(8),
        Row::Field(9),
        Row::Gap,
        Row::Section("Component Parameters"),
        Row::Field(3),
        Row::Gap,
        Row::Section("Physical Parameters"),
        Row::Field(10),
        Row::Field(11),
        Row::Gap,
        Row::Section("Electrical Parameters"),
        Row::Field(12),
        Row::Field(13),
        Row::Gap,
        Row::Button { label: "Analyze", id: 0 },
        Row::Button { label: "Synthesize", id: 1 },
        Row::Button { label: "Reset to Defaults", id: 2 },
        Row::Gap,
        Row::Section("Results"),
        Row::Field(14),
        Row::Field(15),
        Row::Field(16),
        Row::Field(17),
        Row::Field(18),
    ];

    pub const SPEC: Spec = Spec {
        slug: "transline_microstrip",
        model: "microstrip",
        settings: "MicroStrip",
        maps: &[
            ER_FM,
            TAND_FM,
            RHO_FM,
            FREQUENCY_FM,
            fm("H", "substrate_height_m").check(Check::Negative),
            fm("H_t", "cover_height_m").check(Check::NonPositive),
            fm("T", "conductor_thickness_m"),
            fm("Rough", "roughness_m"),
            fm("mu Rel S", "mur_substrate").check(Check::Negative),
            fm("mu Rel C", "mur_conductor").check(Check::Negative),
            fm("W", "width_m").status("width"),
            fm("L", "length_m").status("length"),
            fm("Z0", "z0_ohm").status("z0"),
            fm("Ang_l", "angle_rad").status("angle"),
            NONE,
            NONE,
            NONE,
            NONE,
            NONE,
        ],
        analyse: &[(12, "z0_ohm"), (13, "angle_rad")],
        synthesize: &[(10, "width_m", None), (11, "length_m", None), (12, "z0_ohm", None), (13, "angle_rad", None)],
        results: &[line(14, "epsilon_eff", ""), line(15, "unit_prop_delay_ps_per_cm", "ps/cm"), line(16, "conductor_loss_db", "dB"), line(17, "dielectric_loss_db", "dB"), microns(18, "skin_depth_m")],
        modes: &[],
        solve: &[],
    };

    const COLUMNS: [&[Row]; 2] = super::halves(ROWS);

    pub static PANEL: Panel = Panel { slug: SPEC.slug, title: "Microstrip", fields: FIELDS, choices: &[], body: Body::Rows(&COLUMNS), on, load, save };
}

mod coupled_microstrip {
    use super::*;

    pub const FIELDS: &[FieldSpec] = &[
        ER,
        TAND,
        RHO,
        FREQUENCY,
        length("H:", "Height of substrate", "0.2"),
        length("H_t:", "Height of box top", "1e+20"),
        length("T:", "Strip thickness", "0.035"),
        length("Roughness:", "Conductor roughness", "0"),
        plain("\u{3bc}(conductor):", MURC_TIP, "1"),
        length("W:", "Line width", "0.2"),
        length("S:", "Gap width", "0.2"),
        length("L:", "Line length", "50"),
        impedance("Zeven:", "Even mode impedance (lines driven by common voltages)"),
        impedance("Zodd:", "Odd mode impedance (lines driven by opposite (differential) voltages)"),
        ANGLE,
        result("Effective \u{3b5}r (even):"),
        result("Effective \u{3b5}r (odd):"),
        result("Unit propagation delay (even):"),
        result("Unit propagation delay (odd):"),
        result("Conductor losses (even):"),
        result("Conductor losses (odd):"),
        result("Dielectric losses (even):"),
        result("Dielectric losses (odd):"),
        result("Skin depth:"),
        result("Differential Impedance (Zd):"),
    ];

    pub const ROWS: &[Row] = &[
        Row::Section("Substrate Parameters"),
        COMMON[0],
        COMMON[1],
        COMMON[2],
        Row::Field(4),
        Row::Field(5),
        Row::Field(6),
        Row::Field(7),
        Row::Field(8),
        Row::Gap,
        Row::Section("Component Parameters"),
        Row::Field(3),
        Row::Gap,
        Row::Section("Physical Parameters"),
        Row::Field(9),
        Row::Field(10),
        Row::Field(11),
        Row::Gap,
        Row::Section("Electrical Parameters"),
        Row::Field(12),
        Row::Field(13),
        Row::Field(14),
        Row::Gap,
        Row::Button { label: "Analyze", id: 0 },
        Row::Button { label: "Synthesize", id: 1 },
        Row::Button { label: "Reset to Defaults", id: 2 },
        Row::Gap,
        Row::Section("Results"),
        Row::Field(15),
        Row::Field(16),
        Row::Field(17),
        Row::Field(18),
        Row::Field(19),
        Row::Field(20),
        Row::Field(21),
        Row::Field(22),
        Row::Field(23),
        Row::Field(24),
    ];

    pub const SPEC: Spec = Spec {
        slug: "transline_coupled_microstrip",
        model: "coupled_microstrip",
        settings: "Coupled_MicroStrip",
        maps: &[
            ER_FM,
            TAND_FM,
            RHO_FM,
            FREQUENCY_FM,
            fm("H", "substrate_height_m").check(Check::Negative),
            fm("H_t", "cover_height_m").check(Check::NonPositive),
            fm("T", "conductor_thickness_m"),
            fm("Rough", "roughness_m"),
            fm("mu rel C", "mur_conductor").check(Check::Negative),
            fm("W", "width_m").status("width"),
            fm("S", "spacing_m").status("spacing"),
            fm("L", "length_m").status("length"),
            fm("Zeven", "z0_even_ohm").status("z0_even"),
            fm("Zodd", "z0_odd_ohm").status("z0_odd"),
            fm("Ang_l", "angle_rad").status("angle"),
            NONE,
            NONE,
            NONE,
            NONE,
            NONE,
            NONE,
            NONE,
            NONE,
            NONE,
            NONE,
        ],
        analyse: &[(12, "z0_even_ohm"), (13, "z0_odd_ohm"), (14, "angle_rad")],
        synthesize: &[(9, "width_m", None), (10, "spacing_m", None), (11, "length_m", None)],
        results: &[
            line(15, "epsilon_eff_even", ""),
            line(16, "epsilon_eff_odd", ""),
            line(17, "unit_prop_delay_even_ps_per_cm", "ps/cm"),
            line(18, "unit_prop_delay_odd_ps_per_cm", "ps/cm"),
            line(19, "conductor_loss_even_db", "dB"),
            line(20, "conductor_loss_odd_db", "dB"),
            line(21, "dielectric_loss_even_db", "dB"),
            line(22, "dielectric_loss_odd_db", "dB"),
            microns(23, "skin_depth_m"),
            line(24, "z_diff_ohm", "\u{3a9}"),
        ],
        modes: &[],
        solve: &["width"],
    };

    const COLUMNS: [&[Row]; 2] = super::halves(ROWS);

    pub static PANEL: Panel = Panel { slug: SPEC.slug, title: "Coupled Microstrip", fields: FIELDS, choices: &[], body: Body::Rows(&COLUMNS), on, load, save };
}

mod stripline {
    use super::*;

    pub const FIELDS: &[FieldSpec] = &[
        ER,
        TAND,
        RHO,
        FREQUENCY,
        length("H:", "Height of substrate", "0.2"),
        length("a:", "Distance between strip and top metal", "0.2"),
        length("T:", "Strip thickness", "0.035"),
        plain("\u{3bc}(conductor):", MURC_TIP, "1"),
        length("W:", "Line width", "0.2"),
        length("L:", "Line length", "50"),
        Z0,
        ANGLE,
        result("Effective \u{3b5}r:"),
        result("Unit propagation delay:"),
        result("Conductor losses:"),
        result("Dielectric losses:"),
        result("Skin depth:"),
    ];

    pub const ROWS: &[Row] = &[
        Row::Section("Substrate Parameters"),
        COMMON[0],
        COMMON[1],
        COMMON[2],
        Row::Field(4),
        Row::Field(5),
        Row::Field(6),
        Row::Field(7),
        Row::Gap,
        Row::Section("Component Parameters"),
        Row::Field(3),
        Row::Gap,
        Row::Section("Physical Parameters"),
        Row::Field(8),
        Row::Field(9),
        Row::Gap,
        Row::Section("Electrical Parameters"),
        Row::Field(10),
        Row::Field(11),
        Row::Gap,
        Row::Button { label: "Analyze", id: 0 },
        Row::Button { label: "Synthesize", id: 1 },
        Row::Button { label: "Reset to Defaults", id: 2 },
        Row::Gap,
        Row::Section("Results"),
        Row::Field(12),
        Row::Field(13),
        Row::Field(14),
        Row::Field(15),
        Row::Field(16),
    ];

    pub const SPEC: Spec = Spec {
        slug: "transline_stripline",
        model: "stripline",
        settings: "StripLine",
        maps: &[
            ER_FM,
            TAND_FM,
            RHO_FM,
            FREQUENCY_FM,
            fm("H", "substrate_height_m").check(Check::Negative).status("substrate_height"),
            fm("a", "distance_to_top_plane_m").check(Check::NonPositive).status("distance_to_top_plane"),
            fm("T", "conductor_thickness_m").status("conductor_thickness"),
            fm("mu Rel C", "mur_conductor").check(Check::Negative),
            fm("W", "width_m").status("width"),
            fm("L", "length_m").status("length"),
            fm("Z0", "z0_ohm").status("z0"),
            fm("Ang_l", "").status("angle"),
            NONE,
            NONE,
            NONE,
            NONE,
            NONE,
        ],
        analyse: &[(10, "z0_ohm"), (11, "angle_rad")],
        synthesize: &[(9, "length_m", None), (8, "width_m", None)],
        results: &[line(12, "epsilon_eff", ""), line(13, "unit_prop_delay_ps_per_cm", "ps/cm"), line(14, "conductor_loss_db", "dB"), line(15, "dielectric_loss_db", "dB"), microns(16, "skin_depth_m")],
        modes: &[],
        solve: &[],
    };

    const COLUMNS: [&[Row]; 2] = super::halves(ROWS);

    pub static PANEL: Panel = Panel { slug: SPEC.slug, title: "Stripline", fields: FIELDS, choices: &[], body: Body::Rows(&COLUMNS), on, load, save };
}

mod coupled_stripline {
    use super::*;

    pub const FIELDS: &[FieldSpec] = &[
        ER,
        TAND,
        RHO,
        FREQUENCY,
        length("H:", "Height of substrate", "0.2"),
        length("T:", "Strip thickness", "0.035"),
        plain("\u{3bc}(conductor):", MURC_TIP, "1"),
        length("W:", "Line width", "0.2"),
        length("S:", "Gap width", "0.2"),
        length("L:", "Line length", "50"),
        impedance("Zeven:", "Even mode impedance (lines driven by common voltages)"),
        impedance("Zodd:", "Odd mode impedance (lines driven by opposite (differential) voltages)"),
        ANGLE,
        result("Effective \u{3b5}r (even):"),
        result("Effective \u{3b5}r (odd):"),
        result("Unit propagation delay (even):"),
        result("Unit propagation delay (odd):"),
        result("Skin depth:"),
        result("Differential Impedance (Zd):"),
    ];

    pub const ROWS: &[Row] = &[
        Row::Section("Substrate Parameters"),
        COMMON[0],
        COMMON[1],
        COMMON[2],
        Row::Field(4),
        Row::Field(5),
        Row::Field(6),
        Row::Gap,
        Row::Section("Component Parameters"),
        Row::Field(3),
        Row::Gap,
        Row::Section("Physical Parameters"),
        Row::Field(7),
        Row::Field(8),
        Row::Field(9),
        Row::Gap,
        Row::Section("Electrical Parameters"),
        Row::Field(10),
        Row::Field(11),
        Row::Field(12),
        Row::Gap,
        Row::Button { label: "Analyze", id: 0 },
        Row::Button { label: "Synthesize", id: 1 },
        Row::Button { label: "Reset to Defaults", id: 2 },
        Row::Gap,
        Row::Section("Results"),
        Row::Field(13),
        Row::Field(14),
        Row::Field(15),
        Row::Field(16),
        Row::Field(17),
        Row::Field(18),
    ];

    pub const SPEC: Spec = Spec {
        slug: "transline_coupled_stripline",
        model: "coupled_stripline",
        settings: "Coupled_MicroStrip",
        maps: &[
            ER_FM,
            TAND_UNUSED,
            RHO_FM,
            FREQUENCY_FM,
            fm("H", "substrate_height_m").check(Check::Negative),
            fm("T", "conductor_thickness_m"),
            fm("mu rel C", "mur_conductor").check(Check::Negative),
            fm("W", "width_m").status("width"),
            fm("S", "spacing_m").status("spacing"),
            fm("L", "length_m").status("length"),
            fm("Zeven", "z0_even_ohm").status("z0_even"),
            fm("Zodd", "z0_odd_ohm").status("z0_odd"),
            fm("Ang_l", "").status("angle"),
            NONE,
            NONE,
            NONE,
            NONE,
            NONE,
            NONE.status("z_diff"),
        ],
        analyse: &[(10, "z0_even_ohm"), (11, "z0_odd_ohm"), (12, "angle_rad")],
        synthesize: &[(7, "width_m", None), (8, "spacing_m", None), (9, "length_m", None)],
        results: &[
            line(13, "epsilon_eff_even", ""),
            line(14, "epsilon_eff_odd", ""),
            line(15, "unit_prop_delay_even_ps_per_cm", "ps/cm"),
            line(16, "unit_prop_delay_odd_ps_per_cm", "ps/cm"),
            microns(17, "skin_depth_m"),
            line(18, "z_diff_ohm", "\u{3a9}"),
        ],
        modes: &[],
        solve: &["width"],
    };

    const COLUMNS: [&[Row]; 2] = super::halves(ROWS);

    pub static PANEL: Panel = Panel { slug: SPEC.slug, title: "Coupled Stripline", fields: FIELDS, choices: &[], body: Body::Rows(&COLUMNS), on, load, save };
}

mod coplanar {
    use super::*;

    pub const FIELDS: &[FieldSpec] = &[
        ER,
        TAND,
        RHO,
        FREQUENCY,
        length("H:", "Height of substrate", "0.2"),
        length("T:", "Strip thickness", "0.035"),
        plain("\u{3bc}(conductor):", MURC_TIP, "1"),
        length("W:", "Line width", "0.2"),
        length("S:", "Gap width", "0.2"),
        length("L:", "Line length", "50"),
        Z0,
        ANGLE,
        result("Effective \u{3b5}r:"),
        result("Unit propagation delay:"),
        result("Conductor losses:"),
        result("Dielectric losses:"),
        result("Skin depth:"),
    ];

    pub const ROWS: &[Row] = &[
        Row::Section("Substrate Parameters"),
        COMMON[0],
        COMMON[1],
        COMMON[2],
        Row::Field(4),
        Row::Field(5),
        Row::Field(6),
        Row::Gap,
        Row::Section("Component Parameters"),
        Row::Field(3),
        Row::Gap,
        Row::Section("Physical Parameters"),
        Row::Radio { field: 7, choice: SOLVE, option: 0 },
        Row::Radio { field: 8, choice: SOLVE, option: 1 },
        Row::Field(9),
        Row::Gap,
        Row::Section("Electrical Parameters"),
        Row::Field(10),
        Row::Field(11),
        Row::Gap,
        Row::Button { label: "Analyze", id: 0 },
        Row::Button { label: "Synthesize", id: 1 },
        Row::Button { label: "Reset to Defaults", id: 2 },
        Row::Gap,
        Row::Section("Results"),
        Row::Field(12),
        Row::Field(13),
        Row::Field(14),
        Row::Field(15),
        Row::Field(16),
    ];

    const MAPS: &[Fm] = &[
            ER_FM,
            TAND_FM,
            RHO_FM,
            FREQUENCY_FM,
            fm("H", "substrate_height_m").check(Check::Negative),
            fm("T", "conductor_thickness_m"),
            fm("mu Rel C", "mur_conductor").check(Check::Negative),
            fm("W", "width_m"),
            fm("S", "gap_m"),
            fm("L", "length_m").status("length"),
            fm("Z0", "z0_ohm").status("z0"),
            fm("Ang_l", "angle_rad").status("angle"),
            NONE,
            NONE,
            NONE,
            NONE,
            NONE,
    ];
    const RESULTS: &[Line] =
        &[line(12, "epsilon_eff", ""), line(13, "unit_prop_delay_ps_per_cm", "ps/cm"), line(14, "conductor_loss_db", "dB"), line(15, "dielectric_loss_db", "dB"), microns(16, "skin_depth_m")];

    pub const SPEC: Spec = Spec {
        slug: "transline_coplanar",
        model: "coplanar",
        settings: "CoPlanar",
        maps: MAPS,
        analyse: &[(10, "z0_ohm"), (11, "angle_rad")],
        synthesize: &[(7, "width_m", Some(0)), (8, "gap_m", Some(1)), (9, "length_m", None)],
        results: RESULTS,
        modes: &[],
        solve: &["width", "gap"],
    };

    pub const GROUNDED_SPEC: Spec = Spec {
        slug: "transline_grounded_coplanar",
        model: "grounded_coplanar",
        settings: "GrCoPlanar",
        maps: MAPS,
        analyse: &[(10, "z0_ohm"), (11, "angle_rad")],
        synthesize: &[(7, "width_m", Some(0)), (8, "gap_m", Some(1)), (9, "length_m", None)],
        results: RESULTS,
        modes: &[],
        solve: &["width", "gap"],
    };

    const COLUMNS: [&[Row]; 2] = super::halves(ROWS);

    pub static PANEL: Panel = Panel { slug: SPEC.slug, title: "Coplanar Waveguide", fields: FIELDS, choices: SELECT_WIDTH_GAP, body: Body::Rows(&COLUMNS), on, load, save };
    pub static GROUNDED_PANEL: Panel = Panel { slug: GROUNDED_SPEC.slug, title: "Grounded Coplanar Waveguide", fields: FIELDS, choices: SELECT_WIDTH_GAP, body: Body::Rows(&COLUMNS), on, load, save };
}

mod rect_waveguide {
    use super::*;

    pub const FIELDS: &[FieldSpec] = &[
        ER,
        TAND,
        RHO,
        FREQUENCY,
        plain("\u{3bc}(insulator):", "Relative permeability (mu) of insulator", "1"),
        plain("\u{3bc}(conductor):", MURC_TIP, "1"),
        length("a:", "Width of waveguide", "10"),
        length("b:", "Height of waveguide", "5"),
        length("L:", "Waveguide length", "50"),
        Z0,
        ANGLE,
        result("ZF(H10) = Ey / Hx:"),
        result("Effective \u{3b5}r:"),
        result("Conductor losses:"),
        result("Dielectric losses:"),
        result("TE-modes:"),
        result("TM-modes:"),
    ];

    pub const ROWS: &[Row] = &[
        Row::Section("Substrate Parameters"),
        COMMON[0],
        COMMON[1],
        COMMON[2],
        Row::Field(4),
        Row::Field(5),
        Row::Gap,
        Row::Section("Component Parameters"),
        Row::Field(3),
        Row::Gap,
        Row::Section("Physical Parameters"),
        Row::Radio { field: 6, choice: SOLVE, option: 0 },
        Row::Radio { field: 7, choice: SOLVE, option: 1 },
        Row::Field(8),
        Row::Gap,
        Row::Section("Electrical Parameters"),
        Row::Field(9),
        Row::Field(10),
        Row::Gap,
        Row::Button { label: "Analyze", id: 0 },
        Row::Button { label: "Synthesize", id: 1 },
        Row::Button { label: "Reset to Defaults", id: 2 },
        Row::Gap,
        Row::Section("Results"),
        Row::Field(11),
        Row::Field(12),
        Row::Field(13),
        Row::Field(14),
        Row::Field(15),
        Row::Field(16),
    ];

    pub const SPEC: Spec = Spec {
        slug: "transline_rect_waveguide",
        model: "rect_waveguide",
        settings: "RectWaveGuide",
        maps: &[
            ER_FM,
            TAND_FM,
            RHO_FM,
            FREQUENCY_FM,
            fm("mu Rel I", "mur_insulator").check(Check::Negative),
            fm("mu Rel C", "mur_conductor").check(Check::Negative),
            fm("a", "width_a_m").status("width_a"),
            fm("b", "height_b_m").status("height_b"),
            fm("L", "length_m"),
            fm("Z0", "z0_ohm").status("z0"),
            fm("Ang_l", "angle_rad").status("angle"),
            NONE,
            NONE,
            NONE,
            NONE,
            NONE,
            NONE,
        ],
        analyse: &[(9, "z0_ohm"), (10, "angle_rad")],
        synthesize: &[(6, "width_a_m", Some(0)), (7, "height_b_m", Some(1)), (8, "length_m", None)],
        results: &[line(11, "z_field_ohm", "Ohm"), line(12, "epsilon_eff", ""), line(13, "conductor_loss_db", "dB"), line(14, "dielectric_loss_db", "dB")],
        modes: &[(15, "te_modes"), (16, "tm_modes")],
        solve: &[],
    };

    const COLUMNS: [&[Row]; 2] = super::halves(ROWS);

    pub static PANEL: Panel = Panel { slug: SPEC.slug, title: "Rectangular Waveguide", fields: FIELDS, choices: SELECT_WAVEGUIDE, body: Body::Rows(&COLUMNS), on, load, save };
}

mod coax {
    use super::*;

    pub const FIELDS: &[FieldSpec] = &[
        ER,
        TAND,
        RHO,
        FREQUENCY,
        plain("\u{3bc}(insulator):", "Relative permeability (mu) of insulator", "1"),
        plain("\u{3bc}(conductor):", MURC_TIP, "1"),
        length("Din:", "Inner diameter (conductor)", "1"),
        length("Dout:", "Outer diameter (insulator)", "8"),
        length("L:", "Line length", "50"),
        Z0,
        ANGLE,
        result("Effective \u{3b5}r:"),
        result("Conductor losses:"),
        result("Dielectric losses:"),
        result("TE-modes:"),
        result("TM-modes:"),
    ];

    pub const ROWS: &[Row] = &[
        Row::Section("Substrate Parameters"),
        COMMON[0],
        COMMON[1],
        COMMON[2],
        Row::Field(4),
        Row::Field(5),
        Row::Gap,
        Row::Section("Component Parameters"),
        Row::Field(3),
        Row::Gap,
        Row::Section("Physical Parameters"),
        Row::Radio { field: 6, choice: SOLVE, option: 0 },
        Row::Radio { field: 7, choice: SOLVE, option: 1 },
        Row::Field(8),
        Row::Gap,
        Row::Section("Electrical Parameters"),
        Row::Field(9),
        Row::Field(10),
        Row::Gap,
        Row::Button { label: "Analyze", id: 0 },
        Row::Button { label: "Synthesize", id: 1 },
        Row::Button { label: "Reset to Defaults", id: 2 },
        Row::Gap,
        Row::Section("Results"),
        Row::Field(11),
        Row::Field(12),
        Row::Field(13),
        Row::Field(14),
        Row::Field(15),
    ];

    pub const SPEC: Spec = Spec {
        slug: "transline_coax",
        model: "coax",
        settings: "Coax",
        maps: &[
            ER_FM,
            TAND_FM,
            RHO_FM,
            FREQUENCY_FM,
            fm("mu Rel I", "mur_insulator").check(Check::Negative),
            fm("mu Rel C", "mur_conductor").check(Check::Negative),
            fm("Din", "inner_diameter_m"),
            fm("Dout", "outer_diameter_m"),
            fm("L", "length_m").status("length"),
            fm("Z0", "z0_ohm").status("z0"),
            fm("Ang_l", "angle_rad").status("angle"),
            NONE,
            NONE,
            NONE,
            NONE,
            NONE,
        ],
        analyse: &[(9, "z0_ohm"), (10, "angle_rad")],
        synthesize: &[(6, "inner_diameter_m", Some(0)), (7, "outer_diameter_m", Some(1)), (8, "length_m", None)],
        results: &[line(11, "epsilon_eff", ""), line(12, "conductor_loss_db", "dB"), line(13, "dielectric_loss_db", "dB")],
        modes: &[(14, "te_modes"), (15, "tm_modes")],
        solve: &["inner_diameter", "outer_diameter"],
    };

    const COLUMNS: [&[Row]; 2] = super::halves(ROWS);

    pub static PANEL: Panel = Panel { slug: SPEC.slug, title: "Coaxial Cable", fields: FIELDS, choices: SELECT_DIAMETER, body: Body::Rows(&COLUMNS), on, load, save };
}

mod twisted_pair {
    use super::*;

    pub const FIELDS: &[FieldSpec] = &[
        ER,
        TAND,
        RHO,
        FREQUENCY,
        plain("Twists:", "Number of twists per length", "0"),
        plain("\u{3bc}(conductor):", MURC_TIP, "1"),
        plain("\u{3b5}r(environment):", "Relative permittivity of environment", "1"),
        length("Din:", "Inner diameter (conductor)", "1"),
        length("Dout:", "Outer diameter (insulator)", "8"),
        length("L:", "Cable length", "50"),
        Z0,
        ANGLE,
        result("Effective \u{3b5}r:"),
        result("Conductor losses:"),
        result("Dielectric losses:"),
        result("Skin depth:"),
    ];

    pub const ROWS: &[Row] = &[
        Row::Section("Substrate Parameters"),
        COMMON[0],
        COMMON[1],
        COMMON[2],
        Row::Field(4),
        Row::Field(5),
        Row::Field(6),
        Row::Gap,
        Row::Section("Component Parameters"),
        Row::Field(3),
        Row::Gap,
        Row::Section("Physical Parameters"),
        Row::Radio { field: 7, choice: SOLVE, option: 0 },
        Row::Radio { field: 8, choice: SOLVE, option: 1 },
        Row::Field(9),
        Row::Gap,
        Row::Section("Electrical Parameters"),
        Row::Field(10),
        Row::Field(11),
        Row::Gap,
        Row::Button { label: "Analyze", id: 0 },
        Row::Button { label: "Synthesize", id: 1 },
        Row::Button { label: "Reset to Defaults", id: 2 },
        Row::Gap,
        Row::Section("Results"),
        Row::Field(12),
        Row::Field(13),
        Row::Field(14),
        Row::Field(15),
    ];

    pub const SPEC: Spec = Spec {
        slug: "transline_twisted_pair",
        model: "twisted_pair",
        settings: "TwistedPair",
        maps: &[
            ER_FM,
            TAND_FM,
            RHO_FM,
            FREQUENCY_FM,
            fm("Twists", "twists_per_m").check(Check::Negative),
            fm("mu Rel C", "mur_conductor").check(Check::Negative),
            fm("ErEnv", "epsilon_r_environment").check(Check::NonPositive),
            fm("Din", "inner_diameter_m"),
            fm("Dout", "outer_diameter_m"),
            fm("L", "length_m").status("length"),
            fm("Z0", "z0_ohm").status("z0"),
            fm("Ang_l", "angle_rad").status("angle"),
            NONE,
            NONE,
            NONE,
            NONE,
        ],
        analyse: &[(10, "z0_ohm"), (11, "angle_rad")],
        synthesize: &[(7, "inner_diameter_m", Some(0)), (8, "outer_diameter_m", Some(1)), (9, "length_m", None)],
        results: &[line(12, "epsilon_eff", ""), line(13, "conductor_loss_db", "dB"), line(14, "dielectric_loss_db", "dB"), microns(15, "skin_depth_m")],
        modes: &[],
        solve: &["inner_diameter", "outer_diameter"],
    };

    const COLUMNS: [&[Row]; 2] = super::halves(ROWS);

    pub static PANEL: Panel = Panel { slug: SPEC.slug, title: "Twisted Pair", fields: FIELDS, choices: SELECT_DIAMETER, body: Body::Rows(&COLUMNS), on, load, save };
}

pub const SPECS: &[Spec] = &[
    microstrip::SPEC,
    coupled_microstrip::SPEC,
    stripline::SPEC,
    coupled_stripline::SPEC,
    coplanar::SPEC,
    coplanar::GROUNDED_SPEC,
    rect_waveguide::SPEC,
    coax::SPEC,
    twisted_pair::SPEC,
];

pub const PANELS: &[&Panel] = &[
    &microstrip::PANEL,
    &coupled_microstrip::PANEL,
    &stripline::PANEL,
    &coupled_stripline::PANEL,
    &coplanar::PANEL,
    &coplanar::GROUNDED_PANEL,
    &rect_waveguide::PANEL,
    &coax::PANEL,
    &twisted_pair::PANEL,
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_spec_has_one_map_per_field_and_one_panel() {
        for (spec, panel) in SPECS.iter().zip(PANELS) {
            assert_eq!(spec.slug, panel.slug);
            assert_eq!(spec.maps.len(), panel.fields.len(), "{}", spec.slug);
        }
    }
}
