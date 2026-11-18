# Stream import-altium

Brief: `docs/briefs/wave5.md`, section `import-altium`. Branch `t3/import-altium-pcb`. Build directory `C:/kelvin-build/target-import-altium`. Oracle and scratch data: `D:/kelvin/oracle/import-altium/`. The gate writes `kicad/` (cached `kicad-cli` output), `kelvin/`, `diff/` and `work*/` there; delete a board's directory under `kicad/` to refresh it. `gate-<n>.log` holds each gate run.

## Slices

1. The compound file layer and the Altium Designer board (`.PcbDoc`). Gate numbers below.
2. Circuit Studio, Circuit Maker, SolidWorks boards, and `--format auto` across them.
3. Schematic (`.SchDoc`), libraries (`.SchLib`, `.PcbLib`, `.IntLib`).

## Gate

`cargo xtask import-compare altium` (dev-next's shared harness, `xtask/src/import_compare.rs`). The corpus has seven Designer boards (`qa/data/pcbnew/plugins/altium/**/*.PcbDoc`); `fakeboard.PcbDoc` is not a compound file and is not read by the Designer plugin.

GATE_NUMBERS

Unit tests: `cargo test -j 4 -p kelvin-engine import::altium`.

TEST_NUMBERS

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
| `tests.rs` | `qa/tests/pcbnew/pcb_io/altium/test_altium_pcb_import.cpp`, the cases with synthetic input |

Also `crates/engine/src/import/common/embedded_files.rs` (the parts of `common/embedded_files.cpp` the importer needs).

## QA tests

- `test_altium_rule_transformer.cpp`: all four cases ported in `rule_transformer.rs`.
- `test_altium_pcb_import.cpp`: the synthetic cases are ported in `tests.rs` (NetCodeRejectsIdPastEnd, DimensionBoldPropertyParsing, ConnectedFullCircleArcPreservesRingGeometry, UnnamedNetPlaceholderAvoidsCollisions, ScopeExprMatchesPolygon, SelectAltiumPolygonRule_PriorityOrder, the helper part of Via_HoleReferencedMaskTenting, SlotDrillDimensionsSurviveUnsupportedRotation, PolygonVertexOutsideCoordinateRangeIsDiscarded). The cases that load a corpus board check a subset of the saved board; the gate compares the whole saved board, so they are not ported one by one. NetNamesTakeSchematicCase needs a `.CSPcbDoc` and a schematic: slices 2 and 3.
- `test_altium_pcblib_import.cpp`, `test_altium_custom_pad_issue23933.cpp`: libraries, slice 3.

## Shared edits (outside the owned paths)

- `import/common/pcbnew_jobs_handler.rs`: the Altium row of `PLUGINS`; `load_board` takes a `Reporter` for the plugin's `wxLog` messages, which the job writes to stderr as `HH:MM:SS: <level prefix><message>` (Error `Error: `, Warning `Warning: `, Info none; Debug messages are not shown by `kicad-cli`). Eagle's row ignores the reporter.
- `xtask/src/import_compare.rs`: masks the wxLog time stamps in stderr; masks v4 uuids inside quoted atoms (the derived v5 half of a footprint `path` stays compared); sorts the children of `footprint` and `members` (KiCad writes them in random-uuid order).
- `pcb/generator.rs`: `Generator.name` (the importer writes Altium union names; the parser sets "Tuning Pattern", as KiCad does on load).
- `pcb/drc/footprint_checks.rs`: `likely_attribute` is `pub(crate)` (the importer's `HelperSetFootprintMountingStyles` uses it).

## Lane base (2026-11-18)

The scope is now part of lane interchange (`docs/progress/lane-interchange.md`). The last stream commit `b4eba65` ("WIP", never built) is kept whole: the `ÿ` replacement in names is U+00A0, as in KiCad's source (bytes C2 A0); `set_poly_shape` moves to `pcb.rs` for the regions; a tests module. It builds on the lane base. The plugin row of the job handler now loads through `designer::load_board_for_job`, which writes the `REPORTER` messages to the shared `WxLog` (`WXLOG_REPORTER::Report`). Open from the merge: the dead-code warnings `DEFAULT_BOARD_THICKNESS_MM` and `convert_component_body6_to_footprint_item`.

## Decisions

- `kicad-cli pcb import` is `LoadBoard` then `SaveBoard`: no zone fill, no connectivity rebuild (`pcbnew/pcbnew_jobs_handler.cpp` `JobImport`).
- `ReadWxString` decodes the bytes as Latin-1 up to the first NUL inside the length. `ReadUnicodeString` keeps 16 bits per code, as a Windows `wchar_t` does.
- wxLog time stamps are UTC: the port has no time zone database. The gate masks them.
- `rule_transformer.rs` drops `CONST_FLOAT` and `fValue`: the tokenizer never makes them. `iValue` is an `i32` (a Windows `long`); an overflow clamps as `wcstol` does.

## Open

OPEN_ITEMS

## Parity rows

ROWS
