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

### 4. Route commit computes the pick tables beside the scene patch

- Cause (profile `~/kelvin-build/tmp-smooth/s1/route.json.gz`): a committed route adds tracks, so the board's lists change and `Pcb::carry` cannot carry the pick tables; `Carry::carried` then rebuilt the footprint boxes, `picks` and `nets` (273 ms) on the UI thread, and only after that `Pcb::rebuilt` patched the scene (111 ms). The route tool is active, so this rebuild runs in the foreground.
- Change (`crates/app/src/shell/pcb.rs`, one line in `shell/mod.rs`): `Pcb::rebuilt` takes the `Carry` itself. When the pick tables must be made again, a scoped thread makes them (`PickGeometry::carried`, then `Carried::fresh`) while the UI thread patches the scene; inside `Carried::fresh` the footprint boxes, `nets` and `picks` run on three threads. Every function still runs once on the same board, so the tables are the same values.
- Numbers (route script, s7 → s8, load 25 to 27, main-thread CPU of the commit frame at t = 2.317 s): 463 → 205 ms. The route gesture overall: main-thread CPU p95 9.01 → 8.97 ms, max 463 → 363 ms (the max is now a router move, item Remaining).
- Proof: same functions on the same input, run concurrently; route snapshot at 3.2 s (after the commit) from s1 and s8 byte-identical.

### 5. Split redraw parts budgeted for 120 Hz (worst GPU frame: zoom 25.7 to 15.1 ms, pan 27.5 to 19.0 ms)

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

## In work

## Remaining

1. **Router moves on the UI thread (route: main-thread p95 8.84 ms, max 370 ms).** Profile `~/kelvin-build/tmp-smooth/r8/route.json.gz` (s8): `route::moved` 1,834 ms of main-thread CPU over the 120 moves of the script, 15 ms per move on average; the walkaround `rh_walk_base` 1,761 ms, half in `route` and half in `optimize_line` → `check_colliding_opts` → `query_colliding_probe` (829 ms); the worst moves are optimizer runs of 90 to 136 ms (quiet machine) and 190 to 370 ms under load 27. The port matches KiCad (`NODE::CheckColliding` with a limit of one obstacle, R-tree query), so this is KiCad's own per-move work; KiCad also runs it on the UI thread. Floor: a router move cannot fit in a frame on jetson. What would fix it: run `route.move` off the UI thread with the latest pointer position winning, while the UI keeps drawing. The existing engine-away path (`send_away`) holds the whole app while the engine is away, so it would freeze the window instead of dropping frames and only hide the cost from the measurement; I did not do that. A real fix needs the router session apart from the `Engine` (or the UI usable without the engine) and changes the route tool's event flow, which lane craft owns: orchestrator's decision. Smaller, behaviour-identical gain: the rule resolver's caches (`clearance_cache`, `temp_clearance_cache`, `hull_cache`, `items`) hash with SipHash, about 250 ms of the 1,834 ms; a fast hasher would cut about 13 %. Route start (`route.start`, 224 ms at t = 0.7 s) is `sync_world` and the router's construction.
2. **Split redraw parts after a pan, zoom or drop still run long (since section 5: up to 15 to 19 ms against 26 to 28 ms).** See section 5 for the cause and the fix. Before section 5: The parts are planned from `GUESS_MS_PER_UNIT` (primitive counts) because the canvas GPU timer gets no samples on Metal (`TIMESTAMP_QUERY_INSIDE_ENCODERS` missing); single coverage passes cost 0.1 to 5 ms and the first part takes about 2.5 times its budget (trace `s3/pan9.trace`, frame 123). The part budget is 12 ms (`FRAME_MS` 16), above 8.33 ms anyway. Fix: time each coverage slice pass with pass timestamps (`TIMESTAMP_QUERY` is on), plan parts from the measured slice costs, and set the budget for 120 Hz.
3. **Memory at rest 2,157 to 2,358 MB against the 800 MB target.** Out of reach without a renderer redesign: see "Memory at rest" below for the split, KiCad's own figure, and the floor.
4. Drag: three frames of 10 to 15 ms main-thread CPU (a lazy pick box made inside `grid::snap`, the text layout of the first frame); rotate: two frames of 9.4 to 9.7 ms. Not fixed: `grid::snap` and the drag tool belong to lane craft (canvas tools). In s11 these frames stay under 16.7 ms (drag max 16.46 ms at load 35, rotate 10.10 ms).
5. GPU time of Rune's own passes (`isolated group`, `frame`: 1 to 5 ms in a split frame) is not visible to the part plan on Metal: the compositor's timer needs `TIMESTAMP_QUERY_INSIDE_ENCODERS`, which Rune's Metal backend does not offer, and pass timestamps overlap (Tried and dropped). The 5 ms part cap stands in for it.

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

Floor: the KiCad model (about 540 MB in KiCad, 350 MB live in Kelvin) plus the GPU allocations Kelvin makes for this board at this window size (690 MB) is already 1,040 MB, over the 800 MB target before Rune, the scene's CPU copy, or allocator slack. The target is out of reach without a renderer redesign. The two large items and what each fix would cost:

1. Coverage array (502 MB). Compose straight into one float accumulator in layer order and keep no per-layer coverage: saves about 420 MB (an RGBA32F accumulator is 80 MB). Cost: every change of highlight, hover, opacity or layer visibility re-rasterizes the whole board (the split redraw: 20 to 60 ms of GPU on jetson) where today it only re-composes. Hover runs at pointer rate, so this trades memory for the smoothness this lane is measured on. Not done; renderer owner's decision.
2. The scene's CPU copy of the prims (196 MB, beside 149 MB on the GPU). The diff refresh of an edit (route commit, delete, undo) patches it and re-uploads ranges; dropping it means a rebuild of the layer from the model on each edit. Not done for the same reason.

Tried and dropped (above): returning freed pages (0 MB) and jemalloc (77 MB).

