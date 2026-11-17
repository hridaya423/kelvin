# Brief: board-plot

Stream name: `board-plot`. Build directory: `D:/kelvin/target-board-plot`. Needs `plot` and `connectivity` on `dev`.

## Goal

`kelvin pcb export gerbers` (and `gerber`, `svg`, `pdf`, `dxf`, `ps`) writes the files that `kicad-cli` writes. These are the files a user sends to a board house, so two independent comparisons must pass: the text of each file, and the raster image of each Gerber layer.

## What exists on your branch

Read the progress file of each:

- `crates/engine/src/plot/` (`docs/progress/plot.md`): the plotters (`PLOTTER` base, Gerber, SVG, PDF, PS, DXF) and the schematic plots. Its progress file says how it compares PDF files with `kicad-cli`; use the same method.
- `crates/engine/src/pcb/` (`docs/progress/pcb-io.md`): the `Board` model; `plot.rs` holds the stored plot parameters (`PCB_PLOT_PARAMS`).
- `crates/engine/src/pcb/connectivity/` (`docs/progress/connectivity.md`): item shapes, `FlashLayer` and the unconnected layer removal that decides which pad and via rings a copper layer shows.
- `crates/engine/src/pcb/export/` (`docs/progress/fab-export.md`): drill files, position files, and the other fab exporters. Reuse its drill maps and hole lists; do not port them again.
- `crates/engine/src/font/` (`docs/progress/font.md`), `crates/engine/src/drawing_sheet/` (`docs/progress/drawing-sheet.md`): text strokes and the page border with the title block.
- `crates/engine/src/gerber/` and `xtask/src/fab.rs` (`docs/progress/gerber.md`): Gerber and Excellon readers, a rasterizer, `cargo xtask fab-compare` (pixel comparison of two Gerber sets), `fab-oracle` (833 files that `kicad-cli` exported from the 19 demo boards).
- `crates/engine/src/jobs/`, `crates/cli/src/cli/` (`docs/progress/cli-surface.md`): the plot jobs. `LayerRef` resolution of `--layers` and `--common-layers` is yours (item 2 of its "Inputs" list).

State on `dev` since the connectivity merge (2026-11-17):

- `docs/progress/connectivity.md` has the public API: `connectivity::build_connectivity(&mut Board)`, `ConnectivityData` with KiCad's queries and the incremental `add`, `remove`, `update`, `move_by`, the ratsnest and the local ratsnest, `FromToCache`, `topo_match`, and the item geometry (`pad_geom.rs`, `track_geom.rs`, `shape_geom.rs`: effective shapes, polygons, boxes, hit tests, `flash_layer`). Use them; do not port item geometry again.
- Gates on its branch: unconnected items equal the DRC oracle on 300 boards, and pad and via nets equal `kicad-cli pcb export ipcd356` on 303 boards. `cargo xtask connectivity-compare` and `ipc356-compare` are regression gates for you.
- An item is named by `ItemRef`, an index into the board's lists. A full build takes 14.2 s on `jetson-agx-thor-baseboard` in release (zone triangulation takes most of it); KiCad triangulates on a thread pool.

From the fab-export stream (2026-11-17): the Gerber X3 position format (`kelvin pcb export pos --format gerber`, `gerber_placefile_writer.cpp`, item 4 of your work) is yours. `cargo xtask fab-export-compare` shows 88 position files different for that reason and 176 equal; after your work it must show 0 different. `docs/progress/fab-export.md` says what the writer gets from the position code.

State on `dev` since the plot merge (2026-11-17):

- The plotters are in `crates/engine/src/plot/`: the `Plotter` trait with `PlotterBase`, `SvgPlotter`, `PsPlotter`, `DxfPlotter`, `PdfPlotter`, `GerberPlotter` with `Aperture`, and `gerber_metadata` (`GbrMetadata`, the aperture and net attributes, the string encoders). `docs/progress/plot.md` lists the API and, under "How the gate compares PDF files", the PDF method to reuse.
- The Gerber plotter has unit tests only; no oracle has checked it yet. Your Gerber gate is its first real test: expect to fix it. You may edit `plot/gerber*.rs`; for the other plotter files, make the smallest edit, because the stream `plot-2` works in `crates/engine/src/plot/` and `crates/engine/src/sch/plot/` at the same time.
- Outline fonts differ from KiCad by up to 0.0135 mm on schematic plots. `plot-2` finds out whether TrueType hinting closes that; read its progress file before you decide the same question for Gerber files, and do not add the hinting twice.

(The orchestrator adds here what changed since this brief was written.)

## Owned paths

- `crates/engine/src/pcb/plot/` (new module; the file `crates/engine/src/pcb/plot.rs` of pcb-io becomes part of it or stays beside it, as fits)
- `xtask/src/board_plot.rs` (plus the smallest edit in `xtask/src/main.rs`)
- the arms of `kelvin_cli::cli::run` for `pcb export gerbers`, `gerber`, `svg`, `pdf`, `dxf`, `ps`, and `fp export svg`
- `docs/progress/board-plot.md`

## Work

KiCad source is in `D:/kelvin/ref/kicad`.

1. `pcbnew/plot_board_layers.cpp`: `PlotOneBoardLayer`, `PlotStandardLayer`, `PlotLayerOutlines`, the solder mask layers with their minimum web width, the paste layers, `PlotLayer` with the plot-on-all-layers sequence, `StartPlotBoard`, the Gerber X2 file attributes and file function per layer.
2. `pcbnew/plot_brditems_plotter.cpp`: `BRDITEMS_PLOTTER` for every item class (pads in every shape and plot mode, footprint text and fields, graphics, dimensions, tables, text boxes, barcodes, zones, tracks, vias, drill marks), with the aperture attributes and net attributes of `gbr_metadata` and `gbr_netlist_metadata`.
3. `pcbnew/pcbplot.cpp`, `pcbnew/pcb_plotter.cpp`, `pcb_plot_params.cpp`: file names, layer suffixes and Protel extensions, the plot sequence of one job, sketch modes, mirror, negative, scale, the drawing sheet on a plot, colour and black-and-white output.
4. `pcbnew/exporters/gerber_jobfile_writer.cpp` (`.gbrjob`) and `gerber_placefile_writer.cpp`.
5. `pcbnew/exporters/export_svg.cpp` and the footprint SVG export of `pcbnew/pcbnew_jobs_handler.cpp`.
6. `pcbnew/pcbnew_jobs_handler.cpp`: `JobExportGerbers`, `JobExportGerber`, `JobExportSvg`, `JobExportPdf` (single file, one file per layer, the property popups and the bookmarks), `JobExportDxf`, `JobExportPs`, `JobExportFpSvg`: what each loads, each option, the output names, the exit codes. A job with `--check-zones` or a refill option calls the zone filler when the zones stream is merged; until then it plots the stored fills, as `kicad-cli` does without that option.

## Gate

- `cargo xtask board-plot-compare [filter] [--format gerber|svg|pdf|dxf|ps]`: for each of the 19 demo boards and every enabled layer, run the port and `kicad-cli` with the same options (private copies under `D:/kelvin/oracle/board-plot/`; reuse the `fab-oracle` files where the options are the same) and compare the text of the files after masking the creation date and the generator version line. Report files equal and different per format, and for a different file its first differing line. Target: 0 different for Gerber, `.gbrjob`, SVG, DXF, PS; for PDF, equal by the plot stream's method.
- Options: run the Gerber comparison also with X2 off, with Protel extensions, with the drill-origin offset, with subtract-mask-from-silk, and with plot-on-all-layers, on two boards each.
- Second opinion: `cargo xtask fab-compare` between the port's Gerber set and KiCad's set for every demo board: 0 differing pixels at 2 µm per pixel. This is the comparison that counts for a file sent to a board house; a text-equal file passes it at once, and a file that is not text-equal yet must still pass it or be listed.
- Then 20 boards from `qa/data/pcbnew` that cover what the demos lack (custom pads, padstacks, backdrills, tables, barcodes, dimensions, knockout text); name them in the progress file.
- `cargo test -p kelvin-engine -p xtask -j 4` passes.

## Decision the stream makes

`progress.md` records that outline-font glyphs differ from KiCad by up to 20 µm, because KiCad loads hinted glyphs. The Gerber comparison shows whether this reaches a fab file. If it does, add the TrueType hinting (`skrifa` is permitted, MIT or Apache-2.0) in `crates/engine/src/font/` with the smallest change, and re-run the font gate (`docs/progress/font.md`).
