# Stream properties

Branch: `t3/kicad-property-registry`. Build directory: `CARGO_TARGET_DIR=D:/kelvin/target-properties`. Add `-j 4` to every cargo command. Build only `-p kelvin-engine -p xtask`.

Goal: `crates/engine/src/properties/` is the static port of the KiCad `PROPERTY_MANAGER` registrations. One table per item class holds KiCad's names, groups, value kinds, display types, hidden flags, availability rules, writability rules, a getter and a setter on the Kelvin model.

## Public API

All names are in `kelvin_engine::properties`. Class names equal the C++ names (`PCB_TRACK`, `PAD`, `SCH_SYMBOL`). Property names equal the `_HKI( "..." )` strings of KiCad, and a lookup ignores case.

Types:

- `ItemRef<'a>` and `ItemMut<'a>`: one variant per model item. Examples: `ItemRef::Pad(&Pad)`, `ItemRef::Track(&Track)`, `ItemRef::Via(&Via)`, `ItemRef::Footprint(&Footprint)`, `ItemRef::Zone(&Zone)`, `ItemRef::SchSymbol(&Symbol)`. `ItemMut::as_ref()` makes the read view.
- `Kind`: the concrete C++ class of an item (`Kind::PcbTrack`, `Kind::PcbVia`, `Kind::PcbArc`, `Kind::DimAligned`, `Kind::SchGlobalLabel`, and so on). `ItemRef::kind()` returns it. A track item reports `PcbTrack` or `PcbArc`, as `TYPE_HASH( *item )` does.
- `Cx<'a>`: what `GetBoard()` and `GetParentFootprint()` answer. Fields: `nets: &[String]` (net names, indexed by net code), `has_board`, `footprint_holder`, `legacy_teardrops`, `in_footprint`, `library_editor`, `pad_edit_mode`. `Cx::default()` is a context with no board.
- `Value`: `Int(i32)`, `Long(i64)`, `Uint(u32)`, `Double(f64)`, `Bool`, `Str(String)`, `Enum(i32)` (layer, net code or `ENUM_MAP` value), `Color`, `Angle(f64)` (degrees), `OptInt`, `OptDouble`.
- `Listed { prop: &'static Property, owner: &'static Class }`: a property as one class lists it. `Property` has `name`, `group`, `kind: ValueKind`, `display`, `coord`, `hidden` (`HIDE_PROPERTIES_MANAGER`, `HIDE_LIBRARY_EDITORS`, `HIDE_DESIGN_EDITORS`, `HIDE_RULES_EDITOR` bits; test with `is_hidden_from`), `read_only`, `validator`.
- `PropError`: `NoSuchProperty`, `NotAvailable`, `ReadOnly`, `WrongType`, `NotAChoice`, `TooLarge`, `TooSmall`, `Invalid`, `SetterIncomplete`.

Functions:

| Call | KiCad equivalent | Returns |
| --- | --- | --- |
| `properties(kind)` | `GetProperties` | every property of the class, base class first, in `GetDisplayOrder` order |
| `groups(kind)` | `GetGroupDisplayOrder` | the group names in display order |
| `find(kind, name)` | `GetProperty` | `Option<Listed>`; the name compares without case |
| `available(&cx, &item)` | `IsAvailableFor` | the listed properties that apply to this item |
| `get(&cx, &item, name)` | `INSPECTABLE::Get` | `Result<Value, PropError>` |
| `set(&cx, &mut item, name, value)` | `INSPECTABLE::Set` with the checks of the properties panel | `Result<(), PropError>` |
| `class_of(kind)`, `class_by_name(name)`, `all_classes()` | `CLASS_DESC` | `Option<&Class>` and the class list |
| `incomplete()` | none | getters and setters that KiCad has and that this stream did not finish |

`set` checks in this order: the property exists, it is available, it is writable, the value has the property's type, it is one of the choices of a fixed enum, it passes the validator. Then it runs the setter. `get` fails with `NotAvailable` for a property that the item does not offer.

Example for a rule expression such as `A.NetClass`:

```rust
use kelvin_engine::properties::{self, Cx, ItemRef};
let cx = Cx { nets: &board.net_names, has_board: true, ..Cx::default() };
let item = ItemRef::Track(&track);
let value = properties::get(&cx, &item, "NetClass")?;
```

`walk_board` and `walk_screen` in `properties::walk` visit every item of a board or a schematic screen with the right `Cx`. The units module (`properties::units`) ports `EDA_UNIT_UTILS` string formatting.

## Done

- Core types, `CLASS_DESC::rebuild`, `IsAvailableFor`, `IsWriteableFor`, the xtask scanner (`properties-check`, `properties-dump`).
- A table for every class that the scanner finds, with names, groups, kinds, display types, hidden flags, validators and availability and writability predicates.
- Accessors for the EDA item classes, board items, tracks, vias, footprints, pads, shapes, text, dimensions, zones, schematic symbols, fields, labels, lines.
- `properties-sweep`: reads every property of every item of a seeded sample of corpus files, writes each complete writable property back with the value read, and compares the saved bytes. The sweep catches panics of a getter or setter and reports them as errors.

## Remaining

- 20 predicates still call `pending()` in `tables/`: `lib_symbol` (2), `pcb_tuning_pattern` (4), `sch_field` (2), `sch_item` (2), `sch_label` (1), `sch_line` (2), `sch_pin` (1), `sch_shape` (4), `sch_symbol` (2). `incomplete()` lists the accessors that are not finished.
- Gate numbers below are not yet measured. The sweep run of 07:48 was cut off when the machine ran out of memory, and the next run failed with a corrupt build artifact (`memchr` rlib).

## Gate numbers

None yet. The gate is `cargo xtask properties-sweep` (exit 0, no error lines) plus `cargo xtask properties-check` (every KiCad registration found in the source has a table entry) plus `cargo test -p kelvin-engine properties`.
