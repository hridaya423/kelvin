# Stream `plot`

Branch `t3/implement-schematic-plotters`. Build directory `D:/kelvin/target-plot`. Build `-p kelvin-engine -p kelvin-cli -p xtask -j 4`.
`dev` with the drawing sheet is merged (fd0fea2); the drawing sheet is connected in `sch/plot/job.rs` (`plot_sheet_frame`).

## Done

- `crates/engine/src/plot/`: `PLOTTER` base (`plotter.rs`: `Plotter` trait, `PlotterBase` state, base bodies as `base_*` free
  functions), `PSLIKE` helpers (`pslike.rs`), the SVG plotter (`svg.rs`), the PostScript font width tables, `RENDER_SETTINGS`
  (`render_settings.rs`), `%g`/`%f` formatting (`fmt.rs`), the Gerber metadata data types, a PNG codec for plotted bitmaps
  (`png.rs`, `miniz_oxide`), `PlotDrawingSheet` over the drawing-sheet draw items (`drawing_sheet.rs`).
- `crates/engine/src/sch/plot/`: `SCH_SCREEN::Plot` (`mod.rs`) and the `Plot` of every item: lines, junctions, no-connects,
  bus entries, bitmaps (`items.rs`), shapes and rule areas (`shape.rs`), text, text boxes, tables (`text.rs`), labels and sheet
  pins (`label.rs`), sheets (`sheet.rs`), symbols and library symbols (`symbol.rs`), pins (`pin.rs`), fields (`field.rs`), text
  variable resolution (`resolve.rs`), bounding boxes (`bbox.rs`), the screen R-tree as it stands after loading (`tree.rs`).
- `sch/plot/job.rs`: `JobExportPlot` and `InitRenderSettings` (project, `eeschema.json` drawing defaults and default font,
  colour theme through `SettingsManager`, drawing sheet override then project sheet), `createSVGFiles` and `plotOneSheetSVG`
  (page list, `--pages`, unique file names, background rectangle, drawing sheet, CR LF on Windows as KiCad's `"wt"` mode).
- `geom/rtree.rs` is now N-dimensional (default 2; the screen tree uses 3: type, x, y) with `Remove` and the iterator order.
- CLI: `kelvin sch export svg` runs the job (`crates/cli/src/cli/mod.rs::run`). HPGL already returns ERR_ARGS with KiCad's message.
- `xtask/src/plot.rs`: `cargo xtask plot-compare [format] [variant] [prefix]`.

## Gate numbers

`plot-compare svg nosheet demos/` (34 roots, 152 SVG pages), before the pin-box fix in 89c6990: Equal 6, Order 54 (same
elements, other order), Different 92. Most of the 92 replotted too many overlapping symbols because the pin boxes used a
y-flipped `DefaultTransform`. Numbers after the fix: see the next update.

Classes: `Equal` after dropping CR and the title line; `Order`: the same multiset of drawing elements (style groups ignored,
because they follow the item order); `Different`: element counts only in KiCad / only in Kelvin and the first differing line.

## Remaining

- R-tree order: remaining causes of `Order` (load-time bounding boxes of fields that resolve through the current sheet,
  `RecomputeIntersheetRefs` re-inserting root global labels, `RecalculateConnections( GLOBAL_CLEANUP )` wire merges and
  junctions).
- Intersheet references text (`${INTERSHEET_REFS}`), hop-overs, hatch fills, the local power icon, PlotDNP for symbols and
  sheets, PDF popups and bookmarks, operating-point and net-name text variables, embedded fonts.
- PS, PDF, DXF, Gerber plotters and their `sch_plotter.cpp` flows. `sym export svg`. KiCad's plot unit tests.
- Default and B&W variants; outline-font class with the largest coordinate difference.

## Oracle

`D:/kelvin/oracle/plot/gen.sh <format> <variant> [prefix]` runs `kicad-cli sch export` on a private mirror of each project root
schematic (192 roots listed in `D:/kelvin/oracle/plot_roots.txt`; 34 under `demos`). Output:
`D:/kelvin/oracle/plot/<variant>/<format>/<dir>/<stem>/`, with `.status` (exit code), `.log`, `.done`. Variants: `default`,
`bw` (`--black-and-white`), `nosheet` (`--exclude-drawing-sheet`). Done: SVG default (192 roots, 190 OK, 2 exit 3), SVG nosheet
(demos). Kelvin output goes to `D:/kelvin/plot-out/<variant>/<format>/...`.

## Decisions

- Plotters write into `PlotterBase.out`; the caller writes the file.
- Connectivity input: until `sch-connectivity` merges, every wire, bus, junction and bus entry uses the project's `Default`
  net class (`Connectivity::items` is empty).
- Plot order: KiCad iterates `EE_RTREE`. `tree.rs` replays the inserts of the parser (file order, symbols with the dummy
  library symbol), then both `UpdateLocalLibSymbolLinks` passes (parser and `LoadSchematic`). A removal searches the whole tree;
  the path to the leaf is unique, so the tree equals KiCad's.
- Symbol field positions: the file stores `GetPosition()`; the text position is the inverse symbol transform of it.
- Bitmaps: wxImage's PNG bytes are not reproducible; the gate compares decoded pixels (not yet in the gate).

## KiCad surprises

- `DefaultTransform` is the identity (`libs/kimath/src/transform.cpp`); pin layout boxes use it.
- Library pins are always dangling, so a symbol's bounding box includes a 15 mil circle at each pin end; this decides which
  symbols `SCH_SCREEN::Plot` plots twice.
