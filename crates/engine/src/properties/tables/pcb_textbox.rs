// Port of KiCad 10.0.8 pcbnew/pcb_textbox.cpp (the property registrations).

use crate::properties::prelude::*;

pub static PCB_TEXTBOX: Class = Class {
    name: "PCB_TEXTBOX",
    bases: &["PCB_SHAPE", "EDA_SHAPE", "EDA_TEXT"],
    props: &[
        Property { name: "Knockout", group: "Text Properties", kind: K::Bool, base: "BOARD_ITEM", incomplete: "getter and setter not ported", ..D },
        Property { name: "Border", group: "Border Properties", kind: K::Bool, incomplete: "getter and setter not ported", ..D },
        Property { name: "Border Style", group: "Border Properties", kind: K::Enum(Choices::Fixed(crate::properties::enums::LINE_STYLE)), incomplete: "getter and setter not ported", ..D },
        Property { name: "Border Width", group: "Border Properties", kind: K::Int, display: Display::Size, incomplete: "getter and setter not ported", ..D },
        Property { name: "Margin Left", group: "Margins", kind: K::Int, display: Display::Size, incomplete: "getter and setter not ported", ..D },
        Property { name: "Margin Top", group: "Margins", kind: K::Int, display: Display::Size, incomplete: "getter and setter not ported", ..D },
        Property { name: "Margin Right", group: "Margins", kind: K::Int, display: Display::Size, incomplete: "getter and setter not ported", ..D },
        Property { name: "Margin Bottom", group: "Margins", kind: K::Int, display: Display::Size, incomplete: "getter and setter not ported", ..D },
    ],
    replaced: &[],
    masked: &[("EDA_SHAPE", "Corner Radius"), ("EDA_SHAPE", "End X"), ("EDA_SHAPE", "End Y"), ("EDA_SHAPE", "Filled"), ("EDA_SHAPE", "Height"), ("EDA_SHAPE", "Line Color"), ("EDA_SHAPE", "Line Style"), ("EDA_SHAPE", "Line Width"), ("EDA_SHAPE", "Shape"), ("EDA_SHAPE", "Start X"), ("EDA_SHAPE", "Start Y"), ("EDA_SHAPE", "Width"), ("EDA_TEXT", "Color"), ("EDA_TEXT", "Hyperlink"), ("PCB_SHAPE", "Soldermask"), ("PCB_SHAPE", "Soldermask Margin Override")],
    avail_overrides: &[],
    write_overrides: &[],
};

