# Speed: board jobs (B7)

Branch `speed/board-jobs`, worktree `t3-0f5b2767-c6d66bf914885b16`, build directory `C:/kelvin-build/target-speed-board`, profile `perf`, scratch `C:/kelvin-build/tmp-speed-board`.

Item B7 of `docs/speed/ranked.md`: board load, `pcb export pdf`, `svg`, `dxf`, `gerbers`, `pcb upgrade --force`, `pcb export step` on the small and middle bench boards (pic_programmer, kit-dev-coldfire-xilinx_5213, video).

## The split before any change (2026-11-29, `dev` b85177d42)

Temporary stage timers (`KELVIN_STAGES=1`), `perf` build, 32 logical processors, 7 to 9 other agents compiled at the same time. Three runs each; the table gives a typical run in ms.

`pcb export pdf -l F.Cu,Edge.Cuts`:

| stage | video | kit-dev-coldfire | pic_programmer |
| --- | --- | --- | --- |
| process start to `main`, arguments, project files | about 1 | about 1 | about 1.5 |
| file read | 2.5 | 1.5 | 0.5 |
| parse to model | 42 to 52 | 19 to 31 | 8 to 10 |
| text variables, properties, project file | 3 | 2 | 2 |
| connectivity: zone layers (fill triangulation, island R-trees) | 426 to 450 | 85 to 107 | 57 to 78 |
| connectivity: items | 11 to 15 | 4 to 5 | 1 |
| connectivity: ratsnest and net propagation | 36 to 45 | 17 to 22 | 2 to 4 |
| drawing sheet, local settings | 0.4 | 0.3 | 0.3 |
| plot parameters and plotter start | 32 to 47 | 32 to 36 | 36 to 52 |
| plot of the layers | 65 to 93 | 24 to 33 | 8 to 9 |
| PDF end (zlib level 9 of the page stream) | 76 to 102 | 29 to 31 | 6 |
| file write | 0.5 | 0.5 | 0.5 |

Whole processes before the change, same load (median of 7, s): see "Numbers".

Findings:
- The connectivity build of the load is the largest cost on every board, and on `video` it is 0.43 s of the 0.6 to 1.1 s job. `video` has two zones, each on one inner layer (In1.Cu, In2.Cu), with 8 fill outlines and about 29,000 points: two triangulation jobs, so the old pool of 8 threads runs 2 of them.
- `pcb export drill` and `pos` do not build connectivity: 0.03 to 0.10 s whole process.
- The plotter start costs 32 to 52 ms on every board: a fixed cost.
- KiCad's `LoadBoard` (the KiCad side of the board-load row) also builds connectivity, and it triangulates the fills at load.
