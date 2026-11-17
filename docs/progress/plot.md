# Stream `plot`

Branch `t3/implement-schematic-plotters`. Build directory `D:/kelvin/target-plot`. Build `-p kelvin-engine -p kelvin-cli -p xtask -j 4`.
`dev` with the drawing sheet is merged (fd0fea2); the drawing sheet is connected in `sch/plot/job.rs` (`plot_sheet_frame`).

## Done

- `crates/engine/src/plot/`: `PLOTTER` base (`plotter.rs`: `Plotter` trait, `PlotterBase` state, base bodies as `base_*` free
  functions), `PSLIKE` helpers (`pslike.rs`), the SVG plotter (`svg.rs`), the PostScript plotter (`ps.rs`, font width tables),
  the DXF plotter (`dxf.rs`), the PDF plotter (`pdf.rs` drawing and text, `pdf_document.rs` objects, pages, outlines, links,
  images, `pdf_stroke_font.rs` Type3 stroke-font subsets), `RENDER_SETTINGS` (`render_settings.rs`), `%g`/`%f` formatting
  (`fmt.rs`), the Gerber metadata data types, a PNG codec for plotted bitmaps (`png.rs`, `miniz_oxide`), `PlotDrawingSheet`
  over the drawing-sheet draw items (`drawing_sheet.rs`).
- `crates/engine/src/sch/plot/`: `SCH_SCREEN::Plot` (`mod.rs`) and the `Plot` of every item: lines, junctions, no-connects,
  bus entries, bitmaps (`items.rs`), shapes and rule areas (`shape.rs`), text, text boxes, tables (`text.rs`), labels and sheet
  pins (`label.rs`), sheets (`sheet.rs`), symbols and library symbols (`symbol.rs`, with PlotDNP), pins (`pin.rs`), fields
  (`field.rs`), text variable resolution (`resolve.rs`), bounding boxes (`bbox.rs`), the screen R-tree (`tree.rs`).
- PDF hooks: symbol property popups and the "Symbols" bookmark; sheet hyperlink box or property menu; hierarchical label link
  to the parent page, label property menus (fields only), the "Hierarchical Labels" bookmark; sheet pin link to the child page.
- `sch/plot/job.rs`: `JobExportPlot`, `InitRenderSettings`, `createSVGFiles`, `createPSFiles`, `createDXFFiles`, and
  `createPDFFile` with `setupPlotPagePDF` (one file; title from the root title block; per-page author and subject metadata;
  page names "Root" or the top-level sheet name; parent pages for the outline).
- `geom/rtree.rs` is N-dimensional (the screen tree uses 3: type, x, y) with `Remove` and the iterator order.
- CLI: `kelvin sch export svg|ps|dxf|pdf` runs the job (`crates/cli/src/cli/mod.rs::run`). HPGL returns ERR_ARGS with KiCad's
  message.
- `xtask/src/plot.rs`: `cargo xtask plot-compare [format] [variant] [prefix]` for svg, ps, dxf. PDF comparison: not yet.

## Gate numbers

`demos/` (34 roots), `nosheet` variant, at 58e34b7. SVG, PS and DXF count pages (152); PDF counts files (one per root).

| Format | Equal | Streams | Order | Different |
| --- | --- | --- | --- | --- |
| SVG | 37 | - | 88 | 27 |
| PS | 39 | - | 104 | 9 |
| DXF | 39 | - | 75 | 38 |
| PDF | 0 | 23 | 0 | 11 |

Classes: `Equal` after dropping CR, date, version and path lines; `Order`: the same multiset of drawing elements in another
order; `Different`: element counts only in KiCad / only in Kelvin and the first differing line.

PDF comparison: each object in file order with its stream inflated (miniz), stream-length objects masked, `/CreationDate`
masked, cross-reference table and trailer dropped. `Equal` needs the whole dump equal. `Streams`: every inflated stream (page
contents, Type3 glyph procedures, images) equal in order, while annotation objects differ. All 23 `Streams` files differ only
by the wire and label net menus (`Net = ...`, `Resolved netclass = ...`), which need connectivity.

Remaining SVG `Different`: embedded PNG bytes (pixels not compared yet), outline fonts (CM5), a false overlap of U30 in jetson
"USB Debug, PD".

## Remaining

- PDF gate in `xtask/src/plot.rs`: object structure and decompressed streams; normalise `/Length`, xref offsets, CreationDate.
  Oracle: `gen.sh pdf nosheet demos/`.
- Re-measure DXF after the handle fix; investigate DXF `Different`.
- R-tree order: remaining causes of `Order` (load-time bounding boxes of fields that resolve through the current sheet,
  `RecomputeIntersheetRefs` re-inserting root global labels, `RecalculateConnections( GLOBAL_CLEANUP )` wire merges and
  junctions). Any bounding-box mismatch changes the tree shape.
- PDF hooks still missing: the intersheet-references field menu, text and text-box hyperlinks, wire and bus menus.
- Hop-overs, hatch fills, the local power icon, operating-point and net-name text variables, embedded fonts.
- Gerber plotter. `sym export svg` (10 most-used stock libraries). KiCad's plot unit tests.
- Default and B&W variants per format; a PNG pixel class; an outline-font class with the largest coordinate difference.
- `git merge dev` at a clean point (`python D:/kelvin/bin/resolve_xtask.py xtask/src/main.rs` for that file's conflict).

## Oracle

`D:/kelvin/oracle/plot/gen.sh <format> <variant> [prefix]` runs `kicad-cli sch export` on a private mirror of each project root
schematic (192 roots listed in `D:/kelvin/oracle/plot_roots.txt`; 34 under `demos`). Output:
`D:/kelvin/oracle/plot/<variant>/<format>/<dir>/<stem>/`, with `.status` (exit code), `.log`, `.done`. Variants: `default`,
`bw` (`--black-and-white`), `nosheet` (`--exclude-drawing-sheet`). Done: SVG default (192 roots, 190 OK, 2 exit 3); SVG, PS,
DXF nosheet (demos). Kelvin output goes to `D:/kelvin/plot-out/<variant>/<format>/...`.

## Decisions

- Plotters write into `PlotterBase.out`; the caller writes the file. The PDF plotter's `base.out` is the current stream; the
  file is `PdfPlotter.output`.
- Connectivity input: until `sch-connectivity` (branch `t3/schematic-connectivity-netlists`) merges, every wire, bus, junction
  and bus entry uses the project's `Default` net class, and PDF menus have no Net or netclass entries.
- Plot order: KiCad iterates `EE_RTREE`. `tree.rs` replays the parser inserts, both `UpdateLocalLibSymbolLinks` passes,
  `UpdateAllScreenReferences` per sheet, and the plotter's updates. A removal tries the item's current box, then the whole tree.
- Symbol field positions: the file stores `GetPosition()`; the text position is the inverse symbol transform of it.
- Bitmaps: wxImage's PNG bytes are not reproducible; the gate must compare decoded pixels.
- Times: the PS `ctime` and the PDF CreationDate are in UTC.
- Not ported: DXF sketch mode; the PS image mask; PDF outline-font embedding and its phantom text (outline text draws nothing in
  PDF); the PDF `@{` expression evaluator; image mask and background handling in PDF.
- PDF JavaScript string escaping works on code points, not UTF-16 units.

## KiCad surprises

- `DefaultTransform` is the identity (`libs/kimath/src/transform.cpp`); pin layout boxes use it.
- Library pins are always dangling, so a symbol's bounding box includes a 15 mil circle at each pin end; this decides which
  symbols `SCH_SCREEN::Plot` plots twice.
- MSVC evaluates function arguments right to left: in the DXF BLOCKS section, ENDBLK gets the handle before BLOCK's.
