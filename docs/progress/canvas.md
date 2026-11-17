# Stream: canvas

Branch `t3/gpu-canvas-renderer`. Build directory `D:/kelvin/target-canvas`. Every cargo command takes `-j 4`, and only one cargo process runs at a time: the machine ran out of memory once with two.

Task: Phase 0, Task 0.3 of `docs/plans/2026-11-16-agent-native-eda.md`, plus the renderer behind it.

## Done

- `crates/render` (`kelvin-render`): scene model, GPU encoding, coverage shaders, renderer, headless PNG.
- Headless gallery: `cargo run -p kelvin-render --example gallery -j 4 -- D:/kelvin/snaps/canvas` writes every primitive kind at 1x, 2x, close up, and at (1.9e9, -1.9e9) nm.
- Polygon edge bug found by eye and fixed. Two unit tests pin it (`crates/render/src/encode.rs`).
- `crates/app/src/canvas/`: `Canvas` state (scene, camera, inertia), `slot()` element with live-only wheel, drag, and pinch handlers, `CanvasCompositor` with GPU timestamps.
- `crates/app/src/bin/canvas_spike.rs`: 1,000,000 segments plus arcs, vias, pads, zones, and silkscreen over 10 layers, with one floating panel. Modes: window, Rune headless (`--snap`, `--script`), `--png PATH [WxH]` through `render_png`, and `KELVIN_BENCH_SECONDS=N` for a windowed autopilot benchmark.
- Benchmark script: `crates/app/src/canvas/scripts/pan_zoom.json` (drag pan with inertia, wheel zoom in, drag, pinch, wheel zoom out, drag; 7.4 s).

## Remaining

- Measurements per GPU with `--profile perf` (build started 2026-11-17). Plan: Rune headless `--script scripts/pan_zoom.json --fps 120 --frames 888` on the Intel UHD 770 (Rune's offscreen default) and on the RTX 4070 Ti (`WGPU_ADAPTER_NAME=NVIDIA`), at scale 1 and 2; then the windowed autopilot (`KELVIN_BENCH_SECONDS=10`) on each GPU; then `KELVIN_SPIKE_DENSITY=0` for the cost of ten empty layers.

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

## Decisions

- Layer compositing: each layer renders coverage into its own channel pair of an `Rgba8Unorm` array texture (two layers per slice), with `Max` blending, so overlaps inside a layer do not double blend. One composite draw reads every slice and applies each layer's colour and opacity once. Highlight is a second coverage channel, so it costs no extra pass.
- Precision: positions stay `i32` nm on the GPU. The vertex shader subtracts the camera centre in two 16-bit halves before the float conversion. When a primitive reaches more than 2^17 px from the camera, line offsets, circle equations, and arc angles use exact 64-bit integer products emulated in WGSL. Fragments read their position from `@builtin(position)`, never from an interpolated large value.
- Rotated (not axis-aligned) rectangles far from the camera use f32 for their centre offset: error about size × 6e-8 px. Axis-aligned ones are exact.
- The display on this machine is 1920x1080 at 60 Hz on the RTX 4070 Ti. A window cannot show 120 fps here, so the gate reads GPU time and CPU time per frame against the 8.33 ms budget.
