# Stream sim: simulator (ngspice runs, workbook, kibis)

Branch `t3/sim-models-port`. Build directory `C:/kelvin-build/target-sim`. Every command sets `TMP=D:/kelvin/tmp TEMP=D:/kelvin/tmp KICAD_CLI=D:/KiCad/bin/kicad-cli.exe`; cargo uses `-j 4`.

## Paused 2026-11-17 20:52 (orchestrator: memory limit)

- Last: the gate `cargo xtask sim-compare` (pre-WIP build) gave KiCad QA 18 passed (94 values), 1 failed (issue16223, IBIS, slice 3); disabled in KiCad 4 pass, 3 fail; export checks 5/5. I stopped it in the corpus part: legacy_laser_driver and legacy_sallen_key differed only by rounding (1e-17 A, 5e-9 V). Then I added a tier at ngspice's `reltol`/`abstol` to the corpus comparison. The WIP commit holds uncompiled code: `sim/simulator/queries.rs` (sim.run, sim.signals, sim.trace), `plot_tab.rs`, `crates/cli/src/cli/sim.rs` (`kelvin sch sim`), and the `load_schematic_with` and `with_loaded_netlist` refactors.
- Next: compile and fix the WIP code, try `kelvin sch sim` on a demo, run the full gate, `git merge dev-next` (178 commits behind), tests, write slice 1 numbers here and report; then slice 2 (workbook, measurements, cursors, tuners) and slice 3 (kibis).
- First command: `CARGO_TARGET_DIR=C:/kelvin-build/target-sim TMP=D:/kelvin/tmp TEMP=D:/kelvin/tmp KICAD_CLI=D:/KiCad/bin/kicad-cli.exe cargo build -j 4 -p kelvin-engine -p kelvin-cli -p xtask`
