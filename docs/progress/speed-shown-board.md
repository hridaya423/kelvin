# Progress: the shown board and display changes (stream `speed-shown-board`, item A41)

Branch `speed/shown-board` (from `dev` `e81513c6b`), worktree `t3-2322279e-9e19feda50d1cca1`. Start 2026-12-01, time limit 5 hours.

Build directory `C:/kelvin-build/target-speed-undo`, profile `perf` only. Scratch and tools `C:/kelvin-build/tmp-speed-undo/a41`: `b.sh` (cargo guard), `ec.py` (A33's `edit-click` loop), `bin-start/kelvin-app.exe` (the start program), `jetson/` (a copy of the board).

## Goal 1: the stale highlight in `edit-click`

Count on the start program (`e81513c6b`, `ec.py`, reference A33's `ref-uhd.png` / `ref-rtx.png`): UHD **0 of 100** wrong, RTX **0 of 30** wrong (one to three compilers of other agents and my own builds ran beside the loops). The fault is not reproduced on the present code, so step 3 (the asserting debug build) did not run. A33's 1 of 60 was on a program before A35's pairing fix; A35's fix is the only change in this area since, so it is the likely cure, but these counts alone do not prove it.

A33's lead (layer 39 of the scene digest): layer 39 is the ratsnest layer. After the move, its shapes have the same style and the same bounds in both states; the digest differs only in pool layout (slot order, free lists). After the rotate, the thread state also has extra empty colored ratsnest layers (not drawn). The committed test (`shown_board_tests::a_selection_and_a_net_highlight_made_while_the_rebuild_runs_draw_the_content_of_a_rebuild_on_the_frame`) compares drawn content instead: `Pcb::drawn_digest` (shapes per named layer, emphasis per shape, layer looks, draw order) and the ratsnest shapes with their layer style.

## Goal 2

1. Hidden nets after a rebuild: **real**, on both paths (rebuild on the frame and on the thread): with every net hidden, an edit brought back 6 ratsnest lines on pic_programmer (`probe_hidden_nets` on the start code). Cause: `Pcb::built` starts with no hidden nets and nothing applied them again (`hide_nets` was called only from `show_appearance`). Fix: the rebuild job carries the hidden net codes (`Rebuild.hidden_nets`, applied before the ratsnest is drawn on the thread), the rebuild on the frame applies them to the new `Pcb`, and `install_board` applies the current codes (no work when they are equal). Test: `hidden_nets_stay_hidden_when_an_edit_rebuilds_the_board`.
2. Ctrl+Shift+Z (zone tool) beside an undo: **not reproduced**. In the Kelvin keymap the chord gives `[DrawZone, Redo]`; `key_beside_rebuild` lets no two-action chord pass, so `on_key` finishes the running rebuild, and only the zone tool starts (no redo runs). A probe test (pic_programmer, waker set: move, undo with the rebuild running, Ctrl+Shift+Z twice) ended each key with the zone tool active, nothing pending, and `Pcb::indexes_board` true for the engine's board. A35's 179 frames came from its own instrumented program, whose check is not in the repository; if it tested only the snapshot (`holds_board`), an in-place carry (`carried_to`) reads as a mismatch although the shown board indexes the engine's. No user-visible stale board was found; nothing changed for this item.

## Goal 3: display changes

UI-thread cost of each display change on jetson, start program (app test without GPU, `display_probe_tests`, a compiler and the `edit-click` loop ran beside it; two passes):

| Change | Pass 1 ms | Pass 2 ms |
| --- | ---: | ---: |
| high contrast on | 5,932 | 6,037 |
| next layer, high contrast on | 4,396 | 3,863 |
| high contrast off | 4,050 | 3,534 |
| next layer, normal | 0.1 | 0.1 |
| opacity step | 0.1 | 0.1 |
| net colour mode (3 steps) | 401 / 2,573 / 3,738 | 587 / 3,120 / 3,725 |
| hide one layer | 9,819 | 7,694 |
| sketch pads, and back | 3,306 / 1,580 | 2,225 / 2,281 |
| flip, and back | 1,514 / 1,707 | 1,998 / 1,765 |
| zone outline, filled | 2,269 / 4,777 | 1,367 / 2,335 |

The in-place repaint (`BoardScene::repaint_where`: high contrast, visibility, net colours) is slower than a whole new build (flip, display options): it releases and commits each item one at a time.

What a display change repaints (render probe on jetson: 376,598 items, 3,443,357 primitives; whole build 768 ms; paint of each item compared with its painting before the change):

| Change | Items repainted at the start | Items whose painting differs |
| --- | ---: | ---: |
| high contrast dimmed | 376,472 (every item with `ACTIVE_LAYER`, zones too) | 37,485: 32,108 footprint drawings (locked-item shadows), 3,281 tracks (net names), 2,010 pads (inactive flag, flashed layers; 33 of them only change layer), 74 fields, 12 drawings; 0 zones |
| hide In1.Cu | every item with `VISIBILITY` | 0 |
| sketch pads | whole build | 4,862 pads |
| zone outline | whole build | 97 zones |
| flip | whole build | every item |

Paint time by kind (parallel, loaded machine): zones 354 ms for 125 items (the largest fills), footprint drawings 46 ms, drawings 45 ms, fields 38 ms, tracks 29 ms, pads 17 ms.

### Changes

1. `BoardScene::repaint_where` (render): paints in parallel and compares each new painting with the shapes that the scene holds for the item (`Scene::holds_encoded`: same layer, same encoded primitives and triangles, same lod, fade and tint, no image; same deps and bounds). Only the items that differ are released and committed, as before; only they are marked repainted. Drawn content is the same as a release and commit of every item.
2. Zone painting reads no active layer and no board-layer visibility (it reads `LAYER_ZONES`, `LAYER_FOOTPRINTS_FR/BK`, the zone display mode and the net colour). Zones now record `deps::ELEMENTS` (new) instead of `VISIBILITY | ACTIVE_LAYER`; `set_visibility` repaints `ELEMENTS` items only when the hidden elements change. A high contrast change or a layer visibility change no longer paints the 125 zones.
3. Background restyle (app): `show_layers`, `show_appearance` and the net colour mode cycle start a job (`pcb::spawn_restyle`) when the board is drawn in the background (waker, first frame, no tool, no connectivity or rebuild running). The UI thread clones the shown `Pcb` and scene (copy-on-write pools) and returns; the thread runs `Pcb::show`, `appear`, `hide_nets`, `set_ratsnest_rules` and `set_net_colors` (the same functions as on the frame), builds the hit index and compares the pools with the shown ones (`share_with`); `install_board` takes the result like a rebuild (emphasis, markers, net colours, waiting edits). A change made while a job runs marks the view and runs at the install (A35's replay). Flip and display options now finish a running job first (they rebuild the scene); an opacity step finishes it first too (it changes the shown `Pcb`'s colours).
4. Test `shown_board_tests::a_view_change_made_in_the_background_draws_the_content_of_one_made_on_the_frame` (high contrast, next layer, cycle, hidden layer, net colours, two changes in a row, opacity: drawn content, ratsnest and layer alphas equal; the high contrast change runs on a thread). Render test `a_view_changed_in_place_draws_the_content_of_a_whole_build` (preview board, flipped and not: dimmed, hidden on the back, layers hidden, elements hidden, both, back).

### Numbers after the change (jetson, app test without GPU, a compiler of another agent beside)

Background path (a waker, as in the app): UI thread 2.8–13.2 ms per change, install 0.4–11.7 ms, job on the thread:

| Change | Job pass 1 ms | Job pass 2 ms |
| --- | ---: | ---: |
| high contrast on | 1,402 | 693 |
| next layer, high contrast | 860 | 343 |
| high contrast off | 1,052 | 953 |
| net colour mode | 237 | 1,053 |
| net colour mode 2 | 1,002 | 191 |
| hide one layer | 367 | 399 |

On the frame (no waker: tests, a tool active): high contrast on 1,590 / 396 ms (start 5,932 / 6,037), high contrast off 1,874 / 562 (start 4,050 / 3,534), hide one layer 226 / 138 (start 9,819 / 7,694), net colour mode 961–1,251 / 627–700 (start 2,573–3,738). Flip, sketch pads and zone modes are unchanged code (whole build on the UI thread): 541–1,225 ms in this run.
