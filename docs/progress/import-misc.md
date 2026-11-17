# Stream import-misc

Brief: `docs/briefs/wave5.md`, section `import-misc`. Branch `t3/import-misc-formats`. Build directory `C:/kelvin-build/target-import-misc`. Oracle copies under `D:/kelvin/oracle/import-misc/`.

Order: `kicad_legacy` (board, then schematic), `pcad`, `fabmaster`, `allegro`, `geda`, `ltspice`, then `ipc2581`, `odbpp`, `database`, `http_lib`.

## Layout

- `crates/engine/src/import/mod.rs`: one `pub mod <format>;` line per format, as the eagle and altium streams do.
- `crates/engine/src/import/kicad_legacy/`: port of `pcbnew/pcb_io/kicad_legacy/pcb_io_kicad_legacy.cpp` (board) and `eeschema/sch_io/kicad_legacy/sch_io_kicad_legacy.cpp` (schematic). The legacy symbol library reader stays in `engine::sch::legacy_lib` (erc stream).
- `xtask/src/import_misc.rs`: the gate `cargo xtask import-misc <format>` until the eagle stream's `import-compare` harness merges.

## Gate

`cargo xtask import-misc kicad_legacy`: for each legacy `.brd` of the corpus (8 in `qa/data/pcbnew/plugins/legacy_demos`, plus `qa/data/cli/artwork_generation_regressions/ZoneFill-Legacy.brd`), Kelvin's import, saved, against `kicad-cli pcb import` output (the oracle files `*.oracle.kicad_pcb` under `D:/kelvin/oracle/import-misc/legacy/`). Random uuids (items that the legacy format gives no id) are masked in both files. A file counts as "equal" when the masked texts are equal, and "equal as sets" when only the order of items differs (the writer sorts some items by uuid, which is random in both programs).

## Decisions

- A via without a drill in the file (`-1`) gets the drill of the default net class (the `ViaDrill` / `MicroViaDrill` of `$SETUP`) at load. KiCad keeps the drill undefined and writes `GetDrillValue()`, which reads the same default net class; the saved file is the same.
- Kept KiCad bug: a zone's net is set (`ZInfo`) before its layer (`ZLayer`), so `SetNetCode` sees a zone off copper and stores net 0. KiCad 10 writes legacy zones without a net. The port keeps it.
- Kept KiCad bug: the sort and de-duplication of the track width and via size lists in `loadSETUP` sit after the loop's only exit and never run. They do not reach the board file.

## Done

Nothing committed yet.

## Remaining

Everything in the brief.
