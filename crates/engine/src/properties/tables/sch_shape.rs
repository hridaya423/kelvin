// Port of KiCad 10.0.8 eeschema/sch_shape.cpp (the property registrations).

use crate::properties::prelude::*;

pub static SCH_SHAPE: Class = Class {
    name: "SCH_SHAPE",
    bases: &["SCH_ITEM", "EDA_SHAPE"],
    props: &[
        Property { name: "Fill Mode", group: "Shape Properties", kind: K::Enum(Choices::Fixed(crate::properties::enums::FILL_T)), avail: Some(is_symbol_item), incomplete: "getter and setter not ported", ..D },
    ],
    replaced: &[],
    masked: &[],
    avail_overrides: &[("EDA_SHAPE", "Filled", is_schematic_item), ("SCH_ITEM", "Position X", is_polygon), ("SCH_ITEM", "Position Y", is_polygon)],
    write_overrides: &[("EDA_SHAPE", "Fill Color", is_fill_color_editable)],
};

fn is_fill_color_editable(_: &Cx, _: &ItemRef) -> bool {
    pending()
}

fn is_polygon(_: &Cx, _: &ItemRef) -> bool {
    pending()
}

fn is_schematic_item(_: &Cx, _: &ItemRef) -> bool {
    pending()
}

fn is_symbol_item(_: &Cx, _: &ItemRef) -> bool {
    pending()
}

