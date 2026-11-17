# Stream import-altium

Brief: `docs/briefs/wave5.md`, section `import-altium`. Branch `t3/import-altium-pcb`. Build directory `C:/kelvin-build/target-import-altium` (orchestrator, 19:08). Oracle and scratch data: `D:/kelvin/oracle/import-altium/` (`src/` holds private copies of `qa/data/pcbnew/plugins/altium`, `qa/data/eeschema/plugins/altium`, and the `fakeboard.*` files; `out/` holds `kicad-cli` output).

## Slices

1. The compound file layer and the Altium Designer board (`.PcbDoc`). In progress.
2. Circuit Studio, Circuit Maker, SolidWorks boards.
3. Schematic (`.SchDoc`), libraries (`.SchLib`, `.PcbLib`, `.IntLib`).

## Files (engine, `crates/engine/src/import/altium/`)

| Rust file | KiCad source | State |
| --- | --- | --- |
| `compound_file_reader.rs` | `thirdparty/compoundfilereader/compoundfilereader.h` | written |
| `binary_parser.rs` | `common/io/altium/altium_binary_parser.cpp` | written |
| `ascii_parser.rs` | `common/io/altium/altium_ascii_parser.cpp` | written |
| `props_utils.rs` | `common/io/altium/altium_props_utils.cpp` | written |
| `parser_utils.rs` | `common/io/altium/altium_parser_utils.cpp` | written |
| `parser_pcb.rs` | `pcbnew/pcb_io/altium/altium_parser_pcb.cpp` (enums, property records) | written |
| `parser_pcb_records.rs` | same file (binary records: arc, body, pad, via, track, text, fill, region) | next |
| `pcb_compound_file.rs` | `pcbnew/pcb_io/altium/altium_pcb_compound_file.cpp` | next |
| `pcb*.rs` | `pcbnew/pcb_io/altium/altium_pcb.cpp` | not started |
| `rule_transformer.rs` | `pcbnew/pcb_io/altium/altium_rule_transformer.cpp` | not started |
| `designer.rs` | `pcbnew/pcb_io/altium/pcb_io_altium_designer.cpp` | not started |

Nothing is built yet. No gate has run.

## Gate design (decided)

`cargo xtask import-compare altium`: for each board, `kicad-cli pcb import --format altium` output against Kelvin's import saved with `write_board`.

- KiCad gives every imported item a random version-4 uuid and writes footprints, drawings, tracks and zones in uuid order (`BOARD_ITEM::ptr_cmp`). Two `kicad-cli` runs on `issue24847/PCB1.PcbDoc` differ only in v4 uuids and in that order (checked 19:02). The first part of a footprint `path` is a random v4 uuid; the second is a v5 uuid derived from the source.
- So the compare masks every v4 uuid on both sides and compares the children of `kicad_pcb` and of each `footprint` as multisets; everything else compares in order. A v5 (derived) uuid stays unmasked and must be equal.

## Decisions

- `kicad-cli pcb import` is `LoadBoard` then `SaveBoard`: no zone fill, no connectivity rebuild (`pcbnew/pcbnew_jobs_handler.cpp` `JobImport`).
- KiCad's `wxLogError` messages from the parser are collected in a `Log` (a list of strings) on the importer; where `kicad-cli` shows them is not checked yet.
- `ReadWxString` decodes the bytes as Latin-1 up to the first NUL inside the length.
- `ReadUnicodeString` keeps 16 bits per code, as a Windows `wchar_t` does (the oracle runs on Windows).

## Paused 2026-11-17 20:52 (orchestrator: memory limit)

- Last: wrote `pcb.rs`, `pcb_board.rs`, `pcb_dimensions.rs`, `pcb_primitives.rs`, `pcb_regions.rs`, `pcb_pads.rs`, `project_variants.rs`, `import/common/embedded_files.rs` (all unbuilt WIP); was reading `HelperCreateTuningPatterns` (altium_pcb.cpp 5352-5493) — `Generator` needs a `name` field (oracle keeps Altium union names), a small shared edit in `pcb/generator.rs`.
- Next: write `pcb_fold.rs` (tuning patterns, mounting styles, fold copper into pads, stackups), `pcb_texts.rs`, fix `pcb.rs` (`polygon_fills`, `fix_radial_dimensions`, `center_board`), register modules in `altium/mod.rs`, write `designer.rs`, then build and fix errors.
- First command on resume: `CARGO_TARGET_DIR=C:/kelvin-build/target-import-altium TMP=D:/kelvin/tmp TEMP=D:/kelvin/tmp KICAD_CLI=D:/KiCad/bin/kicad-cli.exe cargo build -j 4 -p kelvin-engine` only after the files above exist; before that, `sed -n 5534,5811p D:/kelvin/ref/kicad/pcbnew/pcb_io/altium/altium_pcb.cpp` to continue the fold port.
