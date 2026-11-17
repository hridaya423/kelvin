# Stream properties

Branch: `t3/kicad-property-registry`. Build dir: `CARGO_TARGET_DIR=D:/kelvin/target-properties`. Add `-j 4` to every cargo command. Build only `-p kelvin-engine -p xtask`.

Goal: `crates/engine/src/properties/`, the static port of KiCad's `PROPERTY_MANAGER` registrations: one table per item class, with KiCad's names, groups, value kinds, display types, hidden flags, availability and writability rules, a getter and a setter on Kelvin's model.

## Design

- `value.rs`: `Value` (one enum for all values), `ValueKind`, `Choices` (`ENUM_MAP`), `Display` (`PROPERTY_DISPLAY`), `CoordType`, `Validator`, `PropError`.
- `core.rs`: `Property`, `Class`, and the ports of `CLASS_DESC::rebuild` (`listed_properties`, `group_display_order`), `IsAvailableFor` (`is_available`) and `IsWriteableFor` (`is_writable`). A class lists its bases by name (`InheritsAfter`), the properties it registers in order, and its `ReplaceProperty`, `Mask`, `OverrideAvailability`, `OverrideWriteability` calls.
- `item.rs`: `ItemRef` and `ItemMut` over every model item, `Kind` (the concrete class of an item), `Cx` (what `GetBoard()` and `GetParentFootprint()` answer).
- Class names equal KiCad's C++ names, so `cargo xtask properties-check` can compare them with the source.
- `cargo xtask properties-dump` prints every registration that the scanner finds in the KiCad source.

## Done

- Core types and the xtask scanner.

## Remaining

- Everything else: see the commits.

## Gate numbers

None yet.
