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

State after round 1 of lane `output` (see the section at the end for the numbers):

- jetson-agx-thor-baseboard User_Eco1 and User_Eco2: solved on 2026-11-19 (patched skrifa, `vendor/skrifa`); see
  `docs/progress/font-hinting.md`, "Lato: solved".
- `--check-zones`: ported in round 1 (`ZONE_FILLER_TOOL::FillAllZones` through the zone filler of the board lane, then
  `BuildConnectivity`). Checked on one board only (below); no gate case runs it.
- `todo!` where no corpus file shows the case: the hatching of a hatched shape in the contours and in
  `GenerateLayerPoly` (`EDA_SHAPE::GetHatching` is not ported anywhere; no corpus file has a hatched fill), a target on a
  silk or mask layer in `GenerateLayerPoly` (the corpus has one target, on Edge.Cuts), the DNP cross-out of a footprint
  without a courtyard (`FOOTPRINT::GetEffectiveShape`), and `fp export svg` of a library footprint off the origin.
- The `SHEETNAME`/`SHEETPATH` overrides reach the drawing sheet. Other job variable overrides need no code here: in
  `pcbnew_jobs_handler.cpp` only the DRC job (line 2721) and `fp export svg` (line 2226) call `ApplyTextVars`; no plot job
  does, and `sch export bom` and `sch export netlist` have no `-D` option in KiCad.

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
- The `.gbrjob` design rules call `GetOwnClearance`, which is `DRC_ENGINE::GetCachedOwnClearance` (checks lane,
  `pcb/drc/eval.rs`). The writer builds the engine as `LoadBoard` does, with the project's `.kicad_dru` (round 1 of
  lane `output`; before, a net-class stand-in).
- `JobExportGerbers` creates the job file writer without a reporter, so the job file reports no messages.
- Render cache: no text plots the cache of the file. KiCad's parser calls `SetVisible( true )` on a board text after
  its render cache, and `parsePCB_TEXT_effects` ends with `SetTextAngle` on a footprint text or field; both clear the
  cache (`EDA_TEXT::SetTextAngle` without a condition). Kelvin's parser keeps the cache for the writer only. Evidence:
  tinytapeout-demo's "Liberation Mono" footprint text plots as `kicad-cli` plots it only with fresh glyphs.
- `max_error` comes from the project's `board.design_settings.rules.max_error`, read as `PARAM_SCALED` reads it (out of
  0.0001..1 mm gives the 0.005 mm default). Without it, the DXF polygons of pic_programmer (0.01 mm) had more segments.
- `fp export svg`: KiCad's `PlotJobToPlotOpts` does `static_cast<JOB_EXPORT_PCB_SVG*>` on a `JOB_FP_EXPORT_SVG` and reads
  `m_precision` from the bytes of `m_libraryPath`. Kelvin uses the clamped value that `kicad-cli` writes
  (`FP_SVG_PRECISION` in `pcb_plotter.rs`).
- Shape polygons: KiCad's parser appends the points to a chain that is already closed, so a closing point equal to the first
  one stays. PDF writes one segment per chain segment, so that point shows (CM5_MINIMA_3 and interf_u silk).
- Outline-font hinting: font-hinting ported it (skrifa). jetson's Lato was one 26.6 unit apart from FreeType 2.13.3;
  the patched skrifa in `vendor/skrifa` closed it (`docs/progress/font-hinting.md`, "Lato: solved").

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

## Output lane, round 1 (2026-11-18)

Commits `5edfbecb` to `af138e97`:

- `PlotBarCode` (`brditems_shapes.rs`): a filled `PCB_SHAPE` polygon of width 0 from `Barcode::plot_polygons`.
- Knockout text boxes: `PCB_TEXTBOX::TransformTextToPolySet` (`brditems_textbox.rs::textbox_text_to_poly_set`), the box
  polygon of `PCB_TEXTBOX::TransformShapeToPolygon` minus the text. The knockout plot and the contours call it.
- Layer contours (DXF polygon mode, `layer_outlines.rs`): text boxes (border, then text), tables
  (`PCB_TABLE::TransformGraphicItemsToPolySet`, dashed borders through `STROKE_PARAMS::Stroke` with the plotter's render
  settings) and barcodes in `ConvertBrdLayerToPolygonalContours`; text boxes and barcodes in
  `TransformFPShapesToPolySet`.
- `GenerateLayerPoly` (`layer_poly.rs`): the virtual `TransformShapeToPolySet` of every item kind except a text
  (`item_to_poly_set`): the text-box border shape, the table (inflated when the clearance is positive), the barcode,
  the dimension. Board items get the render settings, footprint items none, as in KiCad.
- Outline text plots glyph by glyph (`CALLBACK_GAL::DrawGlyphs`), so an overbar follows its letters. Before, all
  stroke segments came first. This was the RoyalBlue54L-Feather silk difference, not hinting.
- A polygon shape keeps the arcs of its file polyline: the Gerber plotter writes G03 arcs and the PDF plotter its arc
  path (api_kitchen_sink F.Silkscreen).
- No text plots the render cache of the file. KiCad's parser clears it: `SetVisible( true )` on a board text, and
  `SetTextAngle` at the end of `parsePCB_TEXT_effects` on a footprint text or field (`EDA_TEXT::SetTextAngle` calls
  `ClearRenderCache` without a condition). The `keeps_cache` flag is gone. This fixed tinytapeout-demo's
  "Liberation Mono" footprint text (it was put down to font substitution).
- `PCB_TEXT::TransformTextToPolySet` takes an outline glyph as its triangles (`OUTLINE_GLYPH::Triangulate` with
  `CacheTriangulation( false )`, one outline per triangle, then `Simplify`). The union of whole glyph polygons lost three
  collinear vertices in tinytapeout-demo's knockout text "ALPHA".
- The Gerber job file takes each pad's and zone's clearance per layer from `DRC_ENGINE::GetCachedOwnClearance`, with
  the project's `.kicad_dru` (`LoadBoard` initialises the engine so). The net-class stand-in is gone. vme-wren's
  `TrackToRegion` and `RegionToRegion` are now 0.1 mm, from its custom rule.

### Gate numbers on the lane head

`board-plot-compare`, all cases, 19 demo boards and 20 QA boards, build of `189773df` (`D:/kelvin/board-plot/lane/o5-all.txt`):

| Case | Equal | Different | Causes |
| --- | --- | --- | --- |
| gerbers-x2 | 773 | 3 | jetson User_Eco1, User_Eco2 (Lato hinting); vme-wren `.gbrjob` (fixed after this run, see below) |
| gerbers-nox2 | 773 | 3 | the same |
| gerbers-drill-origin | 55 | 0 | |
| gerbers-kicad-ext | 44 | 0 | |
| gerbers-subtract-mask | 57 | 0 | |
| gerbers-common-edge | 8 | 0 | |
| svg-multi | 798 | 2 | jetson User_Eco1, User_Eco2 |
| svg-single-bw | 39 | 0 | |
| ps-multi | 312 | 0 | |
| dxf-multi | 312 | 0 | |
| pdf-separate | 312 | 0 | |
| pdf-multipage | 39 | 0 | |

Total 3,522 files equal, 8 different. Before the round (`80003e8`): 13 different per Gerber case, 12 SVG, 21 PDF.
37 of 39 boards are equal in every case. jetson differs in User_Eco1 and User_Eco2 only: skrifa's TrueType
interpreter and FreeType 2.13.3 hint Lato one 26.6 unit apart (`docs/progress/font-hinting.md`).

Gerber cases again on the build of `af138e97` (the `.gbrjob` clearances from the DRC engine,
`D:/kelvin/board-plot/lane/o6-gerbers.txt`): gerbers-x2 774 equal, 2 different; gerbers-nox2 774 and 2; drill-origin
55 and 0; subtract-mask 57 and 0; common-edge 8 and 0; kicad-ext 44 and 0. The two left are jetson User_Eco1 and
User_Eco2.

Second comparison (gate 3), `fab-compare` (rasterised per layer function, independent of the byte compare) on the same
build, x2 and nox2 on the 19 demo boards (`D:/kelvin/board-plot/lane/fabcmp-o6.txt`): 752 layer pairs, 748 equal,
4 failing, 0 unmatched. The 4 are jetson User_Eco1 and User_Eco2 in both cases.

`--check-zones` (`25330d15`, build of `d78c1418`): `pcb export gerbers --check-zones -l F.Cu,B.Cu` with `kicad-cli` and
Kelvin on private copies of pic_programmer (`D:/kelvin/board-plot/lane/checkzones/run.sh`). Two inputs: the board as
saved, and the board with every `filled_polygon` removed, so that only the refill makes the zone regions. 6 of 6 files
equal (top and bottom copper, `.gbrjob`; creation dates and the version text masked), stdout equal, exit codes 0.

`fp-svg-compare` on the build of `d78c1418` (7 installed libraries, 3 cases, `D:/kelvin/board-plot/lane/o8-fpsvg.txt`):
3,525 files equal, 0 different.
