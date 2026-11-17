# Stream `plot`

Branch `t3/implement-schematic-plotters`. Build directory `D:/kelvin/target-plot`. Build `-p kelvin-engine -p kelvin-cli -p xtask -j 4`.

## Done

- `crates/engine/src/plot/`: `PLOTTER` base (`plotter.rs`: `Plotter` trait, `PlotterBase` state, base bodies as `base_*` free functions), `PSLIKE` helpers (`pslike.rs`), the SVG plotter (`svg.rs`), the PostScript font width tables, `RENDER_SETTINGS` (`render_settings.rs`), `%g`/`%f` formatting (`fmt.rs`), the Gerber metadata data types, a PNG codec for plotted bitmaps (`png.rs`, `miniz_oxide`).

## Remaining

- `crates/engine/src/sch/plot/`: `SCH_SCREEN::Plot` and every item's `Plot`.
- `sch_plotter.cpp` flows, the `sym export svg` job, the CLI connection.
- PS, PDF, DXF, Gerber plotters. KiCad's plot unit tests.
- `cargo xtask plot-compare`.

## Oracle

`D:/kelvin/oracle/plot/gen.sh <format> <variant> [prefix]` runs `kicad-cli sch export` on a private mirror of each project root
schematic (192 roots listed in `D:/kelvin/oracle/plot_roots.txt`; 34 under `demos`). Output:
`D:/kelvin/oracle/plot/<variant>/<format>/<dir>/<stem>/`, with `.status` (exit code), `.log`, `.done`. Variants: `default`,
`bw` (`--black-and-white`), `nosheet` (`--exclude-drawing-sheet`).

## Decisions

- Plotters write into `PlotterBase.out`; the caller writes the file.
- Connectivity input: until `sch-connectivity` merges, every wire, bus, junction and bus entry uses the project's `Default`
  net class. kicad-cli computes connectivity before plotting (`EESCHEMA_HELPERS::LoadSchematic` with
  `aCalculateConnectivity`), so a net with an assigned net class differs until that input is filled.
- Drawing sheet: plotted through one function that takes the draw items. The producer call waits for `drawing-sheet` in
  `dev`.
- Bitmaps: wxImage's PNG bytes are not reproducible; the gate compares decoded pixels.
