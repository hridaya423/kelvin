# Progress: the swap frame after an edit (stream `speed-swap-frame`, item A17)

Branch `speed/swap-frame` (from `dev` `b3209b8a5`), worktree `t3-f28a3e94-e89aa196565958e5`. Build directory `C:/kelvin-build/target-speed-gpu` (profile `perf` only), scratch `C:/kelvin-build/tmp-speed-gpu`. Board: jetson-agx-thor-baseboard, a fresh copy for each run.

Programs: "dev" is a `perf` build of `b3209b8a5` (`C:/kelvin-build/tmp-speed-gpu/bin-dev/`: `kelvin-app`, `pcb_bench`, `pcb_snap`). "Swap" is the branch head (`bin-swap/`).

## Task 1: the merge of `speed/render-edit` (done, `010503afb`)

### How the two designs are joined

- A13's thread rebuild stays: after an edit, the frame repaints the edited items in the shown scene (`Pcb::repaint`, now called inside `Pcb::carry`) or hides the removed ones (`hide_removed`). The thread `kelvin-board-rebuild` builds the new `Pcb` and scene, and the install frame swaps them in.
- A14's update for changed items runs on that thread: `Carry` holds a copy of the shown board scene (`BoardScene` with the canvas scene in it) and the changed ids. `Carry::carried` passes them to `Pcb::rebuilt`, which calls `BoardScene::rebuild`. The frame path (before the first frame, unit tests) takes the same route.
- The thread cannot take the shown scene from the canvas. It gets a copy-on-write copy: the large parts are behind `Arc` (`Pool::items` of every layer pool and of the emphasis, level-of-detail and tint pools, `Scene::slots`, `BoardScene::items`, `BoardScene::owners`), and every write goes through `Arc::make_mut`. `Scene` and `BoardScene` implement `Clone`; a cloned scene starts with an empty hit index (a cache that builds on use).
- The repaint runs before the copy, so the frame does not copy a pool that it changed itself. After the copy, the frame changes the shown scene only by a hover or a selection (the emphasis pool, 2.3 MB on jetson); a press, a key and the next edit wait for the rebuild, as A13 made them.

### Why copy on write (measurement)

`pcb_bench --rebuild U21,1.27,-0.635`, jetson, temporary timers (never committed), 4 `cargo`/`rustc` beside it, three rounds:

| Copy of the shown scene for the thread | ms |
| --- | --- |
| deep copy of the scene pools and slots (267.6 MB, 109 layers) | 56.6, 82.9, 79.5 |
| deep copy of the item map (376,598 entries) | 52.1, 84.4, 74.2 |
| deep copy of the owner list (2,318,410 entries) | 9.9, 14.1, 13.8 |
| copy on write (`Arc` clones) | under 0.1 |

A deep copy costs 120 to 180 ms on the frame, 15 to 20 times the frame budget. The other route, a second scene that the thread keeps from its last build, doubles the scene memory for the whole session (267 MB on jetson) and misses every repaint that the frame makes after the install (net colours, selection), so it falls back to a whole build. Copy on write costs nothing on the frame and holds the memory only during the rebuild.

The same run compared the moved scene with the old one: a parallel byte compare takes 8.2 to 10.2 ms (one thread: 14.5 to 42.7 ms); 96 of 109 layers are equal, and only 154 chunks of 4 KB differ. This sets task 2.

## Task 2: the swap frame (done, in `010503afb`; test `fdf4a3062`)

A13's proposal `inherit_upload` was built, split between the thread and the frame, so that the frame does no byte compare (the 8 to 10 ms compare is over the budget):

- `Scene::share_with(&mut self, base: &Scene)` runs last on the thread, against a copy-on-write copy of the shown scene taken at the edit. For each pool with the same length as the pool at the same index of `base`, it finds the ranges whose bytes differ (chunks of 512 items, in parallel). When nothing differs, the new pool takes `base`'s `Arc`: the two scenes share it, and the memory of the unchanged layers is not held twice. The pool keeps `base`'s `Arc` and the ranges until the install. Any later write to the pool drops them (`Pool::mark`).
- `Scene::inherit_upload(&mut self, uploaded: Scene)` runs on the install frame, with the scene that the renderer holds. A pool whose kept `Arc` is still the shown pool (`Arc::ptr_eq`: the frame did not write it since the copy) uploads only its differing ranges plus the ranges that the shown scene had not uploaded yet. Any other pool uploads whole, as before. The images and the palette of a layer keep the shown scene's upload state when they are equal. The shared `Arc`s of the shown scene are released on the frame, so that a write after the install does not copy a pool, and the rest of the shown scene is dropped on a thread.
- The renderer is not changed: `Renderer::sync` writes the dirty ranges, as for any edit.

Proof of the pixels: `a_new_scene_that_inherits_the_upload_of_the_shown_scene_draws_the_pixels_of_a_whole_upload` (headless GPU, plain and mirrored; a new scene with a moved, a replaced and a highlighted shape; a tint changed and not yet uploaded at the install; a shape moved on the shown scene after the copy, installed one frame later; an edit after the install). It compares every frame's picture with a whole upload. With the identity check removed it fails, and with the pending ranges left out it fails (both checked).

## Numbers

### Actions (`tools/actions.py`, A13's script, RTX 4070 Ti, jetson, back to back)

"Action" is the worst frame of the action; "install" is the worst frame of the 0.75 s after it, less the logged headless wait. "Thread" is the headless wait, the time that the thread build took after the 0.5 s of script time (the build itself is 0.5 s longer). `cargo`/`rustc` processes of other agents beside the runs: 3 before, 7 after.

| Action | dev: action / install / thread | swap: action / install / thread |
| --- | --- | --- |
| drop of U21 (move) | 179 / 154 / 754 | 169 / 17 / 521 |
| rotate | 267 / 189 / 862 | 246 / 22 / 663 |
| flip | 244 / 206 / 1,013 | 258 / 90 / 672 |
| undo | 299 / 188 / 1,090 | 280 / 54 / 678 |
| redo (palette) | 332 / 188 / 1,474 | 264 / 71 / 924 |
| lock (property change) | 280 / 181 / 887 | 284 / 97 / 679 |
| unlock (property change) | 272 / 156 / 892 | 262 / 82 / 682 |
| delete of U21 | 316 / 249 / 1,952 | 329 / 175 / 2,363 |
| undo of the delete | 468 / 210 / 1,987 | 475 / 153 / 1,973 |
| delete of a track segment | 134 / 220 / 3,023 | 153 / 175 / 3,258 |

UHD 770, same script, back to back (`bin-dev` against `bin-swap` at `fdf4a3062`), 7 `cargo`/`rustc` beside the first run, 2 after the second. On this adapter the headless waits of the branch are 0 ms for the drop, redo, lock and unlock (the thread finished inside the 0.5 s of script time) and 66 to 209 ms for the rest of the item edits; `dev` waited 305 to 1,003 ms.

| Action | dev: action / install | swap: action / install |
| --- | --- | --- |
| drop of U21 (move) | 177 / 162 | 207 / 24 |
| rotate | 276 / 171 | 239 / 22 |
| flip | 309 / 199 | 271 / 63 |
| undo | 327 / 201 | 262 / 49 |
| redo (palette) | 309 / 324 | 225 / 116 |
| lock (property change) | 254 / 713 | 270 / 94 |
| unlock (property change) | 284 / 663 | 240 / 99 |
| delete of U21 | 255 / 265 | 250 / 142 |
| undo of the delete | 239 / 250 | 239 / 171 |
| delete of a track segment | 132 / 199 | 152 / 182 |

The action frame is the same within the noise on both adapters: this item does not change it.

What the install frame holds now (temporary timers, never committed, RTX):

- `inherit_upload` 0.6 to 4.7 ms; the swap of `Pcb` under 0.1 ms.
- `emphasize` 5.5 to 12 ms (with U21 selected; 0.1 ms with nothing selected); `refresh_net_colors` 5 to 10.6 ms (the engine query `board.net_colors`; the colours do not change, so nothing is written).
- `Renderer::sync` of the new scene: move and rotate 2 to 3 ms (0.5 to 0.9 MB in 12 to 13 layers); flip, undo, redo, lock 30 to 62 ms (26 to 45 MB in 31 layers); delete, undo of the delete, track delete 58 to 142 ms (36 to 121 MB in 52 to 112 layers). Before: 178 ms (145 MB in 115 layers) for every install.

## Proof (branch at `fdf4a3062` against `dev` `b3209b8a5`)

- `pcb_bench --digest --builds 2` on the six bench boards (`pic_programmer`, `complex_hierarchy`, `video`, `kit-dev-coldfire-xilinx_5213`, `jetson-agx-thor-baseboard`, `vme-wren`) with `WGPU_ADAPTER_NAME=UHD` and `RTX`: 12 of 12 equal (`tmp-speed-gpu/proof2/`).
- A14's `px.sh` (as `px2.sh`, programs `bin-swap` against `bin-dev`; `pxall.sh`): 6 cases (plain; `--select 62,86,71.5,92 --move 0.1,0.05`; `--select … --dim`; first selection in parts at rest; deselection in parts at rest; first picture in parts at rest) × 5 views × 2 adapters: 0 different pixels in each of the 60 pictures (`pxall.log`).
- `snaps.py` (copy of `tmp-speed-ui/tools`, output `tmp-speed-gpu/snaps/a17-*`): RTX: `drag`, `dropped`, `edit-click`, `click-menu`, `click-end` 0 different pixels; `board`, `selection`, `menu` 426,400, 817,946 and 293,168: A14's first RTX picture (the same three numbers that A14 measured), and `snaps_rest.py` gives 0 in all three. UHD 770: 0 different pixels in all cases except `drag`, 3,829: A14's timing-dependent UHD drag snapshot (A14 measured 137 to 4,122 between two runs of one program). `snaps_rest.py` UHD: 0 in all three.
- `cargo test --profile perf -p kelvin-render`: 78 pass, 0 fail (A14's 77 and the new inherit test).
- `cargo test --profile perf -p kelvin-app --bin kelvin-app -- move snap select pick click drag save autosave history props group board stage inspector undo connect ratsnest kiway vcs` (A13's groups): 728 pass, 1 fails, 6 ignored. The failure is the known `select_actions_tests::a_dropped_svg_opens_the_import_form_of_the_editor_with_the_file_filled_in` (`C:/kelvin-build/tmp-shell` does not exist; A12 and A13 report it). A13's `board_rebuild_tests::a_board_rebuilt_on_a_thread_after_an_edit_draws_the_scene_of_a_rebuild_on_the_frame`, extended, passes.
- `cargo check --profile perf --workspace --all-targets`: passes (exit 0) at `010503afb`; the later commits add a test and this file. No new warning in a changed file (`path_shown` never used is a warning on `dev` too).
- New comments: none.

## Still over the bar, with the measured cause

- **Install frame of an edit that changes the number of shapes** (flip, undo, redo, lock: 54 to 97 ms; delete, undo of the delete, track delete: 150 to 175 ms). Each shape has a slot id, and every primitive carries it (`GpuPrim::shape`, `GpuTri::shape`). A whole build numbers the slots in item order, so an edit that adds or removes shapes moves the id of every later shape. Their bytes differ only in that field, but they differ, and `inherit_upload` uploads them (26 to 121 MB). The upload costs about 1.2 ms per MB on this machine (the copy into wgpu's staging memory, `scan_layer` and the lean lists of `write_layer`). Cures, each larger than this item: primitives that name their item by a layer-local index, so that a shift does not reach other layers; or an upload that the thread prepares (`write_layer`'s scan and lists on the thread).
- **Install frame of a move or rotate** (17 to 30 ms, bar 8.33 ms): `emphasize` 5.5 to 12 ms and `refresh_net_colors` 5 to 10.6 ms. The second is the engine query `board.net_colors` (net settings of every net) and returns the same colours; caching it is in `crates/engine` (A16's area now). A board-only `emphasize` at the install (no sheet, symbol and footprint editor emphasis) was measured and gave no gain (5.5 to 12 ms again): the time is in the board part (the selected footprint's fields painted again by `select_footprints`, the emphasis of its 11,960 handles). Reverted.
- **Action frame** (150 to 475 ms): unchanged by this item. A13 measured its parts: the engine commit (the board clone in `Arc::make_mut`, A16's item), `Document::from_engine`, `set_selection`.
- **Thread build of a structural edit** (delete, track delete: 2.0 to 3.3 s): `BoardScene::rebuild` falls back to a whole build when the item list changes (A14's rule).

## Before → after (jetson; `dev` → this branch; ms)

| Measurement | RTX 4070 Ti | UHD 770 |
| --- | --- | --- |
| action frame (worst of the 10 actions) | 134 to 468 → 153 to 475 (not changed) | 132 to 327 → 152 to 271 (not changed) |
| thread build (move, rotate, flip, undo, redo, lock, unlock: headless wait + 500) | 1,254 to 1,974 → 1,021 to 1,424 | 805 to 1,503 → 500 to 709 |
| swap (install) frame, move and rotate | 154 to 189 → 17 to 22 | 162 to 171 → 22 to 24 |
| swap frame, flip, undo, redo, lock, unlock | 156 to 206 → 54 to 97 | 199 to 713 → 49 to 116 |
| swap frame, delete, undo of the delete, track delete | 210 to 249 → 153 to 175 | 199 to 265 → 142 to 182 |
| `Renderer::sync` of the swap frame | 178 (145 MB) → 2 to 142 (0.5 to 121 MB) | not timed |
| drag frame (A14's numbers; this item does not change the drag path) | 11.64 → 10.25 p50 | 13.45 → 12.09 p50 |

## Disk

Drive C stayed between 20.1 and 21.1 GB free from 05:52 to 06:43 (other agents' builds). The guard stopped four cargo commands; none started under 21 GB. It never stayed under 21 GB for 30 minutes in a row, so the build did not move to drive D. Freed in my own folders: A14's old programs (`bin-start`, `bin-new`), the board copies of the runs, stale engine artifacts of the render-edit build, `xtask.exe` and two old render test programs in `target-speed-gpu` (about 0.9 GB).

## Decisions

- Copy on write, not a deep copy and not a second kept scene (numbers above).
- The repaint of the edited items on the shown scene moved into `Pcb::carry`, before the copy: a repaint after the copy would copy the item map (52 to 84 ms) and the edited layers on the frame.
- The frame path (before the first frame, and the unit tests without a waker) uses the same `carry` and the same update for changed items; it repaints the shown scene first, which it then drops (5 to 12 ms, only on that path).
- The compare runs on the thread for every rebuild, also for a structural edit (a whole build): 8 to 10 ms of thread time, and the equal layers share their memory.
- `Scene::digest` is unchanged, because the bench digests compare with `dev`. A new `Scene::digest_drawn` leaves out the upload state (dirty ranges); A13's test compares it, because the scene of the thread path keeps only the differing ranges after the install.
- A13's test now also asserts that the move and the rotate take the carry path (`pcb` kept during the rebuild).
- `Pool` moved to `crates/render/src/scene/pool.rs`, so that `scene.rs` stays under 1,000 lines.

