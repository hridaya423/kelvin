// Port of KiCad 10.0.8 common/eda_shape.cpp (the property registrations).

use crate::properties::prelude::*;

pub static EDA_SHAPE: Class = Class {
    name: "EDA_SHAPE",
    bases: &[],
    props: &[
        Property { name: "Shape", kind: K::Enum(Choices::Fixed(crate::properties::enums::SHAPE_T)), read_only: true, incomplete: "getter and setter not ported", ..D },
        Property { name: "Start X", group: "Shape Properties", kind: K::Int, display: Display::Coord, coord: CoordType::AbsX, avail: Some(is_not_polygon_or_circle), incomplete: "getter and setter not ported", ..D },
        Property { name: "Start Y", group: "Shape Properties", kind: K::Int, display: Display::Coord, coord: CoordType::AbsY, avail: Some(is_not_polygon_or_circle), incomplete: "getter and setter not ported", ..D },
        Property { name: "Center X", group: "Shape Properties", kind: K::Int, display: Display::Coord, coord: CoordType::AbsX, avail: Some(is_circle), incomplete: "getter and setter not ported", ..D },
        Property { name: "Center Y", group: "Shape Properties", kind: K::Int, display: Display::Coord, coord: CoordType::AbsY, avail: Some(is_circle), incomplete: "getter and setter not ported", ..D },
        Property { name: "Radius", group: "Shape Properties", kind: K::Int, display: Display::Size, avail: Some(is_circle), incomplete: "getter and setter not ported", ..D },
        Property { name: "End X", group: "Shape Properties", kind: K::Int, display: Display::Coord, coord: CoordType::AbsX, avail: Some(is_not_polygon_or_circle), incomplete: "getter and setter not ported", ..D },
        Property { name: "End Y", group: "Shape Properties", kind: K::Int, display: Display::Coord, coord: CoordType::AbsY, avail: Some(is_not_polygon_or_circle), incomplete: "getter and setter not ported", ..D },
        Property { name: "Width", group: "Shape Properties", kind: K::Int, display: Display::Size, avail: Some(is_rectangle), incomplete: "getter and setter not ported", ..D },
        Property { name: "Height", group: "Shape Properties", kind: K::Int, display: Display::Size, avail: Some(is_rectangle), incomplete: "getter and setter not ported", ..D },
        Property { name: "Corner Radius", group: "Shape Properties", kind: K::Int, display: Display::Size, avail: Some(is_rectangle), incomplete: "getter, setter and validator not ported", ..D },
        Property { name: "Line Width", group: "Shape Properties", kind: K::Int, display: Display::Size, incomplete: "getter and setter not ported", ..D },
        Property { name: "Line Style", group: "Shape Properties", kind: K::Enum(Choices::Fixed(crate::properties::enums::LINE_STYLE)), incomplete: "getter and setter not ported", ..D },
        Property { name: "Line Color", group: "Shape Properties", kind: K::Color, hidden: HIDE_RULES_EDITOR, incomplete: "getter and setter not ported", ..D },
        Property { name: "Angle", group: "Shape Properties", kind: K::Angle, display: Display::Decidegree, avail: Some(eda_shape_angle_avail), incomplete: "getter and setter not ported", ..D },
        Property { name: "Fill", group: "Shape Properties", kind: K::Enum(Choices::Fixed(crate::properties::enums::UI_FILL_MODE)), avail: Some(fill_available), incomplete: "getter and setter not ported", ..D },
        Property { name: "Fill Color", group: "Shape Properties", kind: K::Color, avail: Some(fill_available), hidden: HIDE_RULES_EDITOR, incomplete: "getter and setter not ported", ..D },
    ],
    replaced: &[],
    masked: &[],
    avail_overrides: &[],
    write_overrides: &[],
};

fn eda_shape_angle_avail(_: &Cx, _: &ItemRef) -> bool {
    pending()
}

fn fill_available(_: &Cx, _: &ItemRef) -> bool {
    pending()
}

fn is_circle(_: &Cx, _: &ItemRef) -> bool {
    pending()
}

fn is_not_polygon_or_circle(_: &Cx, _: &ItemRef) -> bool {
    pending()
}

fn is_rectangle(_: &Cx, _: &ItemRef) -> bool {
    pending()
}

