// Port of KiCad 10.0.8 common/properties/property_mgr.cpp and the PROPERTY_MANAGER registrations of the item classes.

pub mod core;
pub mod enums;
pub mod item;
pub mod tables;
pub mod value;

pub use core::{Class, Listed, Property};
pub use item::{Cx, ItemMut, ItemRef, Kind};
pub use value::{Choices, CoordType, Display, PropError, Value, ValueKind};

pub(crate) mod prelude {
    pub use super::core::{
        Class, HIDE_DESIGN_EDITORS, HIDE_LIBRARY_EDITORS, HIDE_PROPERTIES_MANAGER, HIDE_RULES_EDITOR, Property,
    };
    pub use super::item::{Cx, ItemMut, ItemRef};
    pub use super::value::{Choices, CoordType, Display, PropError, Validator, Value, ValueKind as K};

    pub const D: Property = Property::DEFAULT;

    pub fn pending() -> bool {
        true
    }
}

/// Every registered class, as `REGISTER_TYPE` creates it.
pub fn all_classes() -> &'static [&'static Class] {
    tables::ALL
}

pub fn class_by_name(name: &str) -> Option<&'static Class> {
    all_classes().iter().copied().find(|class| class.name == name)
}

/// The getters and setters that are not complete: `(class, property, what is missing)`.
pub fn incomplete() -> Vec<(&'static str, &'static str, &'static str)> {
    all_classes()
        .iter()
        .flat_map(|class| class.props.iter().filter(|p| !p.incomplete.is_empty()).map(move |p| (class.name, p.name, p.incomplete)))
        .collect()
}
