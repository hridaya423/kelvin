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

### Tried and dropped

- Returning freed heap pages after open (`malloc_zone_pressure_relief` after the connectivity, rebuild, pick fill and drop threads): returns 0 MB on this macOS (the default xzone allocator); reverted. jemalloc injected with `DYLD_INSERT_LIBRARIES`: footprint at rest 2,310 MB against 2,387 MB with the system allocator: 77 MB, not worth a new allocator. `heap` at rest: 771 MB of live allocations, so the rest of the 1.2 GB of malloc pages is fragmentation and allocator caches.

## In work

## Remaining
