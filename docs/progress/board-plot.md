# Stream `board-plot`

Branch `t3/board-plot-implementation`. Build directory `D:/kelvin/target-board-plot`. Build `-p kelvin-engine -p kelvin-cli -p xtask -j 4`.
Brief: `docs/briefs/board-plot.md`.

## Working copy on drive D

On 2026-11-17 drive C had 0 bytes free, and file writes in the T3 worktree failed. The stream moved to a clone at
`D:/kelvin/wt-board-plot`, made from the common git directory `C:/Users/mukes/.t3/projects/kicadrust/.git`, on the same branch.
The worktree on drive C stops at commit `4e01a53`. All later commits are in the clone only. To bring them back when drive C has
space, run this in the worktree: `git pull D:/kelvin/wt-board-plot t3/board-plot-implementation` (a fast-forward).

## Done

- `crates/engine/src/pcb/plot/` module:
  - `params.rs` is the former `pcb/plot.rs` (`PCB_PLOT_PARAMS`), with the runtime fields that the file does not store:
    scale, text mode, DXF mode, colours, the plot-on-all-layers sequence, and SVG fit to board.
  - `pcbplot.rs`: Protel extensions, X2 file function and polarity, `AddGerberX2Header`, `AddGerberX2Attribute`,
    `BuildPlotFileName`.
  - `brditems.rs`, `brditems_text.rs`, `brditems_shapes.rs`, `dimension_shapes.rs`, `stroke.rs`, `arc.rs`: `BRDITEMS_PLOTTER`
    (pads, drill marks, texts, footprint graphics, shapes, dimensions, targets, zones) and `STROKE_PARAMS::Stroke`.
  - `layers.rs`: `PlotBoardLayers`, `PlotOneBoardLayer`, `PlotStandardLayer`, `PlotSolderMaskLayer` for a zero minimum width,
    `PlotInteractiveLayer` for formats other than PDF (KiCad's menus and bookmarks are no-ops there).
  - `start.rs`: `initializePlotter`, `StartPlotBoard` (all formats, the drawing sheet, the PDF start and background, PS scale
    adjust, the DXF layer list), `setupPlotterNewPDFPage`, `plotPdfBackground`.
  - `pcb_plotter.rs`: `PCB_PLOTTER::Plot`, `PlotJobToPlotOpts` (with the colour theme through `SettingsManager`),
    `getPlotSequence`. The Gerber job file and Protel branch of `Plot` are not ported: only the GUI reaches them.
  - `gerber_jobfile.rs`: `GERBER_JOBFILE_WRITER` (the `.gbrjob` file). `json.rs`: the parts of `nlohmann::ordered_json` that it
    uses, with the `to_chars` number format.
  - `gerber_placefile.rs`: `PLACEFILE_GERBER_WRITER` (`pcb export pos --format gerber`).
  - `jobs.rs`: `getBoard` (project, drawing sheet, connectivity), `loadOverrideDrawingSheet`, `convertLayerArg`,
    `JobExportSvg`, `JobExportDxf`, `JobExportPdf`, `JobExportPs`, `JobExportGerbers`, the Gerber part of `JobExportPos`.
- CLI: `finish` runs `pcb::plot::jobs::run` after `pcb::export::jobs::run`.
- `cargo xtask board-plot-compare [filter] [--format gerbers|svg|ps|dxf|pdf]` in `xtask/src/board_plot.rs`. It reuses the fab
  oracle (`D:/kelvin/oracle/fab/<board>/gerber-x2|gerber-nox2`) for the default and no-X2 runs. Other runs write to
  `D:/kelvin/oracle/board-plot/<board>/<case>`. Kelvin output goes to `D:/kelvin/board-plot/kelvin/<board>/<case>`.
  PDF files compare as `plot::pdf_text` dumps (plot-2's method), PS files without `%%CreationDate`.

## Remaining

- PDF: `PlotInteractiveLayer` needs `FOOTPRINT::GetBoundingBox( true/false )` and the board's visible layers and items from
  the `.kicad_prl` (`BOARD::IsLayerVisible`, `IsElementVisible`). Every PDF job panics there now.
- DXF: the default is sketch mode, which needs `PlotLayerOutlines` (`ConvertBrdLayerToPolygonalContours`). Every DXF job
  panics there now.
- `PlotPadNumber`, `GenerateLayerPoly` (mask minimum width, clipped silk), text boxes, tables, barcodes, hatching, the DNP
  cross-out of a footprint without a courtyard.
- `ComputeBoundingBox( false, false )`: A4 output, scaled and autoscaled plots, the negative knockout, and SVG fit to a board
  without an outline need it.
- The `SHEETNAME`/`SHEETPATH` overrides reach the drawing sheet; other job variable overrides do not reach the project text
  variables yet (`project->ApplyTextVars`).
- `--check-zones` is ignored: the zone filler is not ported, so the stored fills plot.
- Outline fonts: tinytapeout-demo uses "Liberation Mono" and "FreeMono", which this machine lacks. KiCad's fontconfig
  substitutes Courier New through `30-metric-aliases.conf` and `40-nonlatin.conf`; `font/fontconfig.rs` only has the
  60-latin preference lists and falls back to sans-serif. That is a font-module fix.
- Footprint SVG export (`fp export svg`). QA boards, the option runs left, fab-compare, cargo test.

## Gate numbers

- Gerbers (before the full run that is in progress): pic_programmer x2 19/19 files equal, nox2 19/19, kicad-ext 21/21;
  complex_hierarchy, ecc83-pp, ecc83-pp_v2, interf_u all equal, including subtract-mask (21 files) and common-edge (4 files);
  CM5_MINIMA_3 x2 23/23, nox2 23/23, drill-origin 34/34.
- `fab-export-compare pos`: equal 264, different 0, kicad failed 0 (the Gerber placement files included).
- SVG over the 19 demo boards: svg-multi (all layers, drawing sheet) 372 equal, 6 different; svg-single-bw 17 equal, 2
  different. All 8 are outline-font text: jetson (Lato, render cache), RoyalBlue54L-Feather (Ubuntu Sans, render cache),
  tinytapeout-demo (font substitution). After the render-cache fix, RoyalBlue54L-Feather differs by under 1 µm (hinting) and
  jetson by about 1 µm vertically (hinting); tinytapeout-demo by the font substitution above.
- PS on pic_programmer: 8/8 equal.

## Decisions

- `PlotData` stays `Option<&GbrMetadata>`. The board plotter passes `Some` where KiCad's `getMetadata()` is not null
  (Gerber and DXF). The DXF plotter gets a sketch flag; KiCad's `cfg && GetDXFPlotMode() == SKETCH` is
  `data.is_some() && sketch`.
- The plotters write to memory. `StartPlotBoard` returns `None` for HPGL, as KiCad 10 does.
- Line ends: KiCad on Windows writes CRLF. Kelvin writes LF. The gate compares after line-end normalization, as the
  fab-export gate does.
- The `.gbrjob` design rules need `GetOwnClearance`, which goes through the DRC engine. The DRC engine is not merged
  (stream drc-engine). `gerber_jobfile.rs` has `OwnClearance`: `EvalRules` for a board without explicit clearance rules.
  That is the net class clearance (net classes from `sch::connectivity::netclass::NetClasses`), raised by the local clearance,
  then by the board minimum. An NPTH pad uses the hole clearance. Replace it with the DRC engine's `GetCachedOwnClearance`
  after that merge.
- `JobExportGerbers` creates the job file writer without a reporter, so the job file reports no messages.
- Render cache: KiCad's parser calls `SetVisible( true )` on every board-level text after its render cache, and `SetVisible`
  clears the cache. So a board text and a dimension text plot fresh glyphs; footprint texts and fields keep the cache. Kelvin's
  parser keeps the cache for the writer, and `brditems_text.rs` takes a `keeps_cache` flag. Evidence: on jetson, KiCad's SVG
  is the same with and without the render caches in the file, and Kelvin's fresh glyphs match it in x.
- Outline-font hinting: not added. plot-2 owns the question (its progress file is not readable from this machine; the brief of
  plot-2 item 5). The residual here is the same 1 µm class that `docs/progress/font.md` describes.
