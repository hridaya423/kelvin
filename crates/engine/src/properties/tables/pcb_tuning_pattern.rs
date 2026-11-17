// Port of KiCad 10.0.8 pcbnew/generators/pcb_tuning_pattern.cpp (the property registrations).

use crate::properties::prelude::*;

pub static PCB_TUNING_PATTERN: Class = Class {
    name: "PCB_TUNING_PATTERN",
    bases: &["PCB_GENERATOR", "BOARD_ITEM"],
    props: &[
        Property { name: "Layer", kind: K::Enum(Choices::AllLayers), incomplete: "getter and setter not ported", ..D },
        Property { name: "Width", kind: K::Int, display: Display::Size, incomplete: "getter and setter not ported", ..D },
        Property { name: "Net", kind: K::Enum(Choices::Nets), display: Display::Net, incomplete: "getter and setter not ported", ..D },
        Property { name: "Soldermask", group: "Technical Layers", kind: K::Bool, incomplete: "getter and setter not ported", ..D },
        Property { name: "Soldermask Margin Override", group: "Technical Layers", kind: K::OptInt, display: Display::Size, incomplete: "getter and setter not ported", ..D },
        Property { name: "End X", group: "Pattern Properties", kind: K::Int, display: Display::Size, coord: CoordType::AbsX, incomplete: "getter and setter not ported", ..D },
        Property { name: "End Y", group: "Pattern Properties", kind: K::Int, display: Display::Size, coord: CoordType::AbsY, incomplete: "getter and setter not ported", ..D },
        Property { name: "Tuning Mode", group: "Pattern Properties", kind: K::Enum(Choices::Fixed(crate::properties::enums::LENGTH_TUNING_MODE)), read_only: true, incomplete: "getter and setter not ported", ..D },
        Property { name: "Min Amplitude", group: "Pattern Properties", kind: K::Int, display: Display::Size, coord: CoordType::AbsX, incomplete: "getter and setter not ported", ..D },
        Property { name: "Max Amplitude", group: "Pattern Properties", kind: K::Int, display: Display::Size, coord: CoordType::AbsX, incomplete: "getter and setter not ported", ..D },
        Property { name: "Initial Side", group: "Pattern Properties", kind: K::Enum(Choices::Fixed(crate::properties::enums::PNS_MEANDER_SIDE)), incomplete: "getter and setter not ported", ..D },
        Property { name: "Min Spacing", group: "Pattern Properties", kind: K::Int, display: Display::Size, coord: CoordType::AbsX, incomplete: "getter and setter not ported", ..D },
        Property { name: "Corner Radius %", group: "Pattern Properties", kind: K::Int, incomplete: "getter and setter not ported", ..D },
        Property { name: "Target Length", group: "Pattern Properties", kind: K::OptInt, display: Display::Size, coord: CoordType::AbsX, avail: Some(is_length_is_space_domain), incomplete: "getter and setter not ported", ..D },
        Property { name: "Target Delay", group: "Pattern Properties", kind: K::OptInt, display: Display::Time, avail: Some(is_length_is_time_domain), incomplete: "getter and setter not ported", ..D },
        Property { name: "Target Skew", group: "Pattern Properties", kind: K::Int, display: Display::Size, coord: CoordType::AbsX, avail: Some(is_skew_is_space_domain), incomplete: "getter and setter not ported", ..D },
        Property { name: "Target Skew Delay", group: "Pattern Properties", kind: K::Int, display: Display::Time, avail: Some(is_skew_is_time_domain), incomplete: "getter and setter not ported", ..D },
        Property { name: "Override Custom Rules", group: "Pattern Properties", kind: K::Bool, incomplete: "getter and setter not ported", ..D },
        Property { name: "Single-sided", group: "Pattern Properties", kind: K::Bool, incomplete: "getter and setter not ported", ..D },
        Property { name: "Rounded", group: "Pattern Properties", kind: K::Bool, incomplete: "getter and setter not ported", ..D },
    ],
    replaced: &[("BOARD_ITEM", "Layer")],
    masked: &[],
    avail_overrides: &[],
    write_overrides: &[],
};

fn is_length_is_space_domain(_: &Cx, _: &ItemRef) -> bool {
    pending()
}

fn is_length_is_time_domain(_: &Cx, _: &ItemRef) -> bool {
    pending()
}

fn is_skew_is_space_domain(_: &Cx, _: &ItemRef) -> bool {
    pending()
}

fn is_skew_is_time_domain(_: &Cx, _: &ItemRef) -> bool {
    pending()
}

