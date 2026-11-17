// Port of KiCad 10.0.8 pcbnew/pcb_reference_image.cpp (the property registrations).

use crate::properties::prelude::*;

pub static PCB_REFERENCE_IMAGE: Class = Class {
    name: "PCB_REFERENCE_IMAGE",
    bases: &["BOARD_ITEM"],
    props: &[
        Property { name: "Associated Layer", kind: K::Enum(Choices::AllLayers), base: "BOARD_ITEM", incomplete: "getter and setter not ported", ..D },
        Property { name: "Scale", group: "Image Properties", kind: K::Double, incomplete: "getter and setter not ported", ..D },
        Property { name: "Transform Offset X", group: "Image Properties", kind: K::Int, display: Display::Coord, coord: CoordType::AbsX, incomplete: "getter and setter not ported", ..D },
        Property { name: "Transform Offset Y", group: "Image Properties", kind: K::Int, display: Display::Coord, coord: CoordType::AbsY, incomplete: "getter and setter not ported", ..D },
        Property { name: "Width", group: "Image Properties", kind: K::Int, display: Display::Coord, incomplete: "getter and setter not ported", ..D },
        Property { name: "Height", group: "Image Properties", kind: K::Int, display: Display::Coord, incomplete: "getter and setter not ported", ..D },
    ],
    replaced: &[("BOARD_ITEM", "Layer")],
    masked: &[],
    avail_overrides: &[],
    write_overrides: &[],
};

