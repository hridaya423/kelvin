// Port of KiCad 10.0.8 pcbnew/pad.cpp (the property registrations).

use crate::properties::prelude::*;

pub static PAD: Class = Class {
    name: "PAD",
    bases: &["BOARD_ITEM", "BOARD_CONNECTED_ITEM"],
    props: &[
        Property { name: "Orientation", kind: K::Double, display: Display::Degree, incomplete: "getter and setter not ported", ..D },
        Property { name: "Pad Type", group: "Pad Properties", kind: K::Enum(Choices::Fixed(crate::properties::enums::PAD_ATTRIB)), incomplete: "getter and setter not ported", ..D },
        Property { name: "Pad Shape", group: "Pad Properties", kind: K::Enum(Choices::Fixed(crate::properties::enums::PAD_SHAPE)), avail: Some(has_normal_padstack), incomplete: "getter and setter not ported", ..D },
        Property { name: "Pad Number", group: "Pad Properties", kind: K::Str, avail: Some(is_copper_pad), incomplete: "getter and setter not ported", ..D },
        Property { name: "Pin Name", group: "Pad Properties", kind: K::Str, hidden: HIDE_LIBRARY_EDITORS, incomplete: "getter and setter not ported", ..D },
        Property { name: "Pin Type", group: "Pad Properties", kind: K::Str, hidden: HIDE_LIBRARY_EDITORS, incomplete: "getter and setter not ported", ..D },
        Property { name: "Size X", group: "Pad Properties", kind: K::Int, display: Display::Size, avail: Some(has_normal_padstack), incomplete: "getter and setter not ported", ..D },
        Property { name: "Size Y", group: "Pad Properties", kind: K::Int, display: Display::Size, avail: Some(pad_size_y_avail), incomplete: "getter and setter not ported", ..D },
        Property { name: "Corner Radius Ratio", group: "Pad Properties", kind: K::Double, avail: Some(has_round_radius), incomplete: "getter and setter not ported", ..D },
        Property { name: "Corner Radius Size", group: "Pad Properties", kind: K::Int, display: Display::Size, avail: Some(has_round_radius), incomplete: "getter and setter not ported", ..D },
        Property { name: "Hole Shape", group: "Pad Properties", kind: K::Enum(Choices::Fixed(crate::properties::enums::PAD_DRILL_SHAPE)), writable: Some(pad_can_have_hole), incomplete: "getter and setter not ported", ..D },
        Property { name: "Hole Size X", group: "Pad Properties", kind: K::Int, display: Display::Size, writable: Some(pad_can_have_hole), validator: Some(Validator::PositiveInt), incomplete: "getter and setter not ported", ..D },
        Property { name: "Hole Size Y", group: "Pad Properties", kind: K::Int, display: Display::Size, writable: Some(pad_can_have_hole), validator: Some(Validator::PositiveInt), avail: Some(pad_hole_size_y_avail), incomplete: "getter and setter not ported", ..D },
        Property { name: "Top Post-machining", group: "Post-machining Properties", kind: K::Enum(Choices::Fixed(crate::properties::enums::PAD_DRILL_POST_MACHINING_MODE)), writable: Some(pad_can_have_hole), avail: Some(pad_top_post_machining_avail), incomplete: "getter and setter not ported", ..D },
        Property { name: "Top Post-machining Size", group: "Post-machining Properties", kind: K::Int, display: Display::Size, writable: Some(pad_can_have_hole), avail: Some(pad_top_post_machining_size_avail), incomplete: "getter and setter not ported", ..D },
        Property { name: "Top Counterbore Depth", group: "Post-machining Properties", kind: K::Int, display: Display::Size, writable: Some(pad_can_have_hole), avail: Some(pad_top_counterbore_depth_avail), incomplete: "getter and setter not ported", ..D },
        Property { name: "Top Countersink Angle", group: "Post-machining Properties", kind: K::Int, display: Display::Decidegree, writable: Some(pad_can_have_hole), avail: Some(pad_top_countersink_angle_avail), incomplete: "getter and setter not ported", ..D },
        Property { name: "Bottom Post-machining", group: "Post-machining Properties", kind: K::Enum(Choices::Fixed(crate::properties::enums::PAD_DRILL_POST_MACHINING_MODE)), writable: Some(pad_can_have_hole), avail: Some(pad_bottom_post_machining_avail), incomplete: "getter and setter not ported", ..D },
        Property { name: "Bottom Post-machining Size", group: "Post-machining Properties", kind: K::Int, display: Display::Size, writable: Some(pad_can_have_hole), avail: Some(pad_bottom_post_machining_size_avail), incomplete: "getter and setter not ported", ..D },
        Property { name: "Bottom Counterbore Depth", group: "Post-machining Properties", kind: K::Int, display: Display::Size, writable: Some(pad_can_have_hole), avail: Some(pad_bottom_counterbore_depth_avail), incomplete: "getter and setter not ported", ..D },
        Property { name: "Bottom Countersink Angle", group: "Post-machining Properties", kind: K::Int, display: Display::Decidegree, writable: Some(pad_can_have_hole), avail: Some(pad_bottom_countersink_angle_avail), incomplete: "getter and setter not ported", ..D },
        Property { name: "Backdrill Mode", group: "Backdrill Properties", kind: K::Enum(Choices::Fixed(crate::properties::enums::BACKDRILL_MODE)), incomplete: "getter and setter not ported", ..D },
        Property { name: "Bottom Backdrill Size", group: "Backdrill Properties", kind: K::OptInt, display: Display::Size, avail: Some(pad_bottom_backdrill_size_avail), incomplete: "getter and setter not ported", ..D },
        Property { name: "Bottom Backdrill Must-Cut", group: "Backdrill Properties", kind: K::Enum(Choices::AllLayers), avail: Some(pad_bottom_backdrill_must_cut_avail), incomplete: "getter and setter not ported", ..D },
        Property { name: "Top Backdrill Size", group: "Backdrill Properties", kind: K::OptInt, display: Display::Size, avail: Some(pad_top_backdrill_size_avail), incomplete: "getter and setter not ported", ..D },
        Property { name: "Top Backdrill Must-Cut", group: "Backdrill Properties", kind: K::Enum(Choices::AllLayers), avail: Some(pad_top_backdrill_must_cut_avail), incomplete: "getter and setter not ported", ..D },
        Property { name: "Fabrication Property", group: "Pad Properties", kind: K::Enum(Choices::Fixed(crate::properties::enums::PAD_PROP)), incomplete: "getter and setter not ported", ..D },
        Property { name: "Copper Layers", group: "Pad Properties", kind: K::Enum(Choices::Fixed(crate::properties::enums::UNCONNECTED_LAYER_MODE)), incomplete: "getter and setter not ported", ..D },
        Property { name: "Pad To Die Length", group: "Pad Properties", kind: K::Int, display: Display::Size, avail: Some(is_copper_pad), incomplete: "getter and setter not ported", ..D },
        Property { name: "Pad To Die Delay", group: "Pad Properties", kind: K::Int, display: Display::Time, avail: Some(is_copper_pad), incomplete: "getter and setter not ported", ..D },
        Property { name: "Clearance Override", group: "Overrides", kind: K::OptInt, display: Display::Size, incomplete: "getter and setter not ported", ..D },
        Property { name: "Soldermask Margin Override", group: "Overrides", kind: K::OptInt, display: Display::Size, incomplete: "getter and setter not ported", ..D },
        Property { name: "Solderpaste Margin Override", group: "Overrides", kind: K::OptInt, display: Display::Size, incomplete: "getter and setter not ported", ..D },
        Property { name: "Solderpaste Margin Ratio Override", group: "Overrides", kind: K::OptDouble, display: Display::Ratio, incomplete: "getter and setter not ported", ..D },
        Property { name: "Zone Connection Style", group: "Overrides", kind: K::Enum(Choices::Fixed(crate::properties::enums::ZONE_CONNECTION)), incomplete: "getter and setter not ported", ..D },
        Property { name: "Thermal Relief Spoke Width", group: "Overrides", kind: K::OptInt, display: Display::Size, incomplete: "getter, setter and validator not ported", ..D },
        Property { name: "Thermal Relief Spoke Angle", group: "Overrides", kind: K::Double, display: Display::Degree, incomplete: "getter and setter not ported", ..D },
        Property { name: "Thermal Relief Gap", group: "Overrides", kind: K::OptInt, display: Display::Size, validator: Some(Validator::PositiveInt), incomplete: "getter and setter not ported", ..D },
    ],
    replaced: &[],
    masked: &[("BOARD_CONNECTED_ITEM", "Layer"), ("BOARD_ITEM", "Locked")],
    avail_overrides: &[("BOARD_CONNECTED_ITEM", "Net", is_copper_pad), ("BOARD_CONNECTED_ITEM", "Net Class", is_copper_pad)],
    write_overrides: &[],
};

fn has_normal_padstack(_: &Cx, _: &ItemRef) -> bool {
    pending()
}

fn has_round_radius(_: &Cx, _: &ItemRef) -> bool {
    pending()
}

fn is_copper_pad(_: &Cx, _: &ItemRef) -> bool {
    pending()
}

fn pad_bottom_backdrill_must_cut_avail(_: &Cx, _: &ItemRef) -> bool {
    pending()
}

fn pad_bottom_backdrill_size_avail(_: &Cx, _: &ItemRef) -> bool {
    pending()
}

fn pad_bottom_counterbore_depth_avail(_: &Cx, _: &ItemRef) -> bool {
    pending()
}

fn pad_bottom_countersink_angle_avail(_: &Cx, _: &ItemRef) -> bool {
    pending()
}

fn pad_bottom_post_machining_avail(_: &Cx, _: &ItemRef) -> bool {
    pending()
}

fn pad_bottom_post_machining_size_avail(_: &Cx, _: &ItemRef) -> bool {
    pending()
}

fn pad_can_have_hole(_: &Cx, _: &ItemRef) -> bool {
    pending()
}

fn pad_hole_size_y_avail(_: &Cx, _: &ItemRef) -> bool {
    pending()
}

fn pad_size_y_avail(_: &Cx, _: &ItemRef) -> bool {
    pending()
}

fn pad_top_backdrill_must_cut_avail(_: &Cx, _: &ItemRef) -> bool {
    pending()
}

fn pad_top_backdrill_size_avail(_: &Cx, _: &ItemRef) -> bool {
    pending()
}

fn pad_top_counterbore_depth_avail(_: &Cx, _: &ItemRef) -> bool {
    pending()
}

fn pad_top_countersink_angle_avail(_: &Cx, _: &ItemRef) -> bool {
    pending()
}

fn pad_top_post_machining_avail(_: &Cx, _: &ItemRef) -> bool {
    pending()
}

fn pad_top_post_machining_size_avail(_: &Cx, _: &ItemRef) -> bool {
    pending()
}

