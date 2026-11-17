// Port of KiCad 10.0.8 pcbnew/board_connected_item.cpp (the property registrations).

use crate::properties::prelude::*;

pub static BOARD_CONNECTED_ITEM: Class = Class {
    name: "BOARD_CONNECTED_ITEM",
    bases: &["BOARD_ITEM"],
    props: &[
        Property { name: "Layer", kind: K::Enum(Choices::AllLayers), incomplete: "getter and setter not ported", ..D },
        Property { name: "Net", kind: K::Enum(Choices::Nets), display: Display::Net, hidden: HIDE_RULES_EDITOR | HIDE_LIBRARY_EDITORS, incomplete: "getter and setter not ported", ..D },
        Property { name: "Net Class", kind: K::Str, hidden: HIDE_RULES_EDITOR | HIDE_PROPERTIES_MANAGER | HIDE_LIBRARY_EDITORS, read_only: true, incomplete: "getter and setter not ported", ..D },
        Property { name: "NetClass", kind: K::Str, hidden: HIDE_PROPERTIES_MANAGER | HIDE_LIBRARY_EDITORS, read_only: true, incomplete: "getter and setter not ported", ..D },
        Property { name: "NetName", kind: K::Str, hidden: HIDE_PROPERTIES_MANAGER | HIDE_LIBRARY_EDITORS, read_only: true, incomplete: "getter and setter not ported", ..D },
        Property { name: "Enable Teardrops", kind: K::Bool, incomplete: "getter and setter not ported", ..D },
        Property { name: "Best Length Ratio", kind: K::Double, incomplete: "getter and setter not ported", ..D },
        Property { name: "Max Length", kind: K::Int, display: Display::Size, incomplete: "getter and setter not ported", ..D },
        Property { name: "Best Width Ratio", kind: K::Double, incomplete: "getter and setter not ported", ..D },
        Property { name: "Max Width", kind: K::Int, display: Display::Size, incomplete: "getter and setter not ported", ..D },
        Property { name: "Curved Teardrops", kind: K::Bool, incomplete: "getter and setter not ported", ..D },
        Property { name: "Prefer Zone Connections", kind: K::Bool, incomplete: "getter and setter not ported", ..D },
        Property { name: "Allow Teardrops To Span Two Tracks", kind: K::Bool, incomplete: "getter and setter not ported", ..D },
        Property { name: "Max Width Ratio", kind: K::Double, incomplete: "getter and setter not ported", ..D },
    ],
    replaced: &[("BOARD_ITEM", "Layer")],
    masked: &[],
    avail_overrides: &[],
    write_overrides: &[],
};

