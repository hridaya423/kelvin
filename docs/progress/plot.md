# Stream `plot`

Branch `t3/implement-schematic-plotters`. Build directory `D:/kelvin/target-plot`. Build `-p kelvin-engine -p kelvin-cli -p xtask -j 4`.
`dev` is merged (0456c6a, with `sch-connectivity`). In `geom/rtree.rs` the merge keeps this stream's N-dimensional tree and adds
`dev`'s `remove_all`.

## Done

- `crates/engine/src/plot/`: `PLOTTER` base (`plotter.rs`: `Plotter` trait, `PlotterBase` state, base bodies as `base_*` free
  functions), `PSLIKE` helpers (`pslike.rs`), the SVG plotter (`svg.rs`), the PostScript plotter (`ps.rs`, font width tables),
  the DXF plotter (`dxf.rs`), the Gerber plotter (`gerber.rs`: apertures, aperture macros, regions, X2 attributes; with
  `gerber_metadata.rs` FormatNetAttribute and the aperture attributes; unit tests only, no schematic flow plots Gerber), the PDF plotter (`pdf.rs` drawing and text, `pdf_document.rs` objects, pages, outlines, links,
  images, `pdf_stroke_font.rs` Type3 stroke-font subsets), `RENDER_SETTINGS` (`render_settings.rs`), `%g`/`%f` formatting
  (`fmt.rs`), the Gerber metadata data types, a PNG codec for plotted bitmaps (`png.rs`, `miniz_oxide`), `PlotDrawingSheet`
  over the drawing-sheet draw items (`drawing_sheet.rs`).
- `crates/engine/src/sch/plot/`: `SCH_SCREEN::Plot` (`mod.rs`) and the `Plot` of every item: lines, junctions, no-connects,
  bus entries, bitmaps (`items.rs`), shapes and rule areas (`shape.rs`), text, text boxes, tables (`text.rs`), labels and sheet
  pins (`label.rs`), sheets (`sheet.rs`), symbols and library symbols (`symbol.rs`, with PlotDNP), pins (`pin.rs`), fields
  (`field.rs`), text variable resolution (`resolve.rs`).
- Shared with the netlist: `sch/tree.rs` (`ScreenTree::at_load`, the `SCH_SCREEN::Items()` order when `LoadSchematic` returns;
  `at_plot`, that order after the plotter's reference updates) and `sch/bbox.rs` (the load-time bounding boxes).
  `sch::plot::job::screen_load_orders` gives that order for every screen; `Netlist::sheet_symbols` and the group loop of
  `make_groups` follow it.
- PDF hooks: symbol property popups and the "Symbols" bookmark; sheet hyperlink box or property menu; hierarchical label link
  to the parent page, label property menus (fields only), the "Hierarchical Labels" bookmark; sheet pin link to the child page.
- `sch/plot/job.rs`: `JobExportPlot`, `InitRenderSettings`, `createSVGFiles`, `createPSFiles`, `createDXFFiles`, and
  `createPDFFile` with `setupPlotPagePDF` (one file; title from the root title block; per-page author and subject metadata;
  page names "Root" or the top-level sheet name; parent pages for the outline).
- `geom/rtree.rs` is N-dimensional (the screen tree uses 3: type, x, y) with `Remove` and the iterator order.
- CLI: `kelvin sch export svg|ps|dxf|pdf` runs the job (`crates/cli/src/cli/mod.rs::run`). HPGL returns ERR_ARGS with KiCad's
  message.
- `xtask/src/plot.rs`: `cargo xtask plot-compare [format] [variant] [prefix]` for svg, ps, dxf, pdf.
- Text and text-box hyperlinks in PDF. Labels and sheet pins set their pen width in both plot passes, as KiCad does.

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

SVG at 5fd0877 (after the base64 fix): Equal 37, Pixels 2, Outline 7, Order 106, Different 0. `Pixels`: every element equal
except embedded PNGs whose decoded pixels are equal (interf_u, v_i_sources). `Outline`: only outline-font glyph paths differ, by
numbers only (all 7 in cm5; largest coordinate difference 0.0103 to 0.0135 mm). KiCad's `base64::encode` writes no `=` padding;
Kelvin now does the same, which moved the jetson, tiny_tapeout and vme-fpga image pages from `Different` to `Order`.

Netlist gate after the load-order change (at c4bb3df + visibility fix): `netlist-compare kicadsexpr` 227 equal, 12 different,
2 KiCad failed (241). On `dev` it was 209 equal, 30 different. Remaining 12: 8 legacy Spice fields (`MigrateSimModels`, not
ported: issue13112, issue13431, issue13591, legacy_laser_driver, legacy_pot, legacy_rectifier, legacy_sallen_key,
legacy_sources), 3 multi-unit `tstamps` orders (jetson, vme-wren, complex_hierarchy_shared), 1 group member order
(nested_groups: `SCH_GROUP::GetItems()` is a `std::unordered_set` of pointers, so the order follows heap addresses and is not
reproducible). `sch-roundtrip`: 689 identical, 0 different.

## Remaining

- PDF gate in `xtask/src/plot.rs`: object structure and decompressed streams; normalise `/Length`, xref offsets, CreationDate.
  Oracle: `gen.sh pdf nosheet demos/`.
- Re-measure DXF after the handle fix; investigate DXF `Different`.
- R-tree order: remaining causes of `Order` (load-time bounding boxes of fields that resolve through the current sheet,
  `RecomputeIntersheetRefs` re-inserting root global labels, `RecalculateConnections( GLOBAL_CLEANUP )` wire merges and
  junctions). Any bounding-box mismatch changes the tree shape.
- PDF hooks still missing: the intersheet-references field menu (needs `RecomputeIntersheetRefs`), wire, bus and label net
  menus (need the connection graph in the plot context; all 23 PDF `Streams` files differ only by these).
- Hop-overs, hatch fills, the local power icon, operating-point and net-name text variables, embedded fonts.
- `sym export svg` (10 most-used stock libraries). KiCad's plot unit tests. A Gerber oracle comes with the board-plot stream.
- Default and B&W variants per format; a PNG pixel class; an outline-font class with the largest coordinate difference.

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
