# Progress: speed-bench (the batch scoreboard)

Branch `speed/bench` (from `dev` `3f45a8321`), worktree `C:/Users/mukes/.t3/worktrees/kicadrust/dev-next`, build directory `C:/kelvin-build/target-bench`, scratch `C:/kelvin-build/tmp-bench`.

## The command

`TMP=C:/kelvin-build/tmp-bench TEMP=C:/kelvin-build/tmp-bench CARGO_TARGET_DIR=C:/kelvin-build/target-bench sh -c 'cargo build --profile perf -p kelvin-cli -p xtask && cargo xtask bench'`

A whole run takes longer than the 600 s limit of a foreground cargo command; `sh xtask/fixtures/bench/run-bench.sh` runs the debug `xtask.exe` directly with the environment of `.cargo/config.toml`. Details: `docs/speed/README.md`.

## Done

- `xtask/src/bench.rs`: `cargo xtask bench` (options `--job`, `--board`, `--runs`, `--timeout`) and the hidden `bench-phases` subcommand that the `perf` build of xtask runs for Kelvin's in-process phase timers.
- Boards copied once to `C:/kelvin-build/bench/boards/`: jetson-agx-thor-baseboard, vme-wren, video, kit-dev-coldfire-xilinx_5213, pic_programmer (board and schematic jobs), complex_hierarchy (schematic jobs). Every board loads on both sides; the set is unchanged.
- Whole-process jobs, same arguments on both sides: `version` (start), pcb export gerbers, drill, svg, pdf, pos, dxf, step, ipc2581, odb; pcb drc; pcb drc --refill-zones; pcb render (1600 x 900); pcb upgrade --force; sch export pdf, svg, netlist, bom; sch erc; sch upgrade (load only); sch upgrade --force. Output goes to the scratch folder and is deleted after each run; upgrade jobs run on a fresh copy of the project.
- Phases: KiCad's Python (`xtask/fixtures/bench/pcbnew_phases.py`) times `LoadBoard`, `BuildConnectivity` and `ZONE_FILLER.Fill` of all zones; Kelvin's `perf` xtask times `DrcBoard::load`, `build_connectivity`, the DRC (connectivity rebuild, tests, text report) and `fill_board_zones`, plus the schematic load with the connection graph and the ERC tests.
- Peak memory: peak working set of the child process (`K32GetProcessMemoryInfo`, no new dependency). Timeout per process: `WaitForSingleObject`.
- Work checks: output file counts, DRC and ERC report item counts, footprint, track, zone, filled-zone and fill-outline counts of both sides, compared in the scoreboard.

## Not measured, and why

- KiCad's DRC phase is `derived` (`pcb drc` minus `version` minus the Python load time): `pcbnew.WriteDRCReport` fails the assert `"process" failed in Pgm()` outside the GUI and then waits on a dialog (seen on 2026-11-29; the process was stopped by its id).
- KiCad's schematic load and ERC are `derived`: eeschema has no Python API. Schematic load = `sch upgrade` without `--force` (KiCad's `LoadSchematic` builds the connection graph; it saves nothing for a current file) minus `version`; ERC = `sch erc` minus that.
- App start, scene build and frame times: not part of this batch scoreboard (`cargo xtask frame-times` covers the canvas; the brief's app rows need the desktop session).

## Results

See `docs/speed/scoreboard.md`.

## For the orchestrator

- `sh C:/kelvin-build/user-files-check` reports the write time 2026-11-24 22:24:35 of the user's `kicad_common.json`: known before this lane, not repaired. Direct KiCad calls of this lane went through `C:/kelvin-build/kpy` and `crate::kicad_cli`.
