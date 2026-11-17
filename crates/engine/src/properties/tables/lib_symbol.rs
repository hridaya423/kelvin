// Port of KiCad 10.0.8 eeschema/lib_symbol.cpp (the property registrations).

use crate::properties::prelude::*;

pub static LIB_SYMBOL: Class = Class {
    name: "LIB_SYMBOL",
    bases: &["SYMBOL"],
    props: &[
        Property { name: "Reference", group: "Fields", kind: K::Str, incomplete: "getter and setter not ported", ..D },
        Property { name: "Value", group: "Fields", kind: K::Str, incomplete: "getter and setter not ported", ..D },
        Property { name: "Footprint", group: "Fields", kind: K::Str, incomplete: "getter and setter not ported", ..D },
        Property { name: "Datasheet", group: "Fields", kind: K::Str, incomplete: "getter and setter not ported", ..D },
        Property { name: "Keywords", group: "Fields", kind: K::Str, incomplete: "getter and setter not ported", ..D },
        Property { name: "Define as Power Symbol", group: "Symbol Definition", kind: K::Bool, incomplete: "getter and setter not ported", ..D },
        Property { name: "Define as Local Power Symbol", group: "Symbol Definition", kind: K::Bool, incomplete: "getter and setter not ported", ..D },
        Property { name: "Place Pin Names Inside", group: "Pin Display", kind: K::Bool, incomplete: "getter and setter not ported", ..D },
        Property { name: "Exclude from Simulation", group: "Attributes", kind: K::Bool, incomplete: "getter and setter not ported", ..D },
        Property { name: "Exclude from Board", group: "Attributes", kind: K::Bool, incomplete: "getter and setter not ported", ..D },
        Property { name: "Exclude from Bill of Materials", group: "Attributes", kind: K::Bool, incomplete: "getter and setter not ported", ..D },
        Property { name: "Exclude from Position Files", group: "Attributes", kind: K::Bool, incomplete: "getter and setter not ported", ..D },
        Property { name: "Number of Symbol Units", group: "Units and Body Styles", kind: K::Int, incomplete: "getter and setter not ported", ..D },
        Property { name: "Units are Interchangeable", group: "Units and Body Styles", kind: K::Bool, incomplete: "getter and setter not ported", ..D },
        Property { name: "Body Styles", group: "Units and Body Styles", kind: K::Str, avail: Some(multi_body_style), incomplete: "getter and setter not ported", ..D },
    ],
    replaced: &[],
    masked: &[],
    avail_overrides: &[],
    write_overrides: &[],
};

pub static SYMBOL: Class = Class {
    name: "SYMBOL",
    bases: &[],
    props: &[
        Property { name: "Show Pin Number", group: "Pin Display", kind: K::Bool, incomplete: "getter and setter not ported", ..D },
        Property { name: "Show Pin Name", group: "Pin Display", kind: K::Bool, incomplete: "getter and setter not ported", ..D },
        Property { name: "Pin Name Position Offset", group: "Pin Display", kind: K::Int, display: Display::Size, incomplete: "getter and setter not ported", ..D },
    ],
    replaced: &[],
    masked: &[],
    avail_overrides: &[],
    write_overrides: &[],
};

fn multi_body_style(_: &Cx, _: &ItemRef) -> bool {
    pending()
}

