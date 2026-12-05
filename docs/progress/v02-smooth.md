# v0.2 lane `smooth`: 120 fps and memory (spec 4.1)

Branch `lane/smooth`, worktree `/Users/hridyaagrawal/Honey/kelvin-wt/smooth`, build directory `~/kelvin-build/target-smooth`.

## How to measure

- Machine: MacBook Pro, Apple M4 Pro, 14 cores, 48 GB. Other lanes build at the same time: the load average is written beside each run.
- Program: `~/kelvin-build/lane-cargo smooth build --profile perf --bin kelvin-app`, copied before each change to `~/kelvin-build/tmp-smooth/kelvin-app-<name>` so that before and after run from the same tree.
- Board: a copy of jetson in `~/kelvin-build/tmp-smooth/jetson`. Size 1440x900 at scale 2 (2880x1800 pixels), 120 fps virtual clock.
- Gestures: `xtask/fixtures/smooth/gestures.py` (pan, zoom, drag of U21, delete of U21, undo, rotate, layer toggle, route a short track). Runner: `KELVIN_APP=<binary> OUT=<dir> python3 xtask/fixtures/smooth/run.py [gesture...]` with `KICAD_STOCK_DATA_HOME=~/kelvin-build/stock/share/kicad`.
- Numbers per gesture: every frame from the first input of the gesture (or the event marked `measure`) to the end of the script. Two figures:
  - **main-thread CPU**: CPU time of the UI thread inside the frame (`quality.thread_cpu_ms` of the trace; added by this lane to Rune's headless trace, `vendor/rune/src/tooling/headless.rs`). It does not count time the thread waits, so a loaded machine does not inflate it, and it does not count the headless waits for worker threads.
  - **wall**: the frame's wall time minus the headless waits for worker threads (`kelvin: headless ... wait` lines). Under load this includes time the thread was not scheduled.
- Profiles: `samply record --save-only --unstable-presymbolicate -r 2000 -o X.json.gz <app> ...`, read with `xtask/fixtures/smooth/prof.py X.json.gz <thread regex> [from to top]` (`FOCUS=<name> DEPTH=n` for callers and callees).
- After each `xctrace record`: delete `$(getconf DARWIN_USER_TEMP_DIR)instruments*.ktrace` (raw recorder scratch, about 1 GB each, never cleaned by xctrace; 17 GB had piled up on 2026-12-04) and keep at most two `.trace` bundles (orchestrator's rule).
- Memory at rest: `--realtime --fps 30 --frames 900`, `footprint -p <pid>` and `ps -o rss=` after 25 s.

## Baseline (lane start, `aa7507861` plus the trace field; binary `kelvin-app-base`)

GPU: Apple M4 Pro, Metal. wgpu offers `TIMESTAMP_QUERY` (pass boundaries) but not `TIMESTAMP_QUERY_INSIDE_ENCODERS` on this GPU (`vendor/wgpu-hal/src/metal/adapter.rs`: needs blit-boundary sampling), so the canvas GPU timer (`crates/app/src/canvas/timer.rs`) never records: "canvas: scene gpu: no samples".

Run of 2026-12-04 00:30, load average 12 to 25 (`OUT=~/kelvin-build/tmp-smooth/base2`):

| Gesture | Frames | Main-thread CPU p50 / p95 / max ms | Frames over 8.33 / 16.7 ms (main thread) | Wall p50 / p95 / max ms | Notes |
| --- | ---: | --- | --- | --- | --- |
| pan (middle drag) | 720 | 4.74 / 6.92 / 13.22 | 2 / 0 | 4.64 / 8.13 / 23.48 | max on the first frame of a pan |
| zoom (wheel) | 768 | 1.61 / 4.03 / 7.02 | 0 / 0 | 1.62 / 4.35 / 89.62 | |
| drag of U21 (699 pads) | 552 | 5.01 / 7.23 / 13.04 | 3 / 0 | 5.08 / 8.15 / 83.22 | drop: engine 10.5 ms, rebuild thread 230 ms, connectivity 183 ms |
| delete of U21 (palette Enter) | 240 | 1.69 / 2.41 / 5.32 | 0 / 0 | 1.65 / 3.27 / 13.80 | engine 9.9 ms, connectivity 178 ms |
| undo of that delete | 384 | 1.60 / 2.12 / 6.62 | 0 / 0 | 1.65 / 3.64 / 27.31 | engine 2.6 ms, connectivity 87 ms |
| rotate U21 twice | 432 | 1.97 / 2.28 / 10.48 | 3 / 0 | 1.98 / 6.43 / 56.04 | engine 107 ms then 5 ms (threads), connectivity 560 / 310 ms |
| layer toggle (In1.Cu eye, 4 clicks) | 528 | 1.74 / 2.22 / 7.67 | 0 / 0 | 1.71 / 4.96 / 21.78 | each click waits 2.0 to 2.1 s for a board rebuild on a thread |
| route a short track (X, click, move, double click) | 480 | 1.81 / 9.39 / 380.87 | 27 / 20 | 2.03 / 29.87 / 3760 | the frames of the router run on the UI thread |

Memory at rest after open (25 s, `--realtime`): phys footprint **2,369 MB** (graphics 1,030 MB, malloc small 670 MB, malloc large 531 MB, other 108 MB), RSS 1,460 MB.

Profile of the pan run (`pan-base.json.gz`, main thread 4.6 s CPU): 48 % in `wgpu::Queue::submit` (command encoder finish: `encode_render_pass` 34 %, of it `begin_render_pass` 13 %), 15 % Rune `frame_step`, 12 % canvas `render_with`, 11 % `device.poll` waits.

## Findings outside this lane

- `~/kelvin-build/lane-cargo` line 43 assigns `status`, which zsh treats as read-only: every run prints `read-only variable: status`; builds still finish with exit code 0. Owner: orchestrator.
- During a part drag, `grid::snap` computes the snap anchors twice per frame (from `tools::edit::moved` and again from `cursor_view::view` through `snap_point`): 121 ms over the drag script, about 0.4 ms per call (profile `~/kelvin-build/tmp-smooth/s3/drag9.json.gz`). Owner: lane craft.
- On the Mac keymap, Backspace is bound to Delete (`keymap.rs`, `Action::Delete` on Mac) and to `pcbnew.InteractiveSelection.unrouteSegment`; with U21 selected, Backspace ran `board.unroute_segment`, not the delete. The forward Delete key does nothing on a Mac. Owner: lane ship or craft.

## Done

### 1. Font match remembered (layer toggle 2.1 s to 0 s)

- Cause (profile `layer.json.gz` of the base binary): a layer toggle repaints the items of the layer on the rebuild thread; every outline-font text paint (`crates/render/src/pcb/paint/text.rs` `cached_glyphs`) calls `fontconfig::find_font`, which opened, mapped and parsed every system font file (`best_in_family` → `legacy_families`, `style_names`) on each call: 2,050 ms of the 2,568 ms of that thread.
- Change: `crates/engine/src/font/fontconfig.rs` remembers each answer by (name, bold, italic) beside the font database, and forgets them when an embedded font file joins the database (the only way the font set changes). The match itself (`match_font`) is unchanged.
- Proof of equal results: `font::fontconfig_tests::a_remembered_font_match_equals_a_fresh_match` (first 60 installed families plus 8 names, 4 styles each: first call, second call and a fresh match give the same `FoundFont`): passes. Snapshots of jetson at 2880x1800 (open view, after 3 layer toggles, after the route) from the base and the new binary: identical files (`shasum` equal, 0 different pixels).
- Numbers (`OUT=~/kelvin-build/tmp-smooth/s1`, load 27): layer toggle, headless wait for the rebuild per click 2,095 / 2,079 / 2,082 / 2,128 ms → 0.0 / 0.0 / 0.0 / 0.0 ms; main-thread CPU p50 / p95 / max 1.74 / 2.22 / 7.67 → 1.67 / 2.09 / 4.88 ms.

### 2. Route commit refreshes by its diff

- Cause: `tools::route::step` called `refresh(BoardChange::Whole)` after a committed route: the whole schematic connectivity (`fresh_sheets`, 121 ms main thread) and a whole board rebuild on the frame (the route tool is active, so the rebuild is in the foreground: 2,788 ms wall for the frame, most of it on the scene build threads).
- Change: `refresh_after(&applied.diff)`, as every other edit does: board-only, item-level change.
- Numbers (same runs): the commit frame wall 2,788 → 647 ms; main thread 381 → 408 ms (now `Carry::carried` 273 ms and the scene patch 111 ms on the frame; next item).
- Proof: snapshot after the route identical to the base binary's (above).

### 3. Pan: cull only the chunks near the strips, one pass per slice for both strips (pan GPU p50 6.4 to 2.2 ms)

- How GPU time is measured: Metal System Trace (`xcrun xctrace record --template 'Metal System Trace' --time-limit 60s --output X.trace --env KELVIN_OFFLINE=1 --env KICAD_STOCK_DATA_HOME=... --launch -- <binary> <jetson> --size 1440x900 --scale 2 --fps 120 --frames 720 --script pan.json`), read with `python3 xtask/fixtures/smooth/gpu_time.py X.trace <binary name> 60`: GPU busy time (union of the encoder intervals) per app frame, a frame ending at Rune's command buffer labelled `frame`, the first 60 frames skipped, plus the time per encoder label. Filter by the binary's own name: other lanes run `kelvin-app` at the same time and their frames land in the same trace. A recording sometimes ends without "Output file saved": record again.
- Cause (trace of the s1 binary, pan): `kelvin cull` 1,862 ms over 987 cull passes, 1.9 ms each. While a pan reuses the composed board, every new strip ran the cull compute over every primitive of every visible layer (3.43 M primitives and triangles on jetson, 127 MB of GPU buffers; Metal runs the ~140 dispatches of a pass one after another), and each of the two strips of a diagonal pan had its own cull and its own render pass per coverage slice (about 37 slices).
- Change:
  - `crates/render/src/renderer/chunks.rs`: each layer keeps, on the CPU, a box per run of 64 primitives (one cull workgroup) and per 64 runs, updated from the same dirty ranges as the primitive buffers. Before a cull, `passes.rs` `cull` lists the runs whose box is near a strip (16 px plus the cross arm plus a float margin, more than the shader's own pad), writes the lists to a buffer bound with a dynamic offset per view slot, and dispatches only those workgroups; a layer with no near run gets no dispatch (the existing copy resets its draw slot to zero instances). While a drag moves shapes (`moved_by != 0`) every run is listed, as before. A workgroup that keeps nothing skips the global atomic.
  - `frame.rs`: the two strips of a frame share one cull (the view's new `also` rectangle carries the second strip; `off_screen` keeps a primitive near either; every drawing view has `also == clip`, so the drawing shaders are unchanged) and `passes.rs` `draw_coverage_of`/`draw_lit` draw both strips in one render pass per slice, switching scissor and view offset inside the pass.
- Measured on the way (pan GPU per frame p50 / p95, frames over 8.33 ms): s1 6.44 / 10.04, 79. Chunk test in the shader only: 5.16 / 9.24, 50. Plus skipping whole layers from the CPU: 2.78 / 8.44, 35. CPU near lists: 2.73 / 7.81, 17. Strips sharing a cull with the covering box as the GPU test: 2.09 / 15.36, 62 (the box of an L-shaped pair is the whole screen; dropped). With the two-rectangle test (s9): **2.22 / 6.81, 19**, max 27.35 → 29.82 ms.
- Encoder totals over the run, s1 → s9: `kelvin cull` 1,862 → 106 ms, `kelvin coverage` 1,478 ms over 49,353 passes → 1,220 ms over 26,149 passes.
- Main-thread CPU of the pan (load 45 to 52, same minute): s1 5.19 / 7.07 / 19.09 ms → s9 4.16 / 5.45 / 9.38 ms (p50 / p95 / max).
- The frames left over 8.33 ms are the redraw after each pan stops (two to three frames of 21 / 13 / 6 ms; item Remaining).
- Proof of equal output: snapshots at 2880x1800 from the s1 binary and the s9 binary, byte-identical (`shasum`): pan at 0.8, 2.4 and 4.6 s (strips drawn on a reused board, both directions), zoom at 1.5 s (zoomed in, culled full frame) and 3.0 s (split redraw), drag of U21 at 1.5 s (moving) and 3.6 s (after the drop), route at 3.2 s. Script `~/kelvin-build/tmp-smooth/snaps.sh <binary> <dir>`. The comparison must use a binary whose canvas timer records no samples on Metal: s2 (with the dropped timer change) fed the renderer 0 ms GPU readings, which switched split drawing off and gave a different zoom frame at 3.0 s.

### 4. Route commit computes the pick tables beside the scene patch (superseded: round 2, item 2)

- Cause (profile `~/kelvin-build/tmp-smooth/s1/route.json.gz`): a committed route adds tracks, so the board's lists change and `Pcb::carry` cannot carry the pick tables; `Carry::carried` then rebuilt the footprint boxes, `picks` and `nets` (273 ms) on the UI thread, and only after that `Pcb::rebuilt` patched the scene (111 ms). The route tool is active, so this rebuild runs in the foreground.
- Change (`crates/app/src/shell/pcb.rs`, one line in `shell/mod.rs`): `Pcb::rebuilt` takes the `Carry` itself. When the pick tables must be made again, a scoped thread makes them (`PickGeometry::carried`, then `Carried::fresh`) while the UI thread patches the scene; inside `Carried::fresh` the footprint boxes, `nets` and `picks` run on three threads. Every function still runs once on the same board, so the tables are the same values.
- Numbers (route script, s7 → s8, load 25 to 27, main-thread CPU of the commit frame at t = 2.317 s): 463 → 205 ms. The route gesture overall: main-thread CPU p95 9.01 → 8.97 ms, max 463 → 363 ms (the max is now a router move, item Remaining).
- Proof: same functions on the same input, run concurrently; route snapshot at 3.2 s (after the commit) from s1 and s8 byte-identical.

### 5. Split redraw parts budgeted for 120 Hz (reverted in round 2, item 1: more frames over 8.33 ms and a longer settle)

`FRAME_MS` 16 → 8.33 for every GPU (it was 8.33 only on discrete GPUs) and `PART_BUDGET_MS` 12 → 5, leaving 2 to 4 ms of the 8.33 ms frame for Rune's passes, the cull and the fills, which the part plan does not count (the canvas GPU timer gets no samples on Metal, so `ui_ms` stays 0).

GPU per frame (`~/kelvin-build/tmp-smooth/gpu.sh <bin> <gesture>`: Metal System Trace, `gpu_time.py`, first 60 frames skipped), s9 → s11, same hour, load 30 to 48:

| Gesture | p50 | p95 | max | frames over 8.33 |
| --- | --- | --- | --- | --- |
| zoom | 1.03 → 1.08 | 6.11 → 6.10 | 25.71 → 15.10 | 19 → 23 |
| pan | 2.08 → 2.07 | 7.71 → 7.72 | 27.51 → 18.95 | 18 → 28 (20 in a second recording) |
| drag | 1.33 → 1.13 | 5.71 → 5.69 | 25.99 → 23.85 | 4 → 3 |

Main-thread CPU, all eight gestures (`all-s9`, load 27, against `all-s11`, load 35): unchanged within the noise (pan p95 5.54 → 5.63, drag 7.12 → 7.44, route 8.84 → 9.36; route's max 370 → 362 ms is the router, item 1 of Remaining).

Settled frames unchanged: snapshots pan 0.8, 2.4 and 4.8 s, zoom 3.0 and 1.7 s, drag 1.5 and 3.6 s are byte-identical to s1. Pan 4.6 s and zoom 1.5 s differ: they fall 0.1 s after the last input, inside the settle, which now takes about 14 frames (13 parts and the composite, from the planner prints) where it took 3; intermediate parts differ by design.

Why frames over 8.33 ms remain: the parts are planned from primitive counts (`GUESS_MS_PER_UNIT`). Planner prints show the exact redraw after each pan stroke split into 13 parts as designed, but in the trace each part draws about 10 slices in 13 to 15 ms of coverage where the plan priced them at 5 ms: at the full-board view the guess is 2.6 times low (large zone fills cost pixels, not primitives); during the zoom it was close. The planner cannot measure slices on this GPU (see Tried and dropped). What would fix it: a cost model with a pixel term (each layer's on-screen extent area beside its primitive count), fitted offline from Metal System Traces of the gestures. Not done in this lane.

### Tried and dropped

- Returning freed heap pages after open (`malloc_zone_pressure_relief` after the connectivity, rebuild, pick fill and drop threads): returns 0 MB on this macOS (the default xzone allocator); reverted. jemalloc injected with `DYLD_INSERT_LIBRARIES`: footprint at rest 2,310 MB against 2,387 MB with the system allocator: 77 MB, not worth a new allocator. `heap` at rest: 771 MB of live allocations, so the rest of the 1.2 GB of malloc pages is fragmentation and allocator caches.

- Planning split parts from per-slice GPU times (s10: a timestamp pair on each coverage slice pass, `TIMESTAMP_QUERY` is on; the planner used the measured ms where the slice layout matched). Measured on zoom against s9 the same hour: GPU p95 6.11 → 6.63 ms, frames over 8.33 ms 19 → 23; pan 7.71 → 8.21 ms, 18 → 30; drag unchanged (5.71, 4). Planner prints (`split-dbg`, a one-off build) showed why: (1) the layout changes at every zoom step (25, 26, 27 slices; the LOD hiding changes), so no split ever started with a measured slice; (2) on this Metal GPU the per-pass begin and end stamps overlap: within one part the per-slice times grow steadily (0.35, 0.50, 0.88, ... 1.46 ms), so each is time since a shared start, and a part planned at 10 ms read 3 ms while xctrace showed 11 to 12 ms of coverage. Pass timestamps cannot price a slice here. Reverted. The guess itself is close mid-split (s9 zoom parts: planned 10 to 11.8 ms, xctrace 11 to 12 ms); the fault was the 12 ms part budget.

## Round 2: the critic's fixes (2026-12-04)

The critic's report is `~/kelvin-build/critic/smooth.md`. The orchestrator's order: do all five fixes. Binaries for this round, all perf builds copied to `~/kelvin-build/tmp-smooth/`:

- `kelvin-app-mb`: the merge base `b14a8a763` (a detached worktree, removed after the build). Reference for the snapshot diff.
- `kelvin-app-s11`: the lane's code before this round (`f358bcb4d`; the lane head `3aa24c6ba` adds only v02's DRC files to it). "Before" in every table below.
- `kelvin-app-k1` (deleted), `-k2`, `-k3`: this round's builds. k2 = items 1, 2, 3 (with the scripted-run fix of item 3), 5. k3 = k2 plus the router drop on a thread. Where a table says k1, the gesture does not reach the code that changed between k1 and k3.

Load: other lanes built the whole time. Load averages are beside each run; main-thread CPU is the robust figure, wall and GPU move with the load.

### 1. Split budget reverted to 12/16 ms (`f482e7175`)

`PART_BUDGET_MS` 5 → 12, `FRAME_MS` 8.33 → 16 again (16 on integrated GPUs, 8.33 on discrete ones, as before the lane's section 5).

GPU per frame, Metal System Trace (`critic/gpu.sh <bin> <tag> <absolute script path>`, then `gpu_time.py`, first 60 frames skipped):

| Gesture | Binary | p50 | p95 | max | frames over 8.33 ms |
| --- | --- | --- | --- | --- | --- |
| pan | s11 | 2.11 | 9.12 | 19.17 | 35 |
| pan | k2 | 2.08 | 7.52 | 26.97 | 17 (20 in a second recording) |
| zoom | s11 | 1.08 | 6.16 | 19.24 | 21 |
| zoom | k2 | 1.08 | 6.22 | 26.52 | 21 |

Settle after the last wheel step of the zoom (t = 5.0 s; `critic/snapat.sh` at 5.025 to 5.15 s, each compared with the same binary's 6.0 s frame by `critic/cmp0.py`): s11 shows the final image from 5.125 s (5.100 still differs by 824,093 pixels), k2 from 5.050 s. So the stale-LOD pop lasts at most 6 frames again, against 12 to 15.

Cost model with a pixel term: not built. The planner can price a part only from what the CPU knows; the fit needs the GPU time of each coverage pass beside its primitive count and on-screen extent. xctrace gives the pass times (each coverage pass is its own encoder), so the fit is possible offline: a one-off build that logs, per split part, the slices it draws with their primitive count and the pixel area of each layer's extent inside the view; match the parts in order to the `kelvin coverage` encoders of a Metal System Trace; least squares for ms = a·primitives + b·pixels + c·slices; put `b` into `units` in `frame.rs` (each layer's `extent` is already on `LayerBuffers`). Not done in this round (two one-off builds and the trace matching; the other four items came first). The budget stays at 12/16 ms until a fitted model shows parts that fit in 8.33 ms.

### 2. The commit frame does not wait for the pick tables (`121ef8ba1`)

`crates/app/src/shell/pcb.rs`: the five pick tables (footprint boxes, picks, nets, owners, pick geometry) are one value, `Tables`, either `Ready` or `Coming` (a thread named `kelvin-pick-tables` and a `OnceLock`). `Pcb::built` no longer joins that thread: the frame installs the patched scene at once. The pick fill thread waits for the tables itself, off the UI thread.

What a click does in the window: every read of a table (`painted`, `bounds`, `on_board`, `net_bounds`, `emphasize`, `footprint_box`, `geometry`, `holds`, `footprint_owners`, spawning a pick job) goes through `Tables::get`, which waits for the thread if it has not finished, then answers from the new tables. So a click in the window waits (at most the thread's remaining time) and picks exactly what a click after it picks; it never reads tables of the old board, whose indices would name the wrong items after an edit. The wait is logged (`kelvin: pick tables wait N ms`). Writes (`carry`, `complete_pick_data`) take the tables out of the `Coming` state first. Test: `board_rebuild_tests::a_click_while_the_pick_tables_of_an_edit_are_made_waits_for_them_and_picks_as_a_later_click` (pic_programmer copy, a track deleted in the foreground; every footprint, pad, via and track midpoint picks the same as on a board whose tables were ready): passes.

Measured: the first read after a route commit waited 0.014 to 0.083 ms in every run (the tables are ready before anything asks).

Commit frame (route script, frame at 2.317 s; main-thread CPU / wall ms):

| Run | s11 | after |
| --- | --- | --- |
| scripted (`run.py route`, load 19 to 24) | 213 / 586 | 184 / 504 (k3) |
| realtime, same load 92 to 112, samply (`rt-try/c-*.json.gz`) | 261 / 1038 | 264 / 965 (k3) |

The wall time of the commit frame did not get measurably shorter. The profile shows why: the frame's own work is the engine commit (`commit_route` 86 ms: `pcb_route::apply` → `Commit::add` 63 ms, dropping the router 22 ms, now on a thread in k3) and the scene patch (`BoardScene::patched` 103 ms, of it SipHash in `part_uuids` and `pair_footprints` 37 ms), plus 73 to 79 ms of `device.poll` waiting for the GPU (equal in s11 and k3); the rest of the wall is scheduling at load 20 to 110. The join the critic found is gone (0.02 ms), but it was not the main cost of that frame.

### 3. Router moves on a worker thread (`1b888af62`, `37d82f6ec`, `66ba321c9`)

- Engine (`core/route_steps.rs`, `core/mod.rs`): `Engine::lend_route_tool` takes the `RouterTool` out of the session while a route is in progress and returns a `RouteLoan` (the tool, an `Arc` of the board, a channel back). `RouteLoan::run` runs a step definition (the same `StepDef` as `route_step`); `give_back` sends it home. `Engine::take_route_back` takes a returned loan without blocking and finishes the step exactly as `route_step` does (status, highlight, `take_changes`, `commit_route`). Every engine path that touches the tool first takes the loan back, blocking: `route_tool()` (so every `route_step`), `end_route` (so every edit, undo and redo), `drop_route_tool`, `route_allows_drc_violations`, `route_dynamic_ratsnest`. So no step, edit or undo can run while a move is out, and order is kept: an edit during a route still commits the route's fixed part first.
- App (`tools/route.rs`, `tools/route/worker.rs`): a thread `kelvin-router` takes `(loan, args)` jobs, runs `route.move`, gives the loan back and wakes the window. A pointer move while routing (not dragging, not route-selected looping) lends the tool if it is home; if a move is out, the new position replaces `pending` (coalescing to the latest). `tools::poll` calls `take_moved`: it shows the result (preview, hidden items, highlight, layer, as `step` did) and sends the pending move. The UI draws the last preview and never blocks on a move.
- Generation: the loan is the generation. Escape (`route.cancel`) drops the pending move and then runs the cancel, which takes the running move back first (blocking for at most that one move), because KiCad's cancel commits the fixed part and must come after the move in order. A tool change drops `Route` and its pending move; the loan returns to the engine and its result is not shown (`take_moved` shows a result only while the route tool is routing). Undo, edits and a document switch take the loan back inside the engine (or the old engine drops it). A result can therefore only surface through `take_route_back` of an unreclaimed loan, so no stale preview can show. Every other step first runs the pending move on the UI thread (`run_pending_move`), so a click, a width key, a layer change or a via sees the latest pointer first, as before.
- Only a real clock coalesces: the worker is used when the window has a waker and the run is not a scripted headless run (`!s.loads_wait`). First version used it in scripted runs too, and 5 of the 22 snapshots differed (`ru-2.0` to `ru-6.4`): the router's result depends on which moves it saw, so coalescing changed the committed track. Scripted runs (snapshots, `--script` without `--realtime`) and the command/MCP API (`route.move` through `route_step`) still run every move in order; their outputs are unchanged.
- Fx hash in `PcbnewRuleResolver` (`items`, `clearance_cache`, `temp_clearance_cache`, `hull_cache`): `rustc-hash` 2.1.3, already in the lock file through Rune and truck (no new crate compiled). Checked: these maps are only read with `get`, written with `insert`/`entry`, and pruned with `retain`/`clear`; nothing iterates them for a result.
- The router's board copy drops on a thread (`kelvin-router-drop`) when the session drops the tool (22 ms of the commit frame).
- Tests: engine `route_tests::a_move_on_a_lent_tool_answers_as_the_step_does_and_a_later_step_or_edit_waits_for_it` (a lent move on another thread gives the same `RouteStep` and preview as `route_step` on a twin engine; a fix sent while a slow lent move runs equals the direct fix; an edit while a move is out commits the same fixed part): passes. App `tools::route::worker_tests::pointer_moves_on_the_router_thread_coalesce_to_the_latest_and_show_what_the_ui_thread_shows` (pic_programmer copy: three moves while one runs give one pending move; the shown preview equals the UI-thread preview after moves 1 and 3; Escape with a move out and one pending leaves no loan, no pending move, no late result, and the same tracks as the direct path): passes. All 47 engine route and font tests pass; the 36 other app route and board-rebuild tests pass. `action_tests::the_nine_router_actions_have_the_keys_of_kicad` fails on this Mac before and after (it expects `Alt+Shift+V`, the Mac label is `⌥+⇧+V`); not this lane's.

Route gesture with a real clock (`SHIFT=8 EXTRA=--realtime run.py route`: the script starts 8 s in, after the board opened; frames 9.0 to 10.15 s are the 120 pointer moves, 138 frames):

| Binary, run | load | frames over 16.7 ms during the moves (wall) | worst move frame wall / thread ms | moves shown, lag p50 / p95 / max ms |
| --- | --- | --- | --- | --- |
| s11, 1 | 19.1 | 17 | 278.9 / 278.8 | all 120 on the UI thread |
| s11, 2 | 18.3 | 17 | 289.7 / 289.5 | all 120 on the UI thread |
| k2, 1 | 19.5 | 0 | 2.8 / 2.8 | 79, 8.3 / 33.3 / 175.0 |
| k2, 2 | 17.1 | 0 | 7.7 / 5.2 | 74, 8.3 / 58.3 / 183.3 |
| k3, 1 | 27.6 | 0 | 15.5 / under 5 | 69, 8.3 / 8.3 / 125.0 |
| k3, 2 | 29.1 | 1 | 16.9 / 4.2 | 69, 8.3 / 8.3 / 125.0 |

Lag is measured in the app's frame clock from sending a move to showing its result: one frame (8.3 ms at 120 fps) at the median; the tail is the router's own cost for one move (up to 183 ms under load), during which the UI keeps drawing the previous preview. The k3 frame of 16.9 ms had 4.2 ms of main-thread CPU (the thread was not scheduled). Target "route preview within one or two frames": met at the median and at p95 in k3's runs, not at the max, which is the cost of a single router move.

Frames over 16.7 ms that remain in the route gesture: the route start (`route.start` builds the router: 128 to 209 ms main thread), the finish click (it runs the pending move on the UI thread first: 52 to 64 ms), the commit (above). The scripted route (every move on the UI thread, by design) is unchanged: main-thread p95 8.99 → 8.41 ms, max 342 → 281 ms (s11 → k3, `r-s11`, `r-k3`).

### 4. Memory

Attribution at rest (one-off build, not committed: `~/kelvin-build/tmp-smooth/memdbg/apply.py` and `apply2.py` patch `vendor/wgpu-hal/src/metal/device.rs` to log every live Metal buffer and texture with `allocatedSize`, `frame.rs` to count channels, the app to print the scene's pool sizes; jetson, `--size 1440x900 --scale 2 --fps 30 --realtime`, 40 s):

| Part | MB |
| --- | ---: |
| `footprint` graphics (owned unmapped) | 1,031 |
| live Metal resources, all | 884 |
| of it: coverage array 2880x1744x25 RGBA8 | 498.4 |
| of it: Kelvin scene buffers (251: prims, tris, looks, emphasis, culls) | 158.9 |
| of it: Rune `readback` buffers (4) and `offscreen` 2880x1800 (headless only; a window has drawables instead) | 79.1 + 20.6 |
| of it: two board textures 2880x1744 | 39.9 |
| of it: Rune `kept instances` 2880x702 RGBA32F, `kept regions` 2880x1800 | 31.1 + 20.6 |
| of it: Rune `isolated group` targets RGBA16F | about 25 |
| of it: images, glyph atlas, small buffers | about 10 |
| graphics not in any resource (driver heaps, pipelines, command buffers) | about 147 |

So the 340 MB "rest" of section Memory is 187 MB of Rune and headless targets plus about 147 MB of Metal driver overhead.

Coverage channel merge: on jetson at rest 100 visible channels; 45 adjacent pairs share colour, opacity, plain mode and LOD state; 40 distinct tones; 64 channels at full opacity. Merging adjacent same-tone layers would take 100 → 55 channels, 25 → 14 slices: about 219 MB. Not done, because it cannot keep settled frames byte-identical: the composite draws each channel with `mix(under, colour, cover·α)` in layer order, and coverage inside a channel combines with `max`. Two layers A and B with coverage a and b give `under·(1−aα)(1−bα) + colour·(1−(1−aα)(1−bα))`; one merged channel gives `under·(1−mα) + colour·mα` with m = max(a, b). They differ wherever both layers have partial coverage at the same pixel (antialiased edges where a track meets a pad edge, and any overlap when α < 1). Blending the merged channel with `over` makes them equal in exact arithmetic for α = 1 only, and the 8-bit storage then rounds a different value (±1 at those pixels). This needs the orchestrator's decision: 219 MB against small pixel differences at overlapping edges.

Scene CPU copy: no slack. Pools at open: prims 109.5 MB used of 109.5 MB capacity, tris 17.3 of 17.3 MB (`reserve_slowly` grows exactly). The critic's suspected 47 MB of `Vec` slack does not exist in these pools.

At-rest footprint (`~/kelvin-build/tmp-smooth/rest.sh <bin> <tag>`, 40 s, `--realtime`):

| Binary | phys footprint MB | graphics MB | malloc small + large MB | RSS MB |
| --- | --- | --- | --- | --- |
| mb (merge base), 4 runs | 2,014 / 2,031 / 2,128 / 2,121 | 1,030 | 883 / 899 / 958 / 953 | 1,328 to 1,398 |
| s11, 2 runs | 2,075 / 2,089 | 1,031 | 906 / 920 | 1,259 / 1,313 |
| k3, 2 runs | 2,010 / 2,063 | 1,031 | 841 / 928 | 1,304 / 1,305 |

No change from this round: the graphics part is fixed by design, malloc varies by 100 MB between runs of one binary. The target of 1,000 MB is not met. What the next cuts cost:

1. Coverage channel merge: −219 MB, small pixel differences (above).
2. One coverage accumulator per change class instead of one channel per layer (KiCad keeps a few cached targets): about −420 MB; a layer visibility or opacity change re-rasterizes the board (20 to 60 ms of GPU on jetson, a split redraw); hover does not stay cheap: the composite applies the highlight per layer (`composite.wgsl`, `over`: `colour = mix(color, bright, lit)` inside the layer-ordered loop), so a pixel-identical accumulator must re-rasterize every layer on each highlight or hover change (correction of the second critic, M5; the record first said that highlight uses the separate `lit` target and so stays cheap, which is wrong).
3. Heap: live 734 MB (section Memory) inside 840 to 960 MB of malloc; the engine model is about 350 MB of it and the rest is the scene copy (196), hit index, pick tables and app state. 800 MB would need items 1 or 2 and a smaller engine model.

### 5. Hygiene

- `.pyc` files removed, `__pycache__/` in `.gitignore` (`dd1d9063c`).
- Font cache: `font::fontconfig_tests::an_embedded_font_file_replaces_a_remembered_substitute` (KiCad's `qa/resources/fonts/symbol_pua_test.ttf`, family `KiCadSymbolTest`, not installed: the first match is remembered as a substitute; with the file embedded the match is that file; the new match is remembered): passes (`56e7091c3`).
- `renderer/mod.rs` 1,031 → 830 lines: `sync`, `write_moved`, `write_layer`, `grow_layers`, `upload_image` moved to `renderer/upload.rs` (205 lines), unchanged.
- The suspected full-primitive scan at layer upload: over the whole realtime route run on jetson (open, route, commit), `Renderer::sync` costs 6.3 ms of UI-thread CPU (`rt-try/commit.json.gz`); full uploads (with `scan_layer` and the chunk bounds) run on the stager thread. No UI-thread cost to remove on this path; a scene that is not staged (tests, a board without a stager) still scans on the calling thread.
- Harness: `run.py` takes `EXTRA` (for example `--realtime`) and `SHIFT` (seconds added to every event, so a realtime run starts after the board opened); `measure.py` reports the route preview lag.

### Correctness: 22 snapshots against the merge base

`critic/ab.sh <tag> <binary>` (route and commit, click on the new track, undo, redo, router drag committed and undone, pan mid-strip and settled, four layer-toggle states, part drag moving and dropped), compared by `critic/cmp0.py` (any channel difference counts): k2 against mb, **22 of 22 identical, 0 differing pixels** in each. Two opened by eye (`k2-ru-2.9`, after the route commit; `k2-pan-3.3`): the board, the routed track and the history pill are right.

### Before and after (s11 → k1/k3; main-thread CPU and frame wall p50 / p95 / max ms, frames over 16.7 ms wall; scripted runs `r-s11`, `r-k1`, `r-k3`, load 17 to 27)

| Gesture | main-thread CPU | wall | over 16.7 | GPU p95, over 8.33 (pan, zoom) |
| --- | --- | --- | --- | --- |
| pan | 4.10 / 5.55 / 8.34 → 4.27 / 5.54 / 10.15 | 4.07 / 6.54 / 49.3 → 4.41 / 5.98 / 36.9 | 11 → 12 | 9.12, 35 → 7.52, 17 |
| zoom | 1.85 / 4.05 / 6.65 → 1.84 / 4.01 / 7.01 | 1.80 / 4.05 / 25.7 → 1.80 / 4.21 / 26.7 | 2 → 2 | 6.16, 21 → 6.22, 21 |
| drag | 5.44 / 7.34 / 16.3 → 5.49 / 7.37 / 13.7 | 5.81 / 7.88 / 34.4 → 5.43 / 7.41 / 27.9 | 10 → 1 | |
| delete | 1.77 / 2.48 / 6.58 → 1.72 / 2.52 / 6.85 | 1.71 / 2.58 / 7.49 → 1.65 / 2.62 / 8.94 | 0 → 0 | |
| undo | 1.81 / 2.55 / 7.23 → 1.72 / 2.39 / 7.12 | 1.78 / 3.52 / 33.2 → 1.68 / 5.06 / 21.6 | 1 → 2 | |
| rotate | 1.94 / 2.30 / 11.0 → 1.86 / 2.05 / 9.77 | 1.87 / 3.01 / 26.9 → 1.80 / 2.45 / 13.8 | 2 → 0 | |
| layer toggle | 1.70 / 2.07 / 6.78 → 1.69 / 2.00 / 5.98 | 1.64 / 2.85 / 59.4 → 1.63 / 2.77 / 40.2 | 5 → 4 | |
| route, scripted (every move on the UI thread) | 1.85 / 8.99 / 342 → 1.83 / 8.41 / 281 | 1.86 / 9.32 / 592 → 1.83 / 13.6 / 546 | 21 → 22 | |
| route, realtime, moves only | worst 279 / 290 → 2.8 to 5.2 | worst 279 / 290 → 2.8 to 16.9 | 17 → 0 or 1 | |
| memory at rest | footprint 2,075 / 2,089 → 2,010 / 2,063 MB; graphics 1,031 → 1,031 MB | | | |

The frame targets of the brief (every gesture's frame p95 under 8.33 ms, no frame over 16.7 ms) remain unmet in wall time: every gesture has a few frames over 16.7 ms of wall, mostly frames whose main-thread CPU is small (the thread waited for the GPU or was not scheduled at load 20+), and the route's start and commit frames. On main-thread CPU, every gesture but the scripted route stays at p95 under 8.33 ms.

## Round 3 (2026-12-04)

Commits: `e055a9919` (route start), `2388f6c10` (route commit), `89fb35694` (this section), `ed121d087` (merge of v02; `cargo check --workspace --all-targets` passes, engine `route_tests` 47 of 47, app `route::worker` passes, `xtask comments` 0). Tests on the code commits: engine lib 2,846 pass, 5 fail, and the same 5 fail on `5956b14c3` (drawing sheet stable file, read-only footprint save, LTspice library folder, simulator multi-run, VCS clone: environment, not this lane); app `route` filter 47 pass, 1 fails as before this round (`the_nine_router_actions_have_the_keys_of_kicad`, the Mac label ⌥+⇧+V); app `board_rebuild` 9 pass; `kelvin-render` 88 pass.

The orchestrator's order: (1) take the coverage-channel merge only if 22 snapshots plus jetson at 4 zooms differ by at most 3/255 and nothing is visible in a 4x crop of the worst region; do not take the per-change-class buffer; then cut the Rune and headless targets that are allocated at full size and unused at rest, and report the footprint as the median of 3 runs. (2) Remove the route start (128 to 209 ms) and route commit (184 to 264 ms) costs from the UI thread, measured with a real clock on jetson; command and MCP results stay byte-identical. (3) Skip the split cost model: 12/16 ms stays.

Binaries (perf builds in `~/kelvin-build/tmp-smooth/`): `kelvin-app-k4a` is the round-2 head after the v02 merge (`5956b14c3`), the "before" of every table here. `-k4b` is k4a plus the coverage merge. `-k9` is the final code of this round. All binaries were deleted at the end of the round to bring the shared disk back over the 12 GB floor; rebuild k4a from `5956b14c3` and k9 from this round's code commits.

### 1. Coverage-channel merge: not taken

Built as k4b (adjacent visible layers with the same colour, opacity and hidden state, and no knockout, painter or diff mode, share one coverage channel; 100 → 55 channels on jetson). Compared with k4a by `critic/cmp0.py` on the 22 snapshots of `critic/ab.sh` plus jetson at four zoom levels (`critic/zooms.sh`: 0, 1, 2 and 5 wheel notches, snapshot at 3.0 s):

| Snapshots | differing pixels | max channel delta |
| --- | --- | --- |
| 22 settled and moving frames (route, router drag, pan, layer toggles, part drag) | 147,680 to 470,586 each | 49 to 52 / 255 |
| jetson at zoom 0, 1, 2 | 275,441 / 265,301 / 184,503 | 50 / 255 |
| jetson at zoom 5 (5136 %) | 912 | 32 / 255 |

Worst-region crops at 4x (`critic/crop.py a b out`: the 96-pixel window with the largest summed difference, before, after, difference x5) opened and judged: `critic/keep-crop-zoom2.png` and `critic/crop-ru44.png`. The difference is visible at a glance: where two same-tone translucent layers overlap (the grey fabrication and courtyard shapes of a part, two silkscreen layers), the stacked darker shade is gone and the overlap is drawn as one layer. This is the exact behaviour of `mix(under, colour, cover·α)` applied once per layer against once per merged channel, not a rounding effect. Max delta 50/255 is far over the bar of 3/255, so the merge is not taken; the code is kept as a patch in `~/kelvin-build/tmp-smooth/coverage-merge.patch` and nothing is committed. The per-change-class buffer is not built, as ordered.

### 2. Memory: the Rune and headless targets

What each of the 187 MB does at rest (attribution of round 2, section Memory at rest):

| Target | MB | At rest |
| --- | ---: | --- |
| Rune `readback` ring (3) and `Offscreen` readback buffer (headless only) | 79.1 | Never written without `--snap` or `--record`, so never resident. Tried: allocated on first use (k6). Footprint graphics stayed 1,031 MB in all six runs: `footprint` counts touched pages only. Reverted, no gain. |
| `offscreen` 2880x1800 (headless only) | 20.6 | The headless window's render target, drawn every frame. A window has drawables instead. |
| `kept instances` 2880x702 RGBA32F | 31.1 | The packed, byte-exact colours of the shadows and rectangles that the window pass draws from it every frame. Its 2880x1800 RGBA32F fill scratch (83 MB) is already freed when the fill is done (`replay.rs`, `find_replay`). |
| `kept regions` 2880x1800 | 20.6 | Copied into every frame. Its rectangles (the panels and bars) cover about 1 of 5.2 Mpx; packing them would save about 16 MB but needs the regions drawn at an offset, which wgpu's viewport cannot do (negative origin); not done. |
| `isolated group` targets RGBA16F | about 25 | Live layer targets, pooled with LRU trimming by Rune already. |
| second board texture (spare) 2880x1744 | 20 | Idle at rest. Kept: freeing it would put a 20 MB texture allocation and its first-touch page faults on the first frame of every pan and every split redraw. |

At-rest footprint, median of 3 (`rest.sh`, 40 s, `--realtime`):

| Binary | runs (MB) | median | graphics |
| --- | --- | ---: | ---: |
| k4a | 2,075 / 2,094 / 2,077 | 2,077 | 1,031 |
| k6 (lazy readback) | 2,115 / 2,088 / 1,938 | 2,088 | 1,031 |
| k9 (final) | 2,106 / 2,059 / 1,956 | 2,059 | 1,031 |

No full-size target that is unused at rest is left in the Rune and headless part; the footprint is unchanged by this round (medians 2,077 → 2,059 MB, inside the 100 MB spread of malloc between runs of one binary). The remaining big items are the coverage array (498 MB, the merge failed the bar) and the engine model.

### 3. Route start off the UI thread (`e055a9919`)

- Engine (`core/route_steps.rs`, `core/pcb_route.rs`, `core/mod.rs`): `RouterInputs` holds everything `RouterTool::new` reads besides the board (the project file, automatic track width, the custom rules path with its modification time and length, size choice, layer pairs); `build(board)` is the old `router_tool`. `Engine::warm_route_tool` builds a tool on a thread (`kelvin-router-warm`) from the board's `Arc` and the inputs; `route_tool()` takes it only if the board is the same `Arc` (pointer) and the inputs are equal, otherwise drops it on a thread and builds as before. `Engine::lend_route_start` lends a loan without a tool: `RouteLoan::run` builds it (or joins the warm one) on the router thread, applies pending settings as `route_tool()` does, then runs the steps. `Engine::wait_route_back` takes a loan back, blocking. `Engine::cool_route_tool` drops the warm tool.
- App (`tools/route.rs`, `tools/route/worker.rs`): in a window or `--realtime` run (the same condition as round 2's moves), `begin` sends `route.set_magnetic` and `route.start` to the router thread as one job and returns; the result is shown when it comes back (`kelvin: route start shown N ms after the input`). Moves during the start are coalesced into `pending` as during a route. Every other input that reads the routing state (click, key action, cancel, tool start, session step, any engine step) first waits for the start (`settle_start`), so order is kept; `prime` (the X key with the pointer on the board) treats a start in flight as routing, as the synchronous path does after its start. `keep_warm` (each poll) warms the tool while the route tool is idle and the engine revision changed, and cools it when the route tool is not active, so no tool is held at rest. Scripted runs and the command and MCP API run `route.start` synchronously as before.
- Test: `route_tests::a_start_on_a_warmed_or_lent_tool_answers_as_the_step_does_and_an_edit_retires_the_warmed_tool` (start, move, fix to the end pad: the answers without the new uuids, the preview and the committed segments equal those of a plain session, for a warmed tool, a lent start, and a lent start on a warmed tool; a tool warmed before an edit that moves the end pad is not used: the session on the edited board equals a cold one).

### 4. Route commit (`2388f6c10`)

Profile of the commit frame (samply, realtime, `prof5/`): k5 had `commit_route` 75 ms (`Commit::add` 73: the first build of the board's child-id index in `reader_ids_among`, 30 ms of it a `Vec` allocated per board item by `pcb_item::ids`, the rest SipHash inserts), `BoardScene::patched` 89 ms (`pair_footprints` 37: SipHash of every part uuid of every footprint, old and new, against the changed set).

- `pcb_item::each_child_id` walks the child ids without allocating (`ids` uses it); the child-id map is an `FxHashMap` and is built from footprints and drawings only (the only items with children).
- The child-id map is prepared on the board lookup thread (`prepare_board_lookups_later`, beside the item map and snap index, only when the design has none) in a `RevisionCache`; `commit_route` adopts it when its revision is the engine's revision and the design has none. Test: `route_tests::a_route_commit_adopts_child_ids_prepared_at_its_revision_and_keeps_the_index_current` (adopted at its revision; a map prepared before an edit is not used; `uuid_index_is_current` after both).
- `BoardScene::plan`/`pair`/`pair_footprints` (`render/src/pcb/rebuild.rs`): the lookup-only sets and maps (`wanted`, `found`, the uuid-to-index maps, `painted`, `again`) are Fx. `released` stays a std `HashSet` because `patched` iterates it to free shapes; `painted` and `again` are only looked up (`again` is iterated once to build its inverse, which is only looked up). `rustc-hash` 2 was already in the lock file.
- Tried and dropped: scanning the board's child ids for the few new ids instead of building the map (44 ms: a route commit calls `add` once per segment, so it scanned the board several times); building the scene hit index (24 ms) on a thread and adopting it (no gain: `set_selection` → `select_footprints` builds it on the UI thread right after the rebuild).

### Numbers (route2 gesture: route, commit, start from the new track end, route, commit; jetson, `--realtime`, `SHIFT=8`, 3 runs each, alternating; UI-thread CPU / frame wall in ms)

`KELVIN_APP=<bin> OUT=<dir> SHIFT=8 EXTRA=--realtime python3 xtask/fixtures/smooth/run.py route2`, frames read by `~/kelvin-build/tmp-smooth/frameat.py <dir>/route2.jsonl 8700 10316.7 10583.3`:

| Frame | k4a | k9 |
| --- | --- | --- |
| first start (X key, 8.7 s) | 140.7 / 180.8, 139.5 / 175.2, 212.2 / 287.0 | 3.4 / 3.3, 2.3 / 2.3, 3.1 / 3.0 |
| commit (10.32 s) | 156.8 / 269.9, 130.8 / 194.3, 155.4 / 270.0 | 87.9 / 187.9, 63.4 / 110.5, 80.1 / 174.9 |
| second start (10.58 s) | 187.3 / 266.0, 163.0 / 223.5, 183.8 / 263.6 | 3.5 / 3.4, 2.0 / 2.0, 2.9 / 2.9 |
| max UI-thread CPU of the run | 187.3, 163.0, 212.2 | 87.9, 63.4, 80.1 |
| loads | 33.8, 23.7, 18.7 | 28.6, 22.0, 15.6 |

The route appears after the start comes back from the router thread: 169 to 258 ms after the first X key (the build of the router world, 128 to 209 ms of round 2's UI-thread time, now on the router thread at load 15 to 29), and 34 to 78 ms after the second start (the tool was warmed after the first commit). Before, the same delay was a frozen frame.

Settled frames: 26 snapshots (`critic/ab.sh k9` plus `critic/zooms.sh k9`) against k4a: 26 of 26 identical, 0 differing pixels.

## Round 4 (2026-12-04)

The orchestrator's order (second critic, `~/kelvin-build/critic/smooth-2.md`): B1 the routing card, I1 no UI-thread wait during a route start, I2 router panics, I3 undo during a route, I4 a ruling on coalescing, the commit frame off the UI thread, memory against KiCad's own resident memory, the minor findings and the files over 1,000 lines. `git merge v02` first (clean).

### B1. The routing card reads pad rectangles from the engine (`bc0a89fc5`)

`route_hud.rs`: `NearPads` caches the pads around the route head per neighbourhood: the board pointer, the engine revision, the flip, the cell size (`PADS_WITHIN` in nm at the current zoom) and the cell of the head. Only when the head enters a new cell does it query the board: each pad's `pad_bbox(pad, max_error)`, mirrored, in the 3 by 3 cells around the head. Each frame filters that short list by distance and by `footprint_shown`. The rendered scene is no longer read. Test: `the_card_keeps_clear_of_the_pads_of_the_board_model_and_reads_them_once_per_neighbourhood` (the model rectangles equal the scene's within 1 px; the cache is kept for a 1 µm move and replaced for a 100 mm move); the other 9 `route_hud` tests pass unchanged.

### I1. Inputs during a lent start or move wait in a queue; Escape drops the start

`tools/route/loan.rs` (new; `route.rs` stays under 1,000 lines). While the router thread holds the tool (`route_lent`), every input that reads the routing state waits in `Route::waiting` in input order instead of blocking: a click release, a route action (`deferred`: the router actions and the layer keys while routing), Escape, an engine step, a session step from a card, the router settings dialog and its result. When the loan comes back (`came_back`), the result is shown and the queue replays in order (`replay`); an input that lends again during the replay keeps its place (`replay_at`). Pointer moves still coalesce to the latest (`pending`, or the last queued move when inputs wait). Escape during a bare start (nothing queued) sets `dropping`: the start's result is not shown, and `route.cancel` runs on it as KiCad's cancel would; the tool stays. Escape behind queued inputs waits in the queue and drops the moves just before it. A release replays with a synchronous move to its own point before the fix, as the direct path does. `settle_start` and every blocking `recv` of the app are gone. `route_allows_drc_violations` reads the lent settings, and `route_dynamic_ratsnest` reads no tool while one is lent (a drag never lends). The engine's `route_tool()` still takes a loan back by waiting; the app never calls it while lent. Undo and edits do the same through `end_route`, which in a window runs on the engine thread (`send_history_away`, `send_call_away`).

Tests (`route/worker_tests.rs`): `a_click_during_a_route_start_waits_in_order_and_fixes_what_the_direct_route_fixes` (the move and the click return in under 5 ms and wait as 2 entries; the fixed segments and the preview equal a direct route's); `escape_during_a_route_start_drops_the_start_without_waiting` (Escape returns in under 5 ms with the start still lent; afterwards no route and no segment; the next start is lent too: M1); the coalescing test now asserts that Escape does not wait for the running move.

### I2. A router panic ends the route with a message, and routing goes on

`route/worker.rs`: the steps of a job run under `catch_unwind`; on a panic the loan is failed (`RouteLoan::fail`: the tool is dropped and the result is `Refused("the router stopped: <panic message>")`) and given back as usual, so the UI thread shows "Not routed" with the reason. `RouteSession::home` bumps the session generation when no tool comes back, so the UI route state resets (`forget_ended`). `Worker::send` hands a job back when the thread is gone, and the app spawns a new worker and resends it. A disconnected loan also bumps the generation. Test: `a_panic_on_the_router_thread_ends_the_route_with_a_message_and_routing_goes_on` (a worker made with `Worker::spawn_with` panics in `route.move`: the toast names the fault, the route ended; a new start and move on a fresh worker route again without reopening the board).

### I3. Undo or an edit during a route resets the UI route state

`RouteSession::generation` grows whenever the tool goes away: `drop_tool` (every `end_route`: undo, redo, edits), a loan that comes back without a tool, a disconnected loan. `Route` remembers the generation of its last lend or step; `forget_ended` (each poll, each pointer move, each action, Escape, and before a move is lent or stepped) sees a newer one, sets `routing = false`, clears `starting`, `pending`, the queue and the preview, unhides and drops the highlight, without calling the engine. `keep_warm` then builds the next tool on its thread, so the next pointer move neither routes nor builds a router on the UI thread, and no old point reaches the next route (M2). `end_route` still takes the lent tool back before it cancels, so the fixed part of the route is committed before the edit, as before. Test: `undo_during_a_route_ends_the_route_and_the_next_move_neither_routes_nor_sends_an_old_point`; engine `a_move_on_a_lent_tool_answers_as_the_step_does_and_a_later_step_or_edit_waits_for_it` still passes. A first version that dropped the loan without waiting lost the fixed segments, and that test caught it.

### I4. Coalescing ruled as event delivery

Recorded in `docs/deviations.md` (section "Lane smooth (v0.2)") with the critic's three-path evidence and the 97/98-of-120 real-clock runs. No code change: scripts and the API run every move.

### Commit frame off the UI thread

`prepare_board_rebuild_beside` now takes the background path when the route tool is active (not dragging, not looping: `tools::route::rebuilds_beside`), as edits with no tool active already did: the patch and the hit index are built by `spawn_rebuild`. Until the patched scene arrives, the route overlay also draws the preview from before the commit (`Route::bridge`), and the items hidden before and after the commit stay hidden, so the screen shows neither the old board nor a gap. `install_board` (when no further rebuild waits) calls `route::board_installed`, which drops the bridge and hides the current preview's items on the new scene. A press with a tool active already waits for the rebuild (`tools::primary` → `finish_board_rebuild`), so a click in that window sees the new hit index.

### Minor

- M1: `lend_new` lends an idle tool as well (a start after Escape or after a commit with a tool kept); `RouteLoan` carries pending settings for every loan and `run` applies them once it has a tool.
- M2: covered by I3 (`pending` and the queue are cleared on a generation change).
- M3: `pcb.rs` split along its job boundary: `pcb/tables.rs` (pick tables: `Tables`, `Coming`, `Carried`, the pick threads) and `pcb/jobs.rs` (background jobs: connectivity, rebuild, restyle, display, `Carry`/`Shown`, board page source, the list comparisons); `pcb.rs` 1,323 → 998 lines. `route.rs` stays at about 930 with the queue in `route/loan.rs`.
- M4: the `route start/move shown` lines print only with `--trace` (`State::timed`).
- M5: the memory record is corrected (see Round 2, item 4, option 2).
- M6: `released` in `render/src/pcb/rebuild.rs` is an `FxHashSet`, so the order in which freed slots are reused is the same in every run.

### A refused start sends no moves (`01c0ba687`)

Found by the route2 runs at head (2 of 6 runs had one frame of 250 to 280 ms UI-thread CPU at 10.8 s; samply profile `p10-3`: `take_moved` → `send_move` → `step("route.move")` → `route_tool` → `RouterInputs::build`). The second start of the gesture is refused by the router ("The routing start point violates DRC", the same in round 3's k9), and the moves coalesced during that start were sent afterwards; with no route running the fallback stepped `route.move` synchronously and built a router on the UI thread. `send_move` now sends nothing unless a route runs or starts. After the fix: 0 of 6 runs.

### Numbers at head (route2 gesture, jetson, `--realtime`, `SHIFT=8`, MacBook, k11 = `01c0ba687`; UI-thread CPU / frame wall in ms)

Round 3's k9 and the critic's head are the "before". The load was 54 to 125 during these runs (other lanes built the whole time).

| Frame | before | k11, 6 runs |
| --- | --- | --- |
| first start (X, 8.7 s) | k9: 2.3 to 3.4 | 3.0 to 4.6 thread; 3.0 to 13.3 wall |
| first dependent click (8.9 s, I1) | critic: 28 to 30 thread, 224 to 326 wall | 2.6 to 3.6 thread; 2.5 to 6.0 wall |
| commit (10.317 s) | critic: 103 to 108 thread, 336 to 490 wall; k9: 63 to 88 thread | 3.1 to 4.6 thread; 3.1 to 36.1 wall |
| second start click (10.5 s) | | 3.3 to 8.5 thread; the first click after a commit waits for the background scene patch (`tools::primary` → `finish_board_rebuild`), as ruled. Corrected after the final review (M2): the `pick tables wait` lines (up to 189 ms) came from the `kelvin-pick-fill` thread; the UI thread never waited for the pick tables |
| route move frames (8.6 to 12.5 s) | critic: about 30 ms thread per frame (B1) | p50 2.4 to 2.9, p95 4.5 to 5.7 thread |
| largest frame of the run | | 24.6, 25.1, 25.2, 27.6, 27.8, 58.8 thread (one frame per run, at 10.2 to 10.8 s, not profiled yet) |
| route moves shown after the pointer | | p50 8.3, p95 33 to 58 ms (57 to 77 moves) |

### Settled frames

The 26 snapshots of `critic/ab.sh` and `critic/zooms.sh` (route and undo, router drag, pan, layer toggles, part drag, jetson at 4 zooms), run on the PC (`D:/kelvin/smooth-mem/ab-pc.sh`) for the round-3 base (`b0d166386`, the `v02` merge before this round) and head (`1ca84fc1f`; the later commits change no scripted frame): 19 of 26 identical. The 7 others (`drag-1.5`, `drag-3.6`, `pan-0.8`, `pan-3.3`, `pan-6.0`, `ru-5.9`, `ru-6.4`) differ by the same amounts between two runs of the base binary itself (base against base2: 23,879 / 22,996 / 5,801 / 1,764,633 / 24,670 pixels on `ru-5.9`, `ru-6.4`, `pan-0.8`, `pan-6.0`, `drag-1.5`), so on the PC these frames depend on when a background job lands. In the second pair (base2 against head2), `ru-6.4`, `pan-0.8` and `pan-6.0` are identical, and `ru-5.9` and `drag-1.5` differ as the base differs from itself. The first pass of the comparison was void: a tar copy from the Mac brought `._*` files, the folder open picked `._jetson-agx-thor-baseboard.kicad_pro`, and every frame showed "jetson did not open". The frames were judged by eye after the rerun.

### Tests and checks at head

On the PC through `pc-sh smooth`: app `tools::route` plus `board_rebuild` 51 of 51 (the 5 worker tests run on `pic_programmer` with `KELVIN_REF`), engine `core::route` 43 of 43, render `pcb::rebuild` 3 of 3, `cargo xtask comments` 0 forbidden. On the Mac before the PC move: engine `core::route` 43 of 43, app `tools::route` 42 of 42.

### Memory against KiCad

The orchestrator's ruling: the bar is "no more than KiCad 10.0.8's own resident memory on the same board and view".

| Program | Machine | How | Memory on jetson |
| --- | --- | --- | ---: |
| KiCad 10.0.8 | Windows PC | `D:/KiCad/bin/python.exe` runs `pcbnew.LoadBoard`, `BuildConnectivity`, `RecalculateRatsnest`, then sleeps; read after 90 s with `Get-Process` (`C:/kelvin-build/tmp-smooth/mem.ps1`, private KiCad settings and cache folders) | working set 595 MB, private 572 MB |
| Kelvin, v02 perf binary of the release lane (`C:/kelvin-build/target-release/perf/kelvin-app.exe`, 3 Dec 19:11) | Windows PC | headless `--size 1440x900 --scale 2 --fps 30 --frames 1800 --realtime` on the project, read after 50 s (the board had opened: `engine 409 ms`) | working set 1,818 MB, private 1,817 MB (Intel UHD 770 shared GPU memory is not in the working set) |
| KiCad 10.0.7 (the Mac's install; 10.0.8 is not installed here) | MacBook | the same Python script, `footprint` after the load | phys_footprint 539 MB |
| Kelvin k9 (round 3) | MacBook | `rest.sh`, median of 3 | phys_footprint 2,059 MB |

| Kelvin head (`1ca84fc1f`, perf build on the PC through `pc-sh`) | Windows PC | as above, read after 60 s, 3 runs | working set 1,824 / 1,857 / 1,863 MB (median 1,857), private median 1,854 MB |
| Kelvin v02 perf binary, the same 3 alternating runs | Windows PC | as above | working set 1,818 / 1,836 / 1,848 MB (median 1,836) |
| Kelvin k11 (head with the malloc relief) | MacBook | `rest.sh`, 3 runs | phys_footprint 2,461 / 2,411 / 2,377 MB (median 2,411); graphics 1,031, Malloc Small 689 dirty + 142 reclaimable, Malloc Large 553 |

KiCad's figure has no view: a Python load builds no GAL view and no GPU caches. KiCad's editor window cannot open in the PC's session 0. Kelvin's figure includes the view (its coverage array alone is 498 MB of graphics on the Mac). Kelvin is at 3.1 to 3.8 times KiCad's no-view figure.

Kelvin is at 3.1 times KiCad's no-view figure on the PC (1,857 against 595 MB) and 4.5 times on the Mac (2,411 against 539 MB, KiCad 10.0.7). This round's code does not change Kelvin's memory: head equals v02 on the PC (1,857 against 1,836 MB, inside the spread). The Mac footprint rose from 2,059 MB (k9) to 2,411 MB, all in malloc (Malloc Small 482 → 689 MB dirty, Malloc Large 442 → 553 MB) and not in graphics (1,031 both). None of this round's code runs at rest, so the rise comes in with the `v02` merge. A Mac baseline build to confirm it was refused at the disk floor.

What was tried for memory this round:

- `malloc_zone_pressure_relief` after each rebuild and after the pick geometry fill (`763185e7f`, dropped in `da1ba8328`). `footprint` counts dirty pages only, and reclaimable pages are not part of it (k9: 482 MB dirty plus 326 MB reclaimable in Malloc Small; the footprint sum matches the dirty column). Returning reclaimable pages therefore cannot lower the footprint. The k11 runs showed reclaimable 142 MB.
- Coverage tile occupancy (`render/src/pcb/occupancy_tests.rs`, ignored test; `KELVIN_OCCUPANCY_BOARD=<jetson .kicad_pcb>`; run on the PC): bounding boxes of every shape, 64-pixel tiles of the 2880x1744 coverage target, the camera fitted to all shapes of the scene (that includes the page frame, so the board covers about 300 of the 1,260 tiles). Per 4-lane slice: 8,025 of 32,760 slice tiles occupied, 26 slices with 103 visible layers. A slice holds 4 layers, and their union covers almost every board tile (309 tiles per slice on average, against about 300 for the whole board). So a tile-sparse RGBA store saves only the margin around the board, not the 200 to 300 MB of the critic's estimate. Per layer: 14,563 tiles in all, 16 % of the 103-layer by 875-tile grid. The large cut needs one-channel (R8) tiles per layer and a lane-aware indirection in the composite, a rewrite of the coverage and composite passes. Not built this round.
- Not done this round: dropping the scene's CPU copy of the primitives (spec 4.1 item 5; the export, headless and patch paths read it) and the engine model de-duplication. Both are the next memory steps, in that order after the per-layer tile store.

### The routing card's search over the view (`2585e0efb`)

When no spot beside the head is free of target pads (`TARGET_COST - HOLD`), `place` tried every spot of a 24 px grid over the view, pricing each against every pad (about 2,000 spots on a 1440x900 view). Now the grid spots are sorted by a lower bound of their price (the distance from the cursor, the off-the-cursor cost and the hold; the other terms of `cost` are never negative, and f32 addition rounds monotonically, so the bound never exceeds the price), and the search stops at the first spot whose bound exceeds the best price found. Ties keep the old order (the held spot and the spots beside the head first, then the grid in rows). `screen_on` maps the pad boxes through one canvas lookup per frame instead of one per corner.

- Proof of the same placement: `a_crowded_head_gets_the_place_that_trying_every_place_finds` compares `place` against the old `place`, copied verbatim into the test, on 60 seeded scenes (rings and grids of target pads around the head, 300 loose pads, a track, side panels, a held spot every fourth scene); 32 of the 60 reach the grid search. The first draft of the test compared against a search that always tried the grid, which the old code never did; it failed on scene 1, where both versions rightly keep a spot beside the head.
- Speed of one placement (the same 60 scenes, 20 calls each, perf build, Mac mini): scenes that reach the grid p50 0.446 → 0.348 ms, max 1.034 → 0.717 ms; scenes that stay beside the head 0.007 ms both.
- route2 on the MacBook (k11b = `9053b4a2d` against k12 = `2585e0efb`, both built on the mini, 3 alternating runs each, `--realtime`, `SHIFT=8`, load 7 to 15; frames 8.6 to 12.5 s, UI-thread CPU ms): p95 5.06 / 5.00 / 3.25 → 3.03 / 4.02 / 3.47; the largest frame is still the commit frame at 10.325 s, 15.2 / 17.8 / 15.4 → 16.4 / 17.7 / 14.0. Over the whole run (samply, `tmp-smooth/prof12`) `route_hud::card` costs 49 ms in k11b and 52 ms in k12, about 0.13 ms per animating frame: route2's head never reaches the grid search, and the card is no hotspot there. The 10 ms of `tools::screen` under the card is gone.
- Tests on the mini: `shell::tools` 256 passed, 3 ignored; `cargo xtask comments` 0 forbidden. This count predates the merge of `v02`; after it, `shell::tools` gives 255 passed, 1 failed, 3 ignored: `probe::tests::a_probe_click_on_a_sheet_below_the_root_...` needs ngspice, `mini-sh` sets `KELVIN_NGSPICE=none`, and since `v02`'s `6589f5323` a missing reference fails instead of skipping (environment, not this lane).

### Merge of `v02` (`cf17e9a85`)

Three conflicts. `docs/deviations.md`: both sides appended a section (smooth's coalescing ruling, drccrash, bugs); both kept. `crates/render/Cargo.toml`: both dependencies kept (`rustc-hash` for `pcb/rebuild.rs`, `skrifa` from `v02`). `crates/engine/src/font/fontconfig.rs`: `v02` carries its own remembered font search (`4608add96`); its version is taken, this lane's `fontconfig_tests.rs` is gone, and its test `a_remembered_font_match_equals_a_fresh_match` moved into `v02`'s test module (the other test duplicated `v02`'s). After the merge, `route_hud_tests.rs` failed to compile: `v02` made `pic` return the state and removed `test_skip` (skipping tests fail); the pad test now calls `pic` as the others do. On the mini: `cargo check --workspace --all-targets` passes, `route_hud` 11 of 11, `font::fontconfig` 2 of 2.

## Final review (`critic/smooth-final.md`, 2026-12-04)

The user's ruling of 22:45: timing taken while the machines are loaded is indicative only; the real benchmarks run after the code phase on restarted, cleaned machines. So each change below is proven by identical results and byte-identical settled frames, with one CPU-time figure from one run as a sanity check.

### M3, M5 (`c26eebb6b`)

`Coming::waited` no longer prints; a panic on the pick tables thread re-raises on the waiter. The worker and pick-table tests open their corpus copy through `crate::test_ref::demo_for` and fail without `KELVIN_REF`.

### I-1. The net list is kept across a route commit (`f108d040a`, `9f35a3f44`)

- `model::nets` keeps the old `NetEntry` rows when the net classes are unchanged (`NetClassCache`) and `kept_nets` finds the board's nets and every pad's net unchanged; otherwise it counts the pads and builds the rows as before. `refresh_documents` hands both the component rows and the net rows to `built_document`, which keeps each when its board test holds.
- `9f35a3f44`: the open path left `doc_board` and the net-class cache empty, so the first commit after an open rebuilt everything. `Opened` now carries both.
- Tests: `the_net_list_is_kept_across_a_track_edit_and_rebuilt_when_a_net_or_a_pad_net_changes`; `the_document_kept_across_edits_after_an_open_equals_a_fresh_one` (a track deleted, then a footprint: `doc.nets` and `doc.components` equal a fresh `Document::from_engine` each time).
- One run each, MacBook, samply over route2 (indicative): `from_engine_keeping` over the whole run 3 → 0 ms; `refresh_documents` under `shown` 3.8 → 0.7 ms. The critic's 12 ms for the net list (load 38) did not reproduce at load 10, where it cost about 3 ms.

### M1. A click while routing runs on the router thread (`8e7904a0e`)

- `primary` on release calls `fix_lent`: when the tool can be lent, the click's `route.move` and its `route.fix` (or `route.finish` on a double click) go to the router thread as one job; only the engine commit (`take_route_back` → `commit_route`) and `shown` run on the UI thread when it comes back. `Route::closing` names the step for `shown` and the timing line. Dragging, loop routing, scripted runs and the API keep the synchronous path.
- Test: `a_click_while_routing_fixes_and_finishes_on_the_router_thread_as_the_direct_route_does` (pic_programmer: the same clicks through the lent and the direct path give the same track and via geometry, sorted, without UUIDs).
- One run, samply over route2 (indicative): `tools::route::primary` on the UI thread 13 → 1 ms; the router steps run on `kelvin-router`. Commit frame UI-thread CPU: 14.7 ms (m35 = `c26eebb6b`, load 10) against 14.8 ms (m1 = `8e7904a0e`, load 18); whole-run UI CPU 2,190 / 3,486 ms. The load differs too much for the frame figures to say more.
- Settled frames: the 34 snapshots of `~/kelvin-build/tmp-smooth/ab5/ab.sh` (the critic's 26 plus `uf`, `lf`, `af`, `rf`, `fixmid` at 11.5 s, `clickafter` at 12.9 s) are byte-identical between m35 and m1 (34 of 34). `fixmid` judged by eye: the fixed segment and the new preview, no gap.

### Minors

- M4: `crates/engine/src/core/mod.rs` 1,557 → 1,515 lines (the router loan methods moved to `core/route_loans.rs`); `crates/app/src/shell/pcb.rs` 1,008 → 947 (`Picks` and `picks` moved to `pcb/tables.rs`). `mod.rs` stays over 1,000 as on `v02`.
- M7: `prime` while the tool is lent queues the press (`Waiting::Prime`) instead of dropping it; on replay it starts a route if none runs. An X pressed right after Escape during a start now starts the route once the dropped start comes back. Test: `a_second_x_right_after_escape_during_a_route_start_starts_a_route`.
- M6: `forget_ended` drops the bridge with the preview (the reset comes from an undo or an edit, so the bridged route is no longer the engine's state; the scene of the next rebuild is correct either way). `install_board` now calls `route::board_installed` on every install: an intermediate scene of a chained rebuild hides the bridge's and the preview's originals and keeps the bridge; only the last install drops it. Accepted transient: an edit that is not an undo, during the patch window, now hides the bridged route until its rebuild installs (at most one background rebuild, 100 to 600 ms on jetson). Corrected after the follow-up review (its M5): at `b6c374e90` the transient followed every lent commit, not only outside edits, because `came_back` kept the generation read before the job (B1 below).

- Checks at `b6c374e90` on the mini: `board_rebuild_tests`, `tools::route`, `route_hud`, `shell::open` 57 of 57; `cargo check --workspace --all-targets` passes; `cargo xtask comments` 0 forbidden. Settled frames: the 34 snapshots of `ab5/ab.sh` are byte-identical between m1 (`8e7904a0e`) and m7 (`b6c374e90`, perf build), 34 of 34.

### Benchmark commands for the later benchmark phase

Run on restarted, cleaned machines, several runs each, alternating base and head:

- route2 gesture (jetson): `KELVIN_APP=<bin> OUT=<dir> SHIFT=8 EXTRA=--realtime python3 xtask/fixtures/smooth/run.py route2`; frames: `python3 ~/kelvin-build/tmp-smooth/frameat.py <dir>/route2.jsonl 8700 10325 10583.3`; summary: `python3 ~/kelvin-build/tmp-smooth/route2stats.py <dir>/route2.jsonl`.
- Profile: `samply record --save-only --unstable-presymbolicate -r 2000 -o r2.json.gz <bin> <jetson .kicad_pro> --size 1440x900 --scale 2 --fps 120 --frames 1704 --script <dir>/route2.json --trace r2.jsonl --realtime`, then `FOCUS=tools::route::primary DEPTH=2 python3 xtask/fixtures/smooth/prof.py r2.json.gz '^kelvin-app' 0 1e9`.
- Settled frames: `sh ~/kelvin-build/tmp-smooth/ab5/ab.sh <tag> <bin>` for base and head, then for each frame `python3 ~/kelvin-build/tmp-smooth/ab5/cmp0.py out/<base-tag>-<name>.png out/<head-tag>-<name>.png` (differing pixels; 0 is byte-identical pixels).

## Follow-up review (`critic/smooth-followups.md`, 2026-12-04)

Verdict before these commits: do not merge (1 blocker, 2 important, 3 minor). I-1 held (12 edit sequences, net rows equal).

- B1 (`92128da79`): `came_back` read no generation after a lent job, so a fix or finish that committed (its `drop_route_tool` raises the generation) looked to `forget_ended` like an outside reset. The bridge, the preview, the hide and the queued input (an X, a second click, a layer key, M7's queued press) were dropped. Now `came_back` stores the engine's generation after an `Ok` result, as `step` does. A failed job (a router panic, `RouteLoan::fail`) keeps the old generation, so its reset still happens (`a_panic_on_the_router_thread_...` caught the first draft, which refreshed it for every result). Tests from the critic, `critic_` prefix dropped: `a_lent_finish_keeps_its_route_shown_until_the_patched_scene_installs`, `an_x_pressed_while_a_finish_is_away_starts_the_next_route`, `seeded_clicks_fix_and_finish_the_same_on_the_router_thread_and_the_ui_thread` (30 seeds), `escape_and_undo_while_a_click_is_away_end_as_on_the_ui_thread`, and in `board_rebuild_tests.rs` `the_net_rows_stay_fresh_across_net_and_class_edits_undo_redo_and_unrefreshed_engine_edits`.
- I1 (`f659c661d`): when the route tool is gone as the job comes back (a view switch), `came_back` still applies `refresh_after` to the commit's diff. Test `a_view_switch_while_a_finish_is_away_still_shows_the_committed_route`.
- I2 (`b57917104` and the A/B set): the 34 settled frames run without `--realtime`, so they never took the lent path. `ab5/ab.sh` now adds 4 realtime frames of `scripts/route_undo_s4.json` (`route_undo.json` + 4 s) at 6.25, 6.4, 6.55 and 6.9 s, after the lent double-click finish at 6.1 s (`ab5/rt.sh <tag> <bin>` runs only those). Against `m35` (`c26eebb6b`, before M1): `m7` (`b6c374e90`) differs by 1,774 px at 6.4 and 6.55 s (the critic's figure, reproduced), 0 at 6.25 and 6.9 s; `b1` (`77aba1575`) differs by 0 px at all four. Judged by eye (crop 1380..1690 × 830..960 at 6.4 s): `m35` and `b1` draw the finished route from the bridge; `m7` draws no route there, and an original track that the route replaced shows. The lent click test now checks that the preview was all head before the click and has fixed items after it (1 head item before, 3 fixed after), instead of `segments > 0`, which held before any click.
- M1 (`77aba1575`): `RouteLoan::run` does nothing once a step of its job failed, so a `[route.move, route.fix]` job reports the move's error and does not run the fix. M2 (same commit): `lend_route_tool` and `lend_route_start` lend nothing while a plugin draft runs; the app then takes the direct path, whose `route_step` refuses. Engine test `a_loan_job_stops_at_its_first_error_and_a_plugin_draft_lends_no_tool`. Against the engine code before the change the test fails at its first check (the job's result was the fix's `Ok`, not the move's error); with the change it passes.
- M5: the M6 note above is corrected.
- Checks at `77aba1575` on the mini: engine `core::route` 44 of 44; app `board_rebuild_tests`, `tools::route`, `route_hud`, `shell::open` 63 of 63; `cargo check --workspace --all-targets` passes; `cargo xtask comments` 0 forbidden.

## Remaining

1. Memory moved to the lane `mem` (the orchestrator's order of 2026-12-04 evening); this lane does not touch the scene or coverage memory code any more. See "For the lane mem" below.
2. One frame per route2 run over 8.33 ms UI-thread CPU: the commit frame at 10.325 s, 14.0 to 17.8 ms in the six runs of this round at load 7 to 15 (19 to 28 ms, once 59 ms, in round 4 at load 54 to 125). Corrected after the final review (I-1): its one hotspot was the document's net list (`Document::from_engine_keeping` → `nets`, 11.9 ms of 19.1 at load 38); the router's share is about 2 ms. I-1 and M1 below remove both from the UI thread; what is left is `set_selection` → `emphasize` (about 2.4 ms), `grid::snap` (about 1 ms, lane craft) and Rune's layout.
3. The first click after a route commit waits for the background scene patch (`finish_board_rebuild`), as ruled ("a click in that window waits"); the pick tables are not what it waits for (M2 of the final review).
4. Drag: three frames of 10 to 16 ms main-thread CPU (`grid::snap` twice per frame; lane craft). Unchanged.
5. GPU time of Rune's own passes is invisible to the part plan on Metal (no `TIMESTAMP_QUERY_INSIDE_ENCODERS`).
6. Found outside this lane: opening a folder that holds macOS `._*` AppleDouble files picks `._<name>.kicad_pro` and fails with "stream did not contain valid UTF-8" (seen on the PC after a tar copy from the Mac).

## For the lane mem (handed over 2026-12-04)

How each figure of "Memory against KiCad" was measured, so that it can be repeated exactly:

- Board: `jetson-agx-thor-baseboard` (the copy in `~/kelvin-build/tmp-smooth/jetson/` on the Mac; the same files in `D:/kelvin/smooth-mem/jetson/` on the PC, with the macOS `._*` files deleted).
- KiCad on the PC: `C:/kelvin-build/tmp-smooth/mem.ps1 -Exe D:/KiCad/bin/python.exe -ArgLine "C:/kelvin-build/tmp-smooth/load.py D:/kelvin/smooth-mem/jetson/jetson-agx-thor-baseboard.kicad_pcb 120" -Wait 90 -Tag kicad1`. `load.py` runs `pcbnew.LoadBoard(path)`, `board.BuildConnectivity()`, `board.GetConnectivity().RecalculateRatsnest()`, prints the counts (1,125 footprints, 25,386 tracks, 125 zones), then sleeps. `mem.ps1` sets `KICAD_CONFIG_HOME=C:/kelvin-build/kicad-config`, `KICAD_CACHE_HOME=C:/kelvin-build/kicad-cache`, `KICAD_CLI=D:/KiCad/bin/kicad-cli.exe`, `KELVIN_OFFLINE=1` and `TMP`/`TEMP`, starts the process with `Start-Process -NoNewWindow`, sleeps `-Wait` seconds, reads `WorkingSet64`, `PrivateMemorySize64` and `PeakWorkingSet64` of that process, and stops it. `user-files-check` passed after the run. Result: working set 595 MB, private 572 MB, peak 598 MB.
- Kelvin on the PC: the same `mem.ps1` with `-Exe <kelvin-app.exe> -ArgLine "D:/kelvin/smooth-mem/jetson/jetson-agx-thor-baseboard.kicad_pro --size 1440x900 --scale 2 --fps 30 --frames 2400 --realtime" -Wait 60` (`C:/kelvin-build/tmp-smooth/memruns.sh` alternates two binaries, 3 runs each). Pass the `.kicad_pro` file, not the folder. The stderr must contain `jetson-agx-thor-baseboard opened`. Binaries: the release lane's `C:/kelvin-build/target-release/perf/kelvin-app.exe` (v02, 3 Dec 19:11): 1,818 / 1,836 / 1,848 MB; this lane's head (copy in `D:/kelvin/smooth-mem/app-head.exe`): 1,824 / 1,857 / 1,863 MB. The app picks the Intel UHD 770 (lowest power); its shared GPU memory is not in the working set.
- KiCad 10.0.7 on the Mac: `/Applications/KiCad/KiCad.app/Contents/Frameworks/Python.framework/Versions/3.9/bin/python3.9` with `PYTHONPATH=/Applications/KiCad/KiCad.app/Contents/Frameworks/python/site-packages`, private `KICAD_CONFIG_HOME` and `KICAD_CACHE_HOME`, the same `load.py`, then `footprint -p <pid>` 5 s after the "loaded" line: 539 MB.
- Kelvin on the Mac: `~/kelvin-build/tmp-smooth/rest.sh <binary> <tag>` (40 s at rest, `--realtime`, then `footprint -p`), median of 3.
- What none of these measure: KiCad's view. A Python load builds no GAL view and no GPU cache. The pcbnew window cannot open in the PC's session 0, and the Mac mini has no KiCad (3 GB free).
- Coverage occupancy: `KELVIN_OCCUPANCY_BOARD=<board .kicad_pcb> cargo test -p kelvin-render --lib -- --ignored coverage_tiles --nocapture` (`render/src/pcb/occupancy_tests.rs`). It fits the camera to every shape of the scene, page frame included; fit it to the board outline for the real camera.

## Memory at rest: where 2.2 GB goes, and the floor

Run: `MallocStackLogging=lite`, jetson, `--size 1440x900 --scale 2 --fps 30 --frames 5400 --realtime`; at 40 s `footprint -p <pid>`, `malloc_history <pid> -callTree` (attribution script: each live block goes to its deepest `kelvin_*` frame). GPU sizes from a one-off build that printed each texture and buffer it created (reverted, not committed).

| Part | MB | Source |
| --- | ---: | --- |
| Phys footprint | 2,157 | `footprint` (2,358 in the s8 run under load) |
| Graphics (unmapped owned) | 1,031 | `footprint` |
| of it: coverage array 2880x1744, 25 slices RGBA8 | 502 | one channel per visible scene layer: jetson shows about 100 |
| of it: two board textures 2880x1744 RGBA8 | 40 | composed board, kept for the pan reuse |
| of it: scene buffers (prims 118, tris 18, look 10, emphasis 3) | 149 | |
| of it: the rest (Rune surfaces and drawables, Metal driver) | about 340 | not split further |
| Malloc large + small | 971 | `footprint`; 343 MB of small is reclaimable |
| Live heap | 734 | `malloc_history` total |
| of it: render scene (CPU copy of the encoded prims, `Scene::insert_all` 134) | 196 | |
| of it: engine board model (footprints 88, shape line chains 64, KIIDs 42, snap index 29, layers 23, connectivity 23, zones 17, triangulation 16, poly sets 13, pads 8) | about 350 | |
| of it: hit index 32, pick tables 35, app state 32, schematic bitmaps 11 | about 110 | |

Reference: KiCad's own `kicad-cli pcb export svg --layers F.Cu` on a copy of jetson peaks at **539 MB footprint** (687 MB RSS), with no window and no GPU; `kicad-cli pcb drc` peaks at 922 MB. The board model alone costs KiCad 540 MB.

This "floor" was wrong (critic finding 4): 1,040 MB is the present design's allocation, not a floor. Round 2, item 4 splits the graphics part fully and gives the cuts with their costs. The first analysis of the two large items:

1. Coverage array (502 MB). Compose straight into one float accumulator in layer order and keep no per-layer coverage: saves about 420 MB (an RGBA32F accumulator is 80 MB). Cost: every change of highlight, hover, opacity or layer visibility re-rasterizes the whole board (the split redraw: 20 to 60 ms of GPU on jetson) where today it only re-composes. Hover runs at pointer rate, so this trades memory for the smoothness this lane is measured on. Not done; renderer owner's decision.
2. The scene's CPU copy of the prims (196 MB, beside 149 MB on the GPU). The diff refresh of an edit (route commit, delete, undo) patches it and re-uploads ranges; dropping it means a rebuild of the layer from the model on each edit. Not done for the same reason.

Tried and dropped (above): returning freed pages (0 MB) and jemalloc (77 MB).

