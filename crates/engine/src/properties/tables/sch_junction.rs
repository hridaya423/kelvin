// Port of KiCad 10.0.8 eeschema/sch_junction.cpp (the property registrations).

use crate::properties::prelude::*;

pub static SCH_JUNCTION: Class = Class {
    name: "SCH_JUNCTION",
    bases: &["SCH_ITEM"],
    props: &[
        Property { name: "Diameter", kind: K::Int, display: Display::Size, incomplete: "getter and setter not ported", ..D },
        Property { name: "Color", kind: K::Color, incomplete: "getter and setter not ported", ..D },
    ],
    replaced: &[],
    masked: &[],
    avail_overrides: &[],
    write_overrides: &[],
};

