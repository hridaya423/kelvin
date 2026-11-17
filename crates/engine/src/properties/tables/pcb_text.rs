// Port of KiCad 10.0.8 pcbnew/pcb_text.cpp (the property registrations).

use crate::properties::prelude::*;

pub static PCB_TEXT: Class = Class {
    name: "PCB_TEXT",
    bases: &["BOARD_ITEM", "EDA_TEXT"],
    props: &[
        Property { name: "Knockout", group: "Text Properties", kind: K::Bool, base: "BOARD_ITEM", incomplete: "getter and setter not ported", ..D },
        Property { name: "Keep Upright", group: "Text Properties", kind: K::Bool, base: "EDA_TEXT", incomplete: "getter and setter not ported", ..D },
    ],
    replaced: &[],
    masked: &[("EDA_TEXT", "Color"), ("EDA_TEXT", "Hyperlink")],
    avail_overrides: &[("EDA_TEXT", "Keep Upright", is_footprint_text)],
    write_overrides: &[],
};

fn is_footprint_text(_: &Cx, _: &ItemRef) -> bool {
    pending()
}

