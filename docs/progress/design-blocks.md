# Stream design-blocks

Branch `t3/implement-design-blocks`. Brief: `docs/briefs/ui.md`, section `design-blocks`, and the orchestrator's block of 21:20 on 2026-11-17. Build directory `C:/kelvin-build/target-design-blocks`, debug profile, `-p kelvin-engine -p kelvin-cli -p xtask` for slice 1. Every cargo command:

`CARGO_TARGET_DIR=C:/kelvin-build/target-design-blocks TMP=D:/kelvin/tmp TEMP=D:/kelvin/tmp KICAD_CLI=D:/KiCad/bin/kicad-cli.exe cargo ... -j 4`

Scratch and oracle data: `D:/kelvin/design-blocks`.

## Resume

1. Read this file, then `crates/engine/src/design_block/` and `crates/engine/src/core/design_block.rs`.
2. The list "Slice 1 plan" gives the order; the first unchecked item is next.
3. Commit before every build.

## Slice 1 plan (engine)

- [x] Format: `DesignBlock`, the `.kicad_block` folder I/O, the metadata JSON as nlohmann `dump(0)` writes it (`design_block/mod.rs`).
- [x] Library tables: the project's and the global `design-block-lib-table`, read at each call; `NormalizePath`; create a library (`design_block/library.rs`).
- [x] File staging: a command stages library writes on the `Commit`; `Engine::apply` writes them after the calls succeed and reverts the design if a write fails; a preview writes nothing; undo leaves the files.
- [ ] Queries: `design_block.libraries`, `design_block.list`, `design_block.info`.
- [ ] Library commands: `design_block.create_library`, `design_block.delete`, `design_block.set_properties`.
- [ ] Schematic save: sheet, selection, update from sheet, update from selection, save to linked.
- [ ] Board save: board, selection, update from board, update from selection, save to linked.
- [ ] Schematic place and place linked.
- [ ] Board place and place linked.
- [ ] Apply layout (needs `MULTICHANNEL_TOOL::RepeatLayout`).
- [ ] Draw sheet from design block.
- [ ] Gate: scripted cases against KiCad (board through KiCad's `pcbnew` Python module, schematic through the sheet's own save and `kicad-cli sch upgrade`), the QA tests.

## Decisions

- Block names in a library are sorted. KiCad lists them in file-system order and its tree sorts them.
- Library tables are read from disk at each call, so a library that a command creates counts in the next call without a reopen.
