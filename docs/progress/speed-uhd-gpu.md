# Progress: GPU time of a board frame on the UHD 770 (stream `speed-uhd-gpu`, item A3)

Branch `speed/uhd-gpu`, worktree `t3-66d193fe-eb99b7364280890a`. Build directory `C:/kelvin-build/target-speed-gpu`, scratch `C:/kelvin-build/tmp-speed-gpu`. Profile `perf`.

## The loop

```
cargo build --profile perf -p kelvin-render --example pcb_bench --example pcb_snap
WGPU_ADAPTER_NAME=UHD pcb_bench <jetson>.kicad_pcb --frames 20 [--zoom 8] [--pan 0]
```

`pcb_bench` draws the jetson board scene at 1440x900 through the same `Renderer` as the app: the coverage passes, then the composite. Its two GPU figures are the layers (all passes before the target pass) and the whole frame. Since this branch, `--pan PX` (default 1) moves the camera by PX on every other frame, so that each frame is a moving frame; `--pan 0` measures a still frame, which the board cache answers. The numbers before this branch match the app's `canvas:` lines of the scoreboard (scene 49 ms, UI and composite 23 to 28 ms).

## The split before any change (2026-11-29, `dev` `0fd68a764`, UHD 770, jetson, whole board, 1440x900)

Measured with a temporary timestamp after each coverage pass (not committed) and three probes: a 1x1 scissor on the coverage passes (no fragment work), coverage passes with no draw calls (clears only), and both.

| Part | GPU ms | How measured |
| --- | --- | --- |
| Coverage pass: clears of 55 slices | 11.0 | passes with no draws; each slice is a full `Rgba8Unorm` texture of 1792x1280 (the capacity, not the used 1440x900), 0.2 ms each |
| Coverage pass: vertex work | about 31 | 1x1 scissor: 42.7 ms minus the clears; 3.44 million primitives, 4 vertex invocations each |
| Coverage pass: fragment work | about 17 | full pass 59.6 ms minus the scissor run |
| Composite (the canvas share of "UI and composite") | 22 to 27 | whole frame minus the layers; 22 ms also with empty coverage |

Findings:

- **109 visible layers, 2 layers in each coverage slice (55 slices).** The composite loops over 109 layers for each pixel and loads a texel for each layer: the same texel twice for the two layers of a slice. Its cost does not depend on the content (22 ms with all slices empty). Each layer has a `Tone` of 64 bytes in a storage buffer, read in the loop. A probe without the tone reads cut the composite to 15 ms: the reads of the tones for each pixel and layer cost about 8 ms.
- **887,000 primitives (26 %) are on layers whose every shape is hidden by the level of detail at this zoom**, and they were still drawn: 4 vertex invocations each, early out in the shader. Seven layers, all segments (net names and similar text): 290,915, 200,210, 127,081, 98,914, 96,763, 47,427 and 25,787 of 214,817 primitives. Their passes cost about 10 ms.
- The vertex shader costs about 3 ns for each invocation also for a culled primitive (zoom 8, where most primitives are off screen: the layers still took 40 ms). The fixed cost of each instance (storage reads, outputs) dominates, not the shape maths.
- Instancing is not the cause: an indexed draw with 6 indices for each quad (4 vertex invocations through the vertex cache) measured the same (39.9 against 39.8 ms). Not kept.
- On the RTX 4070 Ti the same frame was 3.0 ms (layers 2.2 ms).

## What changed

All in `crates/render` (`renderer.rs`, `scene.rs`, `headless.rs`, `shaders/coverage.wgsl`, `shaders/composite.wgsl`, new `shaders/board.wgsl`) and the `--pan` option of `examples/pcb_bench.rs`. The vertex data layout (`GpuPrim`, `GpuTri`) is unchanged.

1. **Four layers in each coverage slice.** A layer takes one channel, or two (coverage and highlight) when a shape of the layer has the highlight emphasis. `Scene` counts the highlighted shapes of each layer (`Layer::highlighted`, kept in `write_emphasis`; `remove` now resets the emphasis before it clears the slot, so that the count goes to the right layer). Jetson: 26 slices instead of 55; the clears fall from 11.0 to 4.7 ms. New fragment entries `prim_cover_fragment` and `tri_cover_fragment` write the coverage to one channel; the paired pipelines keep `prim_fragment`/`tri_fragment`.
2. **Layers hidden by the level of detail.** The renderer keeps for each layer the lowest level-of-detail threshold of its shapes (`lod_floor`, from the dirty ranges at each `sync`, a full scan when the buffers grow). A layer whose every shape is hidden at the scene's `lod_scale` is not drawn; a plain one (no knockout, no paint) also leaves the composite list. The knockout "last of group" flag is computed on the full list, so the knockout groups give the same result.
3. **Composite.** One texel load for each slice; a slice that is empty at the pixel and holds only plain layers is skipped as a whole (`Tone::run`); the whole tone of a layer is read only when the layer covers the pixel. The coverage channel is chosen with `select`, not with a dynamic vector index (a dynamic index made the composite slower: 28 against 22 ms). A uniform buffer for the tones hung the UHD 770 (106 s for one frame) and is not used.
4. **The composed board is kept for still frames.** After the coverage passes, the renderer composes the board into a texture of the target's format (when the format is not sRGB) and draws that texture into the UI pass. A frame whose view, tones, background, mirror, size and GPU buffers did not change draws only that texture. On the first frame the target format is not known yet, and the composite draws directly, as before.
5. **GPU culling.** A compute pass (`cull_prims`, 64 threads for each group, one global atomic for each group) keeps the primitives that the vertex shader would not cull (level of detail and off screen, the same functions) and writes an indirect draw for each layer; `prim_listed_vertex` reads the kept indices. Coverage blends with `max`, so the order of the kept primitives does not change a pixel. The pass runs only for a layer that is less than 85 % on screen (the layer's extent from the same scan as `lod_floor`), because at the whole-board view the pass costs 2.7 ms and saves nothing. The tint passes keep the ordered draw.
6. **Clears.** A coverage slice is cleared by a draw over the used part (`clear_vertex`, `clear_fragment`) instead of a clear of the whole texture, whose capacity is 1.77 times the used area: about 2 ms less on the UHD 770.

## Numbers (pcb_bench, jetson, 1440x900)

UHD 770. "Moving" is a frame whose camera moved (pan, zoom, resize); "still" is a frame where nothing changed. Branch head `26f75df11`, measured with no other GPU process running.

| View | Before: layers | Before: composite | Before: frame | After: frame | After: split |
| --- | --- | --- | --- | --- | --- |
| whole board, moving | 50.6 | 23.3 | 73.9 | 51.0 | coverage passes about 37 (clears about 2.5), board composite about 13, board draw 0.2 |
| zoom 8, moving | 40.3 | 22.6 | 62.9 | 26.4 | |
| any view, still | | | 73.9 | 0.22 | board draw only |

RTX 4070 Ti:

| View | Before: frame (layers) | After: frame |
| --- | --- | --- |
| whole board, moving | 2.99 (2.19) | 2.17 to 2.30 |
| zoom 8, moving | 2.48 (1.69) | 1.40 to 1.57 |
| any view, still | 2.99 | 0.01 |

Between about 17:25 and 18:05 other agents ran `kelvin-app` on the same machine and the UHD 770 figures of every variant doubled at random (for example the whole board 52 to 104 ms in back-to-back runs of one build); those runs are not used.

## bench-app (2026-11-29, measured from `2031fa264`, 9 `cargo`/`rustc` processes of other agents at the start)

The whole `cargo xtask bench-app` run, canvas GPU rows on jetson (p50 / p95 ms, scene + UI and composite summed). The table of the run is kept in `C:/kelvin-build/tmp-speed-gpu/scoreboard-app-after.md`; `docs/speed/scoreboard-app.md` is not changed on this branch.

| Gesture | UHD 770 before | UHD 770 after | RTX before | RTX after |
| --- | --- | --- | --- | --- |
| pan | 75.9 / 79.4 | 49.2 / 53.1 | 3.5 / 4.2 | 7.8 / 19.1 |
| zoom step | 77.4 / 80.9 | 8.4 / 46.2 | 3.1 / 3.6 | 1.1 / 22.0 |
| zoom to fit | 77.4 / 82.4 | 6.4 / 69.5 | 3.1 / 3.8 | 0.2 / 7.1 |
| click (selection) | 76.4 / 79.4 | 15.9 / 21.5 | 2.9 / 10.0 | 3.3 / 4.0 |
| drag of one footprint | 76.7 / 76.9 | 16.8 / 16.8 | 3.9 / 5.0 | 0.6 / 1.3 |
| window resize | 72.4 / 77.2 | 47.1 / 52.5 | 2.8 / 3.2 | 6.2 / 16.0 |

The rows cover the whole run, also the still frames between the gestures; since this branch a still frame costs only the board draw, so the p50 of gestures with pauses falls most. The RTX pan and resize rows rose (scene p50 7.3 and 5.8 ms against 2.4 and 2.0 before), while `pcb_bench` on the RTX card shows the moving frame faster (2.2 against 3.0 ms). The run started with 9 compiler processes of other agents, and other agents' `kelvin-app` processes used the GPUs during the measurement (see above); the RTX rows of this run are not a clean comparison. The orchestrator should run the bench again on a quiet machine before the merge decision for the RTX rows.

The drag gesture does not change the board scene (the move tool draws its preview outside the board scene: `scene gpu` p50 0.00 over the drag, checked with a temporary log in a 260-frame drag run: the board texture is drawn on 259 of 260 frames). The 11.8 to 16.8 ms of "UI and composite" on the UHD 770 in the drag and click runs are therefore rune's UI pass itself (the board draw is 0.2 ms); in the pan run the same pass costs 6.4 ms.

## Pixels

`pcb_snap` at 1440x900 on each adapter, before (`dev` `0fd68a764`) and after each of the three commits, compared with `pixdiff.py`: jetson whole board, one footprint (`--view 62,86,71.5,92`), one pad (`--view 64.8,88.2,66.4,89.2`), and `pic_programmer`. **0 different pixels in each of the 8 pairs** (both adapters), also with the GPU culling active in the footprint and pad views. A still frame drawn from the board cache equals the first frame: the new test `a_still_frame_drawn_again_from_the_board_cache_has_the_pixels_of_the_first_frame` (a highlighted layer, a knockout group with a hidden layer between its layers, a tinted layer); the test fails when the board draw is broken on purpose (6,144 of 6,144 pixels differ). Files judged by eye: `C:/kelvin-build/tmp-speed-gpu/snap-before/jetson-footprint.png`, `snap-before/jetson-pad.png`, `snap-a3/jetson-board.png`. No change can alter pixels by design (no level of detail, no sample count change), so no picture judgement against the design bar was needed beyond that.

## Tests

`cargo test --profile perf -p kelvin-render --lib`: 69 passed. `cargo check --workspace --all-targets`: passes.

## What is still over the bar, and why

The bar is 16.7 ms on the UHD 770. A moving frame of the whole jetson board is 51.0 ms: the vertex work of about 2.5 million visible primitives (about 20 ms), their fragments (about 13 ms; most primitives are smaller than a pixel and each draws a quad padded by 1.5 pixels), the composite of about 100 layers (about 13 ms) and the clears (about 2.5 ms). Zoomed in to 8 times it is 26.4 ms. A still frame is 0.22 ms. Rune's UI pass is 6 to 17 ms on the UHD 770 by itself (outside `crates/render`).

What could close the rest, in the order of the expected gain:

- Level of detail for the whole-board view: draw primitives smaller than a pixel as points or merge them; this changes pixels and needs a judgement by eye.
- Keep the coverage between frames and redraw only a strip on a pan by whole pixels; needs the camera's sub-pixel offset kept fixed during the pan, else pixels differ.
- A composite over tiles with a mask of the slices that are not empty in each tile (a compute pass), so that a pixel reads only the slices it needs.
- Rune's UI pass on the UHD 770 (6 to 17 ms): find what it draws each frame; it is a separate item.

## Notes for the merge

- `crates/render/src/scene.rs` changes in two places: `Layer::highlighted` (counted in `write_emphasis`) and the order of two lines in `Scene::remove`. The stream `speed/scene-build` works in the same file; a bulk insert path that sets the emphasis without `write_emphasis` must keep the count.
- `render_timings` takes a fifth argument (`pan_px`); its only caller is `pcb_bench`.
