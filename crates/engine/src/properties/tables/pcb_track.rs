// Port of KiCad 10.0.8 pcbnew/pcb_track.cpp (the property registrations).

use crate::properties::prelude::*;

pub static PCB_ARC: Class = Class {
    name: "PCB_ARC",
    bases: &["PCB_TRACK"],
    props: &[
    ],
    replaced: &[],
    masked: &[],
    avail_overrides: &[],
    write_overrides: &[],
};

pub static PCB_TRACK: Class = Class {
    name: "PCB_TRACK",
    bases: &["BOARD_CONNECTED_ITEM"],
    props: &[
        Property { name: "Width", kind: K::Int, display: Display::Size, incomplete: "getter and setter not ported", ..D },
        Property { name: "Start X", kind: K::Int, display: Display::Coord, coord: CoordType::AbsX, incomplete: "getter and setter not ported", ..D },
        Property { name: "Start Y", kind: K::Int, display: Display::Coord, coord: CoordType::AbsY, incomplete: "getter and setter not ported", ..D },
        Property { name: "End X", kind: K::Int, display: Display::Coord, coord: CoordType::AbsX, incomplete: "getter and setter not ported", ..D },
        Property { name: "End Y", kind: K::Int, display: Display::Coord, coord: CoordType::AbsY, incomplete: "getter and setter not ported", ..D },
        Property { name: "Soldermask", group: "Technical Layers", kind: K::Bool, avail: Some(is_external_layer_track), incomplete: "getter and setter not ported", ..D },
        Property { name: "Soldermask Margin Override", group: "Technical Layers", kind: K::OptInt, display: Display::Size, avail: Some(is_external_layer_track), incomplete: "getter and setter not ported", ..D },
    ],
    replaced: &[("BOARD_ITEM", "Position X"), ("BOARD_ITEM", "Position Y")],
    masked: &[],
    avail_overrides: &[],
    write_overrides: &[],
};

pub static PCB_VIA: Class = Class {
    name: "PCB_VIA",
    bases: &["BOARD_CONNECTED_ITEM"],
    props: &[
        Property { name: "Automatically Update Net", kind: K::Bool, incomplete: "getter and setter not ported", ..D },
        Property { name: "Diameter", group: "Via Properties", kind: K::Int, display: Display::Size, incomplete: "getter, setter and validator not ported", ..D },
        Property { name: "Hole", group: "Via Properties", kind: K::Int, display: Display::Size, incomplete: "getter, setter and validator not ported", ..D },
        Property { name: "Layer Top", group: "Via Properties", kind: K::Enum(Choices::AllLayers), incomplete: "getter, setter and validator not ported", ..D },
        Property { name: "Layer Bottom", group: "Via Properties", kind: K::Enum(Choices::AllLayers), incomplete: "getter, setter and validator not ported", ..D },
        Property { name: "Via Type", group: "Via Properties", kind: K::Enum(Choices::Fixed(crate::properties::enums::VIATYPE)), incomplete: "getter and setter not ported", ..D },
        Property { name: "Front tenting", group: "Via Properties", kind: K::Enum(Choices::Fixed(crate::properties::enums::TENTING_MODE)), incomplete: "getter and setter not ported", ..D },
        Property { name: "Back tenting", group: "Via Properties", kind: K::Enum(Choices::Fixed(crate::properties::enums::TENTING_MODE)), incomplete: "getter and setter not ported", ..D },
        Property { name: "Front covering", group: "Via Properties", kind: K::Enum(Choices::Fixed(crate::properties::enums::COVERING_MODE)), incomplete: "getter and setter not ported", ..D },
        Property { name: "Back covering", group: "Via Properties", kind: K::Enum(Choices::Fixed(crate::properties::enums::COVERING_MODE)), incomplete: "getter and setter not ported", ..D },
        Property { name: "Front plugging", group: "Via Properties", kind: K::Enum(Choices::Fixed(crate::properties::enums::PLUGGING_MODE)), incomplete: "getter and setter not ported", ..D },
        Property { name: "Back plugging", group: "Via Properties", kind: K::Enum(Choices::Fixed(crate::properties::enums::PLUGGING_MODE)), incomplete: "getter and setter not ported", ..D },
        Property { name: "Capping", group: "Via Properties", kind: K::Enum(Choices::Fixed(crate::properties::enums::CAPPING_MODE)), incomplete: "getter and setter not ported", ..D },
        Property { name: "Filling", group: "Via Properties", kind: K::Enum(Choices::Fixed(crate::properties::enums::FILLING_MODE)), incomplete: "getter and setter not ported", ..D },
        Property { name: "Backdrill Mode", group: "Backdrill", kind: K::Enum(Choices::Fixed(crate::properties::enums::BACKDRILL_MODE)), avail: Some(can_have_backdrill), incomplete: "getter and setter not ported", ..D },
        Property { name: "Bottom Backdrill Size", group: "Backdrill", kind: K::OptInt, display: Display::Size, avail: Some(pcb_via_bottom_backdrill_size_avail), incomplete: "getter and setter not ported", ..D },
        Property { name: "Bottom Backdrill Must-Cut", group: "Backdrill", kind: K::Enum(Choices::AllLayers), avail: Some(pcb_via_bottom_backdrill_must_cut_avail), incomplete: "getter and setter not ported", ..D },
        Property { name: "Top Backdrill Size", group: "Backdrill", kind: K::OptInt, display: Display::Size, avail: Some(pcb_via_top_backdrill_size_avail), incomplete: "getter and setter not ported", ..D },
        Property { name: "Top Backdrill Must-Cut", group: "Backdrill", kind: K::Enum(Choices::AllLayers), avail: Some(pcb_via_top_backdrill_must_cut_avail), incomplete: "getter and setter not ported", ..D },
        Property { name: "Front Post-machining", group: "Post-machining", kind: K::Enum(Choices::Fixed(crate::properties::enums::PAD_DRILL_POST_MACHINING_MODE)), incomplete: "getter and setter not ported", ..D },
        Property { name: "Front Post-machining Size", group: "Post-machining", kind: K::Int, display: Display::Size, avail: Some(pcb_via_front_post_machining_size_avail), incomplete: "getter and setter not ported", ..D },
        Property { name: "Front Post-machining Depth", group: "Post-machining", kind: K::Int, display: Display::Size, avail: Some(pcb_via_front_post_machining_depth_avail), incomplete: "getter and setter not ported", ..D },
        Property { name: "Front Post-machining Angle", group: "Post-machining", kind: K::Int, display: Display::Decidegree, avail: Some(pcb_via_front_post_machining_angle_avail), incomplete: "getter and setter not ported", ..D },
        Property { name: "Back Post-machining", group: "Post-machining", kind: K::Enum(Choices::Fixed(crate::properties::enums::PAD_DRILL_POST_MACHINING_MODE)), incomplete: "getter and setter not ported", ..D },
        Property { name: "Back Post-machining Size", group: "Post-machining", kind: K::Int, display: Display::Size, avail: Some(pcb_via_back_post_machining_size_avail), incomplete: "getter and setter not ported", ..D },
        Property { name: "Back Post-machining Depth", group: "Post-machining", kind: K::Int, display: Display::Size, avail: Some(pcb_via_back_post_machining_depth_avail), incomplete: "getter and setter not ported", ..D },
        Property { name: "Back Post-machining Angle", group: "Post-machining", kind: K::Int, display: Display::Decidegree, avail: Some(pcb_via_back_post_machining_angle_avail), incomplete: "getter and setter not ported", ..D },
    ],
    replaced: &[],
    masked: &[("BOARD_CONNECTED_ITEM", "Layer")],
    avail_overrides: &[],
    write_overrides: &[],
};

fn can_have_backdrill(_: &Cx, _: &ItemRef) -> bool {
    pending()
}

fn is_external_layer_track(_: &Cx, _: &ItemRef) -> bool {
    pending()
}

fn pcb_via_back_post_machining_angle_avail(_: &Cx, _: &ItemRef) -> bool {
    pending()
}

fn pcb_via_back_post_machining_depth_avail(_: &Cx, _: &ItemRef) -> bool {
    pending()
}

fn pcb_via_back_post_machining_size_avail(_: &Cx, _: &ItemRef) -> bool {
    pending()
}

fn pcb_via_bottom_backdrill_must_cut_avail(_: &Cx, _: &ItemRef) -> bool {
    pending()
}

fn pcb_via_bottom_backdrill_size_avail(_: &Cx, _: &ItemRef) -> bool {
    pending()
}

fn pcb_via_front_post_machining_angle_avail(_: &Cx, _: &ItemRef) -> bool {
    pending()
}

fn pcb_via_front_post_machining_depth_avail(_: &Cx, _: &ItemRef) -> bool {
    pending()
}

fn pcb_via_front_post_machining_size_avail(_: &Cx, _: &ItemRef) -> bool {
    pending()
}

fn pcb_via_top_backdrill_must_cut_avail(_: &Cx, _: &ItemRef) -> bool {
    pending()
}

fn pcb_via_top_backdrill_size_avail(_: &Cx, _: &ItemRef) -> bool {
    pending()
}

