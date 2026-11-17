# import-cadstar-pads

Paused 2026-11-17 20:52 by the orchestrator: memory commit limit.

- Last done: CADSTAR PCB archive parser and the full board loader port (`crates/engine/src/import/cadstar/pcb_loader*.rs`, `pcb_io.rs`). `cargo check -p kelvin-engine` is clean, with one warning: `get_route_code` is unused. That function feeds KiCad's net classes, which are project data and are not ported. No gate has run yet.
- Next: write the gate `xtask/src/import_cadstar_pads.rs`. It runs `kicad-cli pcb import` on private copies under `D:/kelvin/oracle/import-cadstar-pads/`, masks uuids and timestamps, and compares as multisets, with a tolerance on render caches. Then port `test_cadstar_footprints.cpp` and write this file in full. Then do slice 2 (CADSTAR schematic and parts library) and slice 3 (PADS).
- First command: `TMP=D:/kelvin/tmp TEMP=D:/kelvin/tmp CARGO_TARGET_DIR=C:/kelvin-build/target-import-cadstar-pads KICAD_CLI=D:/KiCad/bin/kicad-cli.exe cargo check -j 4 -p kelvin-engine -p xtask`
