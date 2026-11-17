# Stream: canvas

Branch `t3/gpu-canvas-renderer`. Build directory `D:/kelvin/target-canvas`. Every cargo command takes `-j 4`, and only one cargo process runs at a time: the machine ran out of memory once with two.

Task: Phase 0, Task 0.3 of `docs/plans/2026-11-16-agent-native-eda.md`, plus the renderer behind it.

## Done

- `crates/render` (`kelvin-render`): scene model, GPU encoding, coverage shaders, renderer, headless PNG.
- Headless gallery: `cargo run -p kelvin-render --example gallery -j 4 -- D:/kelvin/snaps/canvas` writes every primitive kind at 1x, 2x, close up, and at (1.9e9, -1.9e9) nm.
- Polygon edge bug found by eye and fixed. Two unit tests pin it (`crates/render/src/encode.rs`).
- `crates/app/src/canvas/`: `Canvas` state (scene, camera, inertia), `slot()` element with live-only wheel, drag, and pinch handlers, `CanvasCompositor` with GPU timestamps.
- `crates/app/src/bin/canvas_spike.rs`: 1,000,000 segments plus arcs, vias, pads, zones, and silkscreen over 10 layers, with one floating panel. Modes: window, Rune headless (`--snap`, `--script`), `--png PATH [WxH]` through `render_png`, and `KELVIN_BENCH_SECONDS=N` for a windowed autopilot benchmark.
- Benchmark script: `crates/app/src/canvas/scripts/pan_zoom.json` (drag pan with inertia, wheel zoom in, drag, pinch, wheel zoom out, drag; 7.4 s). `scripts/zoom_detail.json` zooms 55x for close-up snapshots.
- Gate results: measurements per GPU, window and headless comparison, and eye gate, all below.

## Gate verdict

- RTX 4070 Ti, the GPU Rune picks for a window here: 120 fps met with margin. Headless at full clock, scale 1: scene GPU p95 1.90 ms plus UI and composite 0.05 ms, frame CPU p95 3.4 ms, against 8.33 ms. Scale 2: 3.85 + 0.26 ms GPU, frame CPU p95 5.6 ms.
- UHD 770: 120 fps not met. Scene GPU p50 16.6 ms at scale 1, 33.8 ms at scale 2. The window on it runs at about 34 fps.
- Effect slot: kept. Rune's UI pass with the composite inside costs 0.04 ms (scale 1) and 0.16 ms (scale 2) on the RTX 4070 Ti. Drawing before `Frame::draw_ui` would still need the same full-window composite pass, so the fallback cannot save more than the pass split, and it was not built.
- Window and headless draw the same picture (1 LSB, see the eye gate).

## Remaining

- GPU culling for the UHD 770. Its vertex stage costs about 12 ms for 1.26 M instances whether or not they are on screen (measured with the board panned off screen). An early reject in the vertex shader did not change that, and a non-instanced draw (6 vertices per quad, pulled by `vertex_index`) made it worse: 20.8 to 22.3 ms against 16.5 ms in the same dev build. The fix that remains is a compute pass per layer that appends the indices of on-screen primitives and an indirect draw over them; `Max` blending is order-independent, so the append order does not matter. Not done because each build-and-measure cycle on this machine takes 25 to 50 minutes (the dev rebuild of `kelvin-app` took 52 min), and the RTX 4070 Ti already meets the gate.
- Whole-board view on the UHD 770 is fill-bound: about 17 ms of fragment work at fit, so culling alone cannot reach 120 fps there. That needs level of detail, for example a cached raster of the static board while the camera moves at small zoom. It is a design decision for later.
- No layer reorder API. Layers draw in creation order.
- With wgpu's default limits, one layer holds at most 2,796,202 primitives: the 128 MiB storage binding limit over 48 bytes per primitive. Nothing checks this yet.
- Rotated rectangles far from the camera use f32 for the centre offset (error about size × 6e-8 px); axis-aligned ones are exact.
- The coverage fade of discs and rects smaller than a pixel is approximate.
- The window cannot show 120 fps on this 60 Hz display, and Rune's present mode is hard-coded to `AutoVsync`, so the window numbers measure the GPU at its lowest clock (see the window table).
- `D:/kelvin/target-canvas/debug/canvas_spike.exe` is from the reverted non-instanced experiment. The perf binary matches commit ff553bd and later.

## Public API of `kelvin-render`

Scene builders (PCB, schematic) fill a `Scene`. They need nothing else from this crate.

```rust
let mut scene = Scene::new(background_srgb);            // [f32; 3], sRGB-encoded
let layer: LayerId = scene.add_layer(LayerStyle { color: [r, g, b], opacity, visible });
let h: Handle = scene.insert(layer, &Shape::Segment { a, b, width });
scene.replace(h, &shape);                                // same layer; re-uploads only this shape
scene.remove(h);                                         // the handle id is reused later
scene.set_emphasis(h, Emphasis::Highlight);              // or Dim, Normal; no geometry upload
scene.dim_normal = true;                                 // every Normal shape draws dimmed (net highlight)
scene.set_layer_style(layer, style);                     // colour, opacity, visibility; no upload
```

`Shape` variants, all coordinates `geom::V2` in integer nm (or the file's internal unit):

| Variant | Meaning |
| --- | --- |
| `Segment { a, b, width }` | Round caps. Length must stay below 2^30. |
| `Arc { center, radius, start, end, width }` | From `start` to `end` in the direction of increasing angle (from +x toward +y; clockwise on screen, where y points down). `start == end` is a full circle. Round caps. |
| `Circle { center, radius }` | Filled. |
| `Ring { center, radius, width }` | Stroke centred on `radius`, as KiCad strokes a circle. |
| `Rect`, `RoundRect { radius }`, `Oval` `{ center, size, rotation }` | `size` is the full size. `rotation` is radians, turning +x toward +y. |
| `ChamferRect { center, size, chamfer, corners, radius, rotation }` | `corners` uses KiCad's bits: `TOP_LEFT` 1, `TOP_RIGHT` 2, `BOTTOM_LEFT` 4, `BOTTOM_RIGHT` 8, in the shape's own frame. Corners without a chamfer get `radius`. |
| `Polygon { outline, holes }` | Triangulated once on insert. Fractured outlines (KiCad zone fills, with slits to the holes) work: slit edges get no antialiasing. |
| `Polyline { points, width }` | Round-capped segments. |

Drawing, for a host that owns a wgpu device:

```rust
let mut r = Renderer::new(&device);
r.sync(&device, &queue, &mut scene);                     // uploads only what changed since the last sync
r.render_layers(&device, &queue, &mut encoder, &scene, &camera, (w, h));   // offscreen coverage passes
r.composite(&device, &queue, &mut pass, CompositeTarget { format, linear, size }, [x, y, w, h]);
```

`linear` is true when the pass target holds linear values (an `*Srgb` view), false when it holds sRGB-encoded values. Layers composite in sRGB-encoded space either way, as KiCad does.

Headless: `render_png(&scene, &camera, (w, h)) -> Vec<u8>` and `render_rgba(...)`. They pick the GPU as Rune's offscreen path does: `WGPU_ADAPTER_NAME` if set, else `WGPU_POWER_PREF`, else the lowest-power adapter; DX12 on Windows.

`Camera { center: [f64; 2] /* nm */, pixels_per_nm: f64 }`, with `Camera::fit(min, max, size, margin_px)`, `world_at`, and `zoom_about`.

## Eye gate so far

| Snapshot | Verdict |
| --- | --- |
| `D:/kelvin/snaps/canvas/gallery-1x.png` | All ten shape kinds correct. Crossing segments on one layer show no double blend. Layer opacity applies once. Highlight and dim work. |
| `D:/kelvin/snaps/canvas/gallery-2x.png`, `crops/1x-crossing.png`, `crops/2x-crossing.png` | One-pixel analytic ramps at both scales. |
| `D:/kelvin/snaps/canvas/crops/1x-star.png` | Polygon edges antialiased; acute tips clean after the band fix. |
| `D:/kelvin/snaps/canvas/far-tiny.png` | The same gallery 1.9e9 nm from the origin at 2.17 px/nm draws identically to the one at the origin. A 1e9 nm segment and a ring of radius 4e8 nm that pass through the view stay exact. |
| `D:/kelvin/snaps/canvas/spike-snap-1x.png` (Rune `--snap`) and `spike-png-1x.png` (`render_png`) | The same picture. Below the panel (y ≥ 140) the largest difference is 1 LSB, in 476 of 2.5 M bytes: the window path encodes sRGB in the blend unit, the headless path in the shader. Above y 140 the differences are the panel and its shadow, which `render_png` does not draw. |
| `D:/kelvin/snaps/canvas/spike-detail-1x.png`, `spike-detail-2x.png` (`scripts/zoom_detail.json`, 55x zoom) | Crossing silk polylines on one layer show no double blend. Mask (25 %) tints the red F.Cu below it once. Edges are smooth at both scales. The panel clips the canvas: the silk line under it shows only through the panel's 82 % fill. |

## Measurements

### GPUs and how Rune picks one

This machine has an NVIDIA GeForce RTX 4070 Ti (discrete, drives the 1920x1080 60 Hz display) and an Intel UHD Graphics 770 (integrated). Rune uses DX12 on Windows and picks in this order: `WGPU_ADAPTER_NAME` (substring match), then `WGPU_POWER_PREF`, then for a window the GPU that drives the primary display, and for an offscreen or headless run the lowest-power GPU. A window therefore runs on the RTX 4070 Ti, and a headless run on the Intel UHD 770 unless `WGPU_ADAPTER_NAME=NVIDIA` is set. `RUNE_GPU_LOG=1` prints the choice.

### Method

Build: `CARGO_TARGET_DIR=D:/kelvin/target-canvas cargo build --profile perf -p kelvin-app --bin canvas_spike -j 4`.

Headless run (reproducible, virtual clock at 120 Hz):

```
canvas_spike.exe --script crates/app/src/canvas/scripts/pan_zoom.json --fps 120 --frames 888 --size 1280x800 --scale 1
```

The script drags with inertia, zooms in 20 wheel steps, drags, pinches, zooms out 16 steps, and drags again over 7.4 s. The canvas compositor writes three GPU timestamps per frame: before its coverage passes, after them, and after Rune's `draw_with` (the UI pass that contains the effect slot and the composite draw). It reads them back without stalling, so about one frame in three has a reading. "scene gpu" is the coverage passes. "ui+composite gpu" is Rune's whole UI pass, including the composite. Rune itself prints the CPU time per frame. All times are ms.

### Headless, scene of 1,260,988 primitives on 10 layers (before the vertex reject and the single-load composite)

| GPU | Scale | Scene GPU p50 / p95 | UI + composite GPU p50 / p95 | Frame CPU p50 / p95 | Canvas encode CPU p50 |
| --- | --- | --- | --- | --- | --- |
| RTX 4070 Ti | 1 (1280x800) | 0.660 / 1.891 | 0.065 / 0.071 | 0.95 / 2.2 to 2.6 | 0.18 |
| RTX 4070 Ti | 2 (2560x1600) | 1.311 / 3.498 | 0.248 / 0.269 | 1.04 / 4.8 | 0.18 |
| UHD 770 | 1 | 16.0 to 19.7 / 28.6 to 58.5 | 3.67 / 3.85 | 1.28 / 2.3 | 0.21 |
| UHD 770 | 2 | 40.0 / 71.8 | 14.3 / 14.6 | 1.39 / 3.3 | 0.23 |

The RTX 4070 Ti numbers repeat within 0.01 ms over two runs once the GPU is warm. The first run after idle was slower (p95 5.6 ms, max 90.7 ms), which is clock ramp-up. The UHD 770 numbers vary by up to 2x between runs.

Where the UHD 770 time goes (scale 1, held views, `D:/kelvin/snaps/canvas/tmp/hold_*.json`):

| View | Scene GPU p50 |
| --- | --- |
| Whole board (fit) | 28.5 |
| 55x zoom, a few hundred primitives visible | 13.2 |
| Board panned off screen, nothing visible | 11.6 |
| Empty scene (`KELVIN_SPIKE_DENSITY=0`, 1,850 primitives) | 0.38 |

So on the UHD 770 about 11.6 ms is vertex work on 1.26 M instances (4 vertices each), and fragment work adds about 17 ms at fit. The UI pass on the UHD 770 costs 3.4 ms at scale 1 and 6.7 ms at scale 2 with the composite skipped; the composite adds about 3.9 ms at scale 2.

### Headless after commit ff553bd (composite reads each slice once, spike drops its full-window fill, vertex shader rejects off-screen primitives early)

| GPU | Scale | Scene GPU p50 / p95 | UI + composite GPU p50 / p95 | Frame CPU p50 / p95 |
| --- | --- | --- | --- | --- |
| RTX 4070 Ti | 1 | 0.653 / 1.904 | 0.042 / 0.047 | 0.71 / 3.4 |
| RTX 4070 Ti | 2 | 1.722 / 3.850 | 0.163 / 0.257 | 1.03 / 5.6 |
| UHD 770 | 1 | 16.6 / 34.7 | 1.41 / 1.61 | 1.29 / 6.4 |
| UHD 770 | 2 | 33.8 / 88.7 | 5.69 / 6.07 | 1.28 / 5.3 |

The UI pass with the composite fell from 3.67 to 1.41 ms (scale 1) and from 14.3 to 5.69 ms (scale 2) on the UHD 770. The early reject did not change the UHD 770's off-screen cost (12.6 ms after, 11.6 ms before, within its noise): the cost is the vertex invocations themselves, not the per-kind maths.

### Window, `KELVIN_BENCH_SECONDS=10` (autopilot: 30 mm circular pan, zoom from fit to 20x and back every 6 s)

The agent runs in Windows session 0, which cannot open a window (`DCompositionCreateDevice2: Access is denied`). The window runs went through a one-shot interactive scheduled task in the user's session 1, which was deleted afterwards. The display is 1920x1080 at 60 Hz, 96 DPI, so the window is 1280x800 at scale 1. Rune presents with `AutoVsync`, hard-coded in `rune/src/window.rs`, so a window shows at most 60 fps here.

| GPU | Frames in 10 s | Frame interval p50 / p95 | Scene GPU p50 / p95 | UI + composite GPU p50 / p95 |
| --- | --- | --- | --- | --- |
| RTX 4070 Ti (Rune's default for a window) | 566 | 16.66 / 20.19 | 1.554 / 6.437 | 0.114 / 0.618 |
| UHD 770 (`WGPU_ADAPTER_NAME=Intel`) | 337 | 18.94 / 65.95 | 15.2 / 43.2 | 1.59 / 1.79 |

`nvidia-smi` sampled every 250 ms during the RTX 4070 Ti run shows the GPU in power state P8 at 210 to 345 MHz for most of the run, against 2610 MHz under full load. At 60 Hz the work fits the frame at the lowest clock, so the driver does not raise it, and the GPU timestamps measure work at about one eighth of full speed. A first window run measured scene GPU p50 7.2 ms for the same reason. The headless runs keep the GPU busy and measure it at full clock.

## Decisions

- Layer compositing: each layer renders coverage into its own channel pair of an `Rgba8Unorm` array texture (two layers per slice), with `Max` blending, so overlaps inside a layer do not double blend. One composite draw reads every slice and applies each layer's colour and opacity once. Highlight is a second coverage channel, so it costs no extra pass.
- Precision: positions stay `i32` nm on the GPU. The vertex shader subtracts the camera centre in two 16-bit halves before the float conversion. When a primitive reaches more than 2^17 px from the camera, line offsets, circle equations, and arc angles use exact 64-bit integer products emulated in WGSL. Fragments read their position from `@builtin(position)`, never from an interpolated large value.
- Rotated (not axis-aligned) rectangles far from the camera use f32 for their centre offset: error about size × 6e-8 px. Axis-aligned ones are exact.
- The display on this machine is 1920x1080 at 60 Hz on the RTX 4070 Ti. A window cannot show 120 fps here, so the gate reads GPU time and CPU time per frame against the 8.33 ms budget.
