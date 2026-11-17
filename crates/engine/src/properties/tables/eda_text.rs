// Port of KiCad 10.0.8 common/eda_text.cpp (the property registrations).

use crate::properties::prelude::*;

pub static EDA_TEXT: Class = Class {
    name: "EDA_TEXT",
    bases: &[],
    props: &[
        Property { name: "Orientation", kind: K::Double, display: Display::Degree, incomplete: "getter and setter not ported", ..D },
        Property { name: "Text", group: "Text Properties", kind: K::Str, incomplete: "getter and setter not ported", ..D },
        Property { name: "Font", group: "Text Properties", kind: K::Str, hidden: HIDE_RULES_EDITOR, incomplete: "getter and setter not ported", ..D },
        Property { name: "Auto Thickness", group: "Text Properties", kind: K::Bool, incomplete: "getter and setter not ported", ..D },
        Property { name: "Thickness", group: "Text Properties", kind: K::Int, display: Display::Size, incomplete: "getter and setter not ported", ..D },
        Property { name: "Italic", group: "Text Properties", kind: K::Bool, incomplete: "getter and setter not ported", ..D },
        Property { name: "Bold", group: "Text Properties", kind: K::Bool, incomplete: "getter and setter not ported", ..D },
        Property { name: "Mirrored", group: "Text Properties", kind: K::Bool, incomplete: "getter and setter not ported", ..D },
        Property { name: "Visible", group: "Text Properties", kind: K::Bool, avail: Some(is_field), incomplete: "getter and setter not ported", ..D },
        Property { name: "Width", group: "Text Properties", kind: K::Int, display: Display::Size, incomplete: "getter and setter not ported", ..D },
        Property { name: "Height", group: "Text Properties", kind: K::Int, display: Display::Size, incomplete: "getter and setter not ported", ..D },
        Property { name: "Horizontal Justification", group: "Text Properties", kind: K::Enum(Choices::Fixed(crate::properties::enums::GR_TEXT_H_ALIGN_T)), incomplete: "getter and setter not ported", ..D },
        Property { name: "Vertical Justification", group: "Text Properties", kind: K::Enum(Choices::Fixed(crate::properties::enums::GR_TEXT_V_ALIGN_T)), incomplete: "getter and setter not ported", ..D },
        Property { name: "Color", group: "Text Properties", kind: K::Color, incomplete: "getter and setter not ported", ..D },
        Property { name: "Hyperlink", group: "Text Properties", kind: K::Str, incomplete: "getter and setter not ported", ..D },
    ],
    replaced: &[],
    masked: &[],
    avail_overrides: &[],
    write_overrides: &[],
};

fn is_field(_: &Cx, _: &ItemRef) -> bool {
    pending()
}

