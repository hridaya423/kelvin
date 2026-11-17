// Port of KiCad 10.0.8 eeschema/sch_line.cpp (the property registrations).

use crate::properties::prelude::*;

pub static SCH_LINE: Class = Class {
    name: "SCH_LINE",
    bases: &["SCH_ITEM"],
    props: &[
        Property { name: "Start X", kind: K::Int, display: Display::Coord, coord: CoordType::AbsX, incomplete: "getter and setter not ported", ..D },
        Property { name: "Start Y", kind: K::Int, display: Display::Coord, coord: CoordType::AbsY, incomplete: "getter and setter not ported", ..D },
        Property { name: "End X", kind: K::Int, display: Display::Coord, coord: CoordType::AbsX, incomplete: "getter and setter not ported", ..D },
        Property { name: "End Y", kind: K::Int, display: Display::Coord, coord: CoordType::AbsY, incomplete: "getter and setter not ported", ..D },
        Property { name: "Length", kind: K::Double, display: Display::Size, incomplete: "getter and setter not ported", ..D },
        Property { name: "Line Style", kind: K::Enum(Choices::Fixed(crate::properties::enums::LINE_STYLE)), avail: Some(is_graphic_line), incomplete: "getter and setter not ported", ..D },
        Property { name: "Wire Style", kind: K::Enum(Choices::Fixed(crate::properties::enums::WIRE_STYLE)), avail: Some(is_wire_or_bus), incomplete: "getter and setter not ported", ..D },
        Property { name: "Line Width", kind: K::Int, display: Display::Size, incomplete: "getter and setter not ported", ..D },
        Property { name: "Color", kind: K::Color, incomplete: "getter and setter not ported", ..D },
    ],
    replaced: &[],
    masked: &[],
    avail_overrides: &[],
    write_overrides: &[],
};

fn is_graphic_line(_: &Cx, _: &ItemRef) -> bool {
    pending()
}

fn is_wire_or_bus(_: &Cx, _: &ItemRef) -> bool {
    pending()
}

