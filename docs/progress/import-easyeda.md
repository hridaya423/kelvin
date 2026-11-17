# import-easyeda

Stream: import-easyeda. Branch `t3/import-easyeda`. Build directory `C:/kelvin-build/target-import-easyeda`. Oracle and scratch data: `D:/kelvin/oracle/import-easyeda/`.

Brief: `docs/briefs/wave5.md`, section `import-easyeda`. Slices: (1) EasyEDA Std board and schematic, (2) EasyEDA Pro.

## Paused 2026-11-17 20:52 (machine at its memory limit)

- Last: read all of `eeschema/sch_io/easyeda/` (`sch_io_easyeda.cpp`, `sch_easyeda_parser.cpp`) and Kelvin's `sch` model (`screen.rs`, `symbol.rs`, `lib_symbol.rs`, `field.rs`, `label.rs`, `text.rs`, `common.rs`); no schematic code written yet. The corpus schematic has one SVG `Pimage` in a symbol; Kelvin has no SVG importer (nanosvg, `SVG_IMPORT_PLUGIN`), so images stay open.
- Next: write `import/easyeda/sch_parser.rs` (`SCH_EASYEDA_PARSER`) and `sch.rs` (`FindSchFileInStream`, `LoadSchematic`, `EnumerateSymbolLib`, `LoadSymbol`), then a schematic gate (re-read and re-save byte-identical, item counts against the source), because `kicad-cli` reads no foreign schematic.
- First command on resume: `git merge dev-next`, then `CARGO_TARGET_DIR=C:/kelvin-build/target-import-easyeda TMP=D:/kelvin/tmp TEMP=D:/kelvin/tmp KICAD_CLI=D:/KiCad/bin/kicad-cli.exe cargo build -j 4 -p kelvin-engine -p xtask`.

## Gate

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

Total: 3 equal, 5 refused by both, 1 failed (slice 2).

Glyph residual of the render caches (font engine, not this stream): watch board 12 caches with KiCad's vertex count, largest distance 0.001564 mm, 8 with another vertex count; USB meter 16 and 0.002779 mm, 4 with another count.

The three EasyEDA Pro projects with more than one board fail inside KiCad: `PCB_IO_EASYEDAPRO::LoadBoard` calls the project chooser, which `kicad-cli` does not set.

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

- Slice 1: EasyEDA Std schematic and symbol import (`eeschema/sch_io/easyeda/`).
- Slice 2: EasyEDA Pro board, footprint library, schematic and symbol library; the QA test `test_easyedapro_import.cpp` (`PolygonPadImport`).
- `PCB_IO_EASYEDA::FootprintEnumerate`, `FootprintLoad` (needs `FOOTPRINT::AutoPositionFields` and `GetBoundingBox( false )`), `GetImportedCachedLibraryFootprints`.
- The `pcb import` job of the `kelvin` binary: its `AUTO` format walks every importer, so it waits until the importer streams are on `dev-next`.
- Net classes from `DRCRULE`: `LoadBoard` sets the default net class, which lives in the project file; `kicad-cli pcb import` writes only the board. Not ported until a project write needs it.

## Decisions

- The schematic importers have no `kicad-cli` route (`sch upgrade` loads KiCad and legacy files only). Their gate is listed with slice 1.
- `ConnectBoardShapes`: Kelvin's start order is the order of creation (see Gate).

## Parity rows

| Row | State |
| --- | --- |
| 08-formats: Import EasyEDA Std board and library | board done (gate above); library functions open |
| 08-formats: Import EasyEDA Pro project | open (slice 2) |
| 08-formats: Import EasyEDA Std schematic | open (slice 1) |
| 08-formats: Import EasyEDA Pro schematic and library | open (slice 2) |
| 14-unassigned 603: EasyEDA Pro project | open (slice 2) |
| 14-unassigned 611: EasyEDA Pro schematic and library | open (slice 2) |

The row of 08-formats says that `kicad-cli pcb import` has no EasyEDA format. It has none by name, but `--format auto` finds both EasyEDA plugins through `CanReadBoard`.
