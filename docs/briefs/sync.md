# Brief: sync

Stream name: `sync`. Build directory: `D:/kelvin/target-sync`. Needs `pcb-edit`, `sch-edit`, and `sch-connectivity` on `dev`. Build `-p kelvin-engine -p kelvin-cli -p xtask`.

## Goal

One command brings the board in line with the schematic, and one command brings the schematic in line with the board, with KiCad's result in both directions. An agent that changed a schematic calls `board.update_from_schematic` and gets the list of what changed (footprints added, replaced, removed; nets changed; fields changed), the same list that KiCad's dialog shows. The agent can ask for that list without a change (`dry_run`), which is how it reviews a change before it applies it.

This closes the exit gate of the plan: a scripted session builds a small board from an empty project through MCP only.

## What exists on your branch

- `crates/engine/src/sch/netlist/` (`docs/progress/sch-connectivity.md`, `docs/progress/sim-models.md`): the netlist exporters. The KiCad S-expression netlist equals `kicad-cli` on 235 of 239 corpus projects.
- `crates/engine/src/core/` (`docs/progress/engine-core.md`): `Engine`, `Commit`, the command registry, `kelvin mcp`. The board commands and the schematic commands of the pcb-edit and sch-edit streams are in files of that directory; their progress files list them. Annotation (`annotate.cpp`, `sch_reference_list.cpp`) is in sch-edit.
- `crates/engine/src/pcb/connectivity/` and `crates/engine/src/pcb/export/` (`pcb/footprint_flip.rs`).
- Footprint libraries: `crates/engine/src/project/` reads `fp-lib-table`; `crates/engine/src/pcb/` reads a `.kicad_mod` file (the pcb-io-2 stream closes the stock-library gate).

(The orchestrator adds here what changed since this brief was written.)

## Owned paths

- `crates/engine/src/pcb/netlist_reader/` (new)
- `crates/engine/src/sch/backannotate.rs` (new; split it if it passes 1,000 lines)
- `crates/engine/src/core/sync.rs` (new): the commands and queries, with rows in `COMMANDS` and `QUERIES`
- `crates/engine/src/pcb/multichannel/` (new)
- `xtask/src/sync.rs` (plus the smallest edit in `xtask/src/main.rs`)
- `docs/progress/sync.md`

## Work

KiCad source is in `D:/kelvin/ref/kicad`.

1. `pcbnew/netlist_reader/`: `pcb_netlist.cpp` (`NETLIST`, `COMPONENT`, `COMPONENT_NET`, variants), `netlist_reader.cpp`, `kicad_netlist_reader.cpp` (the S-expression netlist parser), `legacy_netlist_reader.cpp`, `netlist.cpp` (footprint loading for a netlist). The board side receives the netlist as a value: build the `NETLIST` directly from the schematic through the port's exporter data, as `PCB_EDIT_FRAME::FetchNetlistFromSchematic` does through the Kiway mail (it sends the S-expression text; keep one path: text through the parser, so that a netlist file on disk and the live schematic take the same road).
2. `pcbnew/netlist_reader/board_netlist_updater.cpp`, complete, with every option of `DIALOG_UPDATE_PCB` (`pcbnew/dialogs/dialog_update_pcb.cpp`: match by reference or by uuid path, delete unused footprints, replace footprints, override locks, update fields, remove extra fields, transfer groups, update component classes, variants) and its dry-run mode. Keep its message list: the text, the severity, and the order. `PCB_EDIT_FRAME::OnNetlistChanged` and `BOARD_EDITOR_CONTROL::UpdatePCBFromSchematic`: what happens after the update (new footprints spread by `SpreadFootprints` in `pcbnew/spread_footprints.cpp` with `rectpack2d`; port the spread too, because an agent must get a legal placement, not a pile at the origin).
3. `eeschema/tools/backannotate.cpp`, complete, with every option of `DIALOG_UPDATE_FROM_PCB` (references, values, footprints, net names, attributes, other fields, pin and gate swaps, the dry run), and `PCB_EDIT_FRAME`'s side that produces the netlist text for it (`pcbnew/cross-probing.cpp`, `MAIL_PCB_GET_NETLIST`).
4. `pcbnew/tools/multichannel_tool.cpp` (repeat layout between rule areas that hold the same sheet or component class) and `pcbnew/component_classes/`, as far as the updater and the multichannel tool need them.
5. Commands, designed for an agent first: `board.update_from_schematic { options, dry_run }` returns the report rows as data (kind, reference, uuid, old and new value); `schematic.update_from_board { options, dry_run }`; `board.repeat_layout { source_area, target_areas, options }`; a query `sync.status` that returns the differences in both directions without a change (the list that `DRC_TEST_PROVIDER_SCHEMATIC_PARITY` computes; if the drc stream has ported that provider, call it and do not write a second one). `kelvin pcb update` and `kelvin sch update-from-pcb` in the CLI call the same commands.
6. Cross-probing data (`eeschema/cross-probing.cpp`, `pcbnew/cross-probing.cpp`): the mapping from a board item to its schematic item and back, as two queries (`sync.board_item_for`, `sync.schematic_item_for`). The app streams use them for select-in-the-other-editor.

## Gate

`kicad-cli` has no update command. KiCad judges the result instead.

- `cargo xtask sync-compare`, on private copies under `D:/kelvin/oracle/sync/`, for every corpus project that has both a schematic and a board:
  1. Parity agreement: the port's `sync.status` equals the parity violations in `kicad-cli pcb drc --schematic-parity --format json --severity-all` (the store `D:/kelvin/oracle/drc/` already holds these reports for 301 boards). Report projects equal and different.
  2. No-op: on a project where KiCad reports no parity violation, `board.update_from_schematic` changes nothing, and the saved board is byte-identical.
  3. Repair: for each project, damage the board copy with a fixed list of edits (delete 3 footprints, swap the nets of 2 pads, change 2 values, change 1 footprint id to another footprint of the same library, rename 1 reference), run `board.update_from_schematic` with the default options, save, and let KiCad judge: `kicad-cli pcb drc --schematic-parity` on the result reports no parity violation that the undamaged board did not have, and `kicad-cli pcb upgrade` leaves the file unchanged.
  4. Back annotation: damage the schematic copy the other way (2 references, 2 values, 1 footprint field), run `schematic.update_from_board`, save; `kicad-cli sch export netlist` on the result equals the netlist of the undamaged schematic.
- From empty: a command batch through `kelvin mcp` builds the small design of the sch-edit gate, calls `board.update_from_schematic` on an empty board, and saves. `kicad-cli pcb drc --schematic-parity` reports no parity violation; no two footprints overlap (courtyard check of the same report).
- KiCad's tests, ported with their data: `qa/tests/pcbnew/test_netlist_group_instances.cpp`, `test_stacked_pin_netlist.cpp`, `test_component_classes.cpp`, `test_multichannel.cpp`, `qa/tests/eeschema/test_backannotate_unit_swap.cpp`.
- `cargo xtask core-fuzz` with the new commands in its random set, on a filter of 20 projects: undo and redo give exact bytes; 0 failures.
- `cargo test -p kelvin-engine -p kelvin-cli -p xtask -j 4` passes; `pcb-roundtrip`, `sch-roundtrip`, and `netlist-compare` keep their numbers.
