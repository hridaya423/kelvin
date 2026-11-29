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

## Results (2026-11-29, `docs/speed/scoreboard.md` and `.json`)

How the scoreboard was made: run 1 (all jobs, 3 runs, started 15:48, 2 h 3 min) measured every `process` row. At 17:50 the background limit of the agent's shell (2 h) stopped the shell wrapper; the bench process lived on, but every process that it started after that ended at once with 0xC0000142 (DLL initialisation failed, no console). So the phase rows of run 1 from vme-wren run 3 onwards are void. Run 2 (`--reuse C:/kelvin-build/bench/full-run-1.json`, 21.8 min) took the `process` rows of run 1 and measured all phase rows again on all boards. Run 1 is kept at `C:/kelvin-build/bench/full-run-1.{md,json}`, its log at `full-run.log`. Lesson: start a whole run with a background limit over its length (`sh xtask/fixtures/bench/run-bench.sh`, limit 7,200,000 ms, or split with `--reuse`).

Machine load: the machine was not quiet. Two `bench-app` processes of other lanes (`target-bench-app`, `target-speed-gpu`) ran from 17:33 and 17:47; 3 `rustc` processes ran at the start of run 2; the user's qemu VM, WSL and Defender ran throughout. The spread between runs is large on the slow rows (vme-wren `pcb drc --refill-zones`: KiCad 225, 408, 426 s; Kelvin 263, 592, 395 s). Treat a ratio within 20 % of 1.0 on those rows as noise.

Five worst ratios: phase connectivity vme-wren 7.13 (KiCad 0.63 s, Kelvin 4.50 s); phase connectivity pic_programmer 5.58 (0.01 / 0.04 s); phase connectivity video 3.66 (0.11 / 0.39 s); phase zone-fill video 3.63 (1.77 / 6.42 s); phase zone-fill jetson 3.11 (16.22 / 50.41 s). Then zone-fill kit-dev 2.95, pcb render kit-dev 3.02 (process), render jetson 2.32 and video 2.27.

Five largest Kelvin times: pcb drc --refill-zones vme-wren 394.5 s (KiCad 408.4 s); phase zone-fill vme-wren 127.7 s (89.8 s); pcb drc --refill-zones jetson 76.2 s (68.6 s); pcb drc vme-wren 72.6 s (70.5 s); phase drc vme-wren 65.9 s (54.3 s derived).

Work checks: equal on both sides for every row that has counts: zones, filled zones and fill outlines after the fill (jetson 125/97/120, vme-wren 128/122/142), DRC violations and unconnected items of every `pcb drc` row, ERC violations of every `sch erc` row.

Peak memory: Kelvin's `pcb render` peaks at 14.5 GB on jetson and 8.1 GB on vme-wren (KiCad's render takes 11 s and 27 s there).

Failures and timeouts:
- `pcb export ipc2581` on jetson: KiCad did not end in 600 s (in the gauge run and in run 1); Kelvin 7.3 to 9 s. No ratio.
- `pcb export step` on video: KiCad writes the STEP file but exits 2 ("Could not add 3D model for Q3. File not found: SMD_Packages.3dshapes/ST23AK#1.wrl": the KiCad install lacks 3D models after `Transformer_THT`); Kelvin exits 0 on the same input. The exit codes differ: a parity question for the STEP export (Kelvin may not report the missing model as KiCad does), not a timing one. No ratio for that row.

## For the orchestrator

- `cargo xtask kicad-cli-check` fails on `dev` already: `xtask/fixtures/savecopy/savecopy-oracle.cmd:31` sets `KICAD_CLI=D:/KiCad/bin/kicad-cli.exe`. Not this lane's file; left as it is.
- The perf binaries are stale for the next run after this branch's last commit (it touches `xtask/src`): rebuild with the command above first.

- `sh C:/kelvin-build/user-files-check` reports the write time 2026-11-24 22:24:35 of the user's `kicad_common.json`: known before this lane, not repaired. Direct KiCad calls of this lane went through `C:/kelvin-build/kpy` and `crate::kicad_cli`.
