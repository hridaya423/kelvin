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

## Output proof

After changes 1 to 3: 538 of 538 files identical to the baseline (27 projects).
