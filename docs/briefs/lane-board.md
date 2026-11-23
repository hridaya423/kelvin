# Lane `board`: board editing, router, zones, sync, footprint editor

Read `lanes.md` first; its rules apply. Build directory: `C:/kelvin-build/target-board`. Lane index: `docs/progress/lane-board.md`.

Design bar: `docs/design-bar.md` applies to the footprint editor UI (rule 13 of `lanes.md`).

## Step 0: merge order

| Scope | Branch | Head on 2026-11-18 |
| --- | --- | --- |
| router-board | `t3/route-board-track` | `992fbc7` |
| pcb-edit | `t3/pcb-edit-commands` | `ebd469b` |
| zones | `t3/implement-zone-fill` | `b535031` |
| sync | `t3/sync-pcb-schematic` | `3851ba8` (WIP commit last) |
| footprint-editor | `t3/footprint-editor-commands` | `b8f30e2` |
| pcb-io-2 | `t3/pcb-io-2-implementation` | `0fae02c` |

kicad-10-router-logs is merged and finished; `docs/progress/router-logs.md` says how to resolve the one conflict of router-board in `xtask/src/pns/mod.rs`, and names the gate `cargo xtask pns-regressions` to run again after the router-board merge.

## Scopes, in order

1. **router-board** (blocks `generators` and the route tool of lane `shell`). Brief `router-board.md`, progress `docs/progress/router-board.md`. Slice 1: the router runs on a board through the adapter and commits tracks as one transaction; report the functions that start, move, fix and commit a routing session. Then the routing session commands, drag, differential pairs, length tuning on the board.
2. **pcb-edit**. Brief `pcb-edit.md`, progress `docs/progress/pcb-edit.md`. Slice 1 is on `dev`. Next: slice 2 of its brief and every open row of `docs/parity.md` with stream `pcb-edit`; the oracle of slice 1 was at board 7 of 30 at the stop: finish it and record the numbers.
3. **zones**. Brief `zones.md`, progress `docs/progress/zones.md`. Slice 1 is on `dev` (`zones-compare`: 121 boards equal, 11 different, 26 without an oracle). Order: teardrops (`pcbnew/teardrop/`, with KiCad's rebuild before the fill, so that the 11 boards become equal) and the teardrop commands; the reference results of the 26 largest boards; the knockouts for text boxes, tables, targets, barcodes, dimensions; the rest of `test_zone_filler.cpp`; the connectivity check after a refill; `zone_settings.cpp`, `zone_utils.cpp`, the zone manager as commands; timing on `jetson-agx-thor-baseboard` and `vme-wren`.
4. **sync**. Brief `sync.md`, progress `docs/progress/sync.md` (on its branch). Started on 2026-11-17 21:20; slice 1 is "update PCB from schematic" on the corpus with numbers against `kicad-cli`; then back-annotation, netlist import, multichannel layout.
5. **footprint-editor**. Brief `ui.md`, section `footprint-editor`. Engine commands first (slice 1), then the checker, wizards, microwave shapes, the image converter, chooser and viewer queries. The editor UI starts when slice 1 of `app-tools` (lane `shell`) is on `dev-next`; the orchestrator tells you. The library API comes from lane `schematic` (scope `library`) through `dev-next`.
6. **pcb-io-2**. Brief `pcb-io-2.md`, progress `docs/progress/pcb-io-2.md`. On `dev`: `pcb-roundtrip` 597 identical, 47 re-save only, 3 rejected by both, 5 different. Next: the 5 different files and the open rows.
7. **generators** (new; starts when router-board slice 1 is in your lane). Brief `wave6.md`, section `generators`.
8. **cleanup** (new; last, when the orchestrator says that no other lane edits board engine types). Brief `wave6.md`, section `cleanup`.

## Scope move of 2026-11-22 20:10

The scopes `pcb-io` and `pcb-io-2` (17 open rows, weight 41) go to lane output: its queue was at 13 rows.

## Scope move of 2026-11-23 02:03

The scopes `router-board` and `footprint-assignment` (9 open rows, weight 13) go to lane output: its queue was at 9 rows.

## Scope move of 2026-11-23 03:55

To lane schematic (`sch-extra`): the four image converter rows and the action row Update Schematic from PCB. To lane views (`views-extra`): ten footprint editor rows (the Embedded Files page of Footprint Properties, the footprint viewer, the 3D model page, Automatic zoom, Display next and previous footprint, Export > View as PNG, Footprint Generators, the field defaults page, the Pad Table; from lane board). You keep the context menu and the toolbar of the footprint editor, Compare Footprint with Library, `pcb-edit` and `shapes`.

## Scope move of 2026-11-23 05:55

The stream `board-extra` is yours (6 open rows): the three router rows (PNS regression logs, Length and delay calculation with the tuning profiles, the differential pair on the 45 degree diagonal; from lane checks), Tuning Pattern Properties (its Target Delay field needs the length and delay row; from lane interchange), `common.Control.activatePointEditor` and the `pcbnew` package edit calls (from lane plugins).

## Scope move of 2026-11-23 08:00

The two router rows (PNS regression logs, the differential pair on the 45 degree diagonal) go back to lane checks. You keep `common.Control.activatePointEditor`, the `pcbnew` package edit calls and SHAPE file I/O.

## Scope move of 2026-11-23 12:56

The row IPC API command `HitTest` is yours, in the stream `board-extra` (from lane schematic): the open part is `PCB_TUNING_PATTERN::HitTest`, a generator whose outline the router recovers from the board.

## Scope move of 2026-11-23 16:58

Work order of the relay, 2026-11-23 16:50 and 16:54 (the user: "ok hmu as soon as its 100"; "i want to make sure 100% means like fully 100% is done"). 100 % means: every row is `done`; no row has an `unverified: ` note (its full gate ran on the whole corpus and passed, or its interactive test ran); the row list is complete against KiCad's own lists. Order of work in a lane: feature rows, then the set-aside rows (speed rows, database drivers, the 5 zone fills as an exact port, the Board painter layer), then the `unverified: ` list. The one exception: a Space mouse row closes with `unverified: no 3Dconnexion device`. No route round the session boundary (rule 31). Yours, from lane checks (stream `board-extra`): Zone filler: the 5 zones whose fill differs from KiCad by 1 or 2 nm. An exact port: no tolerance. Then the list check of the DRC item codes.

## Scope move of 2026-11-23 18:33

The user raised the cap of child agents from eight to ten on 2026-11-23 (the user's words: "can you make sure it is working as much as possible bro. like you can raise it to about 2 more lanes. so 10 lanes. i want it done ASAP"). At most ten child agents run at one time; never an eleventh. Yours (stream `board-extra`, from lane checks): the 9 router action rows of the list check (`pcbnew.InteractiveRouter.*`): Place Through Via; Place Blind/Buried Via; Place Microvia; Switch Track Posture; Track Corner Mode Switch; Track Corner Mode 45; Track Corner Mode 90; Track Corner Mode Arc 45; Track Corner Mode Arc 90. The router engine (`crates/engine/src/router`) stays lane checks' code: add the tool actions and their calls, `git grep` first.

## Scope move of 2026-11-23 19:56

From lane interchange, which has the longest queue (the relay's point 4 of 18:27: a lane with no row takes rows from the longest queue). (a) Four open rows, now in stream `board-extra`: Legacy schematic writer (`.sch` by `SaveSchematicFile`), Legacy symbol library writer (`.lib` and `.dcm`), 3D model loader X3D (`.x3d`) of the VRML plugin, gEDA footprint library: delete a footprint and delete the library. Lane interchange has no commit on them. (b) The whole stream `dialogs-pcb`: its rows are `done` with an `unverified: ` note (16 GUI rows of board dialogs: Update Footprints from Library, Find, Footprint Checker, Edit Mapping of Imported Layers, Migrate 3D Models, Repeat Multichannel Layout, Generate Multichannel Rule Areas, Produce pcb, Rule area properties placement, Zone Manager, Display html text, Grid settings, the unit entry dialog, Eda reorderable list dialog, Image editor). Verify each by control list (`verified by control list: `) and close the named small difference from KiCad that its note has.

## Scope move of 2026-11-23 20:16

The rows of board dialogs that hold a real difference left your lane again, so that more lanes work at one time: ten GUI rows went to the new lane pcbdlg (stream `pd-extra`: Footprint Properties, Pad Properties, Geographical Reannotation, Delete Items, Set Track and Via Properties, Repeat Multichannel Layout, Tuning Pattern Properties, Rule area properties placement, Display html text, Eda reorderable list dialog), and the four rows that wait for an export gate went to lane output (Plot, Generate Drill Files, Generate Placement Files, Export ODB++). Do not work on them. Yours: the four feature rows of 19:57, the generator rows, Produce pcb, Image editor.
