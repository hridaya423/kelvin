# Progress: speed-sch-jobs (B5, the schematic jobs)

Branch `speed/sch-jobs` (from `dev` `8a6a14e5b`), worktree `C:/Users/mukes/.t3/worktrees/kicadrust/t3-56d1fe1d-6ef6e2bd88622046`, build directory `C:/kelvin-build/target-speed-sch`, scratch `C:/kelvin-build/tmp-speed-sch`.

## Proof set

- Baseline binary: `C:/kelvin-build/tmp-speed-sch/base/kelvin-base.exe` (copy of `target-bench/perf/kelvin.exe`, the `dev` build that made the scoreboard).
- Projects: `C:/kelvin-build/tmp-speed-sch/corpus` (the 6 bench projects and 22 corpus projects: 13 demos, 9 of `qa/data/eeschema`; `microwave` has no schematic and fails the same way on both sides).
- `sh runjobs.sh <kelvin.exe> <outdir>` runs svg, pdf, netlist in the 8 formats, bom, python-bom, erc json and erc text on each project. `python cmp.py out-base <outdir>` compares the files after it replaces dates (SVG title, netlist dates, PDF CreationDate, ERC date).
- Trap found on the way: `sch upgrade` on a corpus copy rewrites the file and changes later output. The timing script no longer runs it; the bench copies were restored from `C:/kelvin-build/bench/boards`.

## The split (before any change, `perf` build, machine loaded by other lanes, times about 2 times the scoreboard)

| Stage | jetson | vme-wren |
| --- | --- | --- |
| parse of the sheet files | 0.24 to 0.28 s | 0.49 to 0.75 s |
| load fix-ups (`loaded_from`) | 0.02 s | 0.03 s |
| load trees for the item order (`screen_load_trees`): a second parse of every file | 0.21 s | 0.47 to 1.0 s |
| load trees: plot session and R-trees | 0.17 s | 0.23 s |
| connection graph (`ConnectionGraph::recalculate`) | 0.78 s | 2.4 to 2.7 s |
| of it `update_item_connectivity` | 0.53 s | 1.5 s |
| netlist write (kicadsexpr) | 0.23 s, with a third parse in the ERC warnings | 1.07 s, the same |
| BOM build | 0.17 s | 0.9 to 1.0 s |
| PDF plot of all sheets | 1.43 s | 3.7 s |
| SVG plot of all sheets | 7.75 s (15 sheets, 45 MB) | 6.6 s (73 sheets) |

Causes:
- Each job parsed every sheet file 2 or 3 times: `Netlist::new` and `plot_connectivity` re-read the files for the load order of the items (`screen_load_trees`), and the ERC warnings of the netlist export did it again.
- `update_item_connectivity` asked "which bus or wire goes through this point" by a walk over every item of every screen (`screen_item_ids`), once per connection point, label and junction: quadratic in the design size.
- SVG is slower than PDF because the SVG plotter formats each path point into 3 temporary strings and the sheets ran one after the other; PDF compresses but writes the same primitives.
- Netlist and BOM: the connection graph, the parses, and then `make_symbols` (field texts) and the BOM data model.

## Changes

1. Parse once: `load_schematic` keeps the symbols as parsed (before the load fix-ups) in `LoadedSchematic::parsed_symbols`; `screen_load_trees` uses them and parses only when a caller built the schematic in memory. `Netlist` keeps its load trees for the ERC calls.
2. The connection graph keeps the wire, bus and note line ids of each screen (`screen_lines`) and searches only those, in the same id order.
3. SVG, PS and DXF: the sheets are plotted on all cores in chunks, the files are written in the fixed order; SVG path points are written into the output buffer without temporary strings (shared file `crates/engine/src/plot/svg.rs`, three lines).
4. The sheet files: for each parent sheet, the new child files are read and parsed on all cores first; the sequential load then takes each result from a map, so the screen order, duplicate files, ancestor checks and error order stay the same (`sch/hierarchy.rs`; legacy `.sch` files keep the sequential path).
5. The load trees of the screens (`screen_load_trees`) and the plot trees of the PDF pages (`ScreenTree::at_plot` and `plot_order`, computed before the sequential PDF page loop) run on all cores.
6. The XML netlist exporter (kicadsexpr, kicadxml, python-bom) indexes the symbols by reference (ASCII lower case, as `eq_ignore_ascii_case` compares) in hierarchy order; the multi-unit loops of `add_symbol_fields` and `component_class_names` walk only the matching symbols, in the same order.
7. The warning "duplicate sheet names" of the netlist and BOM jobs checks the sheet names directly instead of building an ERC tester (dangling state, multi-unit map, a copy of the trees). The result is a yes or no and does not depend on order; checked on a copy of `complex_hierarchy` with two names that differ in case: same warnings as before.

Shared code touched (for `speed/board-jobs`): `crates/engine/src/plot/svg.rs` (`pen_to` and `plot_poly` write numbers straight into the buffer with the same format), `crates/engine/src/geom/rtree.rs` (`#[derive(Clone)]` on `RTree`), `crates/engine/Cargo.toml` (`rayon = "1"`, the same line as `speed/zone-fill`).

## Output proof

Commit `caa72b692`: 538 of 538 files identical to the baseline (27 projects, 14 jobs each), with all threads and with `RAYON_NUM_THREADS=1`; exit codes and stderr identical; stdout of netlist, BOM and python-bom identical on 18 roots.

## Before and after against KiCad 10.0.8

Before: `docs/speed/scoreboard.md` (run of 2026-11-29, `dev`). After: `cargo xtask bench --job sch --runs 3` on `caa72b692` (2026-11-29 21:40, median of 3, 3 `rustc` running at the start; scoreboard of the run at `C:/kelvin-build/tmp-speed-sch/bench/scoreboard.md`). The machine was busier during the after run: KiCad's own times are 1.2 to 2 times those of the scoreboard. The last column divides Kelvin's new time by KiCad's old (quieter) time: the ratio under the least favourable reading.

| Job | Board | KiCad before | Kelvin before | Ratio before | KiCad after | Kelvin after | Ratio after | Kelvin after / KiCad before |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| sch export svg | jetson-agx-thor-baseboard | 2.77 s | 3.82 s | 1.38 | 5.39 s | 0.90 s | 0.17 | 0.32 |
| sch export svg | vme-wren | 4.68 s | 5.16 s | 1.10 | 5.90 s | 0.95 s | 0.16 | 0.20 |
| sch export svg | video | 0.67 s | 0.50 s | 0.74 | 0.87 s | 0.26 s | 0.30 | 0.39 |
| sch export svg | kit-dev-coldfire-xilinx_5213 | 0.40 s | 0.23 s | 0.58 | 0.50 s | 0.17 s | 0.34 | 0.43 |
| sch export svg | pic_programmer | 0.30 s | 0.15 s | 0.50 | 0.36 s | 0.14 s | 0.39 | 0.47 |
| sch export svg | complex_hierarchy | 0.27 s | 0.14 s | 0.50 | 0.33 s | 0.10 s | 0.31 | 0.37 |
| sch export netlist | vme-wren | 2.97 s | 3.30 s | 1.11 | 3.40 s | 0.92 s | 0.27 | 0.31 |
| sch export netlist | jetson-agx-thor-baseboard | 1.44 s | 1.33 s | 0.93 | 1.89 s | 0.50 s | 0.26 | 0.35 |
| sch export netlist | video | 0.49 s | 0.22 s | 0.45 | 0.57 s | 0.16 s | 0.27 | 0.33 |
| sch export netlist | kit-dev-coldfire-xilinx_5213 | 0.33 s | 0.12 s | 0.36 | 0.37 s | 0.10 s | 0.27 | 0.30 |
| sch export netlist | pic_programmer | 0.25 s | 0.07 s | 0.29 | 0.32 s | 0.09 s | 0.27 | 0.36 |
| sch export netlist | complex_hierarchy | 0.24 s | 0.06 s | 0.27 | 0.34 s | 0.08 s | 0.23 | 0.33 |
| sch export bom | vme-wren | 3.58 s | 2.70 s | 0.76 | 5.70 s | 1.65 s | 0.29 | 0.46 |
| sch export bom | jetson-agx-thor-baseboard | 1.49 s | 1.04 s | 0.70 | 1.78 s | 0.41 s | 0.23 | 0.28 |
| sch export bom | video | 0.51 s | 0.19 s | 0.38 | 0.86 s | 0.20 s | 0.24 | 0.39 |
| sch export bom | kit-dev-coldfire-xilinx_5213 | 0.35 s | 0.11 s | 0.31 | 0.47 s | 0.13 s | 0.27 | 0.37 |
| sch export bom | pic_programmer | 0.29 s | 0.09 s | 0.30 | 0.35 s | 0.10 s | 0.28 | 0.34 |
| sch export bom | complex_hierarchy | 0.26 s | 0.06 s | 0.24 | 0.34 s | 0.08 s | 0.22 | 0.31 |
| sch export pdf | vme-wren | 5.30 s | 3.62 s | 0.68 | 7.69 s | 2.26 s | 0.29 | 0.43 |
| sch export pdf | jetson-agx-thor-baseboard | 2.65 s | 1.61 s | 0.61 | 3.55 s | 1.18 s | 0.33 | 0.45 |
| sch export pdf | video | 0.80 s | 0.32 s | 0.40 | 1.61 s | 0.47 s | 0.29 | 0.59 |
| sch export pdf | kit-dev-coldfire-xilinx_5213 | 0.55 s | 0.16 s | 0.29 | 1.04 s | 0.29 s | 0.28 | 0.53 |
| sch export pdf | pic_programmer | 0.50 s | 0.10 s | 0.19 | 0.86 s | 0.16 s | 0.18 | 0.32 |
| sch export pdf | complex_hierarchy | 0.43 s | 0.08 s | 0.18 | 0.75 s | 0.16 s | 0.21 | 0.37 |
| sch erc | vme-wren | 9.32 s | 3.45 s | 0.37 | 16.09 s | 1.90 s | 0.12 | 0.20 |
| sch erc | jetson-agx-thor-baseboard | 3.83 s | 1.37 s | 0.36 | 6.32 s | 0.97 s | 0.15 | 0.25 |

The PDF rows of video and kit-dev in the last column (0.59, 0.53) mix two machine states; their ratio within one run is 0.29 and 0.28. Back to back on the busy machine (mean of 5, two alternations), `sch export pdf` takes the new binary 0.36 and 0.30 s on video against 0.54 and 0.39 s for the `dev` binary, and 0.19 and 0.18 s on kit-dev against 0.22 and 0.20 s: faster, not slower.

`phase sch-load` (Kelvin: `xtask bench-phases sch`, load and connection graph in the process, median of 3, back to back with the `dev` gate program; KiCad: `sch upgrade` without `--force` of the after run minus `version` 0.14 s): vme-wren 3.22 s before, 0.76 s after, KiCad 5.30 s, ratio 0.14 (before 0.64 in the scoreboard); jetson 1.25 s, 0.35 s, KiCad 3.11 s, 0.11; video 0.21 s, 0.14 s, KiCad 0.60 s, 0.23; kit-dev 0.10 s, 0.09 s, KiCad 0.30 s, 0.30; pic_programmer 0.08 s, 0.07 s, KiCad 0.21 s, 0.35; complex_hierarchy 0.07 s, 0.06 s, KiCad 0.16 s, 0.39. The `--job "phase sch-load"` cut of the bench runs every board phase too (zone fill, DRC) and passed 580 s; it was stopped by its time limit.

No schematic row is over 0.5 in the after run.

## Gates (whole corpus, once, `perf` gate program of `caa72b692`, 2026-11-29 21:07 to 21:25)

| Gate | Result | Recorded on `dev` (`finish-gates-sch.md`) | Time |
| --- | --- | --- | --- |
| `plot-compare svg default` | 433 equal, 2 KiCad failed, 0 Kelvin failed (192 roots) | 433, 2 KiCad failed | 114 s |
| `plot-compare pdf default` | 147 equal | 147 | 50 s |
| `plot-compare ps default` | 380 equal | 380 | 83 s |
| `plot-compare dxf default` | 380 equal | 380 | 98 s |
| `netlist-compare` (9 formats) | kicadsexpr, kicadxml, orcadpcb2, cadstar, pads, allegro, pythonbom: 240 equal, 0 different, 2 KiCad failed; spice, spicemodel: 236 equal, 0 different, 6 KiCad failed | the same | 124 s |
| `erc-compare` | 361 equal, 61 equal apart from pointer order, 0 different, 1 known different, 2 refused by KiCad | the same | 132 s |
| `cli-jobs-compare "sch export"` | 351 of 351 equal | 351 of 351 | 407 s |
| `cli-jobs-compare "sch erc"` | 78 cases: 76 equal, 2 equal apart from the violation order, 0 different | the same | 78 s |

Tests: `cargo test --profile perf -p kelvin-engine --lib -- sch:: plot:: geom::rtree jobs::` 235 passed, 0 failed. `cargo check --workspace --all-targets` passes. `cargo xtask comments`: 0 forbidden.

## What was not changed, and why

- PDF: the page streams are plotted one after the other into one `PdfPlotter`, which numbers objects, collects font subsets and compresses each page (level 9) in page order. Pages on all cores would mean a rewrite of the shared PDF plotter (also used by the board plots of `speed/board-jobs`). Only the plot trees run in parallel.
- `finish_connection_graph` (0.09 s jetson, 0.28 s vme-wren under load) and the BOM data model (0.27 s columns, 0.2 s references, 0.27 s preset on vme-wren under load): not needed for the bar; left for a later item.
