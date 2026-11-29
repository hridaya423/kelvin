# Progress: GPU time of a board frame on the UHD 770 (stream `speed-uhd-gpu`, item A3)

Branch `speed/uhd-gpu`, worktree `t3-66d193fe-eb99b7364280890a`. Build directory `C:/kelvin-build/target-speed-gpu`, scratch `C:/kelvin-build/tmp-speed-gpu`. Profile `perf`.

## The loop

```
cargo build --profile perf -p kelvin-render --example pcb_bench --example pcb_snap
WGPU_ADAPTER_NAME=UHD pcb_bench <jetson>.kicad_pcb --frames 20 [--zoom 8]
```

`pcb_bench` draws the jetson board scene at 1440x900 through the same `Renderer` as the app: the coverage passes, then the composite. Its two GPU figures are the layers (coverage passes) and the whole frame; the composite is the difference. Its numbers match the app's `canvas:` lines of the scoreboard (scene 49 ms, UI and composite 23 to 28 ms).

## The split before any change (2026-11-29, `dev` `0fd68a764`, UHD 770, jetson, whole board, 1440x900)

Measured with a temporary timestamp after each coverage pass (not committed) and three probes: a 1x1 scissor on the coverage passes (no fragment work), coverage passes with no draw calls (clears only), and both.

| Part | GPU ms | How measured |
| --- | --- | --- |
| Coverage pass: clears of 55 slices | 11.0 | passes with no draws; each slice is a full `Rgba8Unorm` texture of 1792x1280 (the capacity, not the used 1440x900), 0.2 ms each |
| Coverage pass: vertex work | about 31 | 1x1 scissor: 42.7 ms minus the clears; 3.44 million primitives, 4 vertex invocations each |
| Coverage pass: fragment work | about 17 | full pass 59.6 ms minus the scissor run |
| Composite (the canvas share of "UI and composite") | 22 to 27 | whole frame minus the layers; 22 ms also with empty coverage |

Findings:

- **109 visible layers, 2 layers in each coverage slice (55 slices).** The composite loops over 109 layers for each pixel and loads a texel for each layer: the same texel twice for the two layers of a slice. Its cost does not depend on the content (22 ms with all slices empty). Each layer has a `Tone` of 64 bytes in a storage buffer, read in the loop.
- **887,000 primitives (26 %) are on layers whose every shape is hidden by the level of detail at this zoom**, and they are still drawn: 4 vertex invocations each, early out in the shader. Seven layers, all segments (net names and similar text): 290,915, 200,210, 127,081, 98,914, 96,763, 47,427 and 25,787 of 214,817 primitives. Their passes cost about 10 ms.
- The vertex shader costs about 3 ns for each invocation also for a culled primitive (zoom 8, where most primitives are off screen: the layers still take 40 ms). The fixed cost of each instance (storage reads, outputs) dominates, not the shape maths.
- On the RTX 4070 Ti the same frame is 3.0 ms (layers 2.2 ms).
- `pcb_bench` at zoom 8 on the UHD 770: 63 ms (layers 40 ms).

## The plan, in the order of gain

1. Composite: one texel load for each slice, not for each layer; the tones in a uniform buffer.
2. Layers whose every shape is hidden by the level of detail: no draw, and out of the composite loop.
3. Four single-channel layers in each slice when no shape of the layer has the highlight (the second channel of a layer carries only the highlight): about half the slices, half the clears, half the texel loads.
4. Clear only the used part of each slice.
5. Culling of off-screen primitives before the vertex shader (compute pass or grid), for the zoomed-in views.

## Proof method

`pcb_snap` PNGs of jetson at three zooms (whole board; one footprint, `--view 62,86,71.5,92`; one pad, `--view 64.8,88.2,66.4,89.2`) and of `pic_programmer`, 1440x900, before and after, on each adapter; `pixdiff.py` counts the different pixels. The scripts are in the scratch folder: `snaps.sh <dir> <UHD|4070>`, `pixdiff.py <dir-a> <dir-b> <files>`. The two adapters differ from each other (97,431 pixels on the whole board, max delta 30), so each adapter is compared with itself.
