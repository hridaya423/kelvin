// Port of KiCad 10.0.8 eeschema/sch_item.cpp (the property registrations).

use crate::properties::prelude::*;

pub static SCH_ITEM: Class = Class {
    name: "SCH_ITEM",
    bases: &["EDA_ITEM"],
    props: &[
        Property { name: "Locked", kind: K::Bool, incomplete: "getter and setter not ported", ..D },
        Property { name: "Unit", kind: K::Str, avail: Some(multi_unit), hidden: HIDE_DESIGN_EDITORS, incomplete: "getter and setter not ported", ..D },
        Property { name: "Body Style", kind: K::Str, avail: Some(multi_body_style), hidden: HIDE_DESIGN_EDITORS, incomplete: "getter and setter not ported", ..D },
        Property { name: "Private", kind: K::Bool, hidden: HIDE_DESIGN_EDITORS, incomplete: "getter and setter not ported", ..D },
    ],
    replaced: &[],
    masked: &[],
    avail_overrides: &[],
    write_overrides: &[],
};

fn multi_body_style(_: &Cx, _: &ItemRef) -> bool {
    pending()
}

fn multi_unit(_: &Cx, _: &ItemRef) -> bool {
    pending()
}

