# Stream design-blocks

Lane `schematic` (branch `t3/schematic-lane-port`, build directory `C:/kelvin-build/target-schematic`) since
2026-11-18; before it, branch `t3/implement-design-blocks`. Brief: `docs/briefs/ui.md`, section `design-blocks`.
Scratch and oracle data: `D:/kelvin/design-blocks`. Every cargo command:

`CARGO_TARGET_DIR=C:/kelvin-build/target-schematic TMP=D:/kelvin/tmp TEMP=D:/kelvin/tmp KICAD_CLI=D:/KiCad/bin/kicad-cli.exe cargo ... -j 4`

## Resume

1. Read this file, then `crates/engine/src/design_block/` and `crates/engine/src/core/design_block.rs` with its
   `sch.rs` and `pcb.rs`.
2. "Remaining" gives the order. Commit before every build.

## State

Round 1 of lane `schematic`: the engine slice is done with its gate, except Apply Layout, which waits for the multichannel tool of
stream `sync` (lane `board`). Slice 2 (the panel with search and previews) waits for `app-tools`.

## Gate numbers

`cargo xtask design-blocks` (2026-11-19, release xtask at `ee78f9e7`; the commits after it change tests only): equal
59, different 0, failed 0, 8 selections empty (the board holds no item of that kind), 72 s. Cases: 9 boards
(`pic_programmer`, `video`, `kit-dev-coldfire-xilinx_5213`, `ecc83-pp`, `interf_u`, `multichannel_mixer`, `StickHub`,
`CM5_MINIMA_3`, `microwave`), each saved whole (`design_block.save_board` against `kicad-cli pcb upgrade --force`) and
with 6 selections (footprints, tracks, drawings, zones, groups, all; `design_block.save_selection` against KiCad's
`SaveSelectionAsDesignBlock` through its `pcbnew` Python module), and 4 flat schematic roots (`interf_u`, `ecc83-pp`,
`sonde xilinx`, `StickHub`; `design_block.save_sheet` against `kicad-cli sch upgrade --force`). Work folders:
`D:/kelvin/design-blocks/gate/{kelvin,kicad}/<case>`.

The first run of round 1 had equal 55, different 3, failed 1: the 3 sheet cases differed only by `(embedded_fonts no)`
(an artefact of the upgrade job, see Decisions), and `RoyalBlue54L-Feather` has sub-sheets, which a block refuses as
KiCad does.

Tests: `core/design_block/tests.rs`, 9 tests (the QA tests below, a selection save, two placements, Draw Sheet from
Design Block, properties, a board selection, and the updates from the selection, the sheet and the board).

## Slice 1 (engine)

- [x] Format: `DesignBlock`, the `.kicad_block` folder I/O, the metadata JSON as nlohmann `dump(0)` writes it
  (`design_block/mod.rs`).
- [x] Library tables: the project's and the global `design-block-lib-table`, read at each call; `NormalizePath`;
  create a library (`design_block/library.rs`).
- [x] File staging: a command stages library writes on the `Commit`; `Engine::apply` writes them after the calls
  succeed and reverts the design if a write fails; a preview writes nothing; undo leaves the files.
- [x] Queries: `design_block.libraries`, `design_block.list`, `design_block.info`.
- [x] Library commands: `design_block.create_library`, `design_block.delete`, `design_block.set_properties`.
- [x] Schematic save: `design_block.save_sheet`, `design_block.save_selection`, `design_block.update_from_sheet`,
  `design_block.update_from_selection`, `design_block.save_to_linked`.
- [x] Board save: `design_block.save_board`, `design_block.save_selection`, `design_block.update_from_board`,
  `design_block.update_from_selection`, `design_block.save_to_linked`.
- [x] Place: `design_block.place` and `design_block.place_linked`, on a sheet and on the board.
- [x] Draw Sheet from Design Block: `design_block.place_as_sheet` (round 1 of lane `schematic`).
- [ ] Apply Layout: needs `MULTICHANNEL_TOOL::RepeatLayout` (`pcbnew/tools/multichannel_tool.cpp`), which brief
  `sync.md` assigns to stream `sync` (`crates/engine/src/pcb/multichannel/`). Blocked until it is on `dev-next`.
- [x] Gate `cargo xtask design-blocks` and the QA tests.

## QA tests

- `qa/tests/eeschema/test_design_block_duplicate.cpp` (`TestMultipleDesignBlocksGroupIntegrity`,
  `TestDesignBlockDuplicateUuidHandling`): `core::design_block::tests::placing_a_block_twice_keeps_uuids_unique_and_groups_whole`
  places one block twice, checks that every uuid is held once and that each group keeps its two members, saves, and
  reopens.
- `qa/tests/common/test_design_block_io.cpp`: `ShowTypeIsLocaleIndependent` and `EnumFromStrRoundTrips` are
  `core::design_block::tests::the_library_type_token_is_kicad_in_any_case`. `EnumFromStrAcceptsLegacyTranslatedToken`
  has no counterpart: Kelvin has no translation catalog, so `_( "KiCad" )` is `KiCad`, which the case-insensitive
  match takes already.

## Decisions

- Block names in a library are sorted. KiCad lists them in file-system order and its tree sorts them.
- Library tables are read from disk at each call, so a library that a command creates counts in the next call without
  a reopen.
- The pcbnew Python oracle stays (`xtask/src/design_blocks_oracle.py`). `kicad-cli` has no design block command, and
  only KiCad's own code can say what `SaveSelectionAsDesignBlock` writes for a selection. The gate runs it with KiCad's
  `python.exe` (`D:/KiCad/bin/python.exe`, next to `kicad-cli`) on private copies, with a 600 s timeout and no window.
  Its footprint copies give fields new random identifiers, as Kelvin's do; the gate reads every identifier that the
  source board does not hold as `<new>`, so the identifiers that must be kept are still compared.
- The schematic selection has no oracle: KiCad 10 has no Python module for eeschema, and `kicad-cli` cannot run
  `SaveSelectionAsDesignBlock`. The engine tests cover it. The sheet case of the gate compares Save Current Sheet as
  Design Block with `kicad-cli sch upgrade --force`, which writes the root sheet as KiCad's save does; sub-sheets have
  no oracle, because `sch upgrade` writes the root file only.
- Draw Sheet from Design Block refuses a sheet file that the schematic uses or that exists, where KiCad asks whether
  to link the sheet to it. The command copies the block's schematic file as `wxCopyFile` does, then loads it as the
  new sheet's screen, gives new identifiers to the items whose identifiers the design holds
  (`ReplaceDuplicateTimeStamps`), adds the symbol instances, annotates as the tool does, and groups the sheet.
  A block schematic with sheets is refused, as the block save refuses it.

- The gate's selections leave out generators (tuning patterns): KiCad's Python module has no wrapper for them, so
  `board.Generators()` yields objects that the oracle cannot read or select.
- The gate leaves out boards with teardrops (`complex_hierarchy`): teardrop zones have no uuid in the file, so each
  load gives them new random identifiers, and KiCad's teardrop priority order differs between two loads of one file.
- The gate leaves out `tiny_tapeout`: one oracle run takes more than its 600 s timeout.
- The gate's project copies leave out the other editor's documents (the schematic for a board case, the board for a
  sheet case). In a KiCad 5 project a footprint's uuid equals its symbol's uuid, and the engine's lookup of an
  identifier across documents refuses such a pair (engine core; reported).
- The sheet case compares Kelvin's block without the line `(embedded_fonts no)`: `kicad-cli sch upgrade` saves a
  sheet that it loads again outside the schematic's top-level sheets, so it never writes that line, which
  `SCH_IO_KICAD_SEXPR::Format` anchors to the first top-level sheet. The editor's block save of a root sheet writes
  it, and so does Kelvin's.
- Update Design Block from Selection with a linked group in the selection saves the group's members and the other
  selected items, as both editors keep the other items in the selection after `selection.Remove( group )`; the other
  items then join the group. Before round 1 the port saved the members only.
- Update Design Block from Current Sheet takes the description, keywords and fields, not the name: KiCad's properties
  dialog of an update disables the name. Before round 1 the command read the undeclared `name` argument and panicked on
  every call.

## Remaining

- Apply Layout (see above).
- Slice 2 (done for the schematic view, 2026-11-20): `shell/design_blocks.rs`, the panel with search, tree, detail and the actions. Open: the preview in the panel, the board editor's panel, the properties dialog with the default fields table, double click to place.
