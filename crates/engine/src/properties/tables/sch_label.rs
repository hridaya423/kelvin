// Port of KiCad 10.0.8 eeschema/sch_label.cpp (the property registrations).

use crate::properties::prelude::*;

pub static SCH_DIRECTIVE_LABEL: Class = Class {
    name: "SCH_DIRECTIVE_LABEL",
    bases: &["SCH_LABEL_BASE"],
    props: &[
        Property { name: "Shape", kind: K::Enum(Choices::Fixed(crate::properties::enums::FLAG_SHAPE)), incomplete: "getter and setter not ported", ..D },
        Property { name: "Pin length", kind: K::Int, display: Display::Size, incomplete: "getter and setter not ported", ..D },
    ],
    replaced: &[],
    masked: &[("EDA_TEXT", "Bold"), ("EDA_TEXT", "Horizontal Justification"), ("EDA_TEXT", "Italic"), ("EDA_TEXT", "Text"), ("EDA_TEXT", "Thickness"), ("EDA_TEXT", "Vertical Justification")],
    avail_overrides: &[],
    write_overrides: &[],
};

pub static SCH_GLOBALLABEL: Class = Class {
    name: "SCH_GLOBALLABEL",
    bases: &["SCH_LABEL_BASE"],
    props: &[
    ],
    replaced: &[],
    masked: &[],
    avail_overrides: &[],
    write_overrides: &[],
};

pub static SCH_HIERLABEL: Class = Class {
    name: "SCH_HIERLABEL",
    bases: &["SCH_LABEL_BASE"],
    props: &[
    ],
    replaced: &[],
    masked: &[],
    avail_overrides: &[],
    write_overrides: &[],
};

pub static SCH_LABEL: Class = Class {
    name: "SCH_LABEL",
    bases: &["SCH_LABEL_BASE"],
    props: &[
    ],
    replaced: &[],
    masked: &[],
    avail_overrides: &[],
    write_overrides: &[],
};

pub static SCH_LABEL_BASE: Class = Class {
    name: "SCH_LABEL_BASE",
    bases: &["SCH_TEXT"],
    props: &[
        Property { name: "Shape", kind: K::Enum(Choices::Fixed(crate::properties::enums::LABEL_SHAPE)), avail: Some(has_label_shape), incomplete: "getter and setter not ported", ..D },
    ],
    replaced: &[],
    masked: &[("EDA_TEXT", "Hyperlink")],
    avail_overrides: &[],
    write_overrides: &[],
};

fn has_label_shape(_: &Cx, _: &ItemRef) -> bool {
    pending()
}

