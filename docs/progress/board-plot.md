# Stream `board-plot`

Branch `t3/board-plot-implementation`. Build directory `D:/kelvin/target-board-plot`. Build `-p kelvin-engine -p kelvin-cli -p xtask -j 4`.
Brief: `docs/briefs/board-plot.md`.

## Done

- `crates/engine/src/pcb/plot/` module. `params.rs` is the former `pcb/plot.rs` (`PCB_PLOT_PARAMS`), with the runtime fields
  that the file does not store (scale, text mode, DXF mode, colours, plot-on-all-layers sequence, SVG fit to board).
- `pcbplot.rs`: Protel extensions, X2 file function and polarity, `AddGerberX2Header`, `AddGerberX2Attribute`,
  `BuildPlotFileName`.

## Remaining

- `plot_brditems_plotter.cpp`, `plot_board_layers.cpp`, `pcb_plotter.cpp`, job handlers and CLI arms, `.gbrjob`, Gerber
  placement files, `xtask board-plot-compare`, gates.

## Gate numbers

None yet.

## Decisions

- `PlotData` stays `Option<&GbrMetadata>`. The board plotter passes `Some` where KiCad's `getMetadata()` is not null
  (Gerber and DXF). The DXF plotter gets a sketch flag; KiCad's `cfg && GetDXFPlotMode() == SKETCH` is
  `data.is_some() && sketch`.
