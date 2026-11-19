# Stream import-altium

Brief: `docs/briefs/wave5.md`, section `import-altium`. Since 2026-11-18 a scope of lane `interchange` (`docs/progress/lane-interchange.md`): branch `t3/interchange-lane-port`, build directory `C:/kelvin-build/target-interchange`. Oracle and scratch data: `D:/kelvin/oracle/import-altium/`. The gate writes `kicad/` (cached `kicad-cli` output), `kelvin/`, `diff/` and `work*/` there; delete a board's directory under `kicad/` to refresh it. `gate-<n>.log` holds each gate run.

## Slices

1. The compound file layer and the Altium Designer board (`.PcbDoc`). Gate numbers below.
2. Circuit Studio, Circuit Maker, SolidWorks boards, and `--format auto` across them.
3. Footprint libraries (`.PcbLib`, `.IntLib`); done on the lane head. The schematic side (`.SchDoc`, `.SchLib`) is open.

## Gate

`cargo xtask import-compare altium` (dev-next's shared harness, `xtask/src/import_compare.rs`). The corpus has seven Designer boards (`qa/data/pcbnew/plugins/altium/**/*.PcbDoc`); `fakeboard.PcbDoc` is not a compound file and is not read by the Designer plugin.

`cargo xtask import-compare altium` on `feaef499` (2026-11-18): equal 7 of 7 (7 boards: board, report, stdout and stderr). At the lane base it was 5 of 7: `Fastino` and `HiFive1.B01` differed only in their render caches.

Fixes of this slice:
- Render caches. KiCad's writer builds the cache of each outline-font text as it saves (`formatRenderCache`); Kelvin's writer saves the cache that an item holds. `import/common/render_cache.rs` now fills the caches for the Altium, CADSTAR and EasyEDA boards: board texts, footprint fields and texts, dimension texts and text boxes. It replaces the copies in `easyeda/common.rs` and `cadstar/pcb_io.rs`. A text box anchors its text at `PCB_TEXTBOX::GetDrawPos`.
- `Text::draw_rotation` (`pcb/text.rs`, smallest edit) normalizes the angle of a text that is not in a footprint, as `PCB_TEXT::GetDrawRotation` does.
- `HelperParseDimensions6Radial` measures the text box after `Update()`. In KiCad, each `EDA_TEXT` setter calls the virtual `ClearRenderCache`, and `PCB_DIMENSION_BASE::ClearRenderCache` calls `Update()`, so the text "R 40.00" exists when its box is measured.
- `corners_in_sequence` (`pcb/text_vars.rs`, smallest edit) takes the corners of a text box from `EdaShape::bounding_box`, which is inflated by half the stroke width, as `EDA_SHAPE::GetCornersInSequence` does. Three `GND` text boxes of `HiFive1.B01` had moved by 0.05 mm. The same corners give the column width of the text box line break.
- The font engine (`font/outline.rs`, smallest edit) keeps glyph contours of fewer than 3 points, as `OUTLINE_FONT::getTextAsGlyphs` does. No Altium board needs this; the EasyEDA boards do (see `docs/progress/import-easyeda.md`).

Slice 2, on `8520b420` (2026-11-19): `cargo xtask import-compare altiumcircuitstudio` equal 1 of 1 (`issue25374/altium_import_netname.CSPcbDoc`: board, report, stdout, stderr, exit code); `altiumcircuitmaker` 0 of 0 and `solidworkspcb` 0 of 0, because the corpus has no such compound file; `altiumdesigner` still 7 of 7. A forced or detected format on private copies of the four `fakeboard` files (6 runs: `.SWPcbDoc` with `--format solidworks`, `altium` and `auto`; `.CSPcbDoc` and `.CMPcbDoc` with `auto`; `.PcbDoc` with `altium`) gives the same stdout, stderr and exit code 2 in both tools: `Error during import: Wrong file format`, or `No plugin found for file type 'UNKNOWN (18)'` for `auto`.

Unit tests: `cargo test -j 4 -p kelvin-engine import::altium`.

On `feaef499`: 14 passed, 0 failed. The lane suite (`cargo test -j 4 --no-fail-fast -p kelvin-engine -p kelvin-cli -p xtask`): 1,237 passed, 0 failed, 2 ignored.

## Files (engine, `crates/engine/src/import/altium/`)

| Rust file | KiCad source |
| --- | --- |
| `compound_file_reader.rs` | `thirdparty/compoundfilereader/compoundfilereader.h` |
| `binary_parser.rs` | `common/io/altium/altium_binary_parser.cpp` |
| `ascii_parser.rs` | `common/io/altium/altium_ascii_parser.cpp` |
| `props_utils.rs` | `common/io/altium/altium_props_utils.cpp` |
| `parser_utils.rs` | `common/io/altium/altium_parser_utils.cpp` |
| `parser_pcb.rs` | `pcbnew/pcb_io/altium/altium_parser_pcb.cpp` (enums, helpers, property records) |
| `parser_pcb_records.rs` | same file (binary records) |
| `pcb_compound_file.rs` | `pcbnew/pcb_io/altium/altium_pcb_compound_file.cpp` |
| `pcb.rs` | `pcbnew/pcb_io/altium/altium_pcb.cpp`: importer state, `Parse`, net and component lookups, final passes |
| `pcb_board.rs` | same: board, classes, components, nets, rules, models, extended primitive information |
| `pcb_dimensions.rs` | same: dimensions |
| `pcb_primitives.rs` | same: arcs, tracks, fills, mask expansions |
| `pcb_regions.rs` | same: polygons, regions, shape-based regions |
| `pcb_pads.rs` | same: pads and vias |
| `pcb_texts.rs` | same: texts, text boxes, barcodes |
| `pcb_fold.rs` | same: tuning patterns, mounting styles, component copper folded into pads, footprint stackups |
| `project_variants.rs` | `pcbnew/pcb_io/altium/altium_project_variants.cpp` |
| `rule_transformer.rs` | `pcbnew/pcb_io/altium/altium_rule_transformer.cpp` (no runtime caller in KiCad; QA test only) |
| `designer.rs` | `pcbnew/pcb_io/altium/pcb_io_altium_designer.cpp` |
| `circuit_studio.rs` | `pcbnew/pcb_io/altium/pcb_io_altium_circuit_studio.cpp` |
| `circuit_maker.rs` | `pcbnew/pcb_io/altium/pcb_io_altium_circuit_maker.cpp` |
| `solidworks.rs` | `pcbnew/pcb_io/altium/pcb_io_solidworks.cpp` |
| `tests.rs` | `qa/tests/pcbnew/pcb_io/altium/test_altium_pcb_import.cpp`, the cases with synthetic input |

Also `crates/engine/src/import/common/embedded_files.rs` (the parts of `common/embedded_files.cpp` the importer needs).

## QA tests

- `test_altium_rule_transformer.cpp`: all four cases ported in `rule_transformer.rs`.
- `test_altium_pcb_import.cpp`: the synthetic cases are ported in `tests.rs` (NetCodeRejectsIdPastEnd, DimensionBoldPropertyParsing, ConnectedFullCircleArcPreservesRingGeometry, UnnamedNetPlaceholderAvoidsCollisions, ScopeExprMatchesPolygon, SelectAltiumPolygonRule_PriorityOrder, the helper part of Via_HoleReferencedMaskTenting, SlotDrillDimensionsSurviveUnsupportedRotation, PolygonVertexOutsideCoordinateRangeIsDiscarded). The cases that load a corpus board check a subset of the saved board; the gate compares the whole saved board, so they are not ported one by one. NetNamesTakeSchematicCase needs a `.CSPcbDoc` and a schematic: slices 2 and 3.
- `test_altium_pcblib_import.cpp`, `test_altium_custom_pad_issue23933.cpp`: libraries, slice 3.

## Shared edits (outside the owned paths)

- `import/common/pcbnew_jobs_handler.rs`: the Altium row of `PLUGINS`; `load_board` takes a `Reporter` for the plugin's `wxLog` messages, which the job writes to stderr as `HH:MM:SS: <level prefix><message>` (Error `Error: `, Warning `Warning: `, Info none; Debug messages are not shown by `kicad-cli`). Eagle's row ignores the reporter.
- `xtask/src/import_compare.rs`: masks the wxLog time stamps in stderr; masks v4 uuids inside quoted atoms (the derived v5 half of a footprint `path` stays compared); sorts the children of `footprint` and `members` (KiCad writes them in random-uuid order).
- `import/common/pcbnew_jobs_handler.rs` (slice 2): the rows `Altium Circuit Maker` and `Altium Circuit Studio` (`--format auto` only, as in kicad-cli) and `Solidworks PCB` (`--format solidworks`), in KiCad's registry order.
- `pcb/generator.rs`: `Generator.name` (the importer writes Altium union names; the parser sets "Tuning Pattern", as KiCad does on load).
- `pcb/drc/footprint_checks.rs`: `likely_attribute` is `pub(crate)` (the importer's `HelperSetFootprintMountingStyles` uses it).

## Lane base (2026-11-18)

The scope is now part of lane interchange (`docs/progress/lane-interchange.md`). The last stream commit `b4eba65` ("WIP", never built) is kept whole: the `ÿ` replacement in names is U+00A0, as in KiCad's source (bytes C2 A0); `set_poly_shape` moves to `pcb.rs` for the regions; a tests module. It builds on the lane base. The plugin row of the job handler now loads through `designer::load_board_for_job`, which writes the `REPORTER` messages to the shared `WxLog` (`WXLOG_REPORTER::Report`). Open from the merge: the dead-code warnings `DEFAULT_BOARD_THICKNESS_MM` and `convert_component_body6_to_footprint_item` (see Open).

## Decisions

- `kicad-cli pcb import` is `LoadBoard` then `SaveBoard`: no zone fill, no connectivity rebuild (`pcbnew/pcbnew_jobs_handler.cpp` `JobImport`).
- `ReadWxString` decodes the bytes as Latin-1 up to the first NUL inside the length. `ReadUnicodeString` keeps 16 bits per code, as a Windows `wchar_t` does.
- wxLog time stamps are UTC: the port has no time zone database. The gate masks them.
- Each plugin is `designer::load_board_with` and its own map of stream names. Circuit Studio and Circuit Maker leave `m_reporter` null (the `IO_BASE` default; `JobImport` never calls `SetReporter`), so `ALTIUM_PCB` drops their report messages: every `Report` call of `altium_pcb.cpp` checks for null. Their `wxLogError` messages still reach stderr. SolidWorks and Designer set the `WXLOG_REPORTER`. `AltiumPcb::has_reporter` carries the difference.
- `rule_transformer.rs` drops `CONST_FLOAT` and `fValue`: the tokenizer never makes them. `iValue` is an `i32` (a Windows `long`); an overflow clamps as `wcstol` does.

## Slice 3: the footprint libraries (2026-11-19)

`cargo xtask import-compare altium` on the lane head: equal 12 of 12 (7 boards, 5 footprint libraries: board, report, stdout, stderr, exit code; each library through `kicad-cli fp upgrade`, 29 footprints: `Espressif ESP32-WROOM-32.PcbLib` 1, `GW_JTLMS1_CM.PcbLib` 1, `Tracks.v5.PcbLib` 13, `Tracks.v6.PcbLib` 13, the `.IntLib` 1). The gate reads the libraries of `qa/data/pcbnew/plugins/altium/pcblib/`. After the run `git -C D:/kelvin/ref/kicad status --short --ignored` printed nothing.

- Files: `pcb_library.rs` (`ALTIUM_PCB::ParseFootprint`, with the region-pad fold and the jumpered-pad numbering) and, in `designer.rs`, `can_read_library`, `loadAltiumLibrary`, `FootprintEnumerate` and `FootprintLoad`. The plugin row is the first of `LIBRARY_PLUGINS` (registry order). `LibraryPlugin::footprint_load` takes the `WxLog` now, because `ParseFootprint` reports to the `WXLOG_REPORTER`; the conversion drains it after each load, as it does after the enumeration.
- The earlier agent's uncommitted files (taken over from the stopped worktree, rule 18 of `lanes.md`): `pcb_library.rs` (new) and visibility changes in `pcb_board.rs`, `pcb_compound_file.rs`, `pcb_fold.rs`, `pcb_pads.rs`, `pcb_texts.rs`. I read `pcb_library.rs` against `altium_pcb.cpp` lines 954 to 1367 and found no difference; the whole changed set compiled at the first try. The two dead-code warnings of `pcb_board.rs` are gone: `ParseFootprint` calls `convert_component_body6_to_footprint_item` and `helper_fill_mechanical_layer_assignments`.
- The corpus has no `.IntLib`. `xtask/fixtures/import/altium/Espressif.IntLib` (103 kB) is a hand-built compound file with one `PCBLib` stream: `0x02`, then the zlib-compressed `Espressif ESP32-WROOM-32.PcbLib` (the `DecodeIntLibStream` branch for compressed streams). Kelvin and kicad-cli write the same footprint from it. The branch for a stream with the header `0x00` is not exercised: it needs a fixture of 236 kB.
- `test_altium_pcblib_import.cpp` (every footprint of 3 libraries against the `.pretty` reference; `CheckFootprint`) and `test_altium_custom_pad_issue23933.cpp` (pad 1 and 2 of `GW JTLMS1_CM` are single custom pads with the anchors named there) are not ported as tests: the gate compares the whole saved footprint with kicad-cli's, which includes every field that those tests check.
- An exception of the plugin (`Footprint 'x' not found in 'path'`, `Component name not found`) goes to the job as the error of the conversion, which fails it without a message (`JobExportFpUpgrade` passes no reporter).

## Slice 4: the schematic side (2026-11-19)

Files, all under `crates/engine/src/import/altium/`: `parser_sch.rs` and `parser_sch_items.rs` (`altium_parser_sch`), `sch_loader.rs` (`SchLoader`, the record dispatcher), `sch_records.rs`, `sch_shapes.rs`, `sch_ports.rs`, `sch_sheet.rs`, `sch_helpers.rs` (the record handlers), `sch_post.rs` (`CreateAliases`, `PostProcessBusLabels`, sheet names, `NormalizeRepeatedSheetInstances`), `sch_file.rs` (`LoadSchematicFile`, `ParseAltiumSch`, `ParseStorage`, `ParseAdditional`, `ParseFileHeader`, `ParseASCIISchematic`, `UpdateSymbolLinks`), `sch_lib.rs` (`.SchLib` and `.IntLib`: `ParseLibFile`, `ensureLoadedLibrary`, `can_read_library`, `enumerate_symbol_lib`). The row `Altium Designer` is the first of `SYMBOL_LIBRARY_PLUGINS` in `import/common/eeschema_jobs_handler.rs`, so `kicad-cli sym upgrade` reads `.SchLib` and `.IntLib`.

Gates on the lane head:

- `cargo xtask import-compare altiumdesigner`: equal 1 of 1 (`mounting_holes.SchLib`, byte-identical to `kicad-cli sym upgrade --force`). The corpus has no other `.SchLib` and no `.IntLib`.
- `cargo xtask import-altium sch` (`xtask/src/import_altium_sch.rs`): 10 pass, 0 failed (`kicad-cli` has no schematic import, so the gate is self-consistency): Kelvin's write, read, write is a fixed point; `kicad-cli sch upgrade --force` re-saves each page equal; symbol and junction counts equal the source records, wire, bus and label counts are at least the source counts (a harness adds bus lines and labels). `import-altium sch-pdf` also draws each import with `kicad-cli sch export pdf`. Drawings judged by eye (PyMuPDF renders, `D:/kelvin/tmp/altium-png/`): `it6251_core`, `3_mpcie`, `hierarchical_schematic_top` page 1, `1_cover` page 1, `harness_subscheet`. They look like KiCad imports; the Altium template title block overlaps the KiCad one, as in KiCad.
- `cargo test -p kelvin-engine --lib import::altium`: 26 passed. `tests_sch.rs` ports the tests of `test_altium_parser_sch.cpp` and `test_altium_sch_import.cpp` (unit fractions, sheet name sanitising, extensionless detection and matching, name derivation, text orientation compensation, bus label wrapping, issue 22943, 24843, 16903, 22908). Not ported: issue 24861 (a project import) and two `GetFieldValidationErrorMessage` cases.

Decisions and deviations:

- A repeated sheet loads into its own screen, as in KiCad; `normalize_repeated_sheet_instances` renumbers the pages and appends `_<sheet name>` to the references. A sheet with a missing file (or a converted signal harness) gets an empty screen whose file name is empty; the gate skips such pages.
- The root screen of a single-file import takes `<project>.kicad_sch` and the page `"#"`, as `SCH_EDIT_FRAME::importFile` leaves it.
- Images are PNG only. `PostProcessBusLabels` and `walkBusLine` skip KiCad's bounding box prefilter and use the hit test alone (same result). Aliases go to a `Vec` (no hash order is observable).
- Pages with a parameter named `FOOTPRINT` carry a second field whose name equals a mandatory field without case; the next read merges it, as in KiCad and Kelvin. The gate applies one read to such pages first (`aliased fields` in its report: Channel 2, Repeated_Schematic 7).
- Harness ports in an ASCII file are parsed before the ports, so they never attach; this follows the source.

## Open

- `LoadSchematicProject` (`.PrjPcb`: the `sch0..` properties, the virtual nil-uuid root, removal of sub-sheets from the root, hierarchical labels to global labels on top-level sheets), `ParseAltiumProjectVariants` (the `wxFileConfig` ini reader of `common/io/altium/altium_project_variants.cpp`; no caller exists in the PCB plugins either) and its use for symbol variants, and the default net class wire and bus width (`LoadedSchematic` returns the minima; Kelvin has no project net settings writer yet). No oracle exists for them (`kicad-cli` imports no schematic) and the caller is the project import flow of lane shell (`kicad/import_proj.cpp`), which waits for a new-project writer. The loader already takes a per-file parse into a given sheet frame, so the project loop is a small addition when that flow exists.
- QA test `NetNamesTakeSchematicCase`: it needs the `.CSPcbDoc` and a schematic; both loaders exist now, but the test runs through the project import.
- `.IntLib` schematic libraries: no corpus file; the compressed-stream branch is shared with the footprint reader (fixture `Espressif.IntLib`).
- `import/altium/parser_pcb.rs` is 1,180 lines (the file over 1,000 lines of the orchestrator's list; splitting it is a slice of its own).

## Parity rows

- 08-formats.md, Altium Designer board `.PcbDoc` and library `.PcbLib`, `.IntLib`: done (boards 7 of 7; libraries 5 of 5, see "Slice 3").
- 08-formats.md, CircuitMaker `.CMPcbDoc`, CircuitStudio `.CSPcbDoc`, SolidWorks `.SWPcbDoc`; 14-unassigned.md, SolidWorks: done (slice 2). CircuitMaker and SolidWorks have no corpus board: their note says so.
- 08-formats.md, Altium schematic `.SchDoc`, `.SchLib`, `.IntLib`: in progress; the single-file loader and the library loader are done (slice 4), the project import and project variants are open.
