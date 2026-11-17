# Brief: properties-2

Stream name: `properties-2`. Build directory: `D:/kelvin/target-properties-2`. Needs `properties` on `dev` (merged 2026-11-17).

## Goal

Every property that KiCad registers for an item can be read and written through `engine::properties`, with KiCad's value, unit, availability, and side effects. The inspector of the app, the rule expressions of DRC, and the agent's `item.set` command read and write items only through this table, so a property that is "not ported" is a hole in all three.

## What exists on your branch

- `crates/engine/src/properties/` and `docs/progress/properties.md`: the registry (375 registrations, equal to KiCad's), the public API, the predicates, the two gates. Read its sections "Public API" and "Remaining".
- `properties::incomplete()` lists 216 getters or setters that are not finished. `cargo xtask properties-sweep` reports 60,176 reads as "getter not ported" and skips 148,434 sets for that reason.
- `crates/engine/src/core/` (`docs/progress/engine-core.md`): `Commit`, the command registry. `crates/engine/src/pcb/connectivity/` (item geometry, `move_by`), `crates/engine/src/pcb/footprint_flip.rs` (from fab-export): code that a setter with side effects can call.

(The orchestrator adds here what changed since this brief was written.)

## Owned paths

- `crates/engine/src/properties/`
- `xtask/src/properties.rs` (or the file that holds the two gates)
- methods on item types in `crates/engine/src/pcb/` and `crates/engine/src/sch/` that a getter or setter needs (the port of the KiCad member function that the registration names). The streams pcb-edit and sch-edit work in those directories now and port `Move`, `Rotate`, `Flip` of every item: before you port such a function, look at their branches (`git log --oneline dev..t3/pcb-edit-commands -- crates/engine/src/pcb`, the same for `t3/schematic-edit-commands`) and at `dev`; if it exists, wait for it on `dev` and list the property as blocked by that stream, do not write a second copy.
- `docs/progress/properties-2.md`

## Work

1. The 216 incomplete getters and setters: port each from the KiCad member function that its `PROPERTY` registration names. Sort the list by how many reads the sweep reports for each, and do the most-read first. A setter with a side effect (a footprint's position moves its children; a layer change flips; a net change touches connectivity) keeps KiCad's side effect.
2. The schematic sweep covers 4 files and 11 items. `sch_subjects` keeps a file only if the first screen writes back equal to the source; `cargo xtask sch-roundtrip` proves 689 files identical, so the filter is wrong. Make the sweep cover every schematic and symbol library of the corpus that the roundtrip gate passes, every item of every screen.
3. The 13 known non-identity sets (`EDA_TEXT.Thickness`): keep KiCad's behaviour, and check that no other property hides in that list.
4. One command and one query on the property table, in `crates/engine/src/core/`, with rows in `COMMANDS` and `QUERIES` (read `docs/progress/engine-core.md`, "How to add a command"): `item.set { id, property, value }` through a `Commit` (typed errors for an unknown name, a read-only property, a value out of range, a property that is not available for this item), and `item.properties { id }` that returns every available property with its group, type, unit, choices, value, and whether it is writable. If pcb-edit or sch-edit already added the same command on `dev` when you reach this item, use theirs and add what is missing.

## Gate

- `cargo xtask properties-check`: 375 registrations on both sides, 0 missing, 0 extra, and 0 incomplete (or each remaining one listed with the stream that blocks it).
- `cargo xtask properties-sweep`: every board and every schematic of the corpus; 0 errors, 0 read-back differences, 0 byte differences after the write-back of the unchanged value; 0 reads "not ported". Report files, items, reads, and sets for pcb and for sch.
- `cargo xtask core-fuzz` with `item.set` in its random set, on a filter of 20 files: undo and redo give exact bytes; 0 failures.
- `cargo test -p kelvin-engine -p kelvin-cli -p xtask -j 4` passes; `cargo xtask pcb-roundtrip` and `sch-roundtrip` keep their numbers.
