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
