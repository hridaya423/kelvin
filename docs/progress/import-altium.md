# Stream import-altium

Brief: `docs/briefs/wave5.md`, section `import-altium`. Since 2026-11-18 a scope of lane `interchange` (`docs/progress/lane-interchange.md`): branch `t3/interchange-lane-port`, build directory `C:/kelvin-build/target-interchange`. Oracle and scratch data: `D:/kelvin/oracle/import-altium/`. The gate writes `kicad/` (cached `kicad-cli` output), `kelvin/`, `diff/` and `work*/` there; delete a board's directory under `kicad/` to refresh it. `gate-<n>.log` holds each gate run.

## Slices

1. The compound file layer and the Altium Designer board (`.PcbDoc`). Gate numbers below.
2. Circuit Studio, Circuit Maker, SolidWorks boards, and `--format auto` across them.
3. Schematic (`.SchDoc`), libraries (`.SchLib`, `.PcbLib`, `.IntLib`).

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

## Open

- Slice 3: the footprint libraries `.PcbLib` and `.IntLib` (`PCB_IO_ALTIUM_DESIGNER::FootprintEnumerate`, `FootprintLoad`, `loadAltiumLibrary`, `ALTIUM_PCB::ParseFootprint`). The corpus has 4 `.PcbLib` files under `qa/data/pcbnew/plugins/altium/pcblib/`. The oracle is `kicad-cli fp upgrade <lib> --output <dir>`, which converts a non-KiCad library through `PCB_IO_MGR::ConvertLibrary`; the shared harness already compares footprint libraries (Eagle: 2). The QA tests `test_altium_pcblib_import.cpp` and `test_altium_custom_pad_issue23933.cpp` come with it.
- The two dead-code warnings `DEFAULT_BOARD_THICKNESS_MM` and `convert_component_body6_to_footprint_item` (`pcb_board.rs`). Both are ported KiCad code that only `ParseFootprint` calls (`altium_pcb.cpp` line 1132), so they get their caller in slice 3. Removing them now would only re-add them then.
- Slice 3: the schematic and its libraries (`.SchDoc`, `.SchLib`, `.IntLib`, `eeschema/sch_io/altium/`).
- QA test `NetNamesTakeSchematicCase`: it needs the `.CSPcbDoc` (slice 2) and a schematic (slice 3).

## Parity rows

- 08-formats.md, Altium Designer board `.PcbDoc` and library `.PcbLib`, `.IntLib`: partial (boards 7 of 7; libraries in slice 3).
- 08-formats.md, CircuitMaker `.CMPcbDoc`, CircuitStudio `.CSPcbDoc`, SolidWorks `.SWPcbDoc`; 14-unassigned.md, SolidWorks: done (slice 2). CircuitMaker and SolidWorks have no corpus board: their note says so.
- 08-formats.md, Altium schematic `.SchDoc`, `.SchLib`, `.IntLib`: in progress (slice 3).
