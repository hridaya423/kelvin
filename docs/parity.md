# KiCad 10 parity inventory and ledger

This file defines what "full parity with KiCad 10" means for Kelvin, and it records how far each part is. It lists every feature of KiCad 10.0.8. The lists come from the KiCad source in `D:/kelvin/ref/kicad` and from the installed program in `D:/KiCad`. A feature that is not in these tables is not ported.

The orchestrator uses this file to brief port streams and to report progress. The `parity` research stream wrote the lists on 2026-11-17. The `parity-ledger` stream set the status, stream and note of every row on 2026-11-17 from the progress files, gave every former unassigned row a stream, and ran a second pass at 20:16 on the same day. The method, the counts and the checks are in [docs/progress/parity-ledger.md](progress/parity-ledger.md). The extraction scripts for the lists are not in the repository. Run the extraction again to refresh the counts after a KiCad update. Run the ledger step again after each merge: it is step 1 of the section `parity-ledger` in [docs/briefs/wave5.md](briefs/wave5.md).

## Weighted progress

The count of rows misleads: a property row and the interactive router are one row each. Since 2026-11-18 each row of the files `parity/01` to `parity/13` has a size and a surface, and `cargo xtask parity <date>` computes the table below from the row files and writes it here.

<!-- weighted:begin -->
State of the row files on 2026-11-22, computed by `cargo xtask parity 2026-11-22`.

| Surface | Rows | Weight | Weighted done | Weighted done + half of partial | Unweighted done |
| --- | ---: | ---: | ---: | ---: | ---: |
| engine | 1515 | 3245 | 88.6 % | 92.7 % | 88.4 % |
| app | 848 | 2075 | 63.7 % | 76.6 % | 63.4 % |
| **both** | 2363 | 5320 | 78.9 % | 86.4 % | 79.5 % |

A `done` row is without a KiCad oracle when its oracle column starts with `none` or its note starts with `No KiCad oracle: `; `cargo xtask parity-without-oracle` prints those rows.

| Surface | Weighted done | Done with a KiCad oracle | Done without a KiCad oracle | `done` rows without | Their weight |
| --- | ---: | ---: | ---: | ---: | ---: |
| engine | 88.6 % | 68.0 % | 20.6 % | 348 | 669 |
| app | 63.7 % | 13.8 % | 49.9 % | 394 | 1035 |
| **both** | 78.9 % | 46.9 % | 32.0 % | 742 | 1704 |

| Area | Rows | Weight | Weighted done | Weighted done + half of partial | Unweighted done |
| --- | ---: | ---: | ---: | ---: | ---: |
| kicad-cli commands | 43 | 127 | 87.4 % | 93.7 % | 86.0 % |
| Actions: PCB editor and footprint editor | 362 | 603 | 79.9 % | 85.0 % | 79.3 % |
| Actions: schematic editor, symbol editor and simulator | 227 | 346 | 73.4 % | 83.8 % | 80.2 % |
| Actions: shared framework | 190 | 226 | 54.4 % | 63.9 % | 56.3 % |
| Actions: Gerber viewer, drawing-sheet editor, project manager, 3D viewer, footprint assignment | 124 | 134 | 91.0 % | 95.5 % | 90.3 % |
| Design rule checks | 186 | 275 | 94.2 % | 97.1 % | 96.2 % |
| Electrical rule checks | 80 | 136 | 99.3 % | 99.6 % | 98.8 % |
| File formats, importers, exporters, plotters, netlists | 108 | 722 | 93.2 % | 95.8 % | 83.3 % |
| Item types | 59 | 212 | 90.1 % | 94.3 % | 88.1 % |
| Item properties (`PROPERTY_MANAGER` registrations) | 360 | 360 | 100.0 % | 100.0 % | 100.0 % |
| Dialogs and panels | 266 | 785 | 54.1 % | 70.3 % | 47.0 % |
| Other programs and services | 203 | 683 | 75.0 % | 85.0 % | 75.9 % |
| Core libraries and engines | 155 | 711 | 77.5 % | 86.7 % | 73.5 % |
<!-- weighted:end -->

- **Weight scale.** S = 1, M = 3, L = 8, XL = 20. The weight is a rough measure of the work to port the row, not of its value to a user.
- **Weighted done.** The weight of the `done` rows divided by the weight of all rows. The second number adds half of the weight of the `partial` rows. The status rules are unchanged: `done` needs code on `dev` and a gate number or a test.
- **Surface.** `engine` is the headless part: files, model, commands, checks, output, the CLI and the API. `app` is the interactive program: canvas, painters, tools, panels, dialogs and viewers. Areas 01, 06 to 10 and 13 are `engine`, except the rule editor panels in 06 and the painters, the tool framework, the rendering layer, snapping, the ratsnest display, cross-probing and the net navigator in 13. Area 11 is `app`. An action row (02 to 05) follows its stream: a UI stream (`app-wire`, `app-tools`, `ui-*`, `setup-panels`, `project-manager`, `drc-rule-editor`, `sch-scene-2`, `3d-viewer`, `gerbview-ui`, `drawing-sheet-editor`, `calculator-ui`, `dialogs-*`) makes it `app`; a tool-loop row is `app`. Area 12 is set per row: viewers, panels, choosers and the simulator plots are `app`; the IPC API, jobs, models and services are `engine`.
- **Size rules.** Property rows, action-table rows, violation codes, rule constraints, rule functions, IPC API commands and job types are S. A `kicad-cli` command, a test provider, an ERC test and an item type are M (the container items BOARD, FOOTPRINT, PAD, ZONE, SCHEMATIC, SCH_SYMBOL, LIB_SYMBOL and SCH_SHEET are L). A dialog or panel is S with at most 6 controls, M with 7 to 25, and L above that; the large dialogs (pad, footprint and symbol properties, the fields table, plot, DRC, ERC, the simulation model, the pin table, zones, the stackup, the library tables, and the choosers) are L. Formats, programs and core libraries are M unless set by hand.
- **Sizes set by hand.** XL: the board and schematic file formats; the Altium, Eagle, CADSTAR, PADS, Allegro and EasyEDA Pro importers; STEP and the 3D mesh exports; the 3D viewer renderers, geometry builder and model loaders; the ngspice device models and the simulator plots; the IPC API server; Clipper2; the outline font; connectivity; the zone filler; the connection graph; both painters; the git core; the tool framework; the rendering layer; the router world, the shove and walkaround engine, and the differential-pair router. L: the other importers, plotters and fab writers, the netlist and BOM engines, undo and redo, teardrops, length tuning, and the rows of the same class in files 08, 12 and 13. Tool loops in the action files: L for the route, drag, move, length-tuning, wire, selection and zone tools; M for each other placement or drawing tool and for each geometry or batch operation.
- **Change a size or a surface** in its row file, then run the command again.

## How the lists were made

| List | Method |
| --- | --- |
| Actions | The parser read every `TOOL_ACTION` definition in the eight files that the brief names. The counts are 353, 226, 189, 32, 10, 26, 40 and 16, which is 892. A scan of the other program directories found no other file that defines actions. 64 actions have no label. They are internal events, and each keeps a row. For platform branches (`__WXMAC__`, `__APPLE__`) the parser takes the non-Apple value. |
| `kicad-cli` | The crawler ran `D:/KiCad/bin/kicad-cli.exe <path> --help` on every subcommand. It found 52 commands, which include groups. 43 of them are leaf commands. 42 leaf commands have a row. The removed `pcb export hpgl` stub has no row. |
| DRC and ERC | The parser read `drc_item.cpp` (67 violation codes), `drc_test_provider_*.cpp` (27 providers and one base file), `drc_rule.h` (36 constraint types and 11 disallow flags), `erc_item.cpp` (51 codes) and `erc.cpp` (21 test functions). |
| Item properties | The parser read the `AddProperty` and `ReplaceProperty` calls in the item classes. It takes the first `_HKI("...")` string of each call. A property that a variable holds before the call can show under another name or be missed. Treat the count as a lower bound. |
| Dialogs | The parser read the generated `*_base.cpp` and `*_base.fbp` of every dialog and panel. The labels of checkboxes, radio buttons, static texts and buttons are the capabilities. |
| Formats, programs, core | The author read the directory listings of `pcbnew/pcb_io`, `eeschema/sch_io`, `pcbnew/exporters`, `eeschema/netlist_exporters`, `common/plotters`, `common/jobs`, `common/git`, `eeschema/sim`, `pcb_calculator`, `gerbview`, `3d-viewer`, `libs/kimath`, `common/font`, `api` and `include/wildcards_and_files_ext.h`. The author wrote one row for each capability. A script checked that every source path in the tables exists. |

## Reading the tables

- **Kelvin stream.** The stream that owns the row now. It is a stream from the roadmap in `docs/handoff.md` or a stream with a brief in `docs/briefs/`. A roadmap name such as `drc`, `fab` or `router` stands for its sub-streams. A cell such as `pcb-edit, sch-edit` means that both streams need the feature. When a row was not done and its stream was merged and idle, the note says "was `<stream>` (merged)" and the cell names the stream that continues the work.
- **Assignment rule.** On 2026-11-17 no row is `unassigned` and no row names a `w5:` topic. [14-unassigned.md](parity/14-unassigned.md) keeps the old "nearest stream" suggestion of the former unassigned rows next to the stream that they got.
- **Oracle.** The oracle is the `kicad-cli` command, or the KiCad QA test under `qa/tests`, that can verify the feature. "none" means that no automated oracle exists. "none (GUI)" means that only the KiCad GUI shows the behaviour.
- **Status.** Four values. `done`: code on `dev` and a gate number or a test in a progress file cover the row (the gate and its numbers are in the note). `partial`: some part of the row works and the progress file lists another part as open or different (the note says which). For a row of the app, `partial` also means: built on `dev`, shown in a snapshot (gate 4 of `AGENTS.md`), and covered by no test and no number. `in progress`: nothing in the progress files proves the row, and `docs/handoff.md` or `progress.md` names its stream as running. `not started`: none of the above. A feature that a progress file lists as not ported is `in progress` when its stream runs, and `not started` when it does not.
- **Note.** The evidence for `done` and `partial`, with the progress file and the numbers. An empty note on `in progress` or `not started` means that no progress file mentions the row.
- **Names.** Rows keep the KiCad names of actions, violations and classes.
- **Action rows.** Every action has a default key and a tooltip in KiCad. The `engine-core` command registry must carry the same name, key and description for each action. The actions stream shows this for the table (`docs/progress/actions.md`). It does not make an action row `done`: a row is the behaviour of the action. A schematic action that a command of `sch-edit` performs is `done` when the action has no interactive part beyond the choice of items (rotate, mirror, align, attributes). It is `partial` when KiCad draws or places with the pointer (the command is done, and the tool loop is `app-tools`).

## Summary

Each count is a number of feature rows. State of the streams: 20:16 on 2026-11-17 (`docs/handoff.md` and `progress.md` on `dev` at `0570520`, `docs/progress/` of the merged streams).

| Area | File | Features | done | partial | in progress | not started | % done |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| kicad-cli commands | [01-cli.md](parity/01-cli.md) | 42 | 2 | 18 | 21 | 1 | 4.8 % |
| Actions: PCB editor and footprint editor | [02-actions-pcb.md](parity/02-actions-pcb.md) | 353 | 0 | 37 | 264 | 52 | 0.0 % |
| Actions: schematic editor, symbol editor and simulator | [03-actions-sch.md](parity/03-actions-sch.md) | 226 | 22 | 45 | 105 | 54 | 9.7 % |
| Actions: shared framework | [04-actions-common.md](parity/04-actions-common.md) | 189 | 0 | 18 | 155 | 16 | 0.0 % |
| Actions: Gerber viewer, drawing-sheet editor, project manager, 3D viewer, footprint assignment | [05-actions-apps.md](parity/05-actions-apps.md) | 124 | 0 | 0 | 67 | 57 | 0.0 % |
| Design rule checks | [06-drc.md](parity/06-drc.md) | 186 | 51 | 15 | 120 | 0 | 27.4 % |
| Electrical rule checks | [07-erc.md](parity/07-erc.md) | 79 | 60 | 19 | 0 | 0 | 75.9 % |
| File formats, importers, exporters, plotters, netlists | [08-formats.md](parity/08-formats.md) | 96 | 12 | 33 | 48 | 3 | 12.5 % |
| Item types | [09-items.md](parity/09-items.md) | 59 | 51 | 7 | 1 | 0 | 86.4 % |
| Item properties (`PROPERTY_MANAGER` registrations) | [10-properties.md](parity/10-properties.md) | 360 | 333 | 27 | 0 | 0 | 92.5 % |
| Dialogs and panels | [11-dialogs.md](parity/11-dialogs.md) | 258 | 0 | 0 | 117 | 141 | 0.0 % |
| Other programs and services | [12-programs.md](parity/12-programs.md) | 190 | 0 | 24 | 142 | 24 | 0.0 % |
| Core libraries and engines | [13-core.md](parity/13-core.md) | 137 | 57 | 54 | 23 | 3 | 41.6 % |
| **Total** | | **2299** | **588** | **297** | **1063** | **351** | **25.6 %** |

Before the 20:16 pass the totals were done 228, partial 561, not done 1510 (in progress 821, not started 689). After it they are done 588, partial 297, not done 1414 (in progress 1063, not started 351).

On 2026-11-18 seven rows changed status for the merges since that pass (Eagle board import, import report, VRML export, `PCB_BARCODE`, zone filler, git core, local history): done 590, partial 301, in progress 1057, not started 351. The table above is not recomputed; the section "Weighted progress" is current.

The action areas hold 892 rows (893 in the generated table; `docs/progress/actions.md` explains the difference). The dialog area holds 258 rows. One capability can appear in several areas. A Gerber export is a `kicad-cli` command, an action, a dialog and a format. The totals count rows, not distinct capabilities. The per-stream table counts a row once for each stream that it names.

The property rows (360) follow `properties::incomplete()`, which lists 26 getters and setters after the `properties-2` slice (216 before). Every listed accessor has a row, so 26 rows are `partial`, one more is `partial` (`Net Class` reads empty in the command core), and the other 333 are `done`.

## Rows per stream

Use this table to size a stream. A row that names two streams counts for both.

| Stream | State at 20:16 on 2026-11-17 | Brief | Rows | done | partial | in progress | not started |
| --- | --- | --- | ---: | ---: | ---: | ---: | ---: |
| `properties-2` | running | briefs/properties-2.md | 361 | 333 | 28 | 0 | 0 |
| `pcb-edit` | running | briefs/pcb-edit.md | 176 | 0 | 2 | 174 | 0 |
| `sch-edit` | running | briefs/sch-edit.md | 137 | 23 | 43 | 71 | 0 |
| `app-wire` | running | briefs/app-wire.md | 128 | 0 | 33 | 95 | 0 |
| `ui-layers` | running | briefs/ui.md | 76 | 0 | 32 | 44 | 0 |
| `ipc-api` | running | briefs/wave5.md | 75 | 0 | 0 | 75 | 0 |
| `project-manager` | running | briefs/ui.md | 60 | 0 | 6 | 54 | 0 |
| `setup-panels` | running | briefs/ui.md | 51 | 0 | 0 | 51 | 0 |
| `cli-jobs` | running | briefs/cli-jobs.md | 47 | 0 | 5 | 42 | 0 |
| `gerbview-ui` | running | briefs/ui.md | 46 | 0 | 2 | 44 | 0 |
| `sim` | running | briefs/wave5.md | 46 | 0 | 7 | 39 | 0 |
| `drc-rule-editor` | running | briefs/ui.md | 35 | 0 | 0 | 35 | 0 |
| `app-tools` | running | briefs/ui.md | 34 | 0 | 3 | 31 | 0 |
| `calculator-ui` | running | briefs/ui.md | 34 | 0 | 13 | 21 | 0 |
| `3d-model` | running | briefs/wave5.md | 24 | 0 | 0 | 24 | 0 |
| `drawing-sheet-editor` | running | briefs/ui.md | 22 | 1 | 4 | 17 | 0 |
| `zones` | running | briefs/zones.md | 20 | 0 | 0 | 20 | 0 |
| `plot-2` | running | briefs/plot-2.md | 15 | 0 | 13 | 2 | 0 |
| `fab-export` | running | roadmap row (wave 3) | 13 | 0 | 6 | 7 | 0 |
| `import-misc` | running | briefs/wave5.md | 12 | 0 | 1 | 11 | 0 |
| `import-eagle` | running | briefs/wave5.md | 11 | 0 | 0 | 11 | 0 |
| `router-board` | running | briefs/router-board.md | 11 | 0 | 0 | 11 | 0 |
| `sch-scene-2` | running | briefs/wave6.md | 11 | 0 | 1 | 10 | 0 |
| `vcs` | running | briefs/wave5.md | 11 | 0 | 0 | 11 | 0 |
| `pcb-io-2` | running | briefs/pcb-io-2.md | 6 | 0 | 1 | 5 | 0 |
| `import-altium` | running | briefs/wave5.md | 5 | 0 | 0 | 5 | 0 |
| `board-plot` | running | briefs/board-plot.md | 4 | 0 | 0 | 4 | 0 |
| `import-cadstar-pads` | running | briefs/wave5.md | 4 | 0 | 0 | 4 | 0 |
| `import-easyeda` | running | briefs/wave5.md | 4 | 0 | 0 | 4 | 0 |
| `variants` | running | briefs/wave6.md | 4 | 0 | 0 | 4 | 0 |
| `font-hinting` | running | briefs/wave5.md | 2 | 0 | 2 | 0 | 0 |
| `library` | running | briefs/library.md | 2 | 0 | 0 | 2 | 0 |
| `text-vars` | running | briefs/wave6.md | 2 | 0 | 2 | 0 | 0 |
| `ui-inspector` | running | briefs/ui.md | 2 | 0 | 1 | 1 | 0 |
| `ui-palette` | running | briefs/ui.md | 2 | 0 | 1 | 1 | 0 |
| `drc` | running (roadmap name; see its sub-streams) | briefs/drc.md | 193 | 56 | 41 | 96 | 0 |
| `pcb-io` | running (roadmap name; see its sub-streams) | - | 47 | 29 | 17 | 1 | 0 |
| `fab` | running (roadmap name; see its sub-streams) | roadmap row | 34 | 6 | 13 | 15 | 0 |
| `router` | running (roadmap name; see its sub-streams) | briefs/router-board.md | 34 | 1 | 4 | 29 | 0 |
| `dialogs-pcb` | brief, waiting for its inputs | briefs/ui.md | 79 | 0 | 0 | 0 | 79 |
| `symbol-editor` | brief, waiting for its inputs | briefs/ui.md | 70 | 0 | 0 | 0 | 70 |
| `footprint-editor` | brief, waiting for its inputs | briefs/ui.md | 62 | 0 | 0 | 0 | 62 |
| `3d-viewer` | brief, waiting for its inputs | briefs/ui.md | 59 | 0 | 0 | 0 | 59 |
| `dialogs-sch` | brief, waiting for its inputs | briefs/ui.md | 34 | 0 | 0 | 0 | 34 |
| `design-blocks` | brief, waiting for its inputs | briefs/ui.md | 29 | 0 | 0 | 0 | 29 |
| `footprint-assignment` | brief, waiting for its inputs | briefs/ui.md | 21 | 0 | 0 | 0 | 21 |
| `sync` | brief, waiting for its inputs | briefs/sync.md | 5 | 1 | 0 | 0 | 4 |
| `ui-checks` | brief, waiting for its inputs | briefs/ui.md | 4 | 0 | 1 | 0 | 3 |
| `erc` | merged | - | 78 | 60 | 15 | 3 | 0 |
| `sch-io` | merged | - | 40 | 35 | 5 | 0 | 0 |
| `shapes` | merged | - | 31 | 30 | 0 | 0 | 1 |
| `sch-connectivity` | merged | - | 4 | 4 | 0 | 0 | 0 |
| `engine-core` | merged | - | 3 | 3 | 0 | 0 | 0 |
| `font` | merged | - | 3 | 3 | 0 | 0 | 0 |
| `project-io` | merged | - | 2 | 2 | 0 | 0 | 0 |
| `clipper` | merged | - | 1 | 1 | 0 | 0 | 0 |
| `connectivity` | merged | - | 1 | 1 | 0 | 0 | 0 |
| `gerber` | merged | - | 1 | 1 | 0 | 0 | 0 |
| `libeval` | merged | - | 1 | 1 | 0 | 0 | 0 |
| `pcb-scene` | merged | - | 1 | 1 | 0 | 0 | 0 |
| `polyset` | merged | - | 1 | 1 | 0 | 0 | 0 |
| `sch-scene` | merged | - | 1 | 1 | 0 | 0 | 0 |

## Files

- [1. kicad-cli commands](parity/01-cli.md): 42 rows
- [2. Actions: PCB editor and footprint editor](parity/02-actions-pcb.md): 353 rows
- [3. Actions: schematic editor, symbol editor and simulator](parity/03-actions-sch.md): 226 rows
- [4. Actions: shared framework](parity/04-actions-common.md): 189 rows
- [5. Actions: Gerber viewer, drawing-sheet editor, project manager, 3D viewer, footprint assignment](parity/05-actions-apps.md): 124 rows
- [6. Design rule checks](parity/06-drc.md): 186 rows
- [7. Electrical rule checks](parity/07-erc.md): 79 rows
- [8. File formats, importers, exporters, plotters, netlists](parity/08-formats.md): 96 rows
- [9. Item types](parity/09-items.md): 59 rows
- [10. Item properties (`PROPERTY_MANAGER` registrations)](parity/10-properties.md): 360 rows
- [11. Dialogs and panels](parity/11-dialogs.md): 258 rows
- [12. Other programs and services](parity/12-programs.md): 190 rows
- [13. Core libraries and engines](parity/13-core.md): 137 rows
- [Former unassigned features](parity/14-unassigned.md): 639 rows, one table row each, with the stream and the status that each got

## Rows that had no stream

At the start of the first ledger run 639 rows had the stream "unassigned" and 298 rows named a `w5:` topic. Each now has a stream. The first table groups the 639 rows by the old nearest-stream suggestion and shows the stream that owns each group at 20:16. The second table shows where the `w5:` rows are. [14-unassigned.md](parity/14-unassigned.md) lists every row with its old theme and its stream.

### Former unassigned rows

| Nearest stream (old suggestion) | Assigned stream | Rows |
| --- | --- | ---: |
| `pcb-edit` | `pcb-edit` | 91 |
| `pcb-edit` | `dialogs-pcb` | 35 |
| `pcb-edit` | `sync` | 2 |
| `pcb-edit` | `app-tools` | 1 |
| `sch-edit` | `sch-edit` | 67 |
| `sch-edit` | `footprint-assignment` | 21 |
| `sch-edit` | `dialogs-sch` | 12 |
| `sch-edit` | `variants` | 3 |
| `sch-edit` | `sync` | 2 |
| `sch-edit` | `app-tools` | 1 |
| `project-io` | `project-manager` | 29 |
| `project-io` | `setup-panels` | 23 |
| `project-io` | `vcs` | 11 |
| `project-io` | `variants` | 1 |
| `project-io` | `import-eagle` | 1 |
| `shell` | `app-wire` | 21 |
| `shell` | `setup-panels` | 14 |
| `shell` | `dialogs-pcb` | 12 |
| `shell` | `project-manager` | 2 |
| `shell` | `ui-inspector` | 2 |
| `shell` | `ui-palette` | 1 |
| `cli-mcp` | `cli-jobs` | 36 |
| `cli-mcp` | `project-manager` | 10 |
| `cli-mcp` | `fab-export` | 3 |
| `editors` | `design-blocks` | 29 |
| `editors` | `footprint-editor` | 13 |
| `editors` | `symbol-editor` | 4 |
| `editors` | `project-manager` | 3 |
| `drc` | `drc-rule-editor` | 35 |
| `drc` | `drc` | 1 |
| `fab` | `fab-export` | 8 |
| `fab` | `3d-model` | 8 |
| `fab` | `plot-2` | 7 |
| `fab` | `pcb-edit` | 3 |
| `fab` | `board-plot` | 2 |
| `fab` | `dialogs-sch` | 2 |
| `fab` | `dialogs-pcb` | 2 |
| `fab` | `board-plot, plot-2` | 1 |
| `app-wire` | `app-wire` | 21 |
| `app-wire` | `dialogs-pcb, dialogs-sch` | 3 |
| `app-wire` | `ui-layers` | 3 |
| `app-wire` | `ui-palette` | 1 |
| `app-wire` | `ui-checks` | 1 |
| `app-wire` | `sch-edit` | 1 |
| `zones` | `zones` | 12 |
| `zones` | `dialogs-pcb` | 4 |
| `zones` | `setup-panels` | 2 |
| `w5:importers` | `import-misc` | 6 |
| `w5:importers` | `import-cadstar-pads` | 4 |
| `w5:importers` | `import-easyeda` | 2 |
| `w5:importers` | `import-altium` | 1 |
| `router` | `router-board` | 11 |
| `pcb-io` | `pcb-io-2` | 6 |
| `pcb-io` | `pcb-edit` | 2 |
| `pcb-io` | `import-misc` | 1 |
| `w5:step-export` | `3d-model` | 9 |
| `sch-io` | `import-misc` | 5 |
| `sch-io` | `sch-edit` | 1 |
| `sch-connectivity` | `cli-jobs` | 3 |
| `sch-connectivity` | `ui-layers` | 2 |
| `canvas` | `app-tools` | 3 |
| `sch-scene` | `sch-edit` | 2 |
| `sch-scene` | `sch-scene-2` | 1 |
| `w5:ipc-api` | `ipc-api` | 3 |
| `engine-core` | `app-tools` | 1 |
| `engine-core` | `properties-2` | 1 |
| `libeval` | `text-vars` | 2 |
| `w5:drawing-sheet-editor` | `drawing-sheet-editor` | 2 |
| `connectivity` | `sync` | 1 |
| `pcb-scene` | `pcb-edit` | 1 |
| `shapes` | `pcb-edit` | 1 |
| `w5:3d-viewer` | `3d-model` | 1 |

### Former `w5:` rows

| Former topic cell | Stream now | Rows |
| --- | --- | ---: |
| `w5:3d-viewer` | `3d-viewer` | 59 |
| `w5:calculators` | `calculator-ui` | 34 |
| `w5:drawing-sheet-editor` | `drawing-sheet-editor` | 20 |
| `w5:gerber-viewer-ui` | `gerbview-ui` | 45 |
| `w5:importers` | `import-eagle` | 10 |
| `w5:importers` | `import-altium` | 4 |
| `w5:importers` | `import-easyeda` | 2 |
| `w5:ipc-api` | `ipc-api` | 72 |
| `w5:spice` | `sim` | 46 |
| `w5:step-export` | `3d-model` | 6 |

### Decisions of the first run (17:55)


- A row goes to the stream of its old nearest-stream column, unless that stream is merged and idle. In that case the row goes to the stream that continues the work. The table in `docs/progress/parity-ledger.md` lists the continuation of each merged stream.
- Briefs that claimed rows by count now claim another number. `docs/briefs/sch-edit.md` claims the 103 former unassigned rows with nearest stream `sch-edit`; 21 of them (the footprint assignment tool, CvPcb) went to `footprint-assignment` and 2 (back-annotation and netlist import) went to `sync`, whose brief covers them, and sch-edit gained 4 rows from other columns (design variants, sheet copy, restartMove, clipboard export), so it owns 87 former unassigned rows now. `docs/briefs/pcb-edit.md` claims 119; 2 (multichannel layout) went to `sync`, and pcb-edit gained 7 rows from other columns (drill origin actions, append board, board repair, rehatch event, outline repair), so it owns 134 now. `docs/briefs/app-wire.md` claims the 30 rows of `app-wire` and the nearest-stream `shell` rows; all of them are in `app-wire`, 84 rows together. The BOM rows went from `fab` to `cli-jobs`, whose slice 2 ports `fields_data_model.cpp`. The ERC annotation rows (`unannotated`, `duplicate_reference`, `extra_units`, `unit_value_mismatch`, and the annotation engine row) went from `erc` to `sch-edit`, because `CheckAnnotation` is in `sch_reference_list.cpp`. The property rows went from `pcb-io, sch-io` to `properties-2`.
- The wave 5 briefs (`docs/briefs/wave5.md`) own the former `w5:` rows: `import-*` for the importers, `3d-model` for the exports, `sim` for SPICE, `ipc-api`. The UI rows of the 3D viewer, the Gerber viewer, the calculators and the drawing-sheet editor need the streams below.

### Changes of the 20:16 pass

- **Merge.** `dev` at `0570520` (sch-edit slice 1, app-wire slice 1, pcb-io-2, properties-2). Each changed row was checked in the code (the command name or the module) before its status changed.
- **Properties.** The `properties-2` slice cut the unfinished accessors from 216 to 26. The 26 are mapped to their rows by class and property name. The sweep covers 422 schematics, 299 boards and 44 symbol libraries with 0 errors and 0 byte differences.
- **Schematic commands.** 35 commands of `sch-edit` are in `COMMANDS`. 22 action rows are `done` (rotate, mirror, swap, align, body style, attributes, sheet pin cleanup, edit reference, value and footprint, annotate). 37 rows are `partial` (32 action rows and 5 ERC rows): the placement and drawing actions (the command is done, the tool loop is `app-tools`), move without drag, repeat, properties, the fields table, the page number, the label conversions, delete, paste and replace-all. The ERC annotation rows are `partial`: `check_annotation` exists, and `sch erc` does not call it.
- **App.** 34 action rows that `app-wire` slice 1 built are `partial`: each is built and shown in a snapshot, and no test or number covers it.
- **Board files.** `pcb-io-2` gives `pcb-roundtrip` 597 identical of 652 files with 5 differences (outline-font render caches). `FOOTPRINT`, `PCB_TEXTBOX`, `PCB_TABLE` and `PCB_TABLECELL` are `done`; the dimension rows stay `partial`.
- **Streams.** The briefs `docs/briefs/ui.md` and `docs/briefs/wave6.md` own the rows of the former list "Streams to create". `editors` is split into `symbol-editor` and `footprint-editor` by the source directory of each row (`eeschema/` or `pcbnew/`, `bitmap2component/`); the library-tree actions of `common/` name both. Rows of `app-wire` moved to `ui-layers` (layers, ratsnest, net highlight, net navigator, display modes), `app-tools` (snap, selection, tool framework), `ui-palette`, `ui-inspector`, `ui-checks`, `project-manager` (launcher actions of `kicad/`) and `footprint-editor`. `app-wire` keeps navigation, cross-probing, zoom, undo, and the shell rows. Rows of `sch-edit` for design variants moved to `variants`.
- **Dialogs.** A dialog row of a running or finished engine stream moved to the stream that builds the dialog: the panels of the preferences and of the board and schematic setup to `setup-panels`, the selection filter panels to `app-tools`, the colour picker to `ui-inspector`, the DRC and ERC dialogs to `ui-checks`, the rest to `dialogs-pcb` (`pcbnew/` and `common/`) or `dialogs-sch` (`eeschema/`). Dialogs of the editors, the 3D viewer, the project manager and the other UI streams stay with their stream.
- **Running streams.** `cli-jobs`, the five importers, `3d-model`, `sim`, `ipc-api`, `font-hinting` and `vcs` run now (they waited at 17:55). Their rows moved from `not started` to `in progress`. A row that a progress file lists as not ported follows the same rule: `in progress` when its stream runs.

## Streams that had no brief at 17:55

Every stream that owns rows has a brief now. The table shows where the rows of the former list went. The scope and the source directories of each stream are in its section of `docs/briefs/ui.md` or `docs/briefs/wave6.md`.

| Stream on the list of 17:55 | Rows then | Owner of the rows now |
| --- | ---: | --- |
| `editors` | 127 | `symbol-editor` (70 rows) and `footprint-editor` (62 rows), with the shared library-tree actions in both |
| `3d-viewer` | 59 | `3d-viewer` (59 rows now) |
| `project-manager` | 52 | `project-manager` (60 rows now) |
| `gerbview-ui` | 46 | `gerbview-ui` (46 rows now) |
| `drc-rule-editor` | 35 | `drc-rule-editor` (35 rows now) |
| `calculator-ui` | 34 | `calculator-ui` (34 rows now) |
| `design-blocks` | 29 | `design-blocks` (29 rows now) |
| `setup-panels` | 27 | `setup-panels` (51 rows now) |
| `drawing-sheet-editor` | 22 | `drawing-sheet-editor` (22 rows now) |
| `footprint-assignment` | 21 | `footprint-assignment` (21 rows now) |
| `sch-scene-2` | 11 | `sch-scene-2` (11 rows now) |
| `app-tools` | 4 | `app-tools` (34 rows now) |
| `text-vars` | 2 | `text-vars` (2 rows now) |

Streams of the two briefs, with the rows that they own:

| Stream | Brief | State | Rows | done | partial | in progress | not started |
| --- | --- | --- | ---: | ---: | ---: | ---: | ---: |
| `ui-inspector` | briefs/ui.md | running | 2 | 0 | 1 | 1 | 0 |
| `ui-layers` | briefs/ui.md | running | 76 | 0 | 32 | 44 | 0 |
| `ui-palette` | briefs/ui.md | running | 2 | 0 | 1 | 1 | 0 |
| `ui-checks` | briefs/ui.md | brief, waiting for its inputs | 4 | 0 | 1 | 0 | 3 |
| `app-tools` | briefs/ui.md | running | 34 | 0 | 3 | 31 | 0 |
| `setup-panels` | briefs/ui.md | running | 51 | 0 | 0 | 51 | 0 |
| `drc-rule-editor` | briefs/ui.md | running | 35 | 0 | 0 | 35 | 0 |
| `gerbview-ui` | briefs/ui.md | running | 46 | 0 | 2 | 44 | 0 |
| `drawing-sheet-editor` | briefs/ui.md | running | 22 | 1 | 4 | 17 | 0 |
| `calculator-ui` | briefs/ui.md | running | 34 | 0 | 13 | 21 | 0 |
| `project-manager` | briefs/ui.md | running | 60 | 0 | 6 | 54 | 0 |
| `footprint-assignment` | briefs/ui.md | brief, waiting for its inputs | 21 | 0 | 0 | 0 | 21 |
| `symbol-editor` | briefs/ui.md | brief, waiting for its inputs | 70 | 0 | 0 | 0 | 70 |
| `footprint-editor` | briefs/ui.md | brief, waiting for its inputs | 62 | 0 | 0 | 0 | 62 |
| `dialogs-pcb` | briefs/ui.md | brief, waiting for its inputs | 79 | 0 | 0 | 0 | 79 |
| `dialogs-sch` | briefs/ui.md | brief, waiting for its inputs | 34 | 0 | 0 | 0 | 34 |
| `3d-viewer` | briefs/ui.md | brief, waiting for its inputs | 59 | 0 | 0 | 0 | 59 |
| `design-blocks` | briefs/ui.md | brief, waiting for its inputs | 29 | 0 | 0 | 0 | 29 |
| `sch-scene-2` | briefs/wave6.md | running | 11 | 0 | 1 | 10 | 0 |
| `text-vars` | briefs/wave6.md | running | 2 | 0 | 2 | 0 | 0 |
| `variants` | briefs/wave6.md | running | 4 | 0 | 0 | 4 | 0 |

`generators`, `cleanup` and `kicad-10-router-logs` own no row: `generators` carries the length-tuning generator work, and `cleanup` and `kicad-10-router-logs` have no KiCad feature.

## Stream pitfalls the oracles expose

- `kicad-cli` has no schematic importer, no zone-fill export, no router command and no calculator command. These features verify only by eye or by a KiCad QA test.
- `kicad-cli pcb drc --refill-zones` refills zones before it checks the board. It gives a fresh KiCad fill result for a board that stores no fill, but it does not write the fill polygons. The stored fills in the board file are the primary oracle for `zones`.
- `pcb export gerbers` and `pcb export drill` cover Gerber and Excellon. Specctra DSN, Specctra SES, IPC-2581 and ODB++ have no second oracle. The `fab` gate needs the independent raster compare from the plan.
- The netlist formats of `sch export netlist` are the only oracle for `sch-connectivity`. The option `pcb drc --schematic-parity` checks the board side of the netlist update.
