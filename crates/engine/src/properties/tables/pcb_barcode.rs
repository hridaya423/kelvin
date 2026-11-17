// Port of KiCad 10.0.8 pcbnew/pcb_barcode.cpp (the property registrations).

use crate::properties::prelude::*;

pub static PCB_BARCODE: Class = Class {
    name: "PCB_BARCODE",
    bases: &["BOARD_ITEM"],
    props: &[
        Property { name: "Text", group: "Barcode Properties", kind: K::Str, incomplete: "getter and setter not ported", ..D },
        Property { name: "Show Text", group: "Barcode Properties", kind: K::Bool, incomplete: "getter and setter not ported", ..D },
        Property { name: "Text Size", group: "Barcode Properties", kind: K::Int, display: Display::Coord, incomplete: "getter and setter not ported", ..D },
        Property { name: "Width", group: "Barcode Properties", kind: K::Int, display: Display::Coord, incomplete: "getter and setter not ported", ..D },
        Property { name: "Height", group: "Barcode Properties", kind: K::Int, display: Display::Coord, incomplete: "getter and setter not ported", ..D },
        Property { name: "Orientation", group: "Barcode Properties", kind: K::Double, incomplete: "getter and setter not ported", ..D },
        Property { name: "Barcode Type", group: "Barcode Properties", kind: K::Enum(Choices::Fixed(crate::properties::enums::BARCODE_T)), incomplete: "getter and setter not ported", ..D },
        Property { name: "Error Correction", group: "Barcode Properties", kind: K::Enum(Choices::Fixed(crate::properties::enums::BARCODE_ECC_T)), avail: Some(is_q_r_code), incomplete: "getter and setter not ported", ..D },
        Property { name: "Knockout", group: "Barcode Properties", kind: K::Bool, incomplete: "getter and setter not ported", ..D },
        Property { name: "Margin X", group: "Barcode Properties", kind: K::Int, display: Display::Coord, avail: Some(has_knockout), incomplete: "getter and setter not ported", ..D },
        Property { name: "Margin Y", group: "Barcode Properties", kind: K::Int, display: Display::Coord, avail: Some(has_knockout), incomplete: "getter and setter not ported", ..D },
    ],
    replaced: &[],
    masked: &[],
    avail_overrides: &[],
    write_overrides: &[],
};

fn has_knockout(_: &Cx, _: &ItemRef) -> bool {
    pending()
}

fn is_q_r_code(_: &Cx, _: &ItemRef) -> bool {
    pending()
}

