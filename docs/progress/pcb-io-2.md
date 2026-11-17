# Stream pcb-io-2

Branch: `t3/pcb-io-2-implementation`. Build dir: `CARGO_TARGET_DIR=D:/kelvin/target-pcb-io-2`. Oracle dir: `KELVIN_ORACLE=D:/kelvin/oracle/pcb-io-2`. Gate output goes to `D:/kelvin/pcb-io-2/`.

Gate command: `cargo run -q -j 4 -p xtask -- pcb-roundtrip [path-filter]` (the `cargo xtask` alias does not take `-j` after the subcommand).

## Done

- Item 1, KiCad 5 dimension format (`dimension.rs`): `width`, `feature1`, `feature2`, `crossbar` (with `update_height`), `arrow1a` to `arrow2b`, and the units from the text (`fetch_units_from_string`). Committed; gate not yet run on `ZoneFill-4.0.7`.
- `dev` merged (engine-core, connectivity, sch-connectivity, router placers).

## Remaining

- Item 1 gate run, items 2 to 9.

## Gate numbers

None yet.
