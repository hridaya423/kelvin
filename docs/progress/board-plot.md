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
  - `layers.rs`: `PlotBoardLayers`, `PlotOneBoardLayer`, `PlotStandardLayer`, `PlotSolderMaskLayer` for a zero minimum width.
  - `start.rs`: `initializePlotter`, `StartPlotBoard`.
  - `gerber_jobfile.rs`: `GERBER_JOBFILE_WRITER` (the `.gbrjob` file). `json.rs`: the parts of `nlohmann::ordered_json` that it
    uses, with the `to_chars` number format.
  - `jobs.rs`: `getBoard` (with the project and connectivity), `convertLayerArg`, the common part of `PlotJobToPlotOpts`,
    `JobExportGerbers`.
- CLI: `finish` runs `pcb::plot::jobs::run` after `pcb::export::jobs::run`.
- `cargo xtask board-plot-compare [filter] [--format gerbers]` in `xtask/src/board_plot.rs`. It reuses the fab oracle
  (`D:/kelvin/oracle/fab/<board>/gerber-x2|gerber-nox2`) for the default and no-X2 runs. Other runs write to
  `D:/kelvin/oracle/board-plot/<board>/<case>`. Kelvin output goes to `D:/kelvin/board-plot/kelvin/<board>/<case>`.
  It uses the helpers of `xtask/src/fab_export.rs`, which are now `pub(crate)`.

## Remaining

- Gerber placement file (`pos --format gerber`).
- SVG, PDF, PS, DXF jobs (`PCB_PLOTTER::Plot`, the rest of `PlotJobToPlotOpts`), footprint SVG export.
- `PlotInteractiveLayer`, `PlotPadNumber`, `GenerateLayerPoly` (mask minimum width, clipped silk), `PlotLayerOutlines` and DXF
  sketch mode, text boxes, tables, barcodes, hatching, the DNP cross-out of a footprint without a courtyard.
- `ComputeBoundingBox( false, false )`: A4 output, scaled and autoscaled plots, and the negative knockout need it.
- The drawing sheet on board plots.
- QA boards, fab-compare, cargo test.

## Gate numbers

- `board-plot-compare pic_programmer --format gerbers`: x2 19/19 files equal, nox2 19/19, kicad-ext 21/21.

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
