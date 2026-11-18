# Stream `board-plot`

Branch `t3/board-plot-implementation`. Build directory `D:/kelvin/target-board-plot`. Build `-p kelvin-engine -p kelvin-cli -p xtask -j 4`.
Brief: `docs/briefs/board-plot.md`.

## Working copy on drive D

On 2026-11-17 drive C had 0 bytes free, and file writes in the T3 worktree failed. The stream moved to a clone at
`D:/kelvin/wt-board-plot`, made from the common git directory `C:/Users/mukes/.t3/projects/kicadrust/.git`, on the same branch.
Drive C has space again since the restart at 16:27. After each commit the stream fast-forwards the T3 worktree on drive C:
`git pull --ff-only D:/kelvin/wt-board-plot t3/board-plot-implementation`.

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
  - `jobs.rs`: `getBoard` (project with `rules.max_error`, drawing sheet, `.kicad_prl` visibility, connectivity),
    `loadOverrideDrawingSheet`, `convertLayerArg`, `JobExportSvg`, `JobExportDxf`, `JobExportPdf`, `JobExportPs`,
    `JobExportGerbers`, the Gerber part of `JobExportPos`, `JobExportFpSvg` with `FP_CACHE::Load`.
  - `layer_outlines.rs`: `PlotLayerOutlines` and `ConvertBrdLayerToPolygonalContours` (DXF polygon mode).
  - `PlotInteractiveLayer` for PDF (property menus and bookmarks), `PlotPadNumber`.
- `pcb/footprint_bbox.rs`: `FOOTPRINT::GetBoundingBox`, `BOARD::ComputeBoundingBox`, the board visibility of the
  `.kicad_prl` (`IsLayerVisible`, `IsElementVisible`).
- CLI: `finish` runs `pcb::plot::jobs::run` after `pcb::export::jobs::run`.
- `cargo xtask board-plot-compare [filter] [--format gerbers|svg|ps|dxf|pdf]` in `xtask/src/board_plot.rs`. It reuses the fab
  oracle (`D:/kelvin/oracle/fab/<board>/gerber-x2|gerber-nox2`) for the default and no-X2 runs. Other runs write to
  `D:/kelvin/oracle/board-plot/<board>/<case>`. Kelvin output goes to `D:/kelvin/board-plot/kelvin/<board>/<case>`.
  PDF files compare as `plot::pdf_text` dumps (plot-2's method), PS files without `%%CreationDate`.

## Milestone 1 slice: Gerber

The user set Milestone 1 ("usable editor") on 2026-11-17 at 17:05. From this stream it needs `kelvin pcb export gerbers`.
The drill map is left to fab-export.

- `pcb export gerber` (singular) is not a KiCad 10 command. `kicad/kicad_cli.cpp` registers only
  `PCB_EXPORT_GERBERS_COMMAND`; `PCB_EXPORT_GERBER_COMMAND` exists only as its base class. Kelvin therefore has
  `pcb export gerbers` only.
- Merged `dev-next` (`f50da3c`); `311622f` moves the plot to `Via::drill_value(legacy, net_name)` of pcb-io-2.
  `cargo test -j 4 --no-fail-fast -p kelvin-engine -p kelvin-cli -p xtask` on `311622f`: 760 passed, 0 failed.
- Gerber gate on the demos at `311622f`, 19 demo boards (`D:/kelvin/tmp/bp-gbr3.txt`), the same files as on the merge of
  `origin/dev` (`3aef9df`):

| Case | Equal | Different | Causes |
| --- | --- | --- | --- |
| gerbers-x2 | 387 | 7 | hinting (jetson User_Eco1/User_Eco2, 1-2 um in y; RoyalBlue54L-Feather F/B silk, under 1 um), font substitution (tinytapeout-demo F/B silk), DRC engine (vme-wren `.gbrjob`) |
| gerbers-nox2 | 387 | 7 | the same |
| gerbers-drill-origin | 55 | 0 | |
| gerbers-kicad-ext | 44 | 0 | |
| gerbers-subtract-mask | 55 | 2 | RoyalBlue54L-Feather silk (hinting) |
| gerbers-common-edge | 7 | 1 | tinytapeout-demo F silk (font substitution) |

  Demo total: 935 files equal, 17 different. 15 of 19 demo boards are equal in every Gerber case.
- The same run on the 20 QA boards, Gerber X2 and no-X2: 18 boards equal, 362 files equal per case. issue4257 has F.Fab
  different (project text variables). api_kitchen_sink panics in `ComputeBoundingBox` on a board barcode
  (`footprint_bbox.rs`).
- `fp-svg-compare` (7 installed libraries, 3 cases): 3525 files equal, 0 different.

## Remaining

- Board plot formats after the slice, each to its gate on the demos and the QA set: SVG, PDF, DXF, PS. Their last numbers are
  the table at `80003e8` below; the closing-point, `ComputeBoundingBox`, text box and `GenerateLayerPoly` commits came later.
- QA set: issue4257 (project text variables from the legacy `.pro`: `board_resolve` reads no project text variables and lacks
  `FILENAME`, `FILEPATH`, `PROJECTNAME`, `VARIANT`), api_kitchen_sink (barcodes need zint, tables need
  `PCB_TABLE::DrawBorders` and the cell text).
- Footprint SVG: equal on the 7 libraries. Footprints with a position or orientation other than zero are `todo!`.
- `GenerateLayerPoly` (mask minimum width, clipped silk) compiles, with `DisableArcRadiusCorrection`. No demo board reaches it,
  so no gate checks it yet.
- Tables: `2da3b64` ports the cell text and `PCB_TABLE::DrawBorders`; not compiled or gated yet (api_kitchen_sink).
- Text boxes: knockout and non-cardinal angles are `todo!`. Barcodes, hatched shapes, the DNP cross-out of a
  footprint without a courtyard: `todo!` where they occur.
- The `SHEETNAME`/`SHEETPATH` overrides reach the drawing sheet; other job variable overrides do not reach the project text
  variables yet (`project->ApplyTextVars`).
- `--check-zones` is ignored: the zone filler is not ported, so the stored fills plot.
- Outline fonts: tinytapeout-demo uses "Liberation Mono" and "FreeMono", which this machine lacks. KiCad's fontconfig
  substitutes Courier New through `30-metric-aliases.conf` and `40-nonlatin.conf`; `font/fontconfig.rs` only has the
  60-latin preference lists and falls back to sans-serif. That is a font-module fix.
- Hinting belongs to the stream font-hinting (branch `t3/font-hinting`), which also ports the fontconfig alias rules for
  tinytapeout-demo. Barcodes belong to the stream barcode (`t3/implement-barcode-export`); after its merge, port `PlotBarCode`
  and the barcode bounding box here.
- vme-wren `.gbrjob`: `TrackToRegion` and `RegionToRegion` are 0.1 mm in KiCad from the custom rule `clearance_under_fpga`
  (`intersectsArea`) in `vme-wren.kicad_dru`. That needs the DRC engine (see Decisions).
- fab-compare (the second, independent Gerber comparison): script `D:/kelvin/tmp/fabcmp.sh`, not run yet.

## Gate numbers before the slice

Full run at commit `80003e8` (before the closing-point, ComputeBoundingBox, text box and `fp export svg` commits), 19 demo
boards and 20 QA boards (`D:/kelvin/tmp/bp-all.txt`):

| Case | Equal | Different | Causes |
| --- | --- | --- | --- |
| gerbers-x2 | 743 | 13 | hinting (jetson Eco1/Eco2, RoyalBlue silk), font substitution (tinytapeout silk), DRC engine (vme-wren `.gbrjob`), project text variables (issue4257 F.Fab), QA text boxes and kitchen sink |
| gerbers-nox2 | 743 | 13 | the same |
| gerbers-drill-origin | 55 | 0 | |
| gerbers-kicad-ext | 44 | 0 | |
| gerbers-subtract-mask | 55 | 2 | RoyalBlue silk (hinting) |
| gerbers-common-edge | 7 | 1 | tinytapeout silk (font substitution) |
| svg-multi | 769 | 12 | the outline-font causes above, QA boards |
| svg-single-bw | 34 | 5 | the same |
| ps-multi | 296 | 9 | the same |
| dxf-multi | 291 | 7 | the same |
| pdf-separate | 284 | 21 | the above, and the polygon closing point (CM5, interf_u, jetson, microwave, video) |
| pdf-multipage | 27 | 12 | the same |

- QA boards: 17 of 20 are equal in every case. issue4257: `${stuff}` comes from the legacy `issue4257.pro`
  (`stuff:whatever you want`); `board_resolve` reads no project text variables. ipc2581/textbox-border: text boxes were not
  plotted at that commit. issue23451/3Rs_bv: Kelvin panics. api_kitchen_sink: text boxes, tables, barcodes.
- `fab-export-compare pos`: equal 264, different 0, kicad failed 0 (the Gerber placement files included).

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
- `max_error` comes from the project's `board.design_settings.rules.max_error`, read as `PARAM_SCALED` reads it (out of
  0.0001..1 mm gives the 0.005 mm default). Without it, the DXF polygons of pic_programmer (0.01 mm) had more segments.
- `fp export svg`: KiCad's `PlotJobToPlotOpts` does `static_cast<JOB_EXPORT_PCB_SVG*>` on a `JOB_FP_EXPORT_SVG` and reads
  `m_precision` from the bytes of `m_libraryPath`. Kelvin uses the clamped value that `kicad-cli` writes
  (`FP_SVG_PRECISION` in `pcb_plotter.rs`).
- Shape polygons: KiCad's parser appends the points to a chain that is already closed, so a closing point equal to the first
  one stays. PDF writes one segment per chain segment, so that point shows (CM5_MINIMA_3 and interf_u silk).
- Outline-font hinting: not added. plot-2 owns the question (its progress file is not readable from this machine; the brief of
  plot-2 item 5). The residual here is the same 1 µm class that `docs/progress/font.md` describes.

## Output lane, step 0 (2026-11-18)

The lane `output` merged this branch (`643b3ea`) after plot-2. Changes to this scope's code in the merge:

- `pcb/footprint_bbox.rs` is the one port of `FOOTPRINT::GetBoundingBox` and `BOARD::ComputeBoundingBox` in the lane.
  It takes shape, track and via boxes from `shape_geom.rs` and `track_geom.rs` (`board_bbox::shape_bbox` and
  `board_track_bbox` are gone). Its `todo!` arms are ported: a barcode (`Barcode::bounding_box`), a target, and
  `PCB_REFERENCE_IMAGE::GetBoundingBox` (PNG size and PPI, `REFERENCE_IMAGE::updatePixelSizeInIU`: 25 400 000 nm per
  inch over the PPI, times the scale). fab-export's exporters and the inferred board outline call it too.
- `plot/gerber_placefile.rs` and `plot/layers.rs` take the courtyard from `pcb/footprint_courtyard.rs` (fab-export's
  port, which also sets the outline width).
- `plot/brditems_textbox.rs` takes the shape box from `EdaShape::bounding_box`.
- The CLI runs `pcb::plot::jobs::run` inside cli-jobs' `run_job`.

Duplicates with fab-export that remain for round 1: dimension shapes, text-box corners and draw position, table
borders, pad margins, `text_to_poly_set`. The gates of this scope run on the lane head in round 1.
