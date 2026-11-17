# Stream import-misc

Brief: `docs/briefs/wave5.md`, section `import-misc`. Branch `t3/import-misc-formats`. Build directory `C:/kelvin-build/target-import-misc`. Oracle copies under `D:/kelvin/oracle/import-misc/<format>/`.

Order: `kicad_legacy` (board, then schematic), `pcad`, `fabmaster`, `allegro`, `geda`, `ltspice`, then `ipc2581`, `odbpp`, `database`, `http_lib`.

Every command: `CARGO_TARGET_DIR=C:/kelvin-build/target-import-misc TMP=D:/kelvin/tmp TEMP=D:/kelvin/tmp KICAD_CLI=D:/KiCad/bin/kicad-cli.exe`, `-j 4` on builds.

## Layout

- `crates/engine/src/import/mod.rs`: one `pub mod <format>;` line per format, as the eagle and altium streams do.
- `crates/engine/src/import/kicad_legacy/`: port of `pcbnew/pcb_io/kicad_legacy/pcb_io_kicad_legacy.cpp` (`board.rs`, `footprint.rs`, the C line helpers in `cline.rs`) and `eeschema/sch_io/kicad_legacy/sch_io_kicad_legacy.cpp` (schematic, in progress). The legacy symbol library reader stays in `engine::sch::legacy_lib` (erc stream).
- `xtask/src/import_misc.rs`: the gate `cargo xtask import-misc <format> [filter]` until the eagle stream's `import-compare` harness merges.

Public API: `kelvin_engine::import::kicad_legacy::board::load_board(source, bytes) -> Result<Board, IoError>`.

## Gate

`cargo xtask import-misc kicad_legacy`: each legacy `.brd` of the corpus (8 boards in `qa/data/pcbnew/plugins/legacy_demos`, plus `qa/data/cli/artwork_generation_regressions/ZoneFill-Legacy.brd`; 10 files), Kelvin's import, saved, against `kicad-cli pcb import --output` on a private copy. The oracles are stored at `D:/kelvin/oracle/import-misc/kicad_legacy/<path under ref/kicad>.kicad_pcb`. Random uuids (items that the legacy format gives no id) are masked in both files; legacy timestamps (`00000000-0000-0000-0000-…`) are compared.

A file is "equal" when the masked texts are equal, and "equal as a set of items" when the sorted lists of top-level items are equal. The second measure is needed: KiCad's writer sorts footprints, drawings, tracks and zones by type and uuid, and breaks ties by pointer address. Legacy boards have many ties (random uuids for tracks; footprints that share one timestamp, such as the 8 `SIM72` in `video.brd`). Two `kicad-cli` runs on `ecc83-pp.brd` gave different track orders, so the text order is not reproducible even by KiCad.

Result on 2026-11-17: equal 0, equal as a set of items 10, different 0, failed 0, no oracle 0.

## Paused 2026-11-17 20:52 (orchestrator: memory limit)

- Last: legacy schematic reader (`import/kicad_legacy/schematic.rs`, `schematic_symbol.rs`, unit test passes), the dispatch in `sch/hierarchy.rs`, the gate `import-misc kicad_legacy_sch` (SVG plot and ERC set), and a fix in `sch/plot/symbol.rs` (overplot of an overlapping symbol without a library symbol). The gate with the plot fix has not run yet. Before the fix, ecc83: SVG different (missing symbol fields), ERC different only in `wire_dangling` items (pointer order; the gate now compares those by item count).
- Next: run the gate on ecc83 and read the SVG differences (first one was a text `textLength` 9.8 against 21.09 at line 3329), then all 30 legacy files; then merge dev-next, tests, slice report.
- First command: `CARGO_TARGET_DIR=C:/kelvin-build/target-import-misc TMP=D:/kelvin/tmp TEMP=D:/kelvin/tmp KICAD_CLI=D:/KiCad/bin/kicad-cli.exe cargo xtask import-misc kicad_legacy_sch ecc83`

Found: `kicad-cli sch upgrade` cannot upgrade a legacy `.sch` in KiCad 10.0.8. `JobUpgrade` loads the file with the legacy reader, then loads it again with the S-expression reader, which fails with "Expecting '(' … line 1, offset 1" (exit 2). The schematic gate therefore compares the SVG plot and the ERC. In `kicad-cli` a legacy symbol has no library symbol (no netlist component, no body in the plot), but its fields are plotted where it overlaps another symbol.

## Decisions

- A via without a drill in the file (`-1`) gets the drill of the default net class (the `ViaDrill` / `MicroViaDrill` of `$SETUP`) at load. KiCad keeps the drill undefined and writes `GetDrillValue()`, which reads the same default net class; the saved file is the same.
- Kept KiCad bug: a zone's net is set (`ZInfo`) before its layer (`ZLayer`), so `SetNetCode` sees a zone off copper and stores net 0. KiCad 10 writes legacy zones without a net.
- Kept KiCad bug: the sort and de-duplication of the track width and via size lists in `loadSETUP` sit after the loop's only exit and never run. They do not reach the board file.
- Kept KiCad bug: `is_leg_copperlayer_valid` gets new layer ids for blind vias, as in `loadTrackList`.
- Dimension height: `UpdateHeight( crossBarF, crossBarO )` takes the crossbar's far point as its start. The `double` to `int` assignment of `m_height` truncates.

## Done

- Legacy board reader: all sections of `pcb_io_kicad_legacy.cpp` (`$GENERAL`, `$SHEETDESCR`, `$SETUP`, `$EQUIPOT`, `$CLASS`, `$MODULE` with pads, shapes, texts and 3D, `$DRAWSEGMENT`, `$TEXTPCB`, `$TRACK`, `$ZONE`, `$CZONE_OUTLINE`, `$COTATION`, `$PCB_TARGET`). Gate passes on 10 of 10 files.

## Remaining

- Legacy schematic reader (`sch_io_kicad_legacy.cpp` load side), with a gate against `kicad-cli sch upgrade`.
- Legacy footprint library (`.mod`, `LP_CACHE`): not yet ported.
- pcad, fabmaster, allegro, geda, ltspice, ipc2581, odbpp, database, http_lib.
- `pcb import` CLI job (shared with the eagle and altium streams).
- Parity rows: 08-formats.md rows 25–28, 44–46, 48, 56, 58; 12-programs.md rows 186, 196; 14-unassigned.md rows 349, 538–542, 606–608, 610, 613, 615. All open until each format lands.
