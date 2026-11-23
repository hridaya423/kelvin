# Lane `output`: plots, fab output, barcodes, jobs, fonts

Read `lanes.md` first; its rules apply. Build directory: `C:/kelvin-build/target-output`. Lane index: `docs/progress/lane-output.md`.

Design bar: `docs/design-bar.md` applies to the barcode painter and any scene change (rule 13 of `lanes.md`).

## Step 0: merge order

| Scope | Branch | Head on 2026-11-18 |
| --- | --- | --- |
| plot-2 | `t3/plot-item-order` | `add5a56` (WIP commit last, progress file only) |
| board-plot | `t3/board-plot-implementation` | `643b3ea` |
| fab-export | `t3/implement-fab-exporters` | `73dcfed` |
| barcode | `t3/implement-barcode-export` | `8b99d5f` (WIP commit last, 13 files) |
| cli-jobs | `t3/cli-jobs` | `699283c` |
| font-hinting | `t3/font-hinting` | `8f065a8` |

fab-export has 39 commits that never reached `dev`, and its last merge of `dev-next` is old: expect conflicts. Its commit `e54db2d` changes three DRC files to call the shared pad and shape geometry: check that `drc-compare` keeps 301 equal after the merge. The orchestrator renamed the barcode helper `text_to_poly_set(&EdaText, ..)` to `simplified_text_shape` on `dev-next`, because zones added the port of `PCB_TEXT::TransformTextToPolySet` under the first name; keep that. The WIP commit of barcode edits core files (`core/args.rs`, `commands.rs`, `pcb_select.rs`, `pcb_snap.rs`): read it with care.

## Scopes, in order

1. **plot-2** (lane `checks` waits for it: ERC items; lane `views` waits for the hop-over geometry). Brief `plot-2.md`, progress `docs/progress/plot.md`. 32 commits not merged: run its gates and report the slice.
2. **fab-export**. Progress `docs/progress/fab-export.md` holds its scope and gates (drill, position, IPC-2581, IPC-D-356, ODB++, GenCAD, statistics, the second comparison of gate 3). Report the slice with every gate number.
3. **board-plot**. Brief `board-plot.md`. 41 commits not merged: the Gerber slice report is due.
4. **barcode**. Brief `barcode.md`, progress `docs/progress/barcode.md`. Slice 1 is on `dev-next` (785 of 785 cases equal). Remaining: `pcb-scene-compare` on `api_kitchen_sink` and `issue24525` with a snapshot of each barcode kind judged by eye; `fab-export-compare` statistics; `pcb-roundtrip`; `cargo test -p kelvin-render`; the plot outputs through `Barcode::plot_polygons`.
5. **cli-jobs**. Brief `cli-jobs.md`. Each exporter that this lane merges goes behind its job; slice 2 ports `fields_data_model.cpp` (the BOM rows).
6. **font-hinting**. Brief `wave5.md`, section `font-hinting`. The gate `render-cache-compare` was added before the stop; run it and report.

## Round 3, since 2026-11-20 03:00

The six scopes above are closed (`docs/progress/lane-output.md`, "Now"). The order of the orchestrator of 03:00:

7. **Leftovers.** The cause of the two `pcb-scene-compare api_kitchen_sink` layers under the threshold; fixtures for the code that no corpus file reaches (rule-area flags of the BOM, hatching, DXF sketch mode, the PS image mask); a gate uses the `kelvin` binary of the profile and build directory of the running `xtask`.
8. **3d-export** (moved from lane `views`). The 3D model export formats: `pcb export step`, `stpz`, `brep`, `xao`, `glb`, `stl`, `ply`, `u3d`, `3dpdf`, the rest of `vrml`, every option of the command, and the jobs. Source: `pcbnew/exporters/step/`. No OpenCASCADE: the `truck` crates and Kelvin's own code. The gate `model3d-compare <format>` is geometric (bodies, names, colours, bounding boxes, area and volume within a stated tolerance) with a second, independent read of the STEP output. Progress: `docs/progress/3d-export.md`.
9. **printing**, engine side (`pcbnew_printout.cpp`, `board_printout.cpp`, `sch_printout.cpp`): the pages for each option; lane `shell` builds the dialogs. Plan first, in `docs/progress/printing.md`.

## Scope move of 2026-11-21 08:30

The orchestrator moved the scope `project-manager` from lane `shell` to this lane. It is your scope 10. Brief `ui.md`, section `project-manager`; progress file `docs/progress/project-manager.md` (read it first; keep it current). Its open rows are the rows of stream `project-manager` in `docs/parity` that are not done: the Plugin and Content Manager (dialog, progress dialog, repositories and packages), the remote providers with OAuth and the token store, and the smaller rows. Start after you merged the `dev` that holds the last tag of lane shell for this scope; run the `git grep` of rule 24 before each row, and build on the code of `crates/app/src/project_manager/` that is in `dev`. The shell parts that the scope uses (form system, palette) stay with lane shell: write a need in your report.

## Scope move of 2026-11-22 20:10

The scopes `pcb-io` and `pcb-io-2` (17 open rows, weight 41) come from lane board: the board file format, the dimension items, the embedded files.

## Scope move of 2026-11-22 20:21

The stream `app-files` is yours (15 open rows from lane shell's `app-wire`): New, Open, Save As, Save a Copy, the three drop events, the two library browsers, Get Involved, Donate, Report Bug, unit handling, origin transforms, background jobs.

## Scope move of 2026-11-23 02:03

The scopes `router-board` and `footprint-assignment` (from lane board) and `text-vars` (from lane schematic) are yours: 10 open rows, weight 21.

## Scope move of 2026-11-23 03:14

The stream `app-menus` is yours (12 open rows from lane shell, weight 27): the context menu of the schematic editor, the default hotkeys of the board editor, the Eeschema editing options, Toolbar customization, Collapse All, Expand All, Show Context Menu, Show Datasheet, Draw Bounding Boxes, the space mouse of the 2D editors, the 3D viewer preset colours, the board painter layers that differ.

## Scope move of 2026-11-23 05:55

The row "Python scripting: pcbnew package, plot and export classes" (`PLOT_CONTROLLER`, `PCB_PLOT_PARAMS`) is yours, in the stream `board-plot` (from lane plugins).

## Scope move of 2026-11-23 07:30

To lane schematic (`sch-extra`): the context menu of the schematic editor and Eeschema editing options. To lane views (`views-extra`): Toolbar customization.

## Scope move of 2026-11-23 16:58

Work order of the relay, 2026-11-23 16:50 and 16:54 (the user: "ok hmu as soon as its 100"; "i want to make sure 100% means like fully 100% is done"). 100 % means: every row is `done`; no row has an `unverified: ` note (its full gate ran on the whole corpus and passed, or its interactive test ran); the row list is complete against KiCad's own lists. Order of work in a lane: feature rows, then the set-aside rows (speed rows, database drivers, the 5 zone fills as an exact port, the Board painter layer), then the `unverified: ` list. The one exception: a Space mouse row closes with `unverified: no 3Dconnexion device`. No route round the session boundary (rule 31). Yours: Report Bug (the prefilled new-issue page of GitHub with the version text; the repository address in one constant), the Board painter layer, then the list check of the `kicad-cli` subcommands and options. Space mouse 2D went to lane views.

## Scope move of 2026-11-23 20:16

From lane board, stream `fab-export` now: four dialog rows that wait only for an export gate. Plot (`dialog_plot`: the full oracle gate on the whole corpus), Generate Drill Files (the gate against `kicad-cli pcb export drill`), Generate Placement Files (the gate against `kicad-cli pcb export pos`), Export ODB++ (the gate against `kicad-cli pcb export odb`). You own these gates: run each on the whole corpus from a copy of the gate program (rule 36), one long gate at a time, and remove the note of a row when its gate passes.
