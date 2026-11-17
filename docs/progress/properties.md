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
- A table for every registered class, with names, groups, kinds, display types, hidden flags, validators, availability and writability predicates. No predicate is a placeholder any more.
- Accessors for the EDA item classes, board items, tracks, vias, footprints, pads, shapes, text, dimensions, zones, schematic symbols, fields, labels, lines, sheets, pins, groups, library symbols.
- `Cx` carries what the schematic predicates ask: `in_symbol`, `has_lib_part`, `parent_multi_unit`, `parent_multi_body_style` (set by `walk_screen`).
- A name that occurs twice in a class (the dimension "Text" and the text "Text") resolves to the property that is available for the item; `find(kind, name)` still returns the first.
- `properties-sweep`: see Gate numbers.

## Remaining

- `properties::incomplete()` lists 216 getters or setters that are not finished (getter not ported, or a KiCad setter that needs code outside this stream, for example the move of every child item of a footprint or group). The sweep reports them as "not readable" (60,176 reads) and "partial setters skipped" (148,434). `get` returns `PropError::SetterIncomplete` for a missing getter.
- The schematic sweep covers only 4 files (11 items). `sch_subjects` walks the whole corpus and keeps a file only if `sch::load_schematic` loads it and `write_screen` of its first screen equals the source; only 4 files pass. The cause (load failures, or sheets whose first screen does not write back alone) is not investigated. Schematic properties are therefore little exercised by the sweep.
- `has_lib_part` and the multi-unit predicates need the cached library symbol; callers outside `walk_screen` must fill the four `Cx` fields themselves.
- Renamed public items: none.

## Gate numbers

Run on `t3/kicad-property-registry` after `git merge dev` (merge commit `9d1dc3f`), 2026-11-17:

- `cargo xtask properties-check`: exit 0. KiCad 375 registrations, Kelvin 375; missing 0, extra 0; Mask/Override/Replace/Inherits differences 0; unresolved names 0; incomplete getters or setters 216.
- `cargo xtask properties-sweep`: exit 0.
  - pcb: 26 files, 16,274 items, 341,796 properties read, 149,800 properties set; get or set errors 0, read-back differs 0, saved bytes differ 0.
  - pcb: 13 sets change bytes because KiCad's own accessors do not round-trip: `EDA_TEXT::GetTextThicknessProperty` returns the effective pen width of an automatic thickness (stored as 0) and `SetTextThickness` stores it. The sweep lists `EDA_TEXT.Thickness` as a known change.
  - sch: 4 files, 11 items, 121 read, 60 set; errors 0, differs 0, bytes differ 0.
  - The sweep compares each run with a reference written from the same parse, because KiCad sorts zones by pointer and the engine by a random uuid when a zone has none (`teardrop_spike.kicad_pcb`).
  - Set `KELVIN_SWEEP_ONLY=<substring of the path>` to run one file.
- `cargo test -p kelvin-engine -p xtask`: 591 + 12 + 6 + 3 + 2 tests pass, 0 fail (22 of them in `properties::tests`).

Fixes made on the way, outside `properties/`: `pcb/shape.rs` `set_arc_geometry` uses wrapping subtraction like C++ `int`; the arc-angle fix of `dev` replaced the same lines in the merge.
