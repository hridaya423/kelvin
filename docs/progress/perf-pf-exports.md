# Performance lane pf-exports

Branch `t3/pf-exports-perf`, worktree link `~/Honey/kelvin-wt/pf-exports`, PC build directory `D:/kelvin/build/target-v02-pf-exports`, profile `perf`. Scratch on the PC: `C:/kelvin-build/tmp-perf-pf-exports` (`measure.py`, `run_jobs.py`, `cmp_dirs.py`, `gates.sh`, `stages.sh`; copies of the same files are in `~/kelvin-build/tmp-pf-exports/`).

Scope: `plot/`, `fab/`, `pcb/export/`, `pcb/plot/`, `sch/` (graph, ERC, netlist, `sch/plot/`), `crates/render/src/sch/`, `crates/app/src/shell/sheets.rs`.

## Method

- The "before" binary is `C:/kelvin-build/perf-bin/kelvin.exe` (v02 `5f4439333`), copied to `base-kelvin.exe`; its outputs of the five boards (jetson, vme-wren, video, pic_programmer, kit-dev-coldfire) are in `base/` on the PC. `cmp_dirs.py A B` compares two output trees (zip and tgz members by content, dates masked).
- `KELVIN_STAGES=1` prints the time of each stage (module `crates/engine/src/stage_trace.rs`; temporary, removed in the last commit of the lane).
- The PC is loaded by 10 to 15 other lanes (rustc count 15 to 49): wall times are indicative; the stage times below were taken in one quiet minute. Peak memory is the peak working set of the process (`measure.py`).

## Baseline (before the first edit, loaded PC, best of 3, wall seconds / peak MB)

| board | gerbers | ipc2581 | odb zip | render | sch pdf | sch erc | step |
| --- | --- | --- | --- | --- | --- | --- | --- |
| jetson | 2.20 / 301 | 10.06 / 533 | 11.59 / 857 | 5.81 / 893 | 2.06 / 97 | 1.11 / 92 | 1.78 / 281 |
| vme-wren | 5.55 / 408 | 4.28 / 424 | 4.14 / 433 | 5.41 / 1305 | 2.51 / 195 | 2.21 / 198 | 4.04 / 488 |
| video | 0.41 / 85 | 0.54 / 89 | 0.62 / 103 | 1.61 / 323 | 0.42 / 43 | 0.30 / 45 | 2.61 / 264 |

Scoreboard (quiet machine, 2026-11-30): odb jetson 5.86 s / 874 MB, gerbers vme-wren 3.43 s, render vme-wren 3.10 s.

## Profile (stage times, ms, jetson / vme-wren, build with the first changes)

- `pcb export odb`: get_board 326 / 137, connectivity 184 / 287 (not mine: pf-open, pf-drc), make_layer_entity 46 / 15, init_eda_data 489 / 154, layer features 137 / 22, text 12 / 17, archive 1213 / 614.
- `pcb export ipc2581`: get_board 117 / 145, connectivity 172 / 287, components 450 / 98, layer_features 1281 / 587, bom 151 / 51, xml text 277 / 167.
- `pcb export gerbers`: get_board 263 / 560 (not mine), plot of all layers 307 / 63. The layers already plot on all cores; nothing in the plot is left to gain beyond the load.
- `sch export pdf` vme-wren: load 130, plot_connectivity recalculate 222, items 29, pdf pages 471, end_plot 208.
- `sch erc` vme-wren: load 115, recalculate 198, Erc::new 236, checks about 210 in total.

## Findings (lead, verdict, gain, commit)

Numbers: loaded PC, best of 3 wall seconds / peak MB, before = v02 binary (`base`), after = the lane's binary of the commit. Outputs of all jobs below are equal to `base/` (`cmp_dirs.py`: 587 files for the PCB jobs, 141 for the schematic and IPC/ODB jobs of build 5, dates masked, zip and tgz members by content).

| lead | verdict | before | after | commit |
| --- | --- | --- | --- | --- |
| ODB: a heap string per coordinate; layers on one thread; package clones; package per pad | confirmed | jetson 11.59 s / 857 MB, vme-wren 4.14 s / 433 MB | 1.18 s / 367 MB, 0.92 s / 436 MB | 376866402 |
| ZIP: entries and big entries deflate one after another | confirmed | (in the ODB figure) | odb tgz jetson 2.72 s, vme-wren 1.55 s | 07b4dce81 |
| IPC-2581: per-coordinate strings, package keys, BOM clones | confirmed | jetson 10.06 s / 533 MB, vme-wren 4.28 s / 424 MB | 6.81 s / 693 MB (memory worse: the 226 MB output string) | c5eb094a5 |
| IPC-2581: the whole XML is built as one string | confirmed | 693 MB | jetson 2.67 s / 446 MB, ipc2581z 3.98 s / 437 MB (deflate bound: 8.9 s of CPU), vme-wren 1.33 s / 443 MB | 69385eada |
| PDF: level 9 deflate inline in the page loop | confirmed | sch pdf jetson 2.06 s, vme-wren 2.51 s | 1.40 s, 1.11 s | cff1c1210 |
| schematic plot connectivity: all items scanned for each sheet | confirmed | recalculate 222 ms (vme-wren) | grouped by screen | 376866402 |
| gerbers | too small: the plot is 63 to 307 ms on all cores; the rest is board load | | | |

## Gates

Before the first edit (perf-bin, v02): see `docs/progress/perf-pf-exports.md` section "Gate numbers" once the run ends (the run was started at 10:58 and takes more than an hour on the loaded PC).

## Remaining

The graph (`recalculate`), ERC (`Erc::new`, the pin pairs), PDF pages and `end_plot`, `pcb render`, `pcb export step`, the sheet scene cache of the app.
