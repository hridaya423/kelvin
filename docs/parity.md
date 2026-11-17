# KiCad 10 parity inventory and ledger

This file defines what "full parity with KiCad 10" means for Kelvin, and it records how far each part is. It lists every feature of KiCad 10.0.8. The lists come from the KiCad source in `D:/kelvin/ref/kicad` and from the installed program in `D:/KiCad`. A feature that is not in these tables is not ported.

The orchestrator uses this file to brief port streams and to report progress. The `parity` research stream wrote the lists on 2026-11-17. The `parity-ledger` stream set the status, stream and note of every row on 2026-11-17 from the progress files, and gave every former unassigned row a stream. The method, the counts and the checks are in [docs/progress/parity-ledger.md](progress/parity-ledger.md). The extraction scripts for the lists are not in the repository. Run the extraction again to refresh the counts after a KiCad update. Run the ledger step again after each merge: it is step 1 of the section `parity-ledger` in [docs/briefs/wave5.md](briefs/wave5.md).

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

- **Kelvin stream.** The stream that owns the row now. It is a stream from the roadmap in `docs/handoff.md`, a stream with a brief in `docs/briefs/`, or a stream that this file lists under "Streams to create". A roadmap name such as `drc`, `fab` or `router` stands for its sub-streams. A cell such as `pcb-edit, sch-edit` means that both streams need the feature. When a row was not done and its stream was merged and idle, the note says "was `<stream>` (merged)" and the cell names the stream that continues the work.
- **Assignment rule.** On 2026-11-17 no row is `unassigned` and no row names a `w5:` topic. [14-unassigned.md](parity/14-unassigned.md) keeps the old "nearest stream" suggestion of the former unassigned rows next to the stream that they got.
- **Oracle.** The oracle is the `kicad-cli` command, or the KiCad QA test under `qa/tests`, that can verify the feature. "none" means that no automated oracle exists. "none (GUI)" means that only the KiCad GUI shows the behaviour.
- **Status.** Four values. `done`: a merged stream's progress file on `dev` shows a gate result that covers the row (the gate and its numbers are in the note). `partial`: some part of the row works and the progress file lists another part as open or different (the note says which). `in progress`: nothing in the progress files proves the row, and `docs/handoff.md` or `progress.md` names its stream as running. `not started`: none of the above. A feature that a progress file lists as not ported, and whose stream is not running, is `not started`.
- **Note.** The evidence for `done` and `partial`, with the progress file and the numbers. An empty note on `in progress` or `not started` means that no progress file mentions the row.
- **Names.** Rows keep the KiCad names of actions, violations and classes.
- **Action rows.** Every action has a default key and a tooltip in KiCad. The `engine-core` command registry must carry the same name, key and description for each action. The actions stream shows this for the table (`docs/progress/actions.md`). It does not make an action row `done`: a row is the behaviour of the action.

## Summary

Each count is a number of feature rows. State of the streams: 17:55 on 2026-11-17 (`docs/handoff.md` and `progress.md` on `dev`).

| Area | File | Features | done | partial | in progress | not started | % done |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| kicad-cli commands | [01-cli.md](parity/01-cli.md) | 42 | 2 | 18 | 9 | 13 | 4.8 % |
| Actions: PCB editor and footprint editor | [02-actions-pcb.md](parity/02-actions-pcb.md) | 353 | 0 | 26 | 255 | 72 | 0.0 % |
| Actions: schematic editor, symbol editor and simulator | [03-actions-sch.md](parity/03-actions-sch.md) | 226 | 0 | 5 | 127 | 94 | 0.0 % |
| Actions: shared framework | [04-actions-common.md](parity/04-actions-common.md) | 189 | 0 | 7 | 162 | 20 | 0.0 % |
| Actions: Gerber viewer, drawing-sheet editor, project manager, 3D viewer, footprint assignment | [05-actions-apps.md](parity/05-actions-apps.md) | 124 | 0 | 0 | 8 | 116 | 0.0 % |
| Design rule checks | [06-drc.md](parity/06-drc.md) | 186 | 51 | 15 | 89 | 31 | 27.4 % |
| Electrical rule checks | [07-erc.md](parity/07-erc.md) | 79 | 60 | 14 | 0 | 5 | 75.9 % |
| File formats, importers, exporters, plotters, netlists | [08-formats.md](parity/08-formats.md) | 96 | 12 | 33 | 10 | 41 | 12.5 % |
| Item types | [09-items.md](parity/09-items.md) | 59 | 47 | 11 | 1 | 0 | 79.7 % |
| Item properties (`PROPERTY_MANAGER` registrations) | [10-properties.md](parity/10-properties.md) | 360 | 0 | 360 | 0 | 0 | 0.0 % |
| Dialogs and panels | [11-dialogs.md](parity/11-dialogs.md) | 258 | 0 | 0 | 132 | 126 | 0.0 % |
| Other programs and services | [12-programs.md](parity/12-programs.md) | 190 | 0 | 24 | 5 | 161 | 0.0 % |
| Core libraries and engines | [13-core.md](parity/13-core.md) | 137 | 56 | 48 | 23 | 10 | 40.9 % |
| **Total** | | **2299** | **228** | **561** | **821** | **689** | **9.9 %** |

The action areas hold 892 rows (893 in the generated table; `docs/progress/actions.md` explains the difference). The dialog area holds 258 rows. One capability can appear in several areas. A Gerber export is a `kicad-cli` command, an action, a dialog and a format. The totals count rows, not distinct capabilities. The per-stream table counts a row once for each stream that it names.

The property rows (360) are `partial` because `properties::incomplete()` lists 216 getters or setters that are not finished and the progress file does not say which rows they are. A later run maps that list to the rows.

## Rows per stream

Use this table to size a stream. A row that names two streams counts for both.

| Stream | State at 17:55 on 2026-11-17 | Brief | Rows | done | partial | in progress | not started |
| --- | --- | --- | ---: | ---: | ---: | ---: | ---: |
| `properties-2` | running | briefs/properties-2.md | 361 | 0 | 361 | 0 | 0 |
| `app-wire` | running | briefs/app-wire.md | 253 | 0 | 39 | 206 | 8 |
| `pcb-edit` | running | briefs/pcb-edit.md | 244 | 0 | 0 | 244 | 0 |
| `sch-edit` | running | briefs/sch-edit.md | 190 | 0 | 2 | 183 | 5 |
| `zones` | running | briefs/zones.md | 29 | 0 | 0 | 29 | 0 |
| `plot-2` | running | briefs/plot-2.md | 17 | 0 | 13 | 4 | 0 |
| `fab-export` | running | roadmap row (wave 3) | 13 | 0 | 6 | 7 | 0 |
| `router-board` | running | briefs/router-board.md | 11 | 0 | 0 | 11 | 0 |
| `board-plot` | running | briefs/board-plot.md | 7 | 0 | 0 | 6 | 1 |
| `pcb-io-2` | running | briefs/pcb-io-2.md | 6 | 0 | 1 | 3 | 2 |
| `library` | running | briefs/library.md | 2 | 0 | 0 | 2 | 0 |
| `drc` | running (roadmap name; see its sub-streams) | briefs/drc.md | 195 | 56 | 41 | 98 | 0 |
| `pcb-io` | running (roadmap name; see its sub-streams) | - | 47 | 25 | 21 | 1 | 0 |
| `fab` | running (roadmap name; see its sub-streams) | roadmap row | 41 | 6 | 13 | 22 | 0 |
| `router` | running (roadmap name; see its sub-streams) | briefs/router-board.md | 41 | 1 | 4 | 36 | 0 |
| `ipc-api` | brief, waiting | briefs/wave5.md | 75 | 0 | 0 | 0 | 75 |
| `cli-jobs` | brief, waiting | briefs/cli-jobs.md | 47 | 0 | 5 | 0 | 42 |
| `sim` | brief, waiting | briefs/wave5.md | 46 | 0 | 7 | 0 | 39 |
| `3d-model` | brief, waiting | briefs/wave5.md | 24 | 0 | 0 | 0 | 24 |
| `import-misc` | brief, waiting | briefs/wave5.md | 12 | 0 | 1 | 0 | 11 |
| `import-eagle` | brief, waiting | briefs/wave5.md | 11 | 0 | 0 | 0 | 11 |
| `vcs` | brief, waiting | briefs/wave5.md | 11 | 0 | 0 | 0 | 11 |
| `import-altium` | brief, waiting | briefs/wave5.md | 5 | 0 | 0 | 0 | 5 |
| `sync` | brief, waiting | briefs/sync.md | 5 | 1 | 0 | 0 | 4 |
| `import-cadstar-pads` | brief, waiting | briefs/wave5.md | 4 | 0 | 0 | 0 | 4 |
| `import-easyeda` | brief, waiting | briefs/wave5.md | 4 | 0 | 0 | 0 | 4 |
| `font-hinting` | brief, waiting | briefs/wave5.md | 2 | 0 | 2 | 0 | 0 |
| `editors` | no brief yet | - | 127 | 0 | 0 | 0 | 127 |
| `3d-viewer` | no brief yet | - | 59 | 0 | 0 | 0 | 59 |
| `project-manager` | no brief yet | - | 52 | 0 | 6 | 0 | 46 |
| `gerbview-ui` | no brief yet | - | 46 | 0 | 2 | 0 | 44 |
| `drc-rule-editor` | no brief yet | - | 35 | 0 | 0 | 0 | 35 |
| `calculator-ui` | no brief yet | - | 34 | 0 | 13 | 0 | 21 |
| `design-blocks` | no brief yet | - | 29 | 0 | 0 | 0 | 29 |
| `setup-panels` | no brief yet | - | 27 | 0 | 0 | 0 | 27 |
| `drawing-sheet-editor` | no brief yet | - | 22 | 1 | 4 | 0 | 17 |
| `footprint-assignment` | no brief yet | - | 21 | 0 | 0 | 0 | 21 |
| `sch-scene-2` | no brief yet | - | 11 | 0 | 1 | 0 | 10 |
| `app-tools` | no brief yet | - | 4 | 0 | 0 | 0 | 4 |
| `text-vars` | no brief yet | - | 2 | 0 | 2 | 0 | 0 |
| `erc` | merged | - | 80 | 60 | 15 | 3 | 2 |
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

At the start of the ledger run 639 rows had the stream "unassigned" and 298 rows named a `w5:` topic. Each now has a stream. The first table groups the 639 rows by the old nearest-stream suggestion. The second table shows where the `w5:` rows went. [14-unassigned.md](parity/14-unassigned.md) lists every row with its old theme and its new stream.

### Former unassigned rows

| Nearest stream (old suggestion) | Assigned stream | Rows |
| --- | --- | ---: |
| `pcb-edit` | `pcb-edit` | 127 |
| `pcb-edit` | `sync` | 2 |
| `sch-edit` | `sch-edit` | 83 |
| `sch-edit` | `footprint-assignment` | 21 |
| `sch-edit` | `sync` | 2 |
| `project-io` | `project-manager` | 29 |
| `project-io` | `setup-panels` | 23 |
| `project-io` | `vcs` | 11 |
| `project-io` | `sch-edit` | 1 |
| `project-io` | `import-eagle` | 1 |
| `shell` | `app-wire` | 52 |
| `cli-mcp` | `cli-jobs` | 36 |
| `cli-mcp` | `project-manager` | 10 |
| `cli-mcp` | `fab-export` | 3 |
| `editors` | `design-blocks` | 29 |
| `editors` | `editors` | 17 |
| `editors` | `project-manager` | 3 |
| `drc` | `drc-rule-editor` | 35 |
| `drc` | `drc` | 1 |
| `fab` | `fab-export` | 8 |
| `fab` | `3d-model` | 8 |
| `fab` | `plot-2` | 8 |
| `fab` | `board-plot` | 5 |
| `fab` | `pcb-edit` | 3 |
| `fab` | `board-plot, plot-2` | 1 |
| `app-wire` | `app-wire` | 30 |
| `zones` | `zones` | 18 |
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
| `sch-connectivity` | `app-wire` | 2 |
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

### Decisions of the ledger run

- A row goes to the stream of its old nearest-stream column, unless that stream is merged and idle. In that case the row goes to the stream that continues the work. The table in `docs/progress/parity-ledger.md` lists the continuation of each merged stream.
- Briefs that claimed rows by count now claim another number. `docs/briefs/sch-edit.md` claims the 103 former unassigned rows with nearest stream `sch-edit`; 21 of them (the footprint assignment tool, CvPcb) went to `footprint-assignment` and 2 (back-annotation and netlist import) went to `sync`, whose brief covers them, and sch-edit gained 4 rows from other columns (design variants, sheet copy, restartMove, clipboard export), so it owns 87 former unassigned rows now. `docs/briefs/pcb-edit.md` claims 119; 2 (multichannel layout) went to `sync`, and pcb-edit gained 7 rows from other columns (drill origin actions, append board, board repair, rehatch event, outline repair), so it owns 134 now. `docs/briefs/app-wire.md` claims the 30 rows of `app-wire` and the nearest-stream `shell` rows; all of them are in `app-wire`, 84 rows together. The BOM rows went from `fab` to `cli-jobs`, whose slice 2 ports `fields_data_model.cpp`. The ERC annotation rows (`unannotated`, `duplicate_reference`, `extra_units`, `unit_value_mismatch`, and the annotation engine row) went from `erc` to `sch-edit`, because `CheckAnnotation` is in `sch_reference_list.cpp`. The property rows went from `pcb-io, sch-io` to `properties-2`.
- The wave 5 briefs (`docs/briefs/wave5.md`) own the former `w5:` rows: `import-*` for the importers, `3d-model` for the exports, `sim` for SPICE, `ipc-api`. The UI rows of the 3D viewer, the Gerber viewer, the calculators and the drawing-sheet editor need the streams below.

## Streams to create

These streams own rows and have no brief. Each needs a brief before the orchestrator can start it (`docs/briefs/README.md` has the template). Rows are counted as in the table "Rows per stream".

| Stream | Rows | done | partial | in progress | not started | Scope | Source directories and inputs |
| --- | ---: | ---: | ---: | ---: | ---: | --- | --- |
| `editors` | 127 | 0 | 0 | 0 | 127 | Symbol editor, footprint editor, footprint viewer and chooser, footprint wizards, library browsers, image converter, symbol checker, rescue | `eeschema/symbol_editor/`, `pcbnew/footprint_*.cpp`, `pcbnew/footprint_wizard*.cpp`, `bitmap2component/`; needs pcb-edit, sch-edit, library |
| `3d-viewer` | 59 | 0 | 0 | 0 | 59 | 3D viewer: OpenGL and ray-traced renderers, model loaders, appearance, camera, `pcb render` | `3d-viewer/`, `plugins/3d/`; needs 3d-model slice 1 |
| `project-manager` | 52 | 0 | 6 | 0 | 46 | Project manager, start wizard, templates, archives, plugin and content manager, remote symbol providers, autosave and lock files, jobset dialogs and panel, settings manager | `kicad/` (including `kicad/pcm/`, `kicad/dialogs/`), `common/` autosave and settings files; needs app-wire and cli-jobs |
| `gerbview-ui` | 46 | 0 | 2 | 0 | 44 | Gerber viewer: layer stack, D-code table, attributes, highlight, print, layer mapping and import to a board | `gerbview/` (the readers and rasterizer exist: `engine::gerber`); needs app-wire |
| `drc-rule-editor` | 35 | 0 | 0 | 0 | 35 | The DRC rule editor dialog, its panels, validators, loader and saver | `pcbnew/drc/rule_editor/`; needs app-wire (the loader and saver can start earlier) |
| `calculator-ui` | 34 | 0 | 13 | 0 | 21 | PCB Calculator panels, the data file `.pcbcalc`, the regulator form | `pcb_calculator/` (the computations exist: `engine::calc`); needs app-wire |
| `design-blocks` | 29 | 0 | 0 | 0 | 29 | Design block library, panel, linked blocks, save and apply | `common/design_block*.cpp`, `eeschema/sch_design_block_utils.cpp`, `eeschema/tools/*design_block*`, `pcbnew/tools/*design_block*`; needs pcb-edit, sch-edit |
| `setup-panels` | 27 | 0 | 0 | 0 | 27 | Board and schematic setup, project setup panels, library table and path dialogs | `pcbnew/dialogs/panel_setup_*`, `eeschema/dialogs/panel_setup_*`, `common/dialogs/panel_*`; needs app-wire |
| `drawing-sheet-editor` | 22 | 1 | 4 | 0 | 17 | Drawing-sheet editor: items, properties, undo, preview, colours | `pagelayout_editor/`, `common/drawing_sheet/` (the model and the renderer exist: `engine::drawing_sheet`); needs app-wire |
| `footprint-assignment` | 21 | 0 | 0 | 0 | 21 | The footprint assignment tool (CvPcb) and the assignment files | `cvpcb/`; needs library |
| `sch-scene-2` | 11 | 0 | 1 | 0 | 10 | Schematic canvas items that sch-scene left out: hatch fills, net highlight, OP values, hop-overs, DNP cross, net-name tokens | `eeschema/sch_painter.cpp`; shares geometry with plot-2 |
| `app-tools` | 4 | 0 | 0 | 0 | 4 | Interactive canvas tools: drawing overlays, rulers, snap indicator, measure tool, tool framework, macros | `common/tool/`, `common/view/`, `pcbnew/tools/`, `eeschema/tools/`; needs app-wire and pcb-edit |
| `text-vars` | 2 | 0 | 2 | 0 | 0 | Text variable and expression evaluation beyond the numeric subset: cross-references, pin functions, non-numeric `@{}` | `common/text_eval/`, `eeschema/sch_reference_list.cpp`, `common/string_utils.cpp` |

Of the roadmap streams, `editors` (wave 4) is the largest of these. `docs/handoff.md` names `inspector`, `layers panel`, `checks panel`, `palette and keymap` and `tool overlays` as UI streams after the first app-wire slice; their rows are in `app-wire` and `app-tools` until a brief splits them.

## Stream pitfalls the oracles expose

- `kicad-cli` has no schematic importer, no zone-fill export, no router command and no calculator command. These features verify only by eye or by a KiCad QA test.
- `kicad-cli pcb drc --refill-zones` refills zones before it checks the board. It gives a fresh KiCad fill result for a board that stores no fill, but it does not write the fill polygons. The stored fills in the board file are the primary oracle for `zones`.
- `pcb export gerbers` and `pcb export drill` cover Gerber and Excellon. Specctra DSN, Specctra SES, IPC-2581 and ODB++ have no second oracle. The `fab` gate needs the independent raster compare from the plan.
- The netlist formats of `sch export netlist` are the only oracle for `sch-connectivity`. The option `pcb drc --schematic-parity` checks the board side of the netlist update.
