# Progress: full draws of a board on the UHD 770 (stream `speed-uhd-gpu-3`, item A3c)

Branch `speed/uhd-gpu-3` (from `dev` `aa18a55e3`), worktree `t3-66d193fe-eb99b7364280890a`. Build directory `C:/kelvin-build/target-speed-gpu`, scratch `C:/kelvin-build/tmp-speed-gpu`. Profile `perf`. Work in `crates/render` and `crates/app/src/canvas`.

## The loop

```
cargo build --profile perf -p kelvin-render --example pcb_bench --example pcb_snap
WGPU_ADAPTER_NAME=UHD pcb_bench <jetson> --frames 20 --builds 1 [--zoom 8] [--pan PX]
WGPU_ADAPTER_NAME=UHD pcb_bench <jetson> --builds 1 --zoom-steps 16 [--split]
WGPU_ADAPTER_NAME=UHD pcb_bench <jetson> --builds 1 --resize 16 [--split]
```

`C:/kelvin-build/tmp-speed-gpu/bb.sh` wraps the call (`A=RTX` for the other adapter, `BIN=bin-before` for the `dev` binaries kept in `C:/kelvin-build/tmp-speed-gpu/bin-before`).

New bench options:

- `--zoom-steps N`: 3 still frames, then a zoom gesture of N frames (factor 1.12 in, then out, about a point near the centre), then up to 64 rest frames of the last camera. It prints the GPU p50 and maximum of the gesture frames, the number of rest frames until nothing is pending, and the maximum and sum of their GPU times.
- `--resize N`: the same with a size that changes by 6x4 px on each frame.
- `--split`: the bench feeds each frame's measured GPU time back to the renderer, as the app does, so that a slow full draw is split.

New `pcb_snap` options: `--zooms f;f;..` (one frame for each zoom), `--split-ms MS` (split as if a full draw cost MS), `--rest` (draw the last camera until nothing is pending), `--last` (only the last camera, one fresh frame: the baseline).

## The split of a full draw at the start (UHD 770, jetson, whole board, 1440x900)

Measured with temporary probes (not committed: shader read from a file, switches for each draw kind).

| Part | GPU ms |
| --- | --- |
| Composite | 13.2 (5.0 of it with every slice empty, measured by the agent before) |
| Clears of 26 slices | 3.7 |
| Segments and edges (1.92 million) | 17.6, of it vertex 10.3 |
| Zone triangles | 4.5, of it vertex 3.5 |
| Other primitives | 2.0 |
| Whole frame | 44 to 47 |

## What changed

1. **Lean pipeline for segments and edges** (`b92b76765`). Each layer keeps two index lists, built on the CPU in `write_layer`: segments and edges, and the rest. They are rebuilt only when a dirty primitive changes its class or the count changes. A plain layer draws the first list with `lean_listed_vertex`/`lean_fragment`: two flat output vectors instead of seven (the tone rides in the slot that the kind does not use; `a.w == 0` marks an edge). The same arithmetic in the same order: 0 different pixels. Highlighted layers, tint passes and the GPU-culled path keep the full pipeline. Gain on the UHD 770: 47.3 to 44.2 ms for a full draw of the whole board (measured back to back); the output count was not the whole vertex cost.
2. **Split full draw behind a warped board** (`b92b76765`, `68f36ce3a`).
   - The renderer estimates the GPU time of a full draw from the host's timestamp readings (`Renderer::measured(gpu_ms, share)`; `share` is the part of a full draw that the measured frame did). The canvas host passes its existing `Timer` readings; `pcb_bench --split` does the same.
   - When a full draw is needed because the view or the size changed (not because the scene was edited) and the estimate is over 6 ms, the frame does not draw it. It draws the kept board warped to the current camera in one quad (`board.wgsl`: nearest texel when the scale is the same, bilinear otherwise, background colour outside the old board), and asks for one more frame (`Renderer::pending`, which the compositor adds to `animating`).
   - On the first frame whose camera equals the previous one (the gesture rests), the split starts: the coverage slices, then the composite in horizontal bands into the spare board, over as many frames as the estimate needs at about 6 ms each (weights: primitives and triangles of each slice plus a clear constant; the composite by pixels times layers). The warped board stays on screen until the new board is complete; then the two swap. A pan during the split keeps the split (its view is fixed); a zoom, resize or edit restarts it.
   - An edit of the scene is still drawn whole in its frame, as before, so that a stream of edits cannot starve the split.
   - On the RTX 4070 Ti a full draw is about 2 ms, so the split never starts there.
3. **Exact frame when a pan rests** (point 5, `7daaf6440`). After a frame drawn by the pan reuse (pixel-snapped view), the renderer asks for more frames; when the camera has stayed put for three frames, the next frame is a full draw of the camera's own view (split on the UHD 770). The picture at rest is then exactly the camera's view, which the hit test and the cursor use, and it equals a fresh draw (0 different pixels, below). During the pan itself the picture stays up to 0.5 px from the camera, as before.

Not done, with the reason:

- **Level of detail (point 2).** Upper bound measured with a probe that drops every segment and edge smaller than 1 px outright (drawing nothing in their place): 44.95 to 38.0 ms (0.5 px: 39.2; 2 px: 37.4). The vertex invocations of those primitives stay in the draw, and anything drawn in their place costs more than nothing. So a level of detail would gain at most about 7 ms of 45 and change pixels; with the split, the full draw no longer sets the frame time. Not built.
- **Tile mask for the composite (point 3).** The composite costs 5.0 of its 13.2 ms with every slice empty: the loads of one texel per slice. A mask built from the coverage reads the same texels again; a mask built in the vertex stage needs atomics for each primitive (about 2 million) and helps only tiles where a whole slice is empty, which at the whole-board view are few for the copper slices. With the split, the composite is spread over frames anyway. Not built.
- A tighter pad of the segment triangle (0.5 px plus the error slack instead of 1 px) was measured: 44.1 to 42.6 ms. Not kept: small, and it touches the exactness margin.
- **The 3 (mirrored: 9) pixels of a moving pan frame (point 5b).** They remain in the frames during a pan (zone triangles whose vertices snap to the rasterizer grid differently when the anchor differs by whole pixels; the agent before traced them to triangle edges). The frame at rest is now exact (0 different pixels), so no picture that stays on screen differs.

## Numbers (pcb_bench, jetson, 1440x900, GPU ms)

UHD 770. Before: `dev` `aa18a55e3` binaries, measured at the start of this session. After: branch head.

| Frame | Before | After |
| --- | --- | --- |
| full draw, whole board | 47.6 (47.3 in a repeat) | 44.2 (lean pipeline; the app splits it, below) |
| full draw, zoom 8 | 26.1 | 25.6 |
| zoom gesture frame, whole board (16 steps) | 46.7 p50, 49.9 max (every frame a full draw) | 0.89 p50, 0.96 max |
| zoom gesture frame, zoom 8 | about 26 (full draw) | 0.94 p50, 0.98 max |
| resize gesture frame (16 steps) | 44.3 p50, 45.0 max | 0.38 p50, 0.40 max |
| exact frame after a zoom gesture rests, whole board | the next frame, 47 | after 11 frames, each at most 5.3, sum 49.7 |
| exact frame after a zoom gesture rests, zoom 8 | the next frame, 26 | after 8 frames, each at most 7.3, sum 32.4 |
| exact frame after a resize rests | the next frame, 44 | after 10 frames, each at most 6.6, sum 47.9 |
| pan by 1 px | 6.8 | (unchanged path) |
| still | 0.30 | 0.30 |

RTX 4070 Ti:

| Frame | Before | After |
| --- | --- | --- |
| full draw, whole board | 2.06 | 1.92 |
| full draw, zoom 8 | 1.63 | 1.62 |
| zoom gesture frame (`--split`) | 2.1 (full draw) | 2.15 to 2.40 p50, 2.9 max: still an exact full draw on every frame, the split never starts |
| pan by 1 px | 0.86 | 0.83 |
| still | 0.01 | 0.01 |

## Pixels

Files in `C:/kelvin-build/tmp-speed-gpu`. Views: jetson whole board, one footprint (`--view 62,86,71.5,92`), one pad (`--view 64.8,88.2,66.4,89.2`), the mirrored board (`--flip`) where named, `pic_programmer`.

| Pair | UHD 770 | RTX 4070 Ti |
| --- | --- | --- |
| single frame, `dev` against the lean pipeline (`s3-before` / `s3-lean`) | 0 in 4 views | 0 in 4 views |
| single frame, `dev` against the head (`s3-before` / `s4`, `-rtx`) | 0 in 4 views | 0 in 4 views |
| frame at the rest of a split zoom gesture (`--zooms 1.12;1.12;1.12;0.89;1.3 --split-ms 40 --rest`) against one fresh frame of the last camera (`zrest.sh`, `zr4-UHD`, `zr4-RTX`) | 0 in 5 views | 0 in 5 views |
| frame at the rest of 6 fractional pans against one fresh frame of the last camera (`pansr.sh` with `R=--rest W=--last`, `p4-rest-UHD`, `p4-rest-RTX`) | 0 in 5 views | 0 in 5 views |
| last moving pan frame against whole draws of the same snapped views (`p3-move`) | board 3 px (max 13), mirrored 9 px (max 68), others 0: unchanged from `dev` | |

The new unit test `the_frame_at_the_rest_of_a_split_zoom_and_pan_gesture_equals_a_whole_draw_of_its_camera` (zooms, then fractional pans, plain and mirrored, a highlighted layer, a knockout pair, a tinted layer) checks that the last gesture frame shows the preview (over 100 pixels differ) and that the rest frame equals a fresh draw (0 different pixels).

Judged by eye (preview frames are transient, shown only until the exact frame is ready): `C:/kelvin-build/tmp-speed-gpu/look/in-pair.png` and `look/in-crop.png` (zoom in by 1.73: the preview lines up with the exact frame, slightly soft from the bilinear filter), `look/out-pair.png` (zoom out by 0.61: the old board, aligned, with the background colour beyond its edge until the rest frames fill it).

## Tests

`cargo test --profile perf -p kelvin-render --lib`: 70 passed. `cargo test -p kelvin-app --lib canvas`: 6 passed. `cargo check --workspace --all-targets`: passes. `cargo xtask comments`: 0 forbidden.

## bench-app

Two whole runs of `cargo xtask bench-app`; tables kept in `C:/kelvin-build/tmp-speed-gpu/scoreboard-app-run3.md` (head `68f36ce3a`, 8 `cargo`/`rustc` processes of other agents at the start) and `scoreboard-app-run4.md` (head `7daaf6440`, 12 such processes). `docs/speed/scoreboard-app.md` is not changed on this branch. Canvas GPU rows on jetson, p50 / p95 ms (scene part p50 / p95 / max in brackets). "Before" is the last run of the stream before this one (`scoreboard-app-run2.md`, `dev` state of the render crate, 23 processes at the start).

| Gesture | UHD 770 before | UHD 770 run 4 | RTX before | RTX run 4 |
| --- | --- | --- | --- | --- |
| pan | 25.7 / 30.6 (10.8 / 15.7 / 37.2) | 16.6 / 21.2 (8.8 / 10.4 / 34.0) | 6.1 / 26.7 (5.7 / 25.2 / 31.5) | 1.2 / 4.0 (1.1 / 2.7 / 31.2) |
| zoom step | 10.8 / 55.4 (0.0 / 40.5 / 88.9) | 9.0 / 15.8 (0.0 / 5.1 / 40.1) | 0.2 / 2.2 (0.0 / 1.9 / 12.3) | 1.1 / 5.0 (0.0 / 2.3 / 27.5) |
| zoom to fit | 6.4 / 57.4 (0.0 / 46.9 / 58.3) | 9.7 / 18.0 (0.0 / 6.4 / 25.9) | 0.2 / 9.1 (0.0 / 7.8 / 16.9) | 0.3 / 4.5 (0.0 / 2.8 / 26.7) |
| click (selection) | 15.6 / 17.3 (0.0 / 0.0 / 36.3) | 15.0 / 16.8 (0.0 / 0.0 / 34.4) | 1.2 / 2.4 (0.0 / 0.0 / 22.6) | 0.1 / 1.1 (0.0 / 0.0 / 7.6) |
| drag of one footprint | 16.9 / 16.9 (0.0 / 0.0 / 29.6) | 9.8 / 19.4 (0.0 / 0.0 / 28.2) | 1.3 / 1.3 | 0.1 / 0.6 |
| window resize | 40.4 / 55.6 (34.0 / 46.1 / 61.7) | 10.8 / 21.8 (0.0 / 6.9 / 33.8) | 6.1 / 17.7 (5.7 / 16.1 / 20.6) | 1.5 / 2.6 (1.4 / 2.4 / 2.8) |

- On the UHD 770 the scene part of zoom step, zoom to fit and resize falls to p95 5 to 7 ms (from 40 to 47). The rest of those rows is the UI and composite pass (p50 9 to 11 ms, p95 11 to 15), which is Rune's UI pass (item A6, `speed/ui-pass`).
- The scene maxima (25 to 40 ms on both adapters) are single full draws: the first frame of each run (no estimate yet, the board loads), and the frames where the scene changes (selection, the end of a drag), which stay whole by design.
- Run 3 showed the RTX pan scene p50 at 10.9 ms: the exact pan-rest frame was drawn in the middle of the scripted drag, on frames between two pointer moves. The wait for three still frames (`7daaf6440`) fixed it (run 4: 1.1 ms).
- The RTX zoom step p95 rose from 2.2 to 5.0 ms and its scene max from 12.3 to 27.5 ms; `pcb_bench` gives 1.9 ms for the full draw on the RTX card (2.06 before). The bench runs started with 12 to 23 compiler processes of other agents; a run on a quiet machine should decide that row.

## What is still over the bar, and why

The bar is 16.7 ms on the UHD 770 for every frame.

- **Zoom step, zoom to fit, resize:** the board part of a gesture frame is under 1 ms; the exact frame follows 8 to 11 frames after the gesture rests, at most 5.3 to 7.3 ms of GPU time each. Rune's UI pass adds 9 to 15 ms (A6). The time to the exact frame after a rest is 8 to 11 frames (about 90 to 180 ms, depending on the frame rate), which is longer than one 44 ms full draw; the picture shown meanwhile is the scaled old board.
- **The first frame after a board opens, and a frame whose scene changed** (an edit, a selection, a highlight) is still one full draw: 44 ms at the whole board, 26 ms at zoom 8. A content change is not split on purpose: a stream of edits would keep the split from finishing, and the old picture would stay. A split for edits needs a rule for when to give up the old picture; not done.
- **A full draw itself** is 44 ms (whole board) and 26 ms (zoom 8) on the UHD 770; level of detail and the tile mask have low measured ceilings (above). What would still cut it: a compute pre-pass that computes the shape of each segment once instead of three times per primitive (the vertex stage is 10.3 ms for segments and edges), and fewer composite layers per pixel.
- **Pan:** a pan frame is 6.8 ms of GPU time in `pcb_bench`; in the app the UHD 770 pan row is 16.6 / 21.2 ms, of it the UI pass 7.9 / 10.8 ms.

## Notes for the merge

- `Placement` has a new field `warp` (80 bytes); `board.wgsl` and `composite.wgsl` declare it.
- `render_timings` takes a list of (camera, size) and a `split` flag, and returns `FrameTiming`; `render_png_moves` takes `split_ms` and `rest`. Their callers are the examples and the tests of the render crate.
- `Board` keeps the camera and the used size that it shows; `Renderer::pending`, `share`, `measured` and `set_full_draw_ms` are new public methods. The compositor in `crates/app/src/canvas/compositor.rs` calls `pending` and `measured`; `Timer` has a `recording` accessor.
