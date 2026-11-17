// Port of KiCad 10.0.8 pcbnew/board_item.cpp (the property registrations).

use crate::properties::prelude::*;

pub static BOARD_ITEM: Class = Class {
    name: "BOARD_ITEM",
    bases: &["EDA_ITEM"],
    props: &[
        Property { name: "Parent", kind: K::Str, hidden: HIDE_LIBRARY_EDITORS | HIDE_PROPERTIES_MANAGER, read_only: true, incomplete: "getter and setter not ported", ..D },
        Property { name: "Position X", kind: K::Int, display: Display::Coord, coord: CoordType::AbsX, incomplete: "getter and setter not ported", ..D },
        Property { name: "Position Y", kind: K::Int, display: Display::Coord, coord: CoordType::AbsY, incomplete: "getter and setter not ported", ..D },
        Property { name: "Layer", kind: K::Enum(Choices::AllLayers), incomplete: "getter and setter not ported", ..D },
        Property { name: "Locked", kind: K::Bool, avail: Some(is_not_footprint_holder), incomplete: "getter and setter not ported", ..D },
    ],
    replaced: &[],
    masked: &[],
    avail_overrides: &[],
    write_overrides: &[],
};

fn is_not_footprint_holder(_: &Cx, _: &ItemRef) -> bool {
    pending()
}

