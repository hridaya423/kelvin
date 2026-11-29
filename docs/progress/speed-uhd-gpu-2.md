# Progress: moving frames of a board on the UHD 770 (stream `speed-uhd-gpu-2`, item A3b)

Branch `speed/uhd-gpu-2` (from `dev` `8c4ddfd2d`), worktree `t3-66d193fe-eb99b7364280890a`. Build directory `C:/kelvin-build/target-speed-gpu`, scratch `C:/kelvin-build/tmp-speed-gpu`. Profile `perf`. All work is in `crates/render`.

## The loop

```
cargo build --profile perf -p kelvin-render --example pcb_bench --example pcb_snap
WGPU_ADAPTER_NAME=UHD pcb_bench <jetson>.kicad_pcb --frames 20 --builds 1 [--zoom 8] [--pan PX]
```

`--pan 1` (or `1.5`) moves the camera on every frame, and the pan reuse acts. `--pan 3000` moves it farther than the rebase limit, so every frame is a full draw: that is the cost of a zoom step or a resize frame. `--pan 0` is a still frame. `C:/kelvin-build/tmp-speed-gpu/b.sh` wraps the call.

## The split on `dev` `8c4ddfd2d` (UHD 770, jetson, whole board, 1440x900, moving frame)

Measured with temporary probes (not committed): no composite pass, a 1x1 scissor on the coverage passes (no fragment work), and coverage passes with no draws.

| Part | GPU ms |
| --- | --- |
| Clears of 26 coverage slices | 3.4 |
| Vertex work (1.92 million segments and edges, 51,000 other primitives, 569,000 triangles) | 25.7 |
| Fragment work | 9.3 |
| Composite of 101 layers | 13.2 (5.0 when every slice is empty) |
| Board draw | 0.3 |
| Whole frame | 52.0 |

Findings:

- The size of the visible primitives at the whole board: of 1.36 million segments, 424,000 are under 0.25 px, 617,000 under 1 px; of 556,000 polygon-edge strips, 535,000 are under 1 px. A segment is never drawn thinner than 1 px (`min_line_px`), so a tiny segment is still a dot, not an invisible shape.
- The vertex cost comes from the outputs of each vertex, not from the shader maths. A probe with the full maths and only the position as output: vertex work 11 ms instead of 25.7. A probe with trivial maths and all outputs: 26 ms.
- One triangle for each primitive instead of a strip of two (3 vertex invocations and one triangle setup instead of 4 and 2): 52.0 to 47.1 ms. The fragment time did not rise (9.3 ms).

## What changed

Three commits.

1. `c7cf97c3f` **One triangle for each primitive.** The vertex shader spans the triangle (0,0), (2,0), (0,2) in the corner space of the old quad; the triangle holds the quad. A polygon-edge strip is padded by half a pixel along its length, so that its own `[va, vb]` test decides its end pixels, not the rasterizer's tie rule.
2. `b9cb30b0b` **Pan reuse.**
   - A pan with the same scale and size keeps the integer view centre of the first frame of the pan (`Base`) and moves only the anchor by the pan. The new anchor must be exact in `f32`, else the frame is a full draw and a new base starts. The fragment distance `pos - anchor` is then the same number for a kept pixel as in a full draw of the new view.
   - The composed board texture is copied, shifted, into a second texture (ping-pong), and only the new strips are drawn: up to two strips (a diagonal pan), each with its own slot in the view buffer (dynamic offset), a `clip` rectangle in `View` that the vertex and cull shaders use, a scissor, a scissored clear of the coverage slices, the paint layers and the composite.
   - GPU culling covers triangles too (`cull_tris`, `tri_listed_vertex`, one more indirect draw for each layer). The strip passes cull every layer; the full draws cull the layers that are mostly off screen, as before, now with their triangles.
   - A polygon-edge strip covers an inner band of at least 1/16 px (`EDGE_INNER_PX`). Before, a pixel centre that lay inside a zone by less than the rasterizer's snap error (about 1/256 px) but more than the old band (about 1e-4 px) could drop out of the triangle and of the strip, and lose its coverage. Whether it dropped depended on the sub-pixel phase of the view. This was a fault of `dev`; the pan made it visible as differences between kept pixels and a full draw.
   - `b95125fe9` **Pixel-snapped pan.** The first version reused the board only for a pan within 0.001 px of whole pixels. The app's scripted drag of `bench-app` moves by fractional amounts (and so do a fling and a display scale other than 1), so the first `bench-app` run showed no gain for the pan. Now the shift is rounded: the view keeps the base frame's pixel grid and is at most half a pixel from the camera while the scale and the size stay. After 2,048 px of pan the view starts a new base with a full draw (the fragment distances `pos - anchor` stay small, as before). Hit tests use the camera, so they can be off by up to half a pixel during and after such a pan.
   - `render_png_moves` (headless) and `pcb_snap --pans dx,dy;.. [--redraw-all]` draw a sequence of camera moves, with or without the reuse. They give the pixel proof below.

Mirrored views (the bottom view) use the reuse too: the shift of the board texture and the composite strips are mirrored.

## Numbers (pcb_bench, jetson, 1440x900, 20 frames, GPU p50 ms)

UHD 770. Before: `dev` `8c4ddfd2d`, measured at the start of this session on the same machine. After: branch head.

| View | Frame | Before | After |
| --- | --- | --- | --- |
| whole board | pan by whole pixels (1 px; 40 px) | 51.5 to 52.0 | 7.2 to 9.0 |
| whole board | pan by 1.5 px | 51.5 to 52.0 | 6.2 |
| whole board | full draw (zoom step, resize) | 51.5 to 52.0 | 46.8 to 47.8 |
| whole board | still | 0.25 | 0.30 |
| zoom 8 | pan by whole pixels | 27.3 to 27.8 | 8.2 to 9.0 |
| zoom 8 | pan by 1.5 px | 27.3 to 27.8 | 7.1 |
| zoom 8 | full draw | 27.3 to 27.8 | 25.9 to 26.4 |
| zoom 8 | still | | 0.28 |

RTX 4070 Ti:

| View | Frame | Before | After |
| --- | --- | --- | --- |
| whole board | pan by whole pixels | 2.31 | 0.84 to 1.65 |
| whole board | full draw | 2.31 | 2.08 to 2.09 |
| zoom 8 | pan by whole pixels | 1.58 | 0.94 to 0.96 |
| zoom 8 | full draw | 1.58 | 1.61 |
| any | still | 0.01 | 0.01 |

One RTX pan run gave 7.1 ms (another GPU user); its repeat gave 0.85 ms.

## Pixels

`pcb_snap` at 1440x900 (`snaps.sh`): jetson whole board, one footprint (`--view 62,86,71.5,92`), one pad (`--view 64.8,88.2,66.4,89.2`), `pic_programmer`; compared with `pixdiff.py`. Folders in `C:/kelvin-build/tmp-speed-gpu`: `b2-before` (`dev`), `b2-tri` (commit 1), `b2-pan` (commit 2 without the inner band), `b2-band` (commit 2), each with an `-rtx` twin where taken.

| Pair | Board | Footprint | Pad | pic_programmer |
| --- | --- | --- | --- | --- |
| `dev` → triangle, UHD | 14 px, max delta 72 | 0 | 0 | 1 px, max delta 23 |
| `dev` → triangle, RTX | 13 px, max delta 72 | 0 | 0 | 1 px, max delta 23 |
| triangle → pan reuse (full draws), both adapters | 0 | 0 | 0 | 0 |
| pan reuse → inner band, UHD | 47 px, max delta 104 | 0 | 0 | 15 px, max delta 29 |

- **Triangle.** A probe that drew the old quad enlarged three times gave the same pixels as the triangle (0 different pixels on the board and on `pic_programmer`). So the 14 pixels are places where the `dev` quad cut off real coverage at its border; the new pixels are the correct ones.
- **Inner band.** The changed pixels are pixels that `dev` dropped at zone edges, for example a column of 5 pixels at x = 564, y = 447 to 451 of the board view that goes from the background to half coverage. Judged by eye: `C:/kelvin-build/tmp-speed-gpu/crop-band.png` (before left, after right, 8 times). No loss.
- **Pan reuse against a full draw of the same view.** `pans.sh`: 6 moves (5,0; 0,-7; -3,4; 40,25; -200,-90; 1,1), the last frame with reuse against the same moves drawn whole (`--redraw-all`). After the snapping commit the same run with fractional moves (5.3,0.2; 0,-7.6; -3.4,4.5; 40.2,25.7; -200.5,-90.1; 1.4,0.6; folders `b4-pans`, `b4-pans-rtx`) gave the same counts as this table:

  | Adapter | Board | Footprint | Pad | Board mirrored (`--flip`) | pic_programmer |
  | --- | --- | --- | --- | --- | --- |
  | UHD 770 | 3 px, max delta 13 | 0 | 0 | 9 px, max delta 68 | 0 |
  | RTX 4070 Ti | 3 px, max delta 37 | 0 | 0 | 0 | 0 |

  The rest comes from zone triangles: with the triangles off (probe), the board gives 0 different pixels; with the primitives off, 9. A triangle is rasterized at its exact geometry, and its vertices snap to the rasterizer's 1/256 px grid from a clip position that differs in the last bits when the anchor differs by whole pixels. A pixel centre on a triangle edge can then fall to the other side. The inner band covers this at the zone outline; the remaining pixels lie on inner triangle edges where coverage is not 1 on both sides (most likely the knockout and paint layers or fracture seams; not traced further).
- The unit test `frames_after_pans_by_whole_pixels_equal_whole_draws_of_the_same_views` (a scene with segments, discs, polygons, a knockout pair, rotated rectangles, highlighted and tinted shapes; 7 moves, two of them fractional; plain and mirrored) gives 0 different pixels. With the strips not drawn on purpose it fails (933 pixels).

Files judged by eye: `C:/kelvin-build/tmp-speed-gpu/crop-band.png`.

## Tests

`cargo test --profile perf -p kelvin-render --lib`: 69 passed. `cargo check --workspace --all-targets`: passes. `cargo xtask comments`: 0 forbidden.

## bench-app (2026-11-29, branch head `b95125fe9`)

Two whole runs of `cargo xtask bench-app`. Run 1 (20:01, before the snapping commit) started with 6 `cargo`, 6 `rustc` and 1 `kelvin-app` of other agents; run 2 (20:33, head) with 8 `cargo` and 16 `rustc`. Both are on a loaded machine. The tables are kept in `C:/kelvin-build/tmp-speed-gpu/scoreboard-app-run1.md` and `scoreboard-app-run2.md`; `docs/speed/scoreboard-app.md` is not changed on this branch. Canvas GPU rows on jetson (p50 / p95 ms; scene part in brackets). "Before" is the run of the stream before this one (`speed/uhd-gpu`, `C:/kelvin-build/tmp-speed-gpu/scoreboard-app-after.md`).

| Gesture | UHD 770 before | UHD 770 run 1 | UHD 770 run 2 | RTX run 2 |
| --- | --- | --- | --- | --- |
| pan | 49.2 / 53.1 | 82.3 / 153.0 (scene 64.8 / 97.2) | 25.7 / 30.6 (scene 10.8 / 15.7) | 6.1 / 26.7 (scene 5.7 / 25.2) |
| zoom step | 8.4 / 46.2 | 6.3 / 55.7 | 10.8 / 55.4 (scene 0.0 / 40.5) | 0.2 / 2.2 |
| zoom to fit | 6.4 / 69.5 | 6.4 / 121.1 | 6.4 / 57.4 (scene 0.0 / 46.9) | 0.2 / 9.1 |
| click (selection) | 15.9 / 21.5 | 6.9 / 10.0 | 15.6 / 17.3 (scene 0.0 / 0.0) | 1.2 / 2.4 |
| drag of one footprint | 16.8 / 16.8 | 16.9 / 16.9 | 16.9 / 16.9 (scene 0.0 / 0.0) | 1.3 / 1.3 |
| window resize | 47.1 / 52.5 | 43.0 / 110.7 | 40.4 / 55.6 (scene 34.0 / 46.1) | 6.1 / 17.7 |

- Run 1 showed that the scripted drag of the pan gesture moves by fractional pixels: every pan frame was a full draw. The snapping commit fixed that: the scene part of a pan frame on the UHD 770 fell to 10.8 ms p50. The rest of the pan row is rune's UI pass (14.8 ms p50, outside `crates/render`).
- The RTX scene p50 of pan and resize (5.7 ms) is higher than `pcb_bench` gives (0.9 and 2.1 ms); the same was seen in the run before this branch (7.3 and 5.8 ms) on a loaded machine. A run on a quiet machine should decide the RTX rows.

## What is still over the bar, and why

The bar is 16.7 ms on the UHD 770 for every moving frame.

- **Pan:** under the bar in `pcb_bench` (6 to 9 ms at both views, whole and fractional steps). The first pan of a drag after a zoom or a resize, and every 2,048 px of pan, is one full draw.
- **Zoom step and resize at the whole board: 47 ms. At zoom 8: 26 ms.** These frames change the scale or the size, so nothing of the previous frame is valid; they cost a full draw. Of the 47 ms: vertex work about 21, fragments about 9, composite about 13, clears about 3.4.

What could close the rest, in the order of the expected gain:

1. **Fewer vertex outputs.** A probe showed that the outputs make about 14 of the 25.7 ms of vertex work. 98 % of the visible primitives are segments and edges, which need 2 vectors and one scalar of the 7 output slots. A per-layer index list sorted by kind (built on the CPU in `write_layer`, kept with the dirty ranges) and a lean pipeline for segments and edges would cut the outputs by half. Exact: same maths, other outputs.
2. **Level of detail at the whole board.** 1.15 million primitives are under 1 px. This changes pixels and needs a judgement by eye.
3. **Composite:** 13 ms, 5 of them with empty coverage. A tile mask of the slices that are not empty.
4. **Zoom gesture preview:** draw the kept board scaled at once and the exact frame after it. This needs the app's frame loop to ask for one more frame (outside `crates/render`).
5. **Resize reuse:** with the camera centre kept and an even change of size, the content moves by whole pixels; the same strip path could draw only the new borders.

## Notes for the merge

- `View` has a new field `clip` (64 bytes now); the shared bind group binds the view with a dynamic offset (3 slots of 256 bytes).
- `Board` keeps its `wgpu::Texture` (usage `COPY_SRC | COPY_DST` added); the renderer keeps a spare board texture of the same size (about 9 MB at 1440x900 capacity).
- `Culls` has two draw slots for each layer (primitives, triangles) and a start buffer that is copied into the draws before each cull pass.
