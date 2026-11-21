# import-easyeda

Stream: import-easyeda. Since 2026-11-18 a scope of lane `interchange` (`docs/progress/lane-interchange.md`): branch `t3/interchange-lane-port`, build directory `C:/kelvin-build/target-interchange`. Oracle and scratch data: `D:/kelvin/oracle/import-easyeda/`; the shared harness caches under `D:/kelvin/oracle/import-easyedajlcedastd/` and `import-easyedajlcedapro/`.

Brief: `docs/briefs/wave5.md`, section `import-easyeda`. Slices: (1) EasyEDA Std board and schematic, (2) EasyEDA Pro.

## Schematic gate

`cargo xtask import-easyeda sch [filter]`. `kicad-cli` imports no EasyEDA schematic (`sch upgrade` and every `sch` job load KiCad and legacy files only), so there is no direct oracle. Each corpus file that `CanReadSchematicFile` accepts is checked three ways:

1. Kelvin's saved import reads back and re-saves byte-identical in Kelvin.
2. Its item counts (symbols, labels, wire segments, junctions, no-connects, texts, rectangles) equal the counts of the source shapes.
3. `kicad-cli sch upgrade --force` on a private copy loads it and re-saves it byte-identical. That re-save never writes the top-level `(embedded_fonts no)` (`sch_io_kicad_sexpr.cpp:537`, also in `docs/progress/sch-edit.md`), so that line is removed from Kelvin's text first.

Result on head 1e721f5 (2026-11-17): 2 pass, 7 not a schematic, 0 failed. Both sources (`SCH_ESP32-PICO-D4 smart watch_2023-09-02.json` and the schematic inside `BackupProjects_ESP32-PICO-D4_smart_watch.zip`) give 135 symbols, 65 labels, 284 wire segments, 50 junctions, 50 no-connects, 15 texts. A PDF plot by `kicad-cli sch export pdf` of the import (`D:/kelvin/oracle/import-easyeda/sch/.../plot.pdf`) shows the sheet with its symbols, wires, labels, power flags and notes in place; the EasyEDA frame symbol overlaps KiCad's title block, as expected without the GUI's empty drawing sheet.

What the gate cannot see: whether the geometry equals what KiCad's GUI import makes. A GUI oracle (eeschema, File > Import > EasyEDA) would close that; it is not run.

## Board gate

`cargo xtask import-easyeda oracle` runs `kicad-cli pcb import` three times on a private copy of each file of `qa/data/pcbnew/plugins/easyeda` and `easyedapro` (`.json`, `.zip`, `.epro`, `.efoo`). `cargo xtask import-easyeda [filter]` imports each file with Kelvin, saves it with `write_board`, and compares.

The comparison reads both boards as s-expressions. It blanks every uuid, replaces each group member by the text of the item that owns that uuid, and sorts the children of the board and of each footprint. A board passes when it equals any one of the three KiCad runs. Reasons:

- KiCad gives imported items random uuids, and its writer orders footprints, drawings, tracks and zones by uuid among equal keys. The roundtrip gates already check the writer's order.
- KiCad's `ConnectBoardShapes` walks a `std::set<PCB_SHAPE*>`, ordered by pointer value. The order of start shapes changes between runs, and so does one board outline corner of the ESP32 watch: three runs of the same file gave `155.945242` twice and `155.945181` once, or the reverse. Kelvin walks the shapes in creation order.
- Render caches compare by text and angle. Their glyph points come from the font engine, which the `font-hinting` stream owns; the gate prints the glyph residual apart.

A file that KiCad does not import must also be refused by Kelvin.

### Numbers (head after slice 1 board work)

| File | Result |
| --- | --- |
| easyeda/BackupProjects_ESP32-PICO-D4_smart_watch.zip | equal (KiCad run 0 of 3) |
| easyeda/PCB_PCB_ESP32-PICO-D4 smart watch_2023-09-02.json | equal (run 2 of 3) |
| easyeda/PCB_USBMETER-PD QC修改版_2023-09-02.json | equal (run 1 of 3) |
| easyeda/SCH_ESP32-PICO-D4 smart watch_2023-09-02.json | both refuse (a schematic) |
| easyedapro/PDFN-8_L3.2-W3.1-P0.65-LS3.4-BL-EP2.efoo | both refuse (a footprint library) |
| easyedapro/ProProject_Scanning Tunneling Microscope OpenSTM_2023-09-02.zip | both refuse (KiCad: `std::bad_function_call`, see below) |
| easyedapro/ProProject_Yuzuki Chameleon_2023-09-02.epro | both refuse (same) |
| easyedapro/ProProject_Yuzuki_Chameleon_2022-08-21.zip | both refuse (same) |
| easyedapro/Scanning Tunneling Microscope OpenSTM ControlBoard.zip | FAIL: EasyEDA Pro is slice 2 |

Total: 3 equal, 5 refused by both, 1 failed (slice 2). The Pro board is now equal; see "EasyEDA Pro boards".

Glyph residual of the render caches (font engine, not this stream): watch board 12 caches with KiCad's vertex count, largest distance 0.001564 mm, 8 with another vertex count; USB meter 16 and 0.002779 mm, 4 with another count.

Since the lane base the shared harness holds the board gate: `cargo xtask import-compare easyedajlcedastd` compares the render cache points within 0.025 mm. On `feaef499` (2026-11-18): equal 3 of 3. Before the font fix: equal 0 of 3. The caches "with another vertex count" were the cause. The texts use `NotoSerifCJKsc-Medium`, which both tools replace with `Noto Sans Regular`. Glyphs such as `-`, `/`, `:` and `'` of that font have contours of one point. KiCad's `OUTLINE_FONT::getTextAsGlyphs` keeps every contour and `formatRenderCache` writes it as a polygon of one point. Kelvin's font engine dropped contours of fewer than 3 points (commit `19465b1d`, made to match Gerber regions). `font/outline.rs` now keeps them (smallest edit). The plotters already drop polygons of one point, as KiCad's do. `PCB_TEXT::TransformTextToPolySet` triangulates the glyphs, which drops such outlines, so `append_outline` in `pcb/text_polygons.rs` skips them. The font oracle test keeps the old filter for its raw rings. The render caches moved to the shared `import/common/render_cache.rs`.

The three EasyEDA Pro projects with more than one board fail inside KiCad: `PCB_IO_EASYEDAPRO::LoadBoard` calls the project chooser, which `kicad-cli` does not set.

### EasyEDA Pro boards (slice 2)

`cargo xtask import-compare easyedajlcedapro` is the shared harness with `kicad-cli pcb import --format auto`: `kicad-cli` has no EasyEDA format name, and the detection reaches the plugin through `CanReadBoard`. On `cc80c348` (2026-11-18): equal 4 of 4 (4 boards: board, report, stdout, stderr, exit code).

- `Scanning Tunneling Microscope OpenSTM ControlBoard.zip`: the one project with a single board. Equal on the first run of the draft.
- `ProProject_Scanning Tunneling Microscope OpenSTM_2023-09-02.zip`, `ProProject_Yuzuki Chameleon_2023-09-02.epro`, `ProProject_Yuzuki_Chameleon_2022-08-21.zip`: several boards. `LoadBoard` calls `m_choose_project_handler`, which `kicad-cli` leaves empty, so the call throws `std::bad_function_call`. `JobImport` catches only `IO_ERROR`; `KICAD_CLI_APP::OnRun` catches the exception, `PGM_BASE::HandleException` logs `Error: Unhandled exception class: class std::bad_function_call  what: bad function call` through wxLog, and the process exits with -1. Kelvin's job does the same: `import::common::pcbnew_jobs_handler::LoadError` tells an `IO_ERROR`, a null board ("Failed to load board", exit 1) and an escaped exception apart.
- `PDFN-8_L3.2-W3.1-P0.65-LS3.4-BL-EP2.efoo` is a footprint library: `CanReadBoard` refuses it.

The draft of the old stream (`import/easyedapro/`, 2,195 lines) built after two borrow fixes in `pcb_board.rs`. The QA test `test_easyedapro_import.cpp` (`PolygonPadImport`) is ported in `easyedapro/tests.rs` and passes.

### Footprint libraries (slice 3)

`kicad-cli fp upgrade <lib> --output <dir>` converts a foreign library through `PCB_IO_MGR::ConvertLibrary`: `GuessPluginTypeFromLibPath` takes the first plugin of the registry whose `CanReadLibrary` accepts the file, then `FootprintEnumerate`, `FootprintLoad` and `FootprintSave` of each name. Kelvin's rows in `LIBRARY_PLUGINS` (`import/common/pcbnew_jobs_handler.rs`) follow the registry order. Std: `pcb.rs` ports `FootprintEnumerate` and `FootprintLoad` (`LibShape` reads the `LIB` shapes of a board or module document; `component_package` reads a component document), and `CanReadLibrary` is `CanReadBoard`. Pro: `can_read_library` (the extensions of `GetLibraryDesc`: `.elibz`, `.epro`, `.zip`) and the `footprint_enumerate` and `footprint_load` that slice 2 ported.

Gate on `ddae4e24` (2026-11-19), the shared harness with the library cases:
- `cargo xtask import-compare easyedajlcedastd`: equal 3 of 6 (the 3 boards). On the 3 libraries kicad-cli crashes; Kelvin's library holds every footprint file that kicad-cli wrote before the crash, equal (22 of the ESP32 watch `.json`, 18 of the USB meter `.json`, none of the backup `.zip`). Gate exit 0.
- `cargo xtask import-compare easyedajlcedapro`: equal 10 of 11 (4 boards, 7 libraries). The 4 Pro projects give 74, 73, 73 and 10 footprints, all equal. Two foreign `.zip` files of the demos (`openair-max/Libraries/type-c-31-m-12-1.snapshot.5.zip`, a JLCPCB Gerber archive) reach the Pro plugin by their extension; `ReadProjectOrDeviceFile` throws, and both tools print "Unable to convert library" on stdout and exit with 2. The Std backup `.zip` goes to the Std plugin first and is the one crash case. Gate exit 0.
- `cargo xtask import-compare eagle` on `cca6d4ce`: 8 of 8, with its 2 libraries under the new `.fp` oracle path.

The crash: `FootprintSave` flips a footprint that is not on `F_Cu` (`footprint->Flip`), and `PAD::Flip` calls `GetBoard()->FlipLayer` (`pad.cpp` line 1550). A library footprint has no board, so kicad-cli 10.0.8 dies with 0xC0000005 at the first bottom-side footprint with pads (`MOTOR_1020` of the watch, `ANT-SMD_L3.1-W1.6` of the USB meter; the backup's inner document lists `MOTOR_1020` first). Every footprint written before it is equal.

Decisions:
- A footprint that is not on `F_Cu` is saved flipped, as `FootprintSave` means to do, in the direction of `editing.flip_left_right`. That setting's stored default `false` is `FLIP_DIRECTION::LEFT_RIGHT` (value 0, written through `reinterpret_cast<bool*>`), which is also what this machine's `pcbnew.json` holds. No oracle shows the flipped result, because kicad-cli crashes first.
- When `FootprintLoad` gives no footprint (a component document without `c_para`), KiCad passes a null pointer to `FootprintSave`; Kelvin skips the name. No corpus file shows it.
- A JSON error gets the message of the plugin's `catch` ("Error enumerating footprints in library ..." or "Error reading footprint ..."). An `IO_ERROR` of `Convert` or of the parser leaves with its own text, as in KiCad, where it passes the `catch` clauses. `JobExportFpUpgrade` passes no reporter to `ConvertLibrary`, so none of these texts is printed.
- `DOCUMENT_PCB::c_para` is parsed before `layers`, as `from_json` does, and a null value reads as absent (KiCad's `std::optional` serializer in `json_serializers.h`); `document_sym_c_para` follows the same rule now.
- `ConvertLibrary` fills the render caches of each footprint as it is saved, with no board, as the writer of a detached footprint does.

Shared edits: `import/common/pcbnew_jobs_handler.rs` (`LibraryPlugin` returns the plugin's error; `convert_library` stops on it; `saved_footprint`; the render caches; "Unable to convert library" on stdout, because `REPORTER::Report( const char*, SEVERITY )` drops the severity), `xtask/src/import_compare.rs` (a library case is kept under `<path>.fp`, because an EasyEDA file is both a board and a library; a case where kicad-cli crashes counts apart and must hold what kicad-cli wrote).

## Done

- `crates/engine/src/import/easyeda/base.rs`: `EASYEDA_PARSER_BASE` (`Convert`, `RelPos*`, `ParseLineChains` with SVG arcs and Beziers, `TransformTextToBaseline`), `wxSplit`, `wxAtoi`, `ToCDouble`.
- `structs.rs`: `easyeda_parser_structs.cpp` with nlohmann's conversion errors.
- `zip.rs`: the archive reading of `wxZipInputStream` (stored and deflated entries, central directory order).
- `pcb_parser.rs`: `pcb_io_easyeda_parser.cpp` complete: LIB, TRACK, CIRCLE, RECT, ARC, DIMENSION, SOLIDREGION, COPPERAREA, SVGNODE (3D model and outlines), TEXT, VIA, HOLE, PAD; `ParseFootprint` with the outline healing, the courtyard box and the `${REFERENCE}` text; `ParseBoard`.
- `pcb.rs`: `FindBoardInStream`, `CanReadBoard`, `LoadBoard` with the layer table, the copper layer count and the centring on the page.
- `common.rs`: `UnescapeHTML`, `FOOTPRINT::IsOnLayer`, `FOOTPRINT::GetLayerBoundingBox`, `PCB_TEXT::GetBoundingBox`, `EDA_SHAPE::SetPolyShape`, and the render caches that `formatRenderCache` writes for outline-font text.
- `crates/engine/src/pcb/fix_board_shape.rs` and `crates/engine/src/geom/nanoflann.rs`: copied byte for byte from `t3/pcb-edit-commands`, so that the merge sees the same file.
- `Zone::new` and `Via::new` are `pub(crate)`.

## Remaining

- Slice 2, rest: the EasyEDA Pro schematic and symbol library (`eeschema/sch_io/easyedapro/`).
- `GetImportedCachedLibraryFootprints` of Std and Pro: the board import dialog of pcbnew calls it to save the board's footprints into a library. kicad-cli never calls it.
- The `pcb import` job of the `kelvin` binary: its `AUTO` format walks every importer, so it waits until the importer streams are on `dev-next`.
- Net classes from `DRCRULE`: `LoadBoard` sets the default net class, which lives in the project file; `kicad-cli pcb import` writes only the board. Not ported until a project write needs it.

## Lane base (2026-11-18)

The scope is now part of lane interchange (`docs/progress/lane-interchange.md`). Of the last stream commit `bab1734` ("WIP", never built), the two visibility changes (`set_footprint_orientation`, `move_board`) are kept. The EasyEDA Pro draft `import/easyedapro/` (2,195 lines) stayed out of `import/mod.rs` until slice 2 built it (2026-11-18). The board plugin row loads through `pcb::load_board_for_job`, which writes the parser's load messages to the shared `WxLog`.

## Decisions

- The schematic importers have no `kicad-cli` route (`sch upgrade` loads KiCad and legacy files only). Their gate is listed with slice 1.
- `ConnectBoardShapes`: Kelvin's start order is the order of creation (see Gate).

## Parity rows

| Row | State |
| --- | --- |
| 08-formats: Import EasyEDA Std board and library | done: boards 3 of 3; libraries hold all that kicad-cli writes before its crash (see "Footprint libraries") |
| 08-formats: Import EasyEDA Pro project | done: 10 of 11 (4 boards, 6 libraries; the eleventh is the Std crash case) |
| 08-formats: Import EasyEDA Std schematic | done (Slice 4, below) |
| 08-formats: Import EasyEDA Pro schematic and library | open (slice 2) |
| 14-unassigned 603: EasyEDA Pro project | done: as the 08-formats row |
| 14-unassigned 611: EasyEDA Pro schematic and library | open (slice 2) |

The row of 08-formats says that `kicad-cli pcb import` has no EasyEDA format. It has none by name, but `--format auto` finds both EasyEDA plugins through `CanReadBoard`.

## Slice 4: the Std schematic in a project (2026-11-19)

`import/easyeda/sch.rs` `load_schematic_file(path, project_dir, project_name)` is `SCH_IO_EASYEDA::LoadSchematicFile` into a new schematic: a file with one schematic loads into the root page (`<project>.kicad_sch`, page "1"); a file with several schematics gets one hierarchical sheet per `SCHEMATIC_SHEET` document on the root page, in the order of `LoadSchematic`: the sheet at 200 mils from the left and `200 + (150 + 200) * (page - 1)` mils from the top, size 500 by 150 mils, name the title (or the page number), file `EscapeString( title, CTX_FILENAME ).kicad_sch`, the parser's instance paths `[root, sheet]`. `SchParser::parse_schematic` takes the sheet path for that. Decision: the sub-sheet screens take the new project's folder (KiCad's loader leaves the source folder in their file names, which would save the pages beside the source file; the other loaders of this lane set the project folder too).

- `cargo xtask import-easyeda sch`: 3 pass, 7 not a schematic, 0 failed (at that commit; since `9976b398` the gate reads 2 pass, 8 not a schematic, because `can_read_schematic_file` accepts only `.json`, as KiCad's `GetSchematicFileDesc` does, so the Backup zip is no longer a schematic). It now runs `check_import` (Kelvin's write, read, write, `kicad-cli sch upgrade --force` re-save of each page) and compares the item counts of all pages with the source shapes. The new fixture `xtask/fixtures/import/easyeda/two_sheets.json` (a copy of the watch schematic as sheet "Main", plus an 80-shape copy as sheet "Power/IO") gives 3 pages and the same counts as its source.
- Judged by eye (`kicad-cli sch export pdf`, PyMuPDF at 70 dpi, `D:/kelvin/tmp/two_sheets_0.png` and `two_sheets_2.png`): the root page shows the two sheet symbols at the top left with their names and file names; the sheet page shows the watch schematic as in the single-sheet import. The name and file text of the two sheet symbols touch (the symbols are 350 mils apart).
- `project.import` and `project.import_schematic` take `format` `easyeda` (the `.json` or `.zip` Std schematic): `cargo xtask import-project-sch` 26 pass, 3 refused as KiCad refuses, 0 failed.
- Still open: the EasyEDA Pro schematic and symbol library (`eeschema/sch_io/easyedapro/`, 2,195 lines of C++).

## Slice 5: the Pro schematic and symbol library (2026-11-20)

`import/easyedapro/` gains `sch.rs` (`SCH_IO_EASYEDAPRO`: `LoadSchematicFile`, `EnumerateSymbolLib`, `LoadSymbol`, `CanReadSchematicFile`, `CanReadLibrary`), `sch_parser.rs` and `sch_sheet.rs` (`SCH_EASYEDAPRO_PARSER`: symbols, sheets, netports, power ports, bitmaps, fonts) and `sch_records.rs` (the project records). `load_schematic_file(path, project_dir, project_name, schematic_id, log)` reads one schematic of the project (the `sch_id` argument names it; a project with one schematic needs none), puts each sheet on its own page named `<id>_<escaped name>.kicad_sch` when the schematic has more than one sheet, writes `<ShortenLibName>.kicad_sym` with every project symbol, and keeps KiCad's order: the references of the last current sheet only, junction fixup on every screen, font messages once per font.

- `SYMBOL_LIBRARY_PLUGINS` has the row "EasyEDA / JLCEDA Pro" after the Std row (registry order). `import-compare easyedajlcedapro`: equal 13 of 18 (4 boards, 7 footprint libraries, 7 symbol libraries); 1 `kicad-cli` crash on a footprint library where Kelvin's output holds everything written before the crash; the 4 symbol-library cases that differ differ only by the symbol units that `kicad-cli` draws from SVG pictures (the sheet frame logo of the project template, 17 filled polylines per picture). Every other line equals `kicad-cli sym upgrade`.
- `convert_library` and the project library keep one symbol per name, the last one (`insert_by_name`), as KiCad's library cache does (`SaveSymbol` replaces a symbol of the same name). Before this, a project with two symbols of one name wrote both.
- `project.import` and `project.import_schematic` take `format` `easyedapro` and the optional `sch_id`. `cargo xtask import-project-sch '#'` (the Pro cases, one per schematic of each corpus project): 14 pass, 0 failed. `kicad-cli` imports no schematic, so the pages have no oracle: the gate is Kelvin's write, `kicad-cli` re-save equal, the library re-save equal, Kelvin reopens the project without a load error, and the import into an open project writes the same pages. Judged by eye: page 2 of the Scanning Tunneling Microscope project (`kicad-cli sch export svg`, shown in the browser): parts, wires, net labels, power symbols and the frame are placed and oriented as a schematic should be.
- Slice 9: the SVG picture import is done for the Pro symbol (`OBJ`) and sheet (`OBJ`) and the Std symbol (`Pimage`) and sheet (`I` with the CSS-like transform): `import_gfx/sch.rs` (`SchImporter`, the `GRAPHICS_IMPORTER_SCH` and `GRAPHICS_IMPORTER_LIB_SYMBOL` mappings), `import_gfx/importer.rs` (the trait that `Buffer::import_to` now takes), `import/easyeda/svg_picture.rs`. `import-compare easyedajlcedapro` equal 17 of 18 (was 13 of 18; the rest is the `kicad-cli` crash on a footprint library), `import-compare easyedajlcedastd` equal 5 of 8 (was 3 of 8; the rest are 3 `kicad-cli` crashes on footprint libraries). Open: a picture that is not an SVG (needs a PNG and JPEG decoder for `ConvertImageToLibShapes` and for the re-encode of a sheet bitmap, and the rotation of the image data). Found while porting: the Pro sheet picture rotated its position by 90 degrees where KiCad's `SCH_BITMAP::Rotate( center, false )` turns by 270; fixed.

## Gate numbers of `import-easyeda sch`, verified 2026-11-20

Command: `cargo run -q -j 4 --release -p xtask -- import-easyeda sch` (with `KICAD_CLI=D:/KiCad/bin/kicad-cli.exe`). Result on the lane head after `6bcb5e8a`: **2 pass, 8 not a schematic, 0 failed** (log `D:/kelvin/tmp/ic7-easyeda.log`). The two passes are `easyeda/two_sheets.json` (3 pages) and `SCH_ESP32-PICO-D4 smart watch_2023-09-02.json`. The eight others are `.zip` and `.epro` files: `SCH_IO_EASYEDA::GetSchematicFileDesc` lists `json` only, so `CanReadSchematicFile` refuses them, as KiCad does (`import-project-sch '#'` runs the 14 Pro cases through `project.import_schematic`: 14 pass). The earlier "3 pass, 7 not a schematic" (slice 4 report) counted `BackupProjects_ESP32-PICO-D4_smart_watch.zip` as a schematic, before commit `9976b398` narrowed the reader to `.json`.
