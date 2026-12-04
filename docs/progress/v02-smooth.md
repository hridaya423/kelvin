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

### 3. Cull only the chunks near the strip (pan GPU p50 6.4 to 2.7 ms)

- How GPU time is measured: Metal System Trace (`xcrun xctrace record --template 'Metal System Trace' --time-limit 60s --output X.trace --env KELVIN_OFFLINE=1 --env KICAD_STOCK_DATA_HOME=... --launch -- <binary> <jetson> --size 1440x900 --scale 2 --fps 120 --frames 720 --script pan.json`), read with `python3 xtask/fixtures/smooth/gpu_time.py X.trace <binary name> 60`: GPU busy time (union of the encoder intervals) per app frame, a frame ending at Rune's command buffer labelled `frame`, the first 60 frames skipped, plus the time per encoder label. Filter by the binary's own name: other lanes run `kelvin-app` at the same time and their frames land in the same trace.
- Cause (trace of the s1 binary, pan): `kelvin cull` 1,862 ms over 987 cull passes, 1.9 ms each. While a pan reuses the composed board, every new strip runs the cull compute over every primitive of every visible layer (3.43 M primitives and triangles on jetson, 127 MB of GPU buffers), and Metal runs the ~140 dispatches of a pass one after another.
- Change (`crates/render/src/renderer/chunks.rs`, `passes.rs` `cull`, `coverage.wgsl` `cull_prims`/`cull_tris`/`keep_listed`): each layer keeps, on the CPU, a box per run of 64 primitives (one cull workgroup) and per 64 runs; they are updated from the same dirty ranges as the primitive buffers. Before a cull the CPU lists the runs whose box is near the strip (16 px plus the cross arm plus a float margin, more than the shader's own pad) and dispatches only those workgroups; a layer with no near run gets no dispatch (its draw slot is reset to zero instances by the existing copy). While a drag moves shapes (`moved_by != 0`) every run is listed, as before. A workgroup that keeps nothing no longer takes the global atomic.
- Measured on the way: a chunk test inside the shader alone gave cull 1.31 ms per pass and pan p50 5.16 ms; skipping whole layers from the CPU gave 0.19 ms per pass and p50 2.78 ms; the CPU list gave 0.15 ms and p95 7.81 ms.
- Numbers, pan on jetson, GPU busy per frame (traces `~/kelvin-build/tmp-smooth/s2/pan.trace`, `s3/pan5.trace`): p50 6.44 → 2.73 ms, p95 10.04 → 7.81 ms, max 27.35 → 25.28 ms, frames over 8.33 ms 79 → 17; `kelvin cull` 1,862 → 144 ms in total. The 17 frames left over 8.33 ms are the redraw after each pan stops (item In work). Main-thread CPU (load 30): p50 5.09 → 5.25 ms, p95 6.85 → 6.90 ms (the CPU list costs about 0.15 ms a frame).
- Proof of equal output: snapshots at 2880x1800 from the s1 binary and the new binary, byte-identical (`shasum`): pan at 0.8, 2.4 and 4.6 s (strips drawn on a reused board), zoom at 1.5 s (zoomed in, culled full frame) and 3.0 s (split redraw), drag of U21 at 1.5 s (moving) and 3.6 s (after the drop). Script `~/kelvin-build/tmp-smooth/snaps.sh <binary> <dir>`. The comparison must use a binary whose canvas timer records no samples on Metal: s2 (with the dropped timer change) fed the renderer 0 ms GPU readings, which switched split drawing off and gave a different zoom frame at 3.0 s.

### 4. Route commit computes the pick tables beside the scene patch

- Cause (profile `~/kelvin-build/tmp-smooth/s1/route.json.gz`): a committed route adds tracks, so the board's lists change and `Pcb::carry` cannot carry the pick tables; `Carry::carried` then rebuilt the footprint boxes, `picks` and `nets` (273 ms) on the UI thread, and only after that `Pcb::rebuilt` patched the scene (111 ms). The route tool is active, so this rebuild runs in the foreground.
- Change (`crates/app/src/shell/pcb.rs`, one line in `shell/mod.rs`): `Pcb::rebuilt` takes the `Carry` itself. When the pick tables must be made again, a scoped thread makes them (`PickGeometry::carried`, then `Carried::fresh`) while the UI thread patches the scene; inside `Carried::fresh` the footprint boxes, `nets` and `picks` run on three threads. Every function still runs once on the same board, so the tables are the same values.
- Numbers (route script, s7 → s8, load 25 to 27, main-thread CPU of the commit frame at t = 2.317 s): 463 → 205 ms. The route gesture overall: main-thread CPU p95 9.01 → 8.97 ms, max 463 → 363 ms (the max is now a router move, item Remaining).
- Proof: same functions on the same input, run concurrently; the route snapshot is compared in the final pass (Remaining).

### Tried and dropped

- Returning freed heap pages after open (`malloc_zone_pressure_relief` after the connectivity, rebuild, pick fill and drop threads): returns 0 MB on this macOS (the default xzone allocator); reverted. jemalloc injected with `DYLD_INSERT_LIBRARIES`: footprint at rest 2,310 MB against 2,387 MB with the system allocator: 77 MB, not worth a new allocator. `heap` at rest: 771 MB of live allocations, so the rest of the 1.2 GB of malloc pages is fragmentation and allocator caches.

## In work

## Remaining
