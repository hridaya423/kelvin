# Brief: plot-2

Stream name: `plot-2`. Build directory: `D:/kelvin/target-plot-2`. Needs `plot` on `dev` (merged 2026-11-17 as an interim state).

## Goal

The schematic plots of `kelvin sch export svg|pdf|ps|dxf` equal the `kicad-cli` files. The first stream (`docs/progress/plot.md`) brought every format to equal content, but 103 of 152 demo pages plot their items in another order than KiCad, and it did not find the cause. This stream finds the cause, fixes it at its root, and then closes the rest of the plot list.

The order is not cosmetic. KiCad iterates one R-tree per screen (`EE_RTREE`), and the same iteration order decides the netlist's unit order, the DXF layer of an entity, and the PDF object order. The netlist gate still shows 12 different files, 3 of them for this reason.

## What exists on your branch

- `docs/progress/plot.md`: the state, the gate tables, and under "Remaining" the evidence on the plot order: each KiCad load and plot step that the first stream compared and found equal, the smallest failing page (`vme-wren`, sheet `slow_gpio`: 27 symbols, 38 hierarchical labels, 11 labels, 5 junctions, 80 wires, a text box, a no-connect), and the one netlist line that differs in `vme-wren`. Read it first, and treat its "checked and matching" list as claims to test, not as facts.
- `crates/engine/src/sch/tree.rs`, `sch/bbox.rs`, `crates/engine/src/geom/rtree.rs`: the replay of KiCad's tree. `crates/engine/src/plot/`, `crates/engine/src/sch/plot/`: the plotters and the schematic plot. `xtask/src/plot.rs`: `cargo xtask plot-compare <format> <variant> [filter]` with the classes `Equal`, `Pixels`, `Outline`, `Streams`, `Order`, `Different`.
- `crates/engine/src/sch/connectivity/`, `sch/netlist/` (`docs/progress/sch-connectivity.md`): the connection graph is on `dev` now; the PDF net menus need it.

(The orchestrator adds here what changed since this brief was written.)

## Owned paths

- `crates/engine/src/plot/`, `crates/engine/src/sch/plot/`, `crates/engine/src/sch/tree.rs`, `crates/engine/src/sch/bbox.rs`, `crates/engine/src/geom/rtree.rs`
- `xtask/src/plot.rs` (plus the smallest edit in `xtask/src/main.rs`), the `sch export svg|pdf|ps|dxf` and `sym export svg` arms of `kelvin_cli::cli::run`
- `docs/progress/plot.md` (continue it; add a section for this stream)
- Smallest edits in `crates/engine/src/sch/` where the cause of the order turns out to be a load step. The streams erc, sch-edit, and sim-models work in `sch/` now; say in the progress file what you changed there.

## Work

### Part 1: the item order (do this first; do not start part 2 before it is closed or proven out of reach)

`kicad-cli` is the only oracle, and it shows the order: an SVG page lists the items of a screen in tree order within each item type (`SCH_SCREEN::Plot` sorts stably by type and layer only), and the netlist lists symbols in tree order. Use that as a measuring tool, not only as a pass or fail gate:

1. Make a tool (an `xtask` subcommand) that prints, for one screen, KiCad's order of each item type as read from the `kicad-cli` SVG (match plotted elements back to items by position and text) beside Kelvin's order, and the first index where they differ.
2. Reduce the failing input. Copy `slow_gpio` into a one-sheet project under `D:/kelvin/oracle/plot-2/`. Remove items from the copy (halves first, then single items) and run `kicad-cli` on each version until the smallest file that still differs remains. Do the same from the other side: start from an equal page and add items until it differs. Each run takes a second; a script does hundreds. The smallest pair of files that differ by one item names the mechanism.
3. With the mechanism known, read that code path in KiCad again, completely: `thirdparty/rtree` (KiCad's own copy: the split, `PickBranch`, the volume function and its number type, the iterator), `eeschema/sch_rtree.h` (the box that `insert` uses, the type dimension), `SCH_SCREEN::Append`, `Update`, `Remove`, and every caller between the parser and the plot that inserts, removes, or updates an item (`sch_io_kicad_sexpr_parser.cpp`, `LoadSchematic`, `UpdateSymbolLinks`, `UpdateLocalLibSymbolLinks`, `FixupJunctions` and the other fix-ups of `eeschema_helpers.cpp`, `SetSheetNumberAndCount`, `UpdateAllScreenReferences`, annotation, `RecomputeIntersheetRefs`, `MigrateSimModels`). A box that is computed before the symbol has its library symbol, or with another text size, gives another tree; so does an equal-volume tie that a float type breaks differently.
4. Fix the port at that point. Then run `plot-compare` for all four formats on `demos/` and on the `qa/data/eeschema` schematics, and `netlist-compare` for every format.

If two full days of work would not close it, stop part 1 with the reduced pair of files, the mechanism as far as known, and the list of what was excluded, and go on with part 2.

### Part 2: the rest of the plot list

1. The PDF net menus of wires and labels (23 files differ only there), with the connection graph from `dev`; the intersheet-reference field menu.
2. The variants that `docs/progress/plot.md` lists as not measured: with the drawing sheet, black and white, `--no-background-color`, `--pages`, `--exclude-drawing-sheet`, the default theme and a named theme; `sym export svg`.
3. What that file lists as not ported: DXF sketch mode, the PS image mask, PDF outline-font embedding with its hidden text, hop-overs and hatch fills (put their geometry in shared code under `crates/engine/src/sch/`, because the canvas scene draws them too).
4. KiCad's plot unit tests (`qa/tests/common/test_plotters*`, `qa/tests/eeschema/test_sch_plot*` or what exists; find them).
5. The outline-font differences on 7 pages (up to 0.0135 mm): find out whether they come from hinting (`progress.md`, "Known gaps"). If `skrifa` hinting closes them, add it in `crates/engine/src/font/` with the smallest change and re-run the font gate (`docs/progress/font.md`); the board-plot stream has the same question for Gerber files, so tell the result in your progress file early.

## Gate

- `cargo xtask plot-compare svg|ps|dxf|pdf` on `demos/` (152 pages, 34 PDF files) and on `qa/data/eeschema`: target 0 in `Order` and 0 in `Different`; `Outline` 0 after item 5 or listed with its cause. Report the full table per format before and after.
- `cargo xtask netlist-compare` for every format: no number falls; the three unit-order differences close.
- `cargo xtask sch-roundtrip`: 689 identical.
- `cargo test -p kelvin-engine -p kelvin-cli -p xtask -j 4` passes.
