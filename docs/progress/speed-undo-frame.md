# Progress: the undo frame and edits during a rebuild (stream `speed-undo-frame`, item A31)

Branch `speed/undo-frame` (from `dev` `dc5e92dfa`), worktree `t3-e21009e3-1c33204a92608528`. Start 2026-11-30 about 19:55, time limit 4 hours. Board: jetson-agx-thor-baseboard, copied from `C:/kelvin-build/bench/boards` for each run.

Build directory `C:/kelvin-build/target-speed-undo`, profile `perf` only. Scratch `C:/kelvin-build/tmp-speed-undo` (my files in `a31/`). Run output under `D:/kelvin/build/run-speed-undo`.

## Tools (`C:/kelvin-build/tmp-speed-undo/a31/`)

- `b.sh <cargo args>`: the cargo guard (stops under 21 GB free on drive C, prints the cargo and rustc counts, sets the build directory, `TMP`, `TEMP` and `KICAD_CLI`; `TL` sets the time limit, default 590 s). `bb.sh`: the app and the two render examples in one build (cold 831 s; after an engine edit 672 to 704 s; after an app edit 183 to 227 s). The engine test build in `perf` takes 500 to 590 s: run it detached.
- `crates.sh`: my running rustc processes by crate. `appbin.sh`: whether the app binary compiles (do not edit app files before it has run for a minute).
- `actions.py <adapter> <tag> [snap]`: A28's action script with my action list: drop U21 (0.4 s), rotate (1.6 s) and rotate again 150 ms later, delete U21 (3.0 s) and undo 150 ms later, redo by the palette (4.6 s), undo (5.8 s). Work folder `D:/kelvin/build/run-speed-undo/work`; `APP` names the program.
- `proof/`: `pxall.sh` + `px2.sh` (60 pictures), `dg.sh` (12 digests), `snaps.py` (A28's; output in `D:/kelvin/build/run-speed-undo/proof/snaps`).
- Programs: `D:/kelvin/build/run-speed-undo/bin-start/` (start `dc5e92dfa`), `bin-end/` (`d7206ab76`).

## Changes

1. `d4076bcb2`, `e69155e2c` **Pick geometry kept over list edits.** `PickGeometry::carried(old, old_board, board)` (engine, `core/pcb_select_point.rs`) moves every cached hull, text hit box, rendered text, text cover, text area and own cover of a footprint, drawing or zone to its new index when the item has the same uuid and is equal on both boards (a footprint: the same `Arc` or equal content; drawings and zones: the same shared list, or equal items with the same uuid). Everything else is dropped; the fill thread computes it again. The app (`shell/pcb.rs`) uses it for the in-place carry (same lists) and for the hand-over (delete, undo of a delete, any list change). Before, a hand-over started from an empty geometry and refilled the whole board on half the cores.
2. `d7206ab76` **An edit during a rebuild waits beside it.** `prepare_board_rebuild` no longer blocks on a running background rebuild when the next rebuild would also run in the background: the change joins `State.board_waiting` (`BoardChange::and`). `install_board` installs the arrived result, runs its usual updates (layer alphas, markers, emphasis, net colours), then starts the waiting change from it (the same carry or hand-over as before). `finish_board_rebuild` drains a waiting change too.
3. `d7206ab76` **Edit keys that do not need a settled board do not wait.** `shell::on_key` called `finish_board_rebuild` before every key; that wait was the 0.3 to 6 s frame of a second edit. It now skips the wait when no tool is active and the key resolves to exactly one action that is Undo or Redo (the engine runs them and the refresh is deferred), or one of the deferred edit actions (delete, rotate, flip, lock) while the shown board still indexes the engine's board and the shown selection is not empty (then the selection, its order and its bounds equal those after the wait). A mouse press still waits (a click picks with the pick geometry).
4. `d7206ab76` **No drawing against the wrong board while a change waits.** While the engine holds a newer board than the shown scene, `stage::emphasize` (selected footprints) and `refresh_net_colors` draw against the board that the shown scene draws (`Pcb::drawn_board`: the carried board, else the snapshot), and the view changes (`show_layers`, `show_appearance`, `flip_board`, `apply_board_display`) first settle the board (`settle_shown_board`, the old wait).

## Decisions

- **No chunked pools.** The copy of whole pools happened when the UI wrote its scene while a rebuild held a copy. With change 2 the UI does not write the scene for an edit while a rebuild runs: the edit's scene work runs when the rebuild's result is installed, and then nothing else holds the pools. A chunked copy-on-write pool would change every reader of the pools (A30's paths).
- **The second edit is drawn when the running rebuild arrives, not at once.** Drawing it at once needs a scene that the rebuild does not share. The UI stays live in that time (frames, pan, zoom, hover); before, the UI froze for the same time and then drew the edit. The second edit's scene work lands on the swap frame (install plus carry or hand-over).
- **The slot layout after a waiting edit differs from edits run one at a time; the drawn content does not.** The updates of the install run in another order relative to the engine's board, so slots are allocated in another order. The tests compare `BoardScene::drawn_digest` (items, shapes per layer, layer looks, draw order, bounds) without the ratsnest and marker shapes, plus the ratsnest and marker counts, the board text, the drawn footprint boxes and the selection. The full-scene digest (`Scene::digest_drawn`) includes the slot layout and differs. Pictures: identical (below).
- **Kept shapes for the undo (item 2 of the brief): not done.** The paint of an item depends on the connectivity inputs (`Inputs`: unconnected pads, flashed vias), which change between a delete and its undo; a kept paint needs a proof that the inputs, the view and the zoom are equal. A28 measured the paint at 1 to 3 ms of the show on a quiet machine.
- **A third quick edit still waits.** After a waiting change, the engine's board is no longer indexed by the shown board, so the next key or click waits (`finish_board_rebuild` drains the running rebuild and the waiting change, which can be longer than one rebuild).

## Found: a panic in the start program

`kelvin-app` (start `dc5e92dfa`, and my programs alike) panics at `crates/engine/src/pcb/expr/item.rs:61` ("index out of bounds: the len is 2 but the index is 100", an `ItemId::Pad` of another footprint) about 590 ms after a click on U21 that follows: drop U21, delete, undo, redo (palette), undo (script `actions.py` before its reorder, log `D:/kelvin/build/run-speed-undo/work/bt-4070.log`). Two `headless pick wait` lines come just before it, so a pick job's result meets a board with other indexes. Not fixed (outside my paths); the script avoids that click.

## Measurements

Worst frame of each action in ms (`actions.py`, CPU time per frame, headless rebuild waits removed; window: from the action to the next action or 400 ms). One run per cell; the spread between runs of one program is large (factor 2 to 3 on single frames).

Final program `d7206ab76` against start, run m5 (2 to 3 rustc beside):

| Action | RTX start | RTX end | UHD start | UHD end |
| --- | ---: | ---: | ---: | ---: |
| rotate U21 | 30.1 | 57.5 | 31.8 | 147.1 |
| rotate again 150 ms later | 531.9 | 78.3 (swap frame) | 317.5 | 74.4 (swap frame) |
| delete U21 | 32.2 | 94.0 | 117.9 | 40.9 |
| undo 150 ms later | 979.0 | 53.1 (swap frame) | 823.8 | 98.7 (swap frame) |
| redo of the delete | 135.1 | 213.2 | 179.3 | 64.8 |
| undo of the delete | 257.6 | 75.2 | 275.5 | 38.9 |

Run m4 (4 to 6 rustc beside, the app tests compiling): rotate 114.6 → 56.3 (RTX), 31.5 → 37.2 (UHD); second rotate 539.4 → 93.7, 315.7 → 79.4; delete 319.4 → 67.4, 62.6 → 32.8; undo 150 ms later 6,074.3 → 73.2, 1,320.4 → 86.8; redo 183.8 → 170.0, 95.7 → 50.4; undo of the delete 109.5 → 49.1, 74.6 → 47.8. One UHD frame at the install of the second rebuild took 490 ms beyond the headless wait in m4; it did not repeat in m5 (17.4 ms).

Program with change 1 only (`a7cbe2f80`), run m3 (1 to 2 rustc beside): redo of the delete 137.3 → 45.0 (RTX), 81.4 → 45.6 (UHD); undo of the delete 119.8 → 56.3, 96.3 → 27.7; the pairs unchanged (second rotate 459 → 455 and 331 → 369, undo 150 ms later 817 → 643 and 594 → 450), because the key still waited.

Pick geometry fill after the delete pair, its undo, the redo and the undo (log lines `kelvin: pick geometry`): m3 RTX start 2,563 / 1,689 / 2,608 ms, end 780 / 138 / 142 ms; UHD start 3,956 / 1,597 / 2,409 ms, end 159 / 153 / 177 ms. m5 UHD end 179 / 181 / 179 ms. m5 RTX end 3,133 / 1,609 / 407 ms: a fill that starts while the previous one has not finished carries only the part done so far (the first fill after the open takes 2 to 3 s, and that run's rebuild waits were 0.5 to 1 s).

The bar of the brief (render and scene part of every edit frame under 2 ms on the RTX card and 4 ms on the UHD 770) is **not met**: these frames hold the engine command, the document refresh, the paint and insert of the changed items and the swap; the worst frames are 39 to 213 ms. The parts were not timed separately in this item.

## Proof (end `d7206ab76` against start `dc5e92dfa`)

| Check | Result |
| --- | --- |
| Engine test `a_pick_cache_carried_over_deletes_undos_and_moves_equals_a_fresh_one_after_each_edit` (pic_programmer and video: delete of the largest footprint, its undo, a move, delete of the first footprint, delete of a text and its undo, delete of a zone and its add at the end; after each step the carried cache, filled and warmed, equals a fresh one in every part, and keeps every footprint that the step does not change) | passes, with the older carry test (2 of 2) |
| App tests `edits_made_while_a_rebuild_runs_wait_beside_it_and_end_on_the_scene_of_a_rebuild` (engine calls) and `an_edit_key_sent_while_a_rebuild_runs_waits_beside_it_and_ends_on_the_scene_of_edits_run_one_at_a_time` (keys: two rotates, delete and undo, flip and undo, two locks; the second key waits beside the rebuild) | pass |
| `cargo test --profile perf -p kelvin-app --bin kelvin-app` | 1,529 passed, 1 failed (the known `a_dropped_svg_opens_the_import_form_of_the_editor_with_the_file_filled_in`), 24 ignored |
| `cargo test --profile perf -p kelvin-render` | 82 passed, 0 failed |
| px (`proof/pxall.sh`, 60 `pcb_snap` pictures) | 0 different pixels in all 60 |
| Scene digests (`proof/dg.sh`, 6 boards, 2 adapters) | 12 of 12 equal |
| `snaps.py`, RTX | 9 of 9 with 0 different pixels |
| `snaps.py`, UHD | 8 of 9 with 0; `drag` 118 pixels (the known noise of this case) |
| Action script end picture (with both pairs) | 0 different pixels on both adapters |
| Pictures judged by eye | `D:/kelvin/build/run-speed-undo/work/f-end-UHD.png` (board after the actions: U21 back with its ratsnest, history toasts), `D:/kelvin/build/run-speed-undo/proof/snaps/end-UHD/drag.png` (U21 lifted in red over the dimmed board, its inspector): drawn as at the start |
| Comments | no added line of the branch contains `//` (the xtask check was not built) |
| `cargo check --profile perf --workspace --all-targets` | passes |
| Saved files | not checked: no change touches a writer |

## Remaining

- Item 2 of the brief (kept shapes for the undo), see Decisions.
- The bar of 2 ms / 4 ms for the render and scene part: not met; the next cut needs timers on the swap frame of a waiting edit (install, carry or hand-over paint and insert, upload).
- A mouse press during a running rebuild still waits; a third quick key waits for the chain.
- The panic above.
