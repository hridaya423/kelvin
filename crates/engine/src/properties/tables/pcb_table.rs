// Port of KiCad 10.0.8 pcbnew/pcb_table.cpp (the property registrations).

use crate::properties::prelude::*;

pub static PCB_TABLE: Class = Class {
    name: "PCB_TABLE",
    bases: &["BOARD_ITEM", "BOARD_ITEM_CONTAINER"],
    props: &[
        Property { name: "Start X", kind: K::Int, display: Display::Coord, coord: CoordType::AbsX, incomplete: "getter and setter not ported", ..D },
        Property { name: "Start Y", kind: K::Int, display: Display::Coord, coord: CoordType::AbsY, incomplete: "getter and setter not ported", ..D },
        Property { name: "External Border", group: "Table Properties", kind: K::Bool, incomplete: "getter and setter not ported", ..D },
        Property { name: "Header Border", group: "Table Properties", kind: K::Bool, incomplete: "getter and setter not ported", ..D },
        Property { name: "Border Width", group: "Table Properties", kind: K::Int, display: Display::Size, incomplete: "getter and setter not ported", ..D },
        Property { name: "Border Style", group: "Table Properties", kind: K::Enum(Choices::Fixed(crate::properties::enums::LINE_STYLE)), incomplete: "getter and setter not ported", ..D },
        Property { name: "Border Color", group: "Table Properties", kind: K::Color, incomplete: "getter and setter not ported", ..D },
        Property { name: "Row Separators", group: "Table Properties", kind: K::Bool, incomplete: "getter and setter not ported", ..D },
        Property { name: "Cell Separators", group: "Table Properties", kind: K::Bool, incomplete: "getter and setter not ported", ..D },
        Property { name: "Separators Width", group: "Table Properties", kind: K::Int, display: Display::Size, incomplete: "getter and setter not ported", ..D },
        Property { name: "Separators Style", group: "Table Properties", kind: K::Enum(Choices::Fixed(crate::properties::enums::LINE_STYLE)), incomplete: "getter and setter not ported", ..D },
        Property { name: "Separators Color", group: "Table Properties", kind: K::Color, incomplete: "getter and setter not ported", ..D },
    ],
    replaced: &[],
    masked: &[],
    avail_overrides: &[],
    write_overrides: &[],
};

