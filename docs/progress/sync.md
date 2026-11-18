# Stream `sync`: progress

Brief: `docs/briefs/sync.md`. Branch: `t3/sync-pcb-schematic`. Build directory: `C:/kelvin-build/target-sync` (debug only). Scratch data: `D:/kelvin/sync`. Private kicad-cli copies: `D:/kelvin/oracle/sync/`.

## Resume

1. Build: `CARGO_TARGET_DIR=C:/kelvin-build/target-sync TMP=D:/kelvin/tmp TEMP=D:/kelvin/tmp KICAD_CLI=D:/KiCad/bin/kicad-cli.exe cargo build -j 4 -p kelvin-engine -p kelvin-cli -p xtask`.
2. Next item: the first item under "Remains" below.
3. Before a slice report: `git merge dev-next`, `cargo test`, the gate on the merged head, numbers in this file, commit.

## Done

- Netlist reader: `crates/engine/src/pcb/netlist_reader/` (`pcb_netlist.cpp`, `kicad_netlist_reader.cpp`, `legacy_netlist_reader.cpp`, `netlist_reader.cpp`). `Kiid::from_name` (sha1 name-based UUID) in `kiid.rs`.
- Updater: `crates/engine/src/core/sync/`.
  - `board_netlist_updater.rs`: `BOARD_NETLIST_UPDATER::UpdateNetlist` with all dialog options and the dry run.
  - `updater_parameters.rs`: `updateFootprintParameters`, fields.
  - `updater_nets.rs`: pad nets, zone and via nets, `testConnectivity`, `RemoveUnusedNets`.
  - `updater_variants.rs`: footprint variants and the board variant registry.
  - `exchange.rs`: `PCB_EDIT_FRAME::ExchangeFootprint` and `FixUpPadsForBoard`.
  - `similarity.rs`: the `Similarity` functions of pads, shapes, texts, text boxes, fields, zones, points and groups, and `matchItemsBySimilarity`.
  - `mod.rs`: command `board.update_from_schematic` (`DIALOG_UPDATE_PCB::PerformUpdate`, `OnNetlistChanged`, `FetchNetlistFromSchematic`).
- Commit output channel: `Commit::output`, `Applied.output` (omitted from JSON when empty). `Picker::BoardVariants`, `Commit::set_board_variants`.
- `pcb_pack::spread_footprints` takes (sheet, reference, box) and groups by sheet, as `SpreadFootprints( ..., aGroupBySheet = true )`.
- Lane `board`, 2026-11-18: the code builds and its tests pass on the lane branch (1,226 engine, CLI and xtask tests). CLI `kelvin pcb update BOARD` (`crates/cli/src/update.rs`): `board.update_from_schematic` with the flags `--dry-run`, `--relink-footprints`, `--no-replace-footprints`, `--delete-extra-footprints`, `--override-locks`, `--no-update-fields`, `--remove-extra-fields`, `--transfer-groups`; prints the report rows as `severity: message` and the empty rows of `ReportTail` as blank lines, saves the board in place unless `--dry-run` (only the board: `Engine::save` would also write an old-format schematic in the new format, as `SaveProject` does), exits 1 when a row is an error. kicad-cli has no update command, so `crates/cli/src/main.rs` routes `pcb update` before the kicad-cli tree, as it routes `render` and `mcp`, and `cli-parity` does not see it.
- `cargo xtask sync-compare [filter]` (`xtask/src/sync.rs`), the no-op part (2) of the gate: for each report of the DRC store (`KELVIN_ORACLE/drc`, 301 boards, each with a `schematic_parity` list; 248 lists are empty) whose board has a `.kicad_pro` and a `.kicad_sch` of its name, and whose parity list is empty, the update with the dialog's defaults must make no change that the parity test checks. The engine only reads the corpus project, as `core-fuzz` does, so no copy is made.
  - Lane `board`, 2026-11-18: the first run asked for an unchanged board and found 29 changed boards. Each change was of a kind that `DRC_TEST_PROVIDER_SCHEMATIC_PARITY` does not compare: sheet name and sheet file, unit metadata, `exclude_from_pos_files`, and field updates from `~` to an empty Datasheet (parity's `isBlank` reads both as blank; `updateFootprintParameters` compares the texts as they are). The gate now passes a change whose action rows are all of the kinds `update_sheetname`, `update_sheetfile`, `update_units`, `exclude_from_pos_files`, `blank`, `add_net` or `remove_net` (parity compares pad nets, not the net list; `RemoveUnusedNets` removes only nets without pads), or are `update_fields` rows whose footprint keeps its non-blank fields, or are `reconnect_pad` rows from one `unconnected-` name to another. Parity accepts a pad net that starts with `unconnected-` and with the schematic net name. `qa/data/pcbnew/unconnected-netnames` needs this: its footprint has two pads "1" and the symbol one pin, and an older KiCad named the second pad's net `unconnected-(TP1-Pad1)_0`. KiCad 10 starts the suffix at 1 (`updateComponentPadConnections`, `jj = 1`), so its update reconnects the pad to `_1`, as the port does. It counts these boards and their row kinds apart. Any other action row, or an added or removed item without one, fails the gate.

## Gate numbers

Lane `board`, 2026-11-18, head `f412b8b` (release build in `C:/kelvin-build/target-board`): `xtask sync-compare`, the no-op part. Of 301 DRC reports, 209 boards have no schematic of their name and 52 have parity violations; of the other 40, 11 come out unchanged, 29 change only where parity does not check, 0 change where it checks, 0 fail; 3.4 s. Row kinds of the 29: `update_units` 217, `update_sheetname` 101, `blank` 58, `update_fields` with a blank datasheet 53, `update_sheetfile` 29, `exclude_from_pos_files` 16, and one each of `add_net`, `reconnect_pad` between `unconnected-` names, and `remove_net` (`unconnected-netnames`).

## Remains

1. `xtask sync-compare`: the repair part (3) and the back-annotation part (4) of the gate; the parity part (1) waits for item 2.
2. `sync.status` with drc-misc's `DRC_TEST_PROVIDER_SCHEMATIC_PARITY` once it lands.
3. Back-annotation: `sch/backannotate.rs`, `schematic.update_from_board`, `MAIL_PCB_GET_NETLIST`, CLI `kelvin sch update-from-pcb`.
4. Netlist import command.
5. Multichannel: `board.repeat_layout`, placement rule areas, component classes.
6. Cross-probing queries `sync.board_item_for`, `sync.schematic_item_for`.
7. Ported KiCad tests, core-fuzz, the from-empty MCP gate, parity rows.
8. The zone refill after an update that added footprints: `m_commit.Push( ..., m_newFootprintsCount ? ZONE_FILL_OP : 0 )`. The WIP commit `3851ba8` of 2026-11-17 removed the write-only counter `new_footprints_count` and its getter, which nothing called; the lane kept that removal (2026-11-18). The refill comes back with the counter when the command stages a refill (`zone.fill` of the zones stream).

## Decisions

- The updater lives in `core/sync/`, not in `pcb/netlist_reader/`: it needs core's footprint loading, flip, rotate, text style and uuid reset. It works on a clone of the board; adds and exchanges are staged until `push()`, as `BOARD_COMMIT` stages them. The result is diffed by uuid into commit operations. The spread of new footprints runs in the same commit.
- The netlist comes from the in-memory schematic: the XML exporter formats it as KiCad netlist text, and the netlist reader reads it back, as `MAIL_SCH_GET_NETLIST` does.
- List index replaces pointer order where KiCad breaks ties by pointer (`matchItemsBySimilarity`, `GetConnectedPads`).
- `RemoveUnusedNets` keeps the names in the net list (nets only grow in a commit); items on removed nets go to net 0.
- Not ported, with reason: `FP_JUST_ADDED` (UI flag); the pin function cache (never read); `AnnotatePowerSymbols` (power symbols are not netlisted to the board); `ApplyDefaultSettings` (its style flags are false by default); applying design block layouts (refused); dynamic component classes (they do not change the file); similarity of dimensions, reference images, tables and barcodes (they score 0, so they keep fresh uuids).

## Kept KiCad behaviour

- A via with no net gets "Via connected to unknown net ()".
- The removal of excess board variants compares names case-sensitively in one place and case-insensitively in another, as KiCad does.
- `DeleteVariant` acts on the live footprints before push, so added and replacement footprints keep the variant.
- `isInNetlist` matches paths with `StartsWith`.

## Merge note

The drc-misc branch has `pcb/netlist_reader.rs` and `test_netlist`. On merge, delete their file; `sync.status` calls their parity provider.
