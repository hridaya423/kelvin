# Stream zones

Branch: `t3/implement-zone-fill`. Build dir: `CARGO_TARGET_DIR=D:/kelvin/target-connectivity` (the orchestrator's block replaces the brief's directory). Add `-j 4` and `TMP=D:/kelvin/tmp TEMP=D:/kelvin/tmp` to every cargo command. Build `-p kelvin-engine -p xtask` (xtask pulls in `kelvin-cli`).

Brief: `docs/briefs/zones.md`.

## Oracle

`cargo xtask zones-oracle [filter]` (`xtask/src/zones.rs`) runs `kicad-cli pcb drc --refill-zones --save-board --format json --severity-all` on a private copy of each corpus board that holds a `(zone`, smallest first (159 boards, 273 MB). Under `D:/kelvin/oracle/zones/<path>`: the saved copy is the oracle board, `<board>.json` the DRC report, `<board>.time` the wall time; `<board>.fail` records a failure. A board with a `.time` or `.fail` file is skipped on the next run.

## State

- Started 2026-11-17. Reading done: `zone_filler.cpp` (all), `zone.cpp` (BuildSmoothedPoly, TransformSmoothedOutlineToPolygon, TransformShapeToPolygon, HigherPriority, hashes), `zone_filler_tool.cpp::FillAllZones`, `pcbnew_jobs_handler.cpp::JobExportDrc`.

## Remaining

Everything in the brief; see the plan below.

## Plan

1. Slice 1: `pcb/zone_fill/` with `Fill`, `fillCopperZone` (solid), `fillNonCopperZone`, knockouts, the via and pad flashing passes, island removal; `fill_all_zones`; the `zone.fill` command; `zones-compare`.
2. Thermal spokes, hatch fills, the iterative refill, the DRC job options.
3. Teardrops.
4. Byte comparison of the saved boards, the connectivity check, KiCad's tests, timing.
