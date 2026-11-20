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
- The plot job loads through `sch::eeschema_helpers::load_schematic` (the `LoadSchematic` fix-ups, `RepairPageNumbers`) and
  builds each plot function's `sheetList` (`job.rs::sheet_list`): `SortByHierarchicalPageNumbers` for PDF; page order for SVG,
  PS and DXF; without `plot_all` (that is, with `--pages`) SVG, PS and DXF plot only the current sheet, the first top-level
  sheet, as `kicad-cli` does.
- Text and text-box hyperlinks in PDF. Labels and sheet pins set their pen width in both plot passes, as KiCad does.

## Gate numbers

These numbers and the list "Remaining" below are from the first stream. They are out of date: the plot order, the PNG bytes and the hop-overs are solved; the current numbers are in "Remaining (plot-2)" and in the last section of this file.

`demos/` (34 roots), `nosheet` variant, at 8c08b17. SVG, PS and DXF count pages (152); PDF counts files (one per root).

| Format | Equal | Pixels | Outline | Streams | Order | Different |
| --- | --- | --- | --- | --- | --- | --- |
| SVG | 40 | 2 | 7 | - | 103 | 0 |
| PS | 42 | - | - | - | 103 | 7 |
| DXF | 42 | - | - | - | 72 | 38 |
| PDF | 0 | - | - | 23 | - | 11 |

The 7 PS `Different` pages are the 7 cm5 outline-font pages (PS has no outline class). The 38 DXF `Different` pages differ in
the layer of some entities: DXF picks the layer from the current colour, so a changed plot order changes it (vme-wren 13,
jetson 11, cm5 7, royalblue 4, tiny_tapeout 2, openair 1). The 11 PDF `Different` files are the 10 roots with SVG `Order`
pages and cm5. So every non-equal page reduces to plot order, outline fonts, or the PDF net menus.

Classes: `Equal` after dropping CR, date, version and path lines; `Order`: the same multiset of drawing elements in another
order; `Different`: element counts only in KiCad / only in Kelvin and the first differing line.

PDF comparison: each object in file order with its stream inflated (miniz), stream-length objects masked, `/CreationDate`
masked, cross-reference table and trailer dropped. `Equal` needs the whole dump equal. `Streams`: every inflated stream (page
contents, Type3 glyph procedures, images) equal in order, while annotation objects differ. All 23 `Streams` files differ only
by the wire and label net menus (`Net = ...`, `Resolved netclass = ...`), which need connectivity.

`Pixels`: every element equal
except embedded PNGs whose decoded pixels are equal (interf_u, v_i_sources). `Outline`: only outline-font glyph paths differ, by
numbers only (all 7 in cm5; largest coordinate difference 0.0103 to 0.0135 mm). KiCad's `base64::encode` writes no `=` padding;
Kelvin now does the same, which moved the jetson, tiny_tapeout and vme-fpga image pages from `Different` to `Order`. Loading
through `eeschema_helpers::load_schematic` (with `RepairPageNumbers`) fixed the cm5 PCIe-M2 and two vme-wren page numbers.

Netlist gate after the load-order change (at c4bb3df + visibility fix): `netlist-compare kicadsexpr` 227 equal, 12 different,
2 KiCad failed (241). On `dev` it was 209 equal, 30 different. Remaining 12: 8 legacy Spice fields (`MigrateSimModels`, not
ported: issue13112, issue13431, issue13591, legacy_laser_driver, legacy_pot, legacy_rectifier, legacy_sallen_key,
legacy_sources), 3 multi-unit `tstamps` orders (jetson, vme-wren, complex_hierarchy_shared), 1 group member order
(nested_groups: `SCH_GROUP::GetItems()` is a `std::unordered_set` of pointers, so the order follows heap addresses and is not
reproducible). `sch-roundtrip`: 689 identical, 0 different.

## Remaining

- Plot order (`Order`: SVG 103 pages, PS 103, DXF 72 plus the 38 DXF layer pages, all 10 PDF files of those roots): the
  R-tree that KiCad iterates has another shape. By root (SVG pages): vme-wren 62, jetson 15, video 7, royalblue 5,
  multichannel 4, openair 3, complex_hierarchy 2, kit-dev-coldfire 2, tiny_tapeout 2, pic_programmer 1.
  Evidence so far:
  - The cause is not yet found. Checked against KiCad and matching: `UpdateAllScreenReferences` (snapshot, then symbols
    re-inserted; global-label intersheet refs re-insert nothing because `Remove` of a field fails; shapes only update hatching),
    the plotter loop (`SetCurrentSheet`, `UpdateAllScreenReferences`, `SetSheetNumberAndCount`), `SCHEMATIC::CleanUp` (no
    holder in `kicad-cli`, so nothing leaves the tree), `RecomputeIntersheetRefs` (only with `intersheets_ref_show`, false in
    every demo), the connection graph (appends markers only in ERC), and the hierarchical- and local-label body boxes.
  - A small single-use example: vme-wren `slow_gpio` (27 symbols, 38 hierarchical labels, 11 labels, 5 junctions, 80 wires,
    a text box, a no-connect). Its first plotted symbol already differs, so the tree shape differs before plotting.
  - vme-wren and jetson, the two largest `Order` roots, share project settings that the passing demos lack
    (`label_size_ratio` 0.375, no `default_wire_thickness`, `default_bus_thickness` or `default_junction_size` keys). KiCad 10
    does not read the missing keys; the label ratio only affects global labels, which `slow_gpio` has none of.
  - The netlist gives KiCad's load-time order directly: in vme-wren only one line differs, the unit order of the 4-unit
    TYCO_2149027-1 on `pcie_connector` (KiCad: ea490052, ca3c9517, ff998a25 as extra units; Kelvin swaps the first two), while
    the `pcie_connector` SVG page is `Equal`. A tool that dumps Kelvin's tree per step, compared on such a small screen,
    is the next step.
- Outline fonts (7 cm5 pages): glyph coordinates differ by up to 0.0135 mm; the outline-font stream owns the glyph outlines.
- PDF net menus (all 23 `Streams` files): the wire, bus and label menus need the connection graph in the plot context.
- The intersheet-references field menu (needs `RecomputeIntersheetRefs`; intersheet refs are hidden in the demos).
- Hop-overs and hatch fills: not ported. If ported, the geometry goes into shared code under `crates/engine/src/sch/`, so
  that the canvas scene can call it. The local power icon, operating-point and net-name text variables, embedded fonts.
- `sym export svg` (10 most-used stock libraries). KiCad's plot unit tests. A Gerber oracle comes with the board-plot stream
  (the Gerber plotter is ported, with unit tests).
- Default and B&W variants per format.

## Oracle

`D:/kelvin/oracle/plot/gen.sh <format> <variant> [prefix]` runs `kicad-cli sch export` on a private mirror of each project root
schematic (192 roots listed in `D:/kelvin/oracle/plot_roots.txt`; 34 under `demos`). Output:
`D:/kelvin/oracle/plot/<variant>/<format>/<dir>/<stem>/`, with `.status` (exit code), `.log`, `.done`. Variants: `default`,
`bw` (`--black-and-white`), `nosheet` (`--exclude-drawing-sheet`). Done: SVG default (192 roots, 190 OK, 2 exit 3); SVG, PS,
DXF nosheet (demos). Kelvin output goes to `D:/kelvin/plot-out/<variant>/<format>/...`.

Since 2026-11-19 `gen.sh` also copies `*.lib` and `*.mod` files: `MigrateSimModels` reads the SPICE library that a
legacy `Spice_Lib_File` field names, and without it KiCad writes a raw SPICE model (`Sim.Device = SPICE`). The seven
roots with such fields were plotted again (see "Output lane, round 1: text box cache"). The mirror holds only the
root's directory, so `shared_by_multiple_projects/project_b`, whose sheet is `../project_a/project_a.kicad_sch`, was
plotted again by hand from a copy of both project directories. The replaced oracle entries are in
`D:/kelvin/oracle/plot-2/old-spice-lib/`.

## Decisions

- Plotters write into `PlotterBase.out`; the caller writes the file. The PDF plotter's `base.out` is the current stream; the
  file is `PdfPlotter.output`.
- Connectivity input: until `sch-connectivity` (branch `t3/schematic-connectivity-netlists`) merges, every wire, bus, junction
  and bus entry uses the project's `Default` net class, and PDF menus have no Net or netclass entries.
- Plot order: KiCad iterates `EE_RTREE`. `tree.rs` replays the parser inserts, both `UpdateLocalLibSymbolLinks` passes,
  `UpdateAllScreenReferences` per sheet, and the plotter's updates. A removal tries the item's current box, then the whole tree.
- Symbol field positions: the file stores `GetPosition()`; the text position is the inverse symbol transform of it.
- Bitmaps: solved (lane `output`, 2026-11-19). `png.rs` writes what wxImage's PNG handler writes: IHDR, `sBIT` (8 per channel), `pHYs` when the source had one (wx stores the resolution in cm, so the value is cut to a multiple of 100 pixels per metre), IDAT chunks of 8,192 bytes, IEND. libpng's adaptive filter (`png_write_find_filter`: the filter with the smallest sum of absolute values, the earlier one on a tie, first row against a zero row) chooses the filter of each row, and `zlib.rs` and `zlib_trees.rs` are a port of zlib 1.3.1 `deflate_slow` and `trees.c` at level 6 with `Z_FILTERED`, memory level 8 and the window of `png_deflate_claim` (15 bits, fewer for at most 16,384 bytes of rows). The settings were found by recompressing the decoded rows of KiCad's PNG with KiCad's own `zlib1.dll` (1.3.1): only level 6, `Z_FILTERED`, memLevel 8 gives the same 36,734 bytes; Python's zlib is zlib-ng and does not. Unit test `plot::zlib::tests` holds seven streams of `zlib1.dll`. Gate: `plot-compare svg` 433 pages equal, 0 `Pixels` (was 411 equal and 22 `Pixels`); `cli-jobs-compare "sch export svg"` 30 equal (was 28). The earlier decision to leave the bytes unequal is withdrawn.
- Plot order in a jobset: a jobset run keeps one loaded schematic, so each plot starts from the tree that the earlier
  plots left (`ExportSchPlot::earlier_plots`, `ScreenTree::at_plot`: each earlier plot updates the references of its
  sheets, then `restoreEnvironment` those of the root). Not modelled: other schematic jobs of the run (ERC, netlist, BOM)
  that may re-insert items before a plot; no gate case has one.
- Times: the PS `ctime` and the PDF CreationDate are in UTC.
- Not ported: DXF sketch mode; the PS image mask; PDF outline-font embedding and its phantom text (outline text draws nothing in
  PDF); the PDF `@{` expression evaluator; image mask and background handling in PDF.
- PDF JavaScript string escaping works on code points, not UTF-16 units.

## KiCad surprises

- `DefaultTransform` is the identity (`libs/kimath/src/transform.cpp`); pin layout boxes use it.
- Library pins are always dangling, so a symbol's bounding box includes a 15 mil circle at each pin end; this decides which
  symbols `SCH_SCREEN::Plot` plots twice.
- MSVC evaluates function arguments right to left: in the DXF BLOCKS section, ENDBLK gets the handle before BLOCK's.

# Stream `plot-2`

Branch `t3/plot-item-order`. Build directory `D:/kelvin/target-plot-2`. Build `-p kelvin-engine -p kelvin-cli -p xtask -j 4`.
Reduction scripts (Python, outside the repo): `D:/kelvin/oracle/plot-2/tools/` (`sexp.py` splits a `.kicad_sch` into
top-level blocks, `run.py` plots with both tools and classifies, `reduce.py` runs ddmin over the items of a child sheet).

## Part 1: the item order

- Tool: `cargo xtask plot-order <root.kicad_sch> <kicad page.svg>` prints, per item type, Kelvin's plot order beside
  KiCad's (read back from the SVG: the first element of the item's foreground pass that occurs once in KiCad's file) and
  the first index where they differ. `sch::plot::plot_order` exposes the collection and sort of `SCH_SCREEN::Plot`.
- Measured: `slow_gpio` as a one-sheet project plots `Equal`. As the child of a root that holds only its sheet (root UUID
  and sheet UUID kept, so the symbol instances resolve), it plots `Order`. So the difference needs the instance data.
- Checked by reading: `SCH_SCREEN::Plot` uses `std::sort`, not a stable sort; the port already runs a port of MSVC's
  `std::sort` (`geom/stl_sort.rs`), which matches MSVC 14.44 `_Sort_unchecked`, `_Partition_by_median_guess_unchecked`,
  `_Insertion_sort_unchecked` and the heap functions. `thirdparty/rtree` Insert, split, `PickBranch`, the spherical volume
  in `double`, `RemoveRect` with its re-insert stack, and the iterator match the port. `SCH_SYMBOL_T` is 70 in KiCad 10.0.8;
  Kelvin used 80, a constant shift of the type axis that cannot change the tree. Now 70 (`SCH_SHAPE_T` 51 + type rank).
- Reduction: ddmin over the 163 items of `slow_gpio` (63 runs of both tools) leaves 10 symbols that still plot `Order`;
  removing any one of them gives `Equal`. Files: `D:/kelvin/oracle/plot-2/red1/` (root with only the `slow_gpio` sheet,
  child with 10 symbols: 6 `power:GND`, 1 `vme-wren:P3V3`, C278, IC51 `SN74LV595ARGYR`, R460). With one item type the
  `std::sort` keeps the tree order, so the tree itself differed: `plot-order` showed symbols #5 (IC51) and #8 (a GND)
  swapped at index 6.
- Cause: `ScreenTree::update_all_screen_references` computed each re-inserted symbol's box with the context of the
  *current* sheet. `LoadSchematic` runs `UpdateAllScreenReferences` for every sheet while the root is the current sheet,
  and `PlotContext::lib_symbol` looks the library symbol up in the current sheet's screen. A symbol on a child screen whose
  library symbol the root screen lacks (C278, IC51, R460 here; the GND symbols are also on the root) got the dummy body
  (`LIB_SYMBOL::GetDummy()`, 400 mil square and `??`) instead of its own. In KiCad the body comes from the symbol's
  `m_part`, which does not depend on the current sheet. Only the reference field depends on it: `SetText` clears the
  field's box cache, and `SCH_FIELD::GetShownText` resolves `GetRef( CurrentSheet )`, which for a symbol of another sheet
  finds no instance and returns the field text that `UpdateAllScreenReferences` just set. The trace of the 10-symbol file
  showed the three dummy boxes in that step. A one-sheet project has the root as its only sheet, so it was not affected.
- Fix (`sch/tree.rs`): the body box uses the sheet's own context; the instances are kept only when that sheet is the
  current sheet, so the reference resolves to the field text otherwise. Both the 10-symbol pair and the full two-sheet
  `slow_gpio` now plot `Equal`; vme-wren went from 62 `Order` pages to 0 (13 left pages differ only in junction colour).
- `plot-compare` classes: `Order` hid colour changes, because it dropped the style lines. Now each element carries the
  state it is drawn in (SVG group style; PS `setrgbcolor`, `setlinewidth`, dash; PDF `rg`, `RG`, `w`, `d`). `Order`: the
  same shapes in the same states in another order. `Style` (new): the same shapes, some in another state (a colour or
  width difference, or a reorder that changes the state an item inherits). `Different`: other shapes, as before.

### Part 1 gate numbers

`plot-compare <format> nosheet demos` (34 roots; SVG, PS, DXF count 152 pages, PDF counts 34 files), with the new
classes. "Before": the base behaviour of `tree.rs` (0c7aedd) with the new `plot-compare`. "After": the fix (f1d6ed9),
before the connection graph was added to the plot.

| Format | | Equal | Pixels | Outline | Streams | Order | Style | Different |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| SVG | before | 40 | 2 | 7 | - | 5 | 98 | 0 |
| SVG | after | 108 | 6 | 7 | - | 0 | 31 | 0 |
| PS | before | 42 | - | - | - | 72 | 31 | 7 |
| PS | after | 114 | - | - | - | 0 | 31 | 7 |
| DXF | before | 42 | - | - | - | 72 | - | 38 |
| DXF | after | 114 | - | - | - | 0 | - | 38 |
| PDF | before | 0 | - | - | 23 | - | - | 11 |
| PDF | after | 0 | - | - | 28 | - | - | 6 |

With the old classes (no `Style`), "before" equals the plot stream's table (SVG `Order` 103 = 5 + 98). `Order` is 0 in
every format after the fix. The 31 SVG and PS `Style` pages and the 38 DXF `Different` pages differ in the colour of
bus junctions and bus labels (DXF picks the layer by colour); the 7 PS `Different` pages are the cm5 outline-font pages.

## Part 2

### Connection graph in the plot (a21012e)

`sch::plot::nets::plot_connectivity` builds the connection graph once per plot (`ConnectionGraph::recalculate` with the
bus aliases, rule areas and net classes, as the netlist does) and gives each item on each sheet its net name, bus
members, `GetEffectiveNetClass()` (composite classes as `makeEffectiveNetclass` builds them, the name as
`GetHumanReadableName`) and the bus-junction flag. Used by: wire, bus and junction colour, width and dash; the label
layer (`LAYER_BUS` for a label on a bus); the PDF menus of wires (`Net`, `Resolved netclass`), buses (the members), labels
and sheet pins without a hierarchical link. `plot-compare nosheet demos` with it:

| Format | Equal | Pixels | Outline | Streams | Order | Style | Different |
| --- | --- | --- | --- | --- | --- | --- | --- |
| SVG | 125 | 20 | 7 | - | 0 | 0 | 0 |
| PS | 145 | - | - | - | 0 | 0 | 7 |
| DXF | 145 | - | - | - | 0 | 0 | 7 |
| PDF | 18 | - | - | 14 | - | - | 2 |

`Pixels` (the same images, other PNG bytes) rose from 6 to 20: 14 jetson pages were `Style` and are equal apart from their
images now. The 7 pages left in SVG, PS and DXF are the cm5 pages, which also plot some items in another order (seen in
the line diff; `Outline` is decided before order, so the class hides it).

Shared-file edits outside the owned paths: `sch/connectivity/netclass.rs` (`effective_constituents`, the list that
`effective_name` joins), `sch/netlist/mod.rs` (`new_design` split out of `with_netlist`; `bus_aliases`,
`DEFAULT_WIRE_WIDTH` and `DEFAULT_BUS_WIDTH` made public), `project/env_vars.rs` (the stock directories end with a
separator, as `PATHS::GetStockSymbolsPath` returns them with `GetPathWithSep`).

### Outline fonts and hinting (early note for the board-plot stream)

The 7 cm5 pages use the face "Avenir Black", which is not installed; the fontconfig fallback is
`C:/Windows/Fonts/NotoSans-Bold.ttf`. That file is hinted: `fpgm` 1972 bytes, `prep` 683, `cvt ` 274,
`maxSizeOfInstructions` 843, and `head` flag 3 (integer ppem). KiCad loads glyphs with `FT_LOAD_NO_BITMAP` only, so
FreeType runs the TrueType interpreter (v40 by default: vertical moves only) at `faceSize()` = 16 × 64 × 1.4 = 1433
(1/64 pt) and 1152 dpi, that is 358 ppem after the integer-ppem rounding that the port already does. One pixel is 1/358
em: 10 to 20 µm at the cm5 text sizes, which matches the residual (largest 0.0135 mm). The text boxes that the R-tree and
the layout use come from the ascender, descender and HarfBuzz advances, not from the hinted outline, so hinting cannot
change the item order. The font stream reached the same cause (`docs/progress/font.md` on the board-plot branch).

Done (ffcb66f): `font/outline.rs` draws glyphs with `skrifa` 0.44 (already in `Cargo.lock` through Rune; MIT or
Apache-2.0) and `HintingOptions::default()` (`AutoFallback`, smooth normal), which runs the TrueType interpreter for a
hinted font and the autohinter for a font without instructions, as FreeType does. The size is the `ppem` of the char size
(`FT_Set_Char_Size` at 1152 dpi), and skrifa rounds it for `FORCE_INTEGER_PPEM` as FreeType does. One `HintingInstance`
per face and size (normal and super/subscript) is cached in the font. Outline residual on the cm5 pages after it: 0.

### The cm5 item order (01b3e59)

Cause: `SCH_IO_KICAD_SEXPR_PARSER` keeps a text's face name unresolved (`SetUnresolvedFontName`), so `Append` inserts
every item into the R-tree with a box measured in the default stroke font. At the end of `ParseSchematic`,
`FixupEmbeddedData` resolves the names (`ResolveFont`, which clears the box cache) and calls `Update( item )` in
`Items()` order for each item whose own text, or a child text (symbol and label fields, sheet fields and pins, table
cells), names a font. Remove and re-insert at the new box changes the tree shape. Kelvin measured with the resolved font
from the first insert, so its tree differed on the cm5 sheets, which use "Avenir Black". `ScreenTree::at_load` now
inserts the parsed form (font names cleared), runs the first `UpdateLocalLibSymbolLinks`, then the `FixupEmbeddedData`
re-inserts, then the second link and `UpdateAllScreenReferences`. Library symbols resolve their fonts in
`parseLibSymbol`, so the link step that runs before the fix-up sees parsed fields only on the schematic symbol.

### Demo gates after the order fix and hinting (build of 61331ca)

`plot-compare <format> nosheet demos`:

| Format | Equal | Pixels | Outline | Streams | Order | Style | Different |
| --- | --- | --- | --- | --- | --- | --- | --- |
| SVG | 132 | 20 | 0 | - | 0 | 0 | 0 |
| PS | 152 | - | - | - | 0 | 0 | 0 |
| DXF | 152 | - | - | - | 0 | 0 | 0 |
| PDF | 32 | - | - | 0 | - | - | 2 |

PDF: the intersheet-reference menus and the outline group action (214ae2c) closed 13 `Streams` files. The `Streams` file
`generic_opamp_bip.pdf` was a harness fault: the gate ran the xtask binary directly, without the `KICAD_CLI` that
`.cargo/config.toml` sets, so `stock_data_dir()` found no stock directory and `${KICAD7_SYMBOL_DIR}` stayed unexpanded.
`tools/gate.sh` now exports the `[env]` values. The 2 `Different` files: `CM5_MINIMA_3.pdf` (KiCad embeds the outline
font, see "Not ported") and `vme-wren.pdf` (KiCad writes heap bytes into the stroke-font `ToUnicode` streams, see "Kept
KiCad bugs").

### `sym export svg` (865f333, eabcaed)

`kelvin sym export svg <lib.kicad_sym> -o <dir> [--symbol <name>] [--theme <name>] [--black-and-white]
[--include-hidden-pins] [--include-hidden-fields]` ports `EESCHEMA_JOBS_HANDLER::JobSymExportSvg` and
`doSymExportSvg`. Public API: `sch::plot::sym_export::run_sym_export_svg(&SymExportSvg) -> Result<Vec<PathBuf>,
SymExportError>`. It writes one file per unit and body style, named `<name>_unit<N>[_demorgan|_<body style>].svg`
(`*?\/:"<>|` become spaces). Shared code it added: `SymbolLib::flatten` (`LIB_SYMBOL::Flatten`), `sch::bbox::lib_unit_bbox`
(`LIB_SYMBOL::GetUnitBoundingBox` with `aIgnoreLabelsOnInvisiblePins`), pin boxes with names and numbers
(`PIN_LAYOUT_CACHE::GetPinBoundingBox`), and `PlotContext::lib_text_shown_text` (a library text with no schematic
resolves through `LIB_SYMBOL::ResolveTextVar`). Pins of type `no_connect` and `not_internally_connected` get no
dangling circle in the box (`SCH_PIN::IsDangling`).

Gate: `cargo xtask sym-compare <variant>` plots the 44 symbol libraries of the corpus (list:
`D:/kelvin/oracle/sym_libs.txt`) and compares with `kicad-cli sym export svg` output under
`D:/kelvin/oracle/sym-<variant>/`. Variants: `default`, `hidden` (both `--include-hidden-*`), `bw`. Before the NC pin and
library text fixes: default 1732 Equal, 2 Different (`TEST_STACKED`: dangling circle on an NC pin; `MOLEX_PICOBLADE`:
`${LOCATION}` not resolved). After them (build of f3c1ca8): default 1734 Equal, hidden 1734 Equal, bw 1734 Equal, 0 KiCad
or Kelvin failures.

### KiCad plot unit tests (aba7833)

`crates/engine/tests/plot_unit.rs` ports `test_pdf_circle_plot.cpp` (6 cases), the two dash cases of
`test_pdf_unicode_plot.cpp`, `test_dxf_plotter.cpp` (R2000 handles and table skeleton), `test_issue24760_plot_page_numbers`
and the file cases of `test_issue25198_multi_top_level_plot`. The tests that need `KELVIN_REF` skip without it.

### PDF outline-font embedding (f3c1ca8)

`plot/pdf_outline_font.rs` ports `pdf_outline_font.cpp`: one subset per font, italic and bold request; glyphs shaped with
rustybuzz (`MONOTONE_GRAPHEMES`, the default), CIDs from 1 in first-use order, `/W`, `ToUnicode` and `CIDToGIDMap`.
`PdfPlotter::render_word` writes the outline branch of `renderWord` (baseline adjustment, synthetic italic shear and
`% syn-italic` comment, synthetic bold widening). `emit_outline_fonts` writes the TrueType file, the CID map, the CMap,
`FontDescriptor`, `CIDFontType2` and `Type0` before the stroke fonts; the font dictionary lists outline subsets first. A
font whose `OS/2 fsType` forbids embedding takes the phantom-text branch of `PDF_PLOTTER::Text` (invisible `/KicadFont`
text per word, then `PLOTTER::Text`). `font/outline.rs` gained `face()`, `is_bold()`, `is_italic()`, `is_fake_italic()`,
`face_is_bold()`, `face_is_italic()` (FreeType `style_flags` from `fsSelection`, else `macStyle`) and
`get_embedding_permission()`. Result: `CM5_MINIMA_3.pdf` is `Equal` (one subset `AAAAAA+Avenir-Black` over
`NotoSans-Bold.ttf`, 24 glyphs, the `/W` widths and the descriptor values as KiCad writes them).

Decision: KiCad keys and orders the subsets by the `OUTLINE_FONT*` pointer, then italic, then bold. The pointer order of
two fonts follows heap addresses, so the port orders fonts by first use and keeps the italic and bold order within a font.
The corpus has one outline font, so the choice does not show in a gate.

### Drawing-sheet and net-class fixes (e443e31)

The `default` variant (with the drawing sheet) on all 192 roots, at f3c1ca8: SVG 3 Equal, 420 Different, 4 Kelvin failed.
Three causes:

- `${SHEETPATH}` and the title block's `Sheet:` line: `SCH_SHEET_PATH::PathHumanReadable()` defaults to the short root
  name (`/HDMI/`), and adds the top-level sheet's name only when the schematic has more than one. Kelvin wrote the root
  file stem (`CM5_MINIMA_3/HDMI/`). 403 of the 420 pages.
- A net class that the project file stores without `wire_width` or `bus_width` (net settings version 0, as in
  `test_global_promotion`, `complex_hierarchy`, `video`): `readNetClass` builds it without defaults, so `GetWireWidth()`
  is -1. KiCad plots those wires with no stroke and sizes the junction from it (`GetJunctionSize` gives 1, radius 1 IU).
  Kelvin used 6 and 12 mils.
- A drawing-sheet file that does not exist (4 roots: `issue18092`, `issue19951`, `issue22938`, `issue14494`):
  `FILENAME_RESOLVER::ResolvePath` returns an empty name, and `LoadDrawingSheet( "" )` loads the default layout without an
  error, so kicad-cli exits 0. Kelvin reported an error and exited 2.

### The `vme-wren.pdf` oracle was corrupt

The KiCad oracle `nosheet/pdf/demos/vme-wren/vme-wren/vme-wren.pdf` held binary bytes, which began with a zlib header
(`0x78`), in place of the stroke-font `ToUnicode` CMaps. The garbage had the same length as the CMap that
`PDF_STROKE_FONT_SUBSET::BuildToUnicodeCMap` writes. A second `kicad-cli` run on a private copy (14:22) writes the CMap,
and its inflated streams differ from the first run only there. So another process wrote into the temporary work file of
`startPdfStream` during the first run. Every stream shared `TMP=D:/kelvin/tmp` then, and other streams ran `kicad-cli`
at the same time. The bad file is kept as `vme-wren.pdf.tempfile-collision`, and the oracle is now the second run. The
oracle scripts (`tools/gen.sh`, `tools/gensym.sh`) now use their own `TMP=D:/kelvin/tmp/plot-2-oracle`. This is not a KiCad
bug, so the earlier "Kept KiCad bugs" entry for it is withdrawn.

### Kept KiCad behaviour (plot-2)

- PDF bookmarks: `PDF_PLOTTER::ClosePage` reassigns `actionHandle` inside the bookmark loop, so the second and later group
  nodes of a page ("Symbols", "Labels", ...) jump to the last bookmark of the group before them, not to the page
  (`PDF_plotter.cpp` 1146 to 1164). The port does the same (214ae2c).
- Outline-font `/W` widths: `EnsureGlyph` loads with `FT_LOAD_NO_SCALE`, so `advance.x` is in font units, but it is still
  divided by 64 as if it were 26.6; `BuildWidthsArray` then divides by `0.0072 * 2.25`. The port computes
  `lrint( hmtx / 64 * 1000 / units_per_em / 0.0162 )` the same way.
- Outline-font subsets are keyed by the font pointer (see the decision under "PDF outline-font embedding").

### Sheet DNP cross and local power icon (3cdea26)

- `SCH_SHEET::Plot` draws the DNP cross of `SCH_SYMBOL::PlotDNP` over the sheet body, widened toward
  `GetBoundingBox`. `sch::plot::symbol::plot_dnp_cross` holds the cross for both; `sch::bbox::sheet_body_bbox` is the
  body box that `sheet_bbox` now starts from.
- `PlotLocalPowerIconShape` and `BuildLocalPowerIconShape`: after a visible value field of a symbol for which
  `IsSymbolLikePowerLocalLabel` holds (local power, one pin, of type power input), both the symbol plot and the second
  plot of overlapping symbols draw three Bézier curves and a filled circle. The shapes store `VECTOR2I`, so the points
  truncate. The line width is `size / 10` truncated. The circle radius is `size / 15` truncated, at least 1.
- Result: `issue22938` (5 pages) and `test_issue24663_sheet_dnp` (2 pages) plot `Equal` in SVG. Both were `Different`.

### Gates at 3cdea26 (handoff state)

Build: release `xtask` and `kelvin` of 3cdea26 (`D:/kelvin/oracle/plot-2/xtask-g3.exe`). Outputs:
`D:/kelvin/oracle/plot-2/gates/g3-*.txt`. Script: `D:/kelvin/oracle/plot-2/tools/gate-order.sh <exe> <tag>`.

`plot-compare <format> <variant> demos` (34 roots; SVG, PS and DXF count 152 pages, PDF counts 34 files):

| Format | Variant | Equal | Pixels | Outline | Streams | Order | Style | Different |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| SVG | default | 132 | 20 | 0 | - | 0 | 0 | 0 |
| SVG | nosheet | 132 | 20 | 0 | - | 0 | 0 | 0 |
| PS | default | 152 | - | - | - | 0 | 0 | 0 |
| PS | nosheet | 152 | - | - | - | 0 | 0 | 0 |
| DXF | default | 152 | - | - | - | 0 | - | 0 |
| DXF | nosheet | 152 | - | - | - | 0 | - | 0 |
| PDF | default | 34 | - | - | 0 | - | - | 0 |
| PDF | nosheet | 34 | - | - | 0 | - | - | 0 |
| SVG | bw | 132 | 20 | 0 | - | 0 | 0 | 0 |
| SVG | nobg | 132 | 20 | 0 | - | 0 | 0 | 0 |
| SVG | classic | 132 | 20 | 0 | - | 0 | 0 | 0 |
| SVG | pages | 30 | 4 | 0 | - | 0 | 0 | 0 |
| SVG | hopover | 50 | 1 | 0 | - | 0 | 0 | 101 |

Before (0c7aedd, `nosheet`, the same classes): SVG 40 Equal, 2 Pixels, 7 Outline, 5 Order, 98 Style; PS 42 Equal, 72
Order, 31 Style, 7 Different; DXF 42 Equal, 72 Order, 38 Different; PDF 23 Streams, 11 Different. The `default` variant
before the drawing-sheet fixes (f3c1ca8, SVG on all 192 roots): 3 Equal, 420 Different, 4 Kelvin failed. `Pixels`: the
same elements, and embedded PNGs with equal decoded pixels but other bytes. `hopover`: hop-overs are not ported.

`plot-compare <format> default qa/data/eeschema` (113 roots; 228 pages, 113 PDF files):

| Format | Build | Equal | Streams | Order | Style | Different |
| --- | --- | --- | --- | --- | --- | --- |
| SVG | a6b27e1 | 196 | - | 5 | 14 | 13 |
| SVG | 3cdea26 | 199 | - | 5 | 14 | 10 |
| PS | a6b27e1 | 196 | - | 19 | - | 13 |
| PS | 3cdea26 | 199 | - | 19 | - | 10 |
| DXF | a6b27e1 | 196 | - | 19 | - | 13 |
| DXF | 3cdea26 | 199 | - | 19 | - | 10 |
| PDF | a6b27e1 | 90 | 3 | - | - | 20 |
| PDF | 3cdea26 | 92 | 3 | - | - | 18 |

PS and DXF have no `Style` class: their 19 `Order` pages are the 5 SVG `Order` pages and the 14 SVG `Style` pages.

`netlist-compare` (241 roots; 2 KiCad failures, `qa/data/pcbnew/issue24543` and `issue24544`):

| Format | Equal | Different | Before (equal / different) |
| --- | --- | --- | --- |
| kicadsexpr | 230 | 9 | 227 / 12 |
| kicadxml | 231 | 8 | 210 / 29 |
| orcadpcb2 | 237 | 2 | 238 / 1 |
| cadstar | 238 | 1 | 238 / 1 |
| pads | 238 | 1 | 238 / 1 |
| allegro | 234 | 5 | 234 / 5 |
| pythonbom | 231 | 8 | 210 / 29 |
| spice, spicemodel | 0 | 0 (235 Kelvin failed, 6 KiCad failed) | not ported |

The three unit-order differences (jetson, vme-wren, complex_hierarchy_shared) are closed. The orcadpcb2 fall is
`test_multiunit_reannotate_5`: Kelvin writes `unconnected-(U2-Pad1)`, KiCad writes `unconnected-(U2-Pad1)_1`. Every saved
build from the base 0c7aedd to 3cdea26 writes the same file. The orcadpcb2 oracle files are dated 2026-11-17 03:42, after
the "before" count. So the oracle changed, not the port. The cause of the suffix is not analysed.

`sch-roundtrip`: 689 identical, 0 different, 0 errors (2 rejected as newer than KiCad 10).
`cargo test -p kelvin-engine -p kelvin-cli -p xtask -j 4`: 698 passed, 0 failed.

### Merge of `dev` with ERC pass 2 (012f5b5)

Text conflicts: `sch/netlist/mod.rs` keeps `dev`'s `with_netlist( file, use_netlist )` and `load_trees`, and this
branch's `new_design`. `load_item_orders( loaded )` (the `Items()` order of each screen, file order for a screen that
no sheet shows) feeds the fourth argument of `ConnectionGraph::recalculate` in `Netlist::new` and in
`sch::plot::nets::plot_connectivity`. The `sym export svg` arm of `cli::run` returns `Ok( EXIT_OK )`.

Cause of the 13 ERC test failures after the merge: `sch/erc/screens.rs` had its own `KICAD_T` constants
(`SCH_MARKER_T` 66, `SCH_LINE_T` 71, `SCH_LABEL_T` 75, `SCH_SYMBOL_T` 80, `SCH_SHEET_T` 83, ...). They matched the old
Kelvin type axis, which started `SCH_SHAPE_T` at 61. This branch moved the axis to KiCad 10.0.8's values
(`SCH_SHAPE_T` 51, `SCH_MARKER_T` 56, `SCH_SYMBOL_T` 70), so every ERC walk selected another type:

- `Items().OfType( SCH_MARKER_T )` (66) returned the global labels. Their indices are below the item count, so
  `Screens::into_markers` subtracted with overflow.
- `OfType( SCH_SYMBOL_T )` (80), `SCH_SHEET_T` (83) and `SCH_LABEL_T` (75) returned nothing, and `SCH_LINE_T` (71)
  returned the groups. So the unit, ground-pin, footprint-filter, driver and label checks counted wrong.

Fix: the schematic `KICAD_T` values live once in `sch/bbox.rs`, beside `kicad_type`. `erc/screens.rs` re-exports them,
and `sch/tree.rs` imports `SCH_SYMBOL_T`. A uniform shift of the type axis leaves every extent and volume of the tree
the same, so the tree shapes of `dev` and of the plot do not change.

Gates on 012f5b5:

- `cargo test -p kelvin-engine -p kelvin-render -p kelvin-cli -p xtask -j 4`: 756 passed, 0 failed (engine library
  702, ERC tests 28).
- `plot-compare <format> default demos`: SVG 132 Equal, 20 Pixels; PS 152 Equal; DXF 152 Equal; PDF 34 Equal. 0
  `Order`, 0 `Style`, 0 `Different` in every format.
- `erc-compare`: equal 357, equal apart from KiCad's pointer order 56, different 9, kelvin failed 0, oracle unreadable
  0, no oracle 2. On `dev`: 357, 55, 10. `demos/vme-wren/vme-wren` moved to pointer order: its `label_multiple_wires`
  difference (`Overlapping( SCH_LINE_T, pt )` order) closed with this branch's tree. The 9 left are 8 files on the R-tree
  list of `docs/progress/erc.md` (`fpga-hd-banks`, `fpga-hp-banks`, `test_multiunit_reannotate`,
  `test_multiunit_reannotate_3`, `erc_test_dynamic_power_symbol_subsheet`, `issue17870`, video `graphic` and `rams`),
  and `issue25406`. Counts that differ (kicad / kelvin): `net_not_bus_member` 1355 / 1354, `pin_not_connected` 1536 /
  1533, as on `dev`.
- `netlist-compare kicadsexpr`: equal 238, different 1 (`nested_groups`), kicad failed 2, kelvin failed 0.

### Gates on 36c45a0 (`dev-next` merged: `dev`, properties-2 slice 1, the parity ledger, pcb-io-2)

The `dev-next` merges had no text conflicts and touched no schematic file. Build directory
`C:/kelvin-build/target-plot-2`.

- `cargo test -p kelvin-engine -p kelvin-render -p kelvin-cli -p xtask -j 4`: 775 passed, 0 failed (engine library 721).
- `plot-compare <format> default demos`: SVG 132 Equal, 20 Pixels; PS 152 Equal; DXF 152 Equal; PDF 34 Equal. 0
  `Order`, 0 `Style`, 0 `Different`.
- `netlist-compare kicadsexpr`: equal 238, different 1 (`nested_groups`), kicad failed 2, kelvin failed 0.
- `erc-compare`: ERC_PENDING

### Remaining (plot-2)

- Tree order: solved on `fed5c628` for every qa root (`issue19646`, `video`, `complex_hierarchy`,
  `test_hier_renaming` and the five legacy SPICE roots); see "Output lane, round 1: parse-time boxes in the tree
  replay". The netlist and the plot's connection graph build their trees with `screen_load_trees`, which has no
  parsed-symbol snapshot (next item).
- `legacy_pot` (`Different` in every format): `MigrateSimModel` moves the new `Sim.Params` field to the right of the
  `Sim.Name` field when the model is in a library (`sim_model.cpp` 1831 to 1849: `m_Pos.x` gets the width of the name
  field's box, then the width plus `KiROUND( 1.25 * height )` again, or minus that for a right-justified name).
  `sim/migrate.rs` (lane `schematic`) keeps the position of `Sim.Name`, so the text "k=0.3 r=1k" is plotted 9.05 mm to
  the left. Reported to the orchestrator.
- Netlist: `nested_groups` in `kicadsexpr` (the group member order follows heap addresses). The eight other formats
  are equal on `d44c06cc` (o11 below).
- Hop-overs in the painter (lane `views`): the plot has them since `675b4b9f`; `sch/line_hop.rs` is the shared part.
- Not ported, because no corpus file reaches them: DXF sketch mode, the PS image mask, hatch fills. Unit tests not ported: the stroke and multilingual cases of
  `test_pdf_unicode_plot.cpp` (they need font files that the corpus does not have), `test_gerber_plotter.cpp`
  (board-plot stream), the JSON job test, and the in-memory multi-top-level case of
  `test_issue25198_multi_top_level_plot.cpp`.

### Public API added by plot-2

- `cargo xtask plot-order <root.kicad_sch> <kicad page.svg>`; the `plot-compare` class `Style`; `cargo xtask sym-compare`.
- `sch::plot::plot_order` (the collection and sort of `SCH_SCREEN::Plot`).
- `kelvin sym export svg`; `sch::plot::sym_export::run_sym_export_svg(&SymExportSvg) -> Result<Vec<PathBuf>,
  SymExportError>`; `SymbolLib::flatten`; `sch::bbox::lib_unit_bbox`; `PlotContext::lib_text_shown_text`.
- `plot::pdf_outline_font::{PdfOutlineFontManager, PdfOutlineFontSubset, PdfOutlineFontRun}`;
  `font::outline::EmbeddingPermission`; `OutlineFont::{face, is_bold, is_italic, is_fake_italic, face_is_bold,
  face_is_italic, get_embedding_permission}`; `plot::fmt::shortest`.
- `sch::plot::nets::plot_connectivity` (the connection graph in the plot context).

### Output lane, step 0 (2026-11-18)

The lane `output` merged this branch (`add5a56`). Its last commit was the WIP of the stop of 2026-11-17: this file
only (the measurements of the `RESOLVER` tree order above). Kept as written. `sch/netlist/mod.rs`: `dev`'s
`with_loaded` calls this branch's `new_design`. `font/outline.rs` takes font-hinting's hinting; plot-2's PDF accessors
stay (`docs/progress/font-hinting.md`). The gates of this scope run on the lane head in round 1.

### Output lane, round 1: hop-overs and gates on the lane head (`675b4b9f`)

Hop-overs (`--draw-hop-over`, `m_plotHopOver`):

- `sch/line_hop.rs`: `SCH_LINE::ShouldHopOver`, `BuildWireWithHopShape` (KiCad's point list with the arc flag, sorted
  with the MSVC `std::sort` port), and `wire_pieces`, the walk over that list that `SCH_SCREEN::Plot` and
  `SCH_PAINTER::draw( SCH_LINE )` share. The walk keeps KiCad's zero-length segment at the start of each arc.
- `sch/tree.rs`: `ScreenTree::overlapping( kind, box )` is `EE_RTREE::Overlapping( aType, aRect )` (it replaces
  `overlapping_symbols`). `plot_screen` builds the plot-time tree once and passes it to `plot_order` and to the hop
  branch. The query box is `SCH_LINE::GetBoundingBox` at plot time (`items::line_bbox`, net-class wire width).
- `items::plot_line_with_hops`: segments are copies of the line plotted with a connectivity that holds only the default
  net class (KiCad's copies have no connection map: default net-class width, no PDF menu), with the original's resolved
  colour and style. Arcs are `SCH_SHAPE` arcs with the original's effective pen width, solid, on the line's layer.

Gates on the lane head (`675b4b9f`, release `xtask` copied to `D:/kelvin/oracle/plot-2/xtask-o1.exe`, outputs
`D:/kelvin/oracle/plot-2/gates/o1-*.txt`):

`plot-compare <format> <variant> demos` (34 roots): SVG `default`, `nosheet`, `bw`, `nobg`, `classic`, `hopover`: 132
Equal, 20 Pixels each; `pages`: 30 Equal, 4 Pixels. PS and DXF `default` and `nosheet`: 152 Equal. PDF `default` and
`nosheet`: 34 Equal. 0 `Order`, 0 `Style`, 0 `Different` in every run. `hopover` was 50 Equal, 1 Pixels, 101
Different.

`plot-compare <format> default qa/data/eeschema` (113 roots):

| Format | Build | Equal | Streams | Order | Style | Different |
| --- | --- | --- | --- | --- | --- | --- |
| SVG | 3cdea26 | 199 | - | 5 | 14 | 10 |
| SVG | 675b4b9f | 202 | - | 5 | 15 | 6 |
| PS | 675b4b9f | 202 | - | 20 | - | 6 |
| DXF | 675b4b9f | 202 | - | 20 | - | 6 |
| PDF | 3cdea26 | 92 | 3 | - | - | 18 |
| PDF | 675b4b9f | 93 | 5 | - | - | 15 |

SVG pages that differ: tree order (`Order` or `Style`) on `issue19646` (3 pages), `complex_hierarchy` (3),
`test_hier_renaming` (2), `video` (7), `legacy_laser_driver`, `legacy_rectifier`, `legacy_sallen_key`,
`legacy_sources`, `sources`; `Different`: `ERC_dynamic_power_symbol_test`, `issue24044`, `test_global_promotion_2`,
`project_b`, `legacy_pot`, `potentiometers`. The PDF `Streams` gained `issue13112` and `issue13591`: the property menu
lists `Sim.Library` where KiCad lists `Sim.Device = SPICE` (field order after `MigrateSimModels`).

`netlist-compare` (241 roots, 2 KiCad failures): kicadsexpr 238 equal, 1 different (`nested_groups`); kicadxml,
orcadpcb2, cadstar, pads, allegro, pythonbom 239 equal, 0 different. spice and spicemodel: 226 equal, 8 different,
6 KiCad failed, 1 Kelvin failed. The 8 differences are symbol order on the tree-order files above (`issue19646`,
`complex_hierarchy`, `video`, `legacy_laser_driver`, `legacy_rectifier`, `legacy_sallen_key`, `legacy_sources`,
`sources`). The Kelvin failure is `demos/simulation/ibis`: "Invalid IBIS file `ibis_v1_1.ibs`" (the IBIS parser, outside
this lane).

`sch-roundtrip`: 689 identical, 0 different, 0 errors, 2 rejected as newer than KiCad 10.

`erc-compare` on the lane head: equal 345, equal apart from KiCad's pointer order 54, different 20, Kelvin failed 0,
oracle unreadable 0, no oracle 5. At 012f5b5 it was 357, 56, 9, with 2 without an oracle. The ERC oracle was made again
on 2026-11-17 between 21:36 and 22:56 (file times under `D:/kelvin/oracle/erc/`), after that measurement; the 3 new
files without an oracle are vme-wren sheets (`power-supply-3`, `pp_driver_2x`, `pp_driver_32x`). The 11 demo files that
are now different differ in `footprint_link_issues` only in Kelvin (`interf_u`: the 2 symbols of the project library
`interf_u`) and in `endpoint_off_grid` only in KiCad (`RoyalBlue54L-Feather`). `erc-compare` copies only the top-level
files of a project directory into its work directory, so the project's `.pretty` folders are missing there; Kelvin on a
private copy of `interf_u` without `interf_u.pretty` reports the same 2 messages with or without a `.kicad_prl`, and with
the folder it reports KiCad's 22 messages (`D:/kelvin/output/erc-prl/`). This is
the ERC gate of the checks lane (`xtask/src/erc.rs::copy_top_level`), not a change of this lane.

While the gates ran, `plot-compare` created `.kicad_prl` files in `D:/kelvin/ref`; see the round-1 section of
`docs/progress/cli-jobs.md`. They are removed, and `plot-compare` now runs through `execute_in_reference`.

### Gates after the `dev-next` merge (`87cf1e71`, schematic lane base)

Release `xtask` of `87cf1e71` (`D:/kelvin/oracle/plot-2/xtask-o2.exe`), outputs `D:/kelvin/oracle/plot-2/gates/o2-*.txt`.
`cargo test -j 4 --no-fail-fast -p kelvin-engine -p kelvin-cli -p xtask` on `8eb26653`: 1,209 passed, 0 failed.

- Demos: the same as on `675b4b9f` in every format and variant (SVG 132 Equal and 20 Pixels, `pages` 30 and 4; PS and
  DXF 152 Equal; PDF 34 Equal; `hopover` 132 and 20).
- qa/data/eeschema: SVG 204 Equal, 5 Order, 15 Style, 4 Different; PS and DXF 204 Equal, 20 Order, 4 Different; PDF 95
  Equal, 5 Streams, 13 Different. `ERC_dynamic_power_symbol_test` and `issue24044` are equal now (the text variables of
  `dev-next`). Left `Different`: `test_global_promotion_2`, `project_b`, `legacy_pot`, `potentiometers`.
- `netlist-compare`: as on `675b4b9f` (kicadsexpr 238 / 1; six formats 239 / 0; spice and spicemodel 226 / 8, 1 Kelvin
  failed).
- `sch-roundtrip`: 689 identical, 0 different, 0 errors, 2 rejected.
- `erc-compare`: 345, 54, 20, 0, 0, 5 (as on `675b4b9f`).
- No `.kicad_prl` is left in `D:/kelvin/ref` after the run.

### Output lane, round 1: text box cache and oracle inputs (`f9133d18`)

- `2f20e792` (intersheet reference defaults) is confirmed: `test_global_promotion` and `test_global_promotion_2` are
  equal in every format. `issue24360_project` is equal on the merged head (`c4ab849e`): the page and bookmark title is
  the project's top-level sheet name.
- `EDA_TEXT::GetTextBox` caches its box by line and draw position, and `EESCHEMA_JOBS_HANDLER::JobExportPlot` clears
  the caches once, before it plots. So a label on a screen that several sheets show keeps the text box of the first
  sheet that plots it, whatever text it shows on later sheets. `SchPlotSession::label_text_boxes` holds that box per
  screen and label (`first_label_text_boxes`, in `sheet_list` order), and `plot_label` takes it for the shape, the
  PDF link and menu boxes and the bookmark. The R-tree replay keeps its own boxes. Files that show it: `issue23962`
  (hierarchical labels `Out@{(${#}-2)*8+0}`: "Out0" and "Out8" on pages 2 and 3, "Out16" and "Out24" on 4 and 5, all
  with the box of "Out0") and `ERC_dynamic_power_symbol_test` (a hierarchical label `${param}`). Both PDFs are equal
  now.
- Plot oracle inputs (see "Oracle"): `issue13112` and `issue13591` differed only because the oracle mirror had no
  SPICE library, so KiCad wrote `Sim.Device = SPICE` where Kelvin, which reads the corpus directory, wrote
  `Sim.Library`. A KiCad plot of a full copy equals Kelvin's PDF apart from stream lengths and offsets. `project_b`
  differed because the mirror had no `project_a`; with both, KiCad and Kelvin are equal in the four formats.

Gates on the release build of `f9133d18` (`D:/kelvin/oracle/plot-2/xtask-o4.exe`; outputs
`D:/kelvin/oracle/plot-2/gates/o4-*.txt` and, with the corrected oracle, `o5-*.txt`), `qa/data/eeschema` (113 roots):

| Format | Build | Equal | Streams | Order | Style | Different |
| --- | --- | --- | --- | --- | --- | --- |
| PDF | 87cf1e71 | 95 | 5 | - | - | 13 |
| PDF | c4ab849e | 98 | 4 | - | - | 11 |
| PDF | f9133d18, corrected oracle | 103 | 0 | - | - | 10 |
| SVG | 87cf1e71 | 204 | - | 5 | 15 | 4 |
| SVG | f9133d18, corrected oracle | 207 | - | 5 | 15 | 1 |
| PS | f9133d18, corrected oracle | 207 | - | 20 | - | 1 |
| DXF | f9133d18, corrected oracle | 207 | - | 20 | - | 1 |

The `project_b` numbers come from `plot-compare <format> default
qa/data/eeschema/schematic_object_tests/shared_by_multiple_projects` after its oracle was made again (SVG, PS and DXF 3
of 3 equal, PDF 2 of 2); the rows above add them to the `o5` runs. Left: the tree order on 9 roots (SVG `Order` or
`Style`, PS and DXF `Order`, PDF `Different`: `issue19646`, `complex_hierarchy`, `test_hier_renaming`, `video`, and the
five legacy SPICE roots above) and `legacy_pot`. Demos on the same build (`o4-*-demos.txt`, `o5-*-demos.txt`): PDF
34 of 34 equal; SVG 132 equal and 20 equal in pixels; PS and DXF 152 of 152 equal.

### Output lane, round 1: parse-time boxes in the tree replay (`511aea3e`, `31386219`)

The R-tree replay (`sch/tree.rs`) inserts each item with the box that KiCad's `EE_RTREE::insert` sees at that moment.
Two inserts used boxes that KiCad computes later.

- A text inserted by the parser. `EESCHEMA_HELPERS::LoadSchematic` calls `SCHEMATIC::CreateDefaultScreens` before the
  parse, so the current sheet is then an unnamed placeholder top-level sheet (screen file `untitled.kicad_sch`, page
  "1", empty title block). `SCH_TEXT::GetShownText` resolves `${SHEETNAME}` to "" there, and `EDA_TEXT::GetTextBox`
  keeps that box until the plot's `ClearCaches`. `PlotContext::text_shown_text_while_loading` resolves the sheet's
  mandatory fields to "" and the title block variables on an empty title block; `ScreenTree::insert_parsed` uses it
  for the parse insert and for `FixupEmbeddedData`. Evidence: ddmin (`D:/kelvin/oracle/plot-2/tools/reduce2.py`) cut
  the `issue19646` `RESOLVER` sheet to 9 items (6 texts and 3 labels, `red19646-min.kicad_sch`), one of them the text
  `${SHEETNAME}`. A probe that moved each item's box by up to 60 mm found no single box that gave KiCad's order; the
  text `${SHEETNAME}` measured as "" gave it. `10a2be60`, which left the variables unresolved at parse time, is
  replaced by `511aea3e`. Not ported, because no corpus file shows one: the other tokens (`#`, `##`, `SHEETPATH`,
  project variables) at parse time; they stay unresolved.
- A symbol of a file older than version 20221002. `LoadSchematic` changes fields after both
  `UpdateLocalLibSymbolLinks` passes, without a re-insert: `SCH_SHEET_LIST::UpdateSymbolInstanceData` (reference,
  value and footprint from `symbol_instances`), `FixLegacyPowerSymbolMismatches` and `MigrateSimModels`. So the parse
  insert, the first `UpdateLocalLibSymbolLinks`, `FixupEmbeddedData` and the second `UpdateLocalLibSymbolLinks` see
  the fields as the parser read them, and `UpdateAllScreenReferences` sees the final ones. `SchPlotSession` keeps a
  copy of each symbol whose fields or prefix the fix-ups changed (`parsed_symbols`, from `load_schematic_with`), and
  `ScreenTree::at_load` inserts that copy until the second link. Evidence: ddmin cut `legacy_rectifier` to 9 items
  (a wire, a text, a label and 6 symbols, `redrect-min.kicad_sch`), and the SPICE sources there have a `Value` of ""
  in the file and "SINE(0 1.5 1k 0 0 0 0)" in `symbol_instances`.
- A wire, bus or bus entry without a stroke width (`fed5c628`). `SCH_ITEM`'s constructor leaves the connectivity
  clean, so when the parser appends a wire, `SCH_LINE::GetPenWidth` reads `GetEffectiveNetClass()->GetWireWidth()`
  of the default net class (the item has no connection yet). A project net class without `wire_width` is read
  without defaults (`readNetClass`), and `NETCLASS::GetWireWidth()` is then -1, so the box is the bare segment and
  the insert deflates it by 1. A bus takes `GetBusWidth()` the same way. `load_pen_width` took `DEFAULT_WIRE_WIDTH`
  and `DEFAULT_BUS_WIDTH`, the values of a dirty item. Evidence: ddmin cut the `video` `RAMS` sheet to 6 junctions,
  2 no-connects and 5 wires (`redrams-min.kicad_sch`), and a probe found KiCad's order when the wire boxes shrink by
  6 to 40 mil (or the junction boxes grow by as much). The qa `video` and `complex_hierarchy` projects (files of 2020)
  have a `Default` net class with PCB fields only; the plot draws their wires with the plotter's default pen width,
  so only the tree order showed it. `test_hier_renaming` has a `Default` class with `bus_width` 6 mil, and its
  sheets have 17 buses each.

Gates, `qa/data/eeschema` (113 roots): release builds of `511aea3e` (`o8`), `31386219` (`o9`) and `fed5c628`
(`o10`, which has `4127cc9b`); `D:/kelvin/oracle/plot-2/xtask-o<n>.exe`, outputs
`D:/kelvin/oracle/plot-2/gates/o<n>-*.txt`:

| Format | Build | Equal | Pixels | Order | Style | Different |
| --- | --- | --- | --- | --- | --- | --- |
| SVG | f9133d18 | 207 | - | 5 | 15 | 1 |
| SVG | 511aea3e | 209 | 1 | 5 | 12 | 1 |
| SVG | 31386219 | 213 | 2 | 3 | 9 | 1 |
| SVG | fed5c628 | 225 | 2 | 0 | 0 | 1 |
| PDF | f9133d18 | 103 | - | - | - | 10 |
| PDF | 31386219 | 108 | - | - | - | 5 |
| PDF | fed5c628 | 112 | - | - | - | 1 |
| PS | 511aea3e | 210 | - | 17 | - | 1 |
| PS | 31386219 | 215 | - | 12 | - | 1 |
| PS | fed5c628 | 227 | - | 0 | - | 1 |
| DXF | 31386219 | 215 | - | 12 | - | 1 |
| DXF | fed5c628 | 227 | - | 0 | - | 1 |

Every page plots in KiCad's item order on `fed5c628`. The two SVG `Pixels` pages hold images that Kelvin's PNG
encoder writes with other bytes (`issue19646` `OSC, RESET AND DEBUG`, `legacy_sources`; see "Bitmaps"). The one
`Different` root in every format is `legacy_pot` (lane `schematic`, `sim/migrate.rs`; see "Remaining (plot-2)"). Demos
on `fed5c628`: SVG 132 equal and 20 in pixels, PDF 34 of 34, PS and DXF 152 of 152.

The `issue19646` PDF differed by one `/SMask` object. Its image is an RGBA PNG whose 568,192 pixels are all opaque.
wxImage's PNG handler reads every PNG with an alpha channel and keeps the channel only when a pixel is not opaque, and
`PDF_PLOTTER` writes an `/SMask` only for `HasAlpha()` or `HasMask()`. `png::decode` sets `has_alpha` the same way
now (`4127cc9b`). Not ported, because no corpus image has it: an image whose alpha values are only 0 and 255, which
wxImage turns into a mask colour (`HasMask()`) instead of an alpha channel. The corpus images are RGB, RGBA with
partial alpha (the `jetson-agx-thor-baseboard` logos), or the `issue19646` image.

### Output lane, round 1: gates on `d44c06cc` (after the dev-next `72dbd027` merge)

Release build `D:/kelvin/oracle/plot-2/xtask-o11.exe`, outputs `D:/kelvin/oracle/plot-2/gates/o11-*.txt`.

| Gate | Equal | Pixels | Pointer order | Different | KiCad failed | Kelvin failed | No oracle |
| --- | --- | --- | --- | --- | --- | --- | --- |
| netlist kicadsexpr | 238 | - | - | 1 | 2 | 0 | - |
| netlist kicadxml, orcadpcb2, cadstar, pads, allegro, pythonbom | 239 | - | - | 0 | 2 | 0 | - |
| netlist spice, spicemodel | 235 | - | - | 0 | 6 | 0 | - |
| qa SVG | 225 | 2 | - | 1 | 0 | 0 | - |
| qa PDF | 112 | - | - | 1 | 0 | 0 | - |
| qa PS, DXF | 227 | - | - | 1 | 0 | 0 | - |
| demos SVG | 132 | 20 | - | 0 | 0 | 0 | - |
| demos PDF | 34 | - | - | 0 | 0 | 0 | - |
| demos PS, DXF | 152 | - | - | 0 | 0 | 0 | - |
| ERC | 360 | - | 58 | 4 | - | 0 | 2 |

The one different plot root is `legacy_pot` (lane `schematic`). The `kicadsexpr` difference is `nested_groups`. The
four ERC differences were different on the baseline o2 too (345 equal, 54 pointer order, 20 different, 5 no oracle):
`erc_test_dynamic_power_symbol_subsheet`, `issue17870`, and `video/graphic` and `video/rams`, whose
`pin_not_connected` reports on hierarchical labels differ. They are on the R-tree list of `docs/progress/erc.md` (lane
`checks`).
