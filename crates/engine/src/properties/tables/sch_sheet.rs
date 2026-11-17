// Port of KiCad 10.0.8 eeschema/sch_sheet.cpp (the property registrations).

use crate::properties::prelude::*;

pub static SCH_SHEET: Class = Class {
    name: "SCH_SHEET",
    bases: &["SCH_ITEM"],
    props: &[
        Property { name: "Sheet Name", kind: K::Str, incomplete: "getter, setter and validator not ported", ..D },
        Property { name: "Border Width", kind: K::Int, display: Display::Size, incomplete: "getter and setter not ported", ..D },
        Property { name: "Border Color", kind: K::Color, incomplete: "getter and setter not ported", ..D },
        Property { name: "Background Color", kind: K::Color, incomplete: "getter and setter not ported", ..D },
        Property { name: "Exclude From Board", group: "Attributes", kind: K::Bool, incomplete: "getter and setter not ported", ..D },
        Property { name: "Exclude From Simulation", group: "Attributes", kind: K::Bool, incomplete: "getter and setter not ported", ..D },
        Property { name: "Exclude From Bill of Materials", group: "Attributes", kind: K::Bool, incomplete: "getter and setter not ported", ..D },
        Property { name: "Do not Populate", group: "Attributes", kind: K::Bool, incomplete: "getter and setter not ported", ..D },
    ],
    replaced: &[],
    masked: &[],
    avail_overrides: &[],
    write_overrides: &[],
};

