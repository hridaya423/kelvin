# Plan 004: Redesign 2D coverage array (batched ping-pong + LoadOp::Clear + MRT), evict parked-tab VRAM, and enable Metal pass timestamps

> **Executor instructions**: Follow this plan step by step. Run every
> verification command and confirm the expected result before moving to the
> next step. If anything in the "STOP conditions" section occurs, stop and
> report — do not improvise. When done, update the status row for this plan
> in `plans/README.md` — unless a reviewer dispatched you and told you they
> maintain the index.
>
> **Drift check (run first)**:
> `git diff --stat 7a14361b8..HEAD -- crates/render/src/renderer/buffers.rs crates/render/src/renderer/frame.rs crates/render/src/renderer/passes.rs crates/render/src/renderer/mod.rs crates/app/src/canvas/timer.rs crates/app/src/canvas/compositor.rs`
> If any in-scope file changed since this plan was written, compare the
> "Current state" excerpts against the live code before proceeding; on a
> mismatch, treat it as a STOP condition.

## Status

- **Priority**: P1
- **Effort**: L
- **Risk**: HIGH
- **Depends on**: none
- **Category**: perf
- **Planned at**: commit `7a14361b8`, 2026-12-05

## Why this matters

This is the single largest speed AND memory win in Kelvin v0.2:
1. **~498 MB VRAM waste**: `crates/render/src/renderer/buffers.rs:109-137` + `frame.rs:46-57` allocates a dense `2880x1744x25` RGBA8 coverage texture array (498.4 MB on jetson) even though per-layer occupancy is only 16%.
2. **Multi-GB parked-tab VRAM leak**: `crates/app/src/canvas/compositor.rs:25,41-48` retains up to `PARKED_MAX = 6` full `Renderer` instances with all coverage/board textures alive when switching project tabs.
3. **48% of pan main-thread CPU + tile-GPU bandwidth burn**: `crates/render/src/renderer/passes.rs:32-61` opens 25+ separate `wgpu::RenderPass`es per frame with `wgpu::LoadOp::Load` and then draws a fullscreen `clear_pipeline` triangle even on full-target redraws (`only.is_none() && scissor.is_none()`), forcing full DRAM reads of every slice on Apple Silicon before overwriting it.
4. **Adaptive 120 Hz pacing is blind on macOS and Split View**: `crates/app/src/canvas/timer.rs:22-26` requires `TIMESTAMP_QUERY_INSIDE_ENCODERS`, which Metal lacks, so `Timer::new` returns `None` on every Mac; `compositor.rs:114-119` skips `renderer.measured(...)` whenever >1 canvas renders (Split View); and `renderer/mod.rs:44-47` reverted budgets to 60 Hz (`12.0 / 16.0 ms`) because primitive counts ignore screen-space pixel area.

## Current state

- `crates/render/src/renderer/buffers.rs:109-137` — `Coverage::new(device, size, slices, format, label)` creates one `D2Array` with `slices = visible.len().div_ceil(4)`.
- `crates/render/src/renderer/frame.rs:46-57` — grows `self.coverage` to `slices` (25 on jetson at 2880x1744 -> 498.4 MB).
- `crates/render/src/renderer/passes.rs:32-65` — loops `for (slice, view) in coverage.slices`, starts 1 render pass per slice with `LoadOp::Load`, then draws `clear_pipeline`.
- `crates/render/src/renderer/mod.rs:44-53` — `PART_BUDGET_MS = 12.0`, `FRAME_MS = 16.0`, `FRAME_MS_DISCRETE = 8.33`, `GUESS_MS_PER_UNIT`.
- `crates/app/src/canvas/timer.rs:22-75` — requires `TIMESTAMP_QUERY | TIMESTAMP_QUERY_INSIDE_ENCODERS` and calls `encoder.write_timestamp(...)`.
- `crates/app/src/canvas/compositor.rs:25,41-48,70-72,94-125` — `PARKED_MAX = 6`, `park()` retains whole `Renderer`, `features()` requests `TIMESTAMP_QUERY_INSIDE_ENCODERS`.

Current excerpts:

```rust
// crates/render/src/renderer/passes.rs:42-62
let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
    label: Some("kelvin coverage"),
    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
        view,
        depth_slice: None,
        resolve_target: None,
        ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
    })],
    depth_stencil_attachment: None,
    timestamp_writes: None,
    occlusion_query_set: None,
    multiview_mask: None,
});
pass.set_viewport(0.0, 0.0, self.used.0 as f32, self.used.1 as f32, 0.0, 1.0);
for &(offset, scissor) in regions {
    if let Some([x0, y0, x1, y1]) = scissor {
        pass.set_scissor_rect(x0, y0, x1 - x0, y1 - y0);
    }
    pass.set_pipeline(clear);
    pass.draw(0..3, 0..1);
```

```rust
// crates/app/src/canvas/timer.rs:22-26
pub(crate) fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Option<Timer> {
    let needed = wgpu::Features::TIMESTAMP_QUERY | wgpu::Features::TIMESTAMP_QUERY_INSIDE_ENCODERS;
    if !device.features().contains(needed) {
        return None;
    }
```

Repo conventions:
- **No comments** in Rust code (`xtask comments`).
- Pixel parity: every 2D board/schematic render must stay visually identical (0 differing pixels on settled frames vs baseline PNGs). Read `crates/render/src/shaders/` composite shader before modifying coverage slices so knockout groups and layer blending remain exact!

## Commands you will need

| Purpose | Command | Expected on success |
| --- | --- | --- |
| Check render + app | `~/kelvin-build/lane-cargo <lane> check -p kelvin-render -p kelvin-app` | exit 0 |
| Render unit tests | `~/kelvin-build/lane-cargo <lane> test -p kelvin-render` | all pass |
| Perf build (Mac Metal / PC DX12) | `~/kelvin-build/lane-cargo <lane> build --profile perf --bin kelvin-app` | exit 0 |
| Smoothness benchmark | `KELVIN_APP=<bin> OUT=~/kelvin-build/tmp-<lane>/after python3 xtask/fixtures/smooth/run.py pan zoom drag` | pan/drag p95 < 8.33 ms, scene gpu samples > 0 |
| Headless memory check | `<bin> --scene board --size 1440x900 --scale 2 --fps 30 --frames 900 --realtime <jetson_copy>` + `footprint -p $PID` | graphics footprint drops >= 400 MB |
| Comment gate | `~/kelvin-build/lane-cargo <lane> xtask comments` | exit 0 |

## Scope

**In scope**:
- `crates/render/src/renderer/buffers.rs`
- `crates/render/src/renderer/frame.rs`
- `crates/render/src/renderer/passes.rs`
- `crates/render/src/renderer/mod.rs`
- `crates/render/src/renderer/composite.rs` (or whichever file builds the composite pass/shader bindings — inspect first)
- `crates/render/src/shaders/composite.wgsl` (only if batching coverage into chunked composite steps)
- `crates/app/src/canvas/timer.rs`
- `crates/app/src/canvas/compositor.rs`

**Out of scope**:
- `crates/render/src/scene.rs` CPU primitive dropping (Plan 005)
- `crates/render/src/model3d/pbr/` (Plan 008)
- `vendor/wgpu-hal`

## Git workflow

- Branch: `lane/p004-render-vram-120hz` from `v02`
- Do NOT push or merge into `v02`
- Capture baseline settled PNGs (`--snap`) BEFORE Step 1 on `pic_programmer` and `jetson-agx-thor-baseboard` and diff pixel-by-pixel after every rendering step.

## Steps

### Step 1: Evict transient VRAM on parked `Renderer`s (immediate multi-GB win, zero visual risk)

1. Add `pub fn release_targets(&mut self)` on `Renderer` in `crates/render/src/renderer/mod.rs`:
   - Drops `self.coverage = None`, `self.lit = None`, `self.paint = None`, `self.composite_bind = None`, `self.base = None` (and any cached offscreen board textures), keeping GPU scene buffers (`self.layers`) intact so re-entering the tab needs no scene rebuild, only cheap target reallocation.
2. In `crates/app/src/canvas/compositor.rs:41-48`:
   - Inside `park()`, call `renderer.release_targets()` before pushing into `parked`.
   - Reduce `PARKED_MAX` from `6` to `3` (or keep `6` now that each parked renderer drops ~540 MB of textures).
3. Add a unit test in `crates/render/src/renderer/` verifying `release_targets()` drops coverage/lit/paint and the next `render_layers` recreates them cleanly.

**Verify**: `~/kelvin-build/lane-cargo <lane> test -p kelvin-render` -> all pass.

### Step 2: Eliminate unnecessary `LoadOp::Load` + fullscreen clear in `passes.rs`

1. In `crates/render/src/renderer/passes.rs:32-65`:
   - Determine `let full_clear = only.is_none() && regions.len() == 1 && regions[0].1.is_none();` (confirm `regions[0].1` is `Option<[u32; 4]>` scissor rect and `self.used` matches the target size; if `self.used != coverage.size`, keep `set_viewport` + `LoadOp::Clear(wgpu::Color::TRANSPARENT)` since clearing the whole attachment to transparent is safe and faster than loading DRAM!).
   - When `full_clear` is true:
     - Set `load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT)` on the `RenderPassColorAttachment`.
     - Skip `pass.set_pipeline(clear); pass.draw(0..3, 0..1);` inside the `regions` loop.
   - When `full_clear` is false (partial damage / masked layer update / scissor region): keep `LoadOp::Load` + `clear` pipeline as before.

**Verify**: Pixel-diff settled snapshots of `pic_programmer` and `jetson` (full draw + pan damage + edit damage) -> 0 differing pixels.

### Step 3: Batch coverage slices into a small reusable scratch array (498 MB -> ~40–80 MB VRAM) + MRT

Read `crates/render/src/renderer/frame.rs` (lines 70–end) and `composite.rs` / `composite.wgsl` completely before editing.
- Understand how `base` (pan-shift cached board texture) and `coverage` interact:
  - Does `self.coverage` need to persist across frames for pan-shift (`shift`) or partial-layer redraw (`only: Some(...)`)?
  - Inspect every reader of `self.coverage` in `crates/render/src/renderer/`.
- **Design A (if `coverage` is only read by `composite` in the same frame after drawing, or can composite incrementally into the board texture):**
  - Allocate `coverage` with at most `const COVERAGE_BATCH_SLICES: u32 = 4;` slices (4 slices = 16 layers = ~80 MB at 2880x1744, down from 25 slices = 498 MB; or `2` slices = 8 layers = ~40 MB!).
  - Partition `visible` layers into contiguous chunks respecting knockout groups (never split a knockout group across two chunks, so knockout math stays exact!).
  - For each chunk of up to `COVERAGE_BATCH_SLICES` slices:
    1. Rasterize the chunk's slices into `coverage.slices[0..chunk_slices]` (using `LoadOp::Clear(TRANSPARENT)` on full draws; where `device.limits().max_color_attachments >= 4`, bind up to 4 slice views in ONE MRT render pass if shaders/pipelines support it, or keep 1 pass per slice within the 2–4 slice batch).
    2. Composite the chunk onto the board target (`LoadOp::Clear` on chunk 0, `LoadOp::Load` with alpha-over blend on chunks 1..N).
  - **Check partial-redraw (`only`) and `base` pan-shift**: Because the composited board texture (`base`) already holds the full composited image for pan-shift blitting, partial-layer invalidation (`only: Some(...)`, e.g., toggling one layer) only needs to re-run the chunks or composite cleanly. Verify how `only` is used in `frame.rs` BEFORE coding; if `only` requires persistent per-layer coverage for fast single-layer eye toggle, measure whether recompositing takes <4 ms (recall on jetson, `v02-smooth.md` says layer toggle already rebuilt the scene on a thread; check if `only` is used for progressive split-redraw chunks!).
- **CRITICAL CHECK on progressive split-redraw**: If `frame.rs` draws slices `start..end` across multiple frames into persistent `self.coverage` (`slices: Range<u32>`), you MUST instead composite each progressive batch into an offscreen accumulation texture (1 RGBA8 texture = 20 MB instead of 25 slices = 498 MB!). Accumulation texture starts cleared on batch 0, composites batch `k` on top of batch `k-1` in front-to-back or back-to-front draw order, and presents the completed texture once all batches finish (while showing the previous completed frame during progressive build).

**Verify**:
- `~/kelvin-build/lane-cargo <lane> test -p kelvin-render` -> all pass
- Visual pixel diff on `pic_programmer` and `jetson` (including translucent layers, knockouts, highlighted nets, pan, and zoom) -> 0 differing pixels
- `footprint -p <pid>` on `jetson` (2880x1800) -> graphics footprint drops by >= 400 MB

### Step 4: Enable Metal pass-level timestamps and fix Split-View timing + area-weighted split budget

1. In `crates/app/src/canvas/compositor.rs:70-72`:
   - Request only `wgpu::Features::TIMESTAMP_QUERY` (remove `TIMESTAMP_QUERY_INSIDE_ENCODERS` from the hard requirement, or check `device.features().contains(TIMESTAMP_QUERY)`).
2. In `crates/app/src/canvas/timer.rs`:
   - Support two modes:
     - If `TIMESTAMP_QUERY_INSIDE_ENCODERS` is present (DX12/Vulkan): keep `encoder.write_timestamp`.
     - If only `TIMESTAMP_QUERY` is present (Apple Metal): expose `pub(crate) fn pass_writes(&self, begin: Option<u32>, end: Option<u32>) -> Option<wgpu::RenderPassTimestampWrites<'_>>` and attach `begin = Some(0)` on the first scene render pass, `end = Some(1)` on the last scene composite pass, and `begin = Some(1), end = Some(2)` (or `2..3` with `STAMPS = 4`) on the UI pass so Metal reports real `scene_gpu_ms` and `ui_gpu_ms`!
3. In `crates/app/src/canvas/compositor.rs:114-119`:
   - Remove the restriction that skips `renderer.measured(...)` in Split View; attribute split-view GPU time proportionally by `recorded_shares` (or measure per active canvas).
4. In `crates/render/src/renderer/mod.rs:44-53`:
   - Add a screen-space pixel-area term to `layer_units` (using each layer's `Extent::area() * px_per_world^2`, clamped to viewport area) so dense copper zone fills are priced accurately instead of 2.6x underpriced.
   - Restore discrete / Apple Silicon target `FRAME_MS = 8.33`, `PART_BUDGET_MS = 5.5` once Metal timing reports valid samples.

**Verify**:
- Run `xtask/fixtures/smooth/run.py pan zoom drag` on `jetson` (Mac M4 Pro, perf profile).
- Confirm stdout prints `canvas: scene gpu: n=...` (no longer `no samples`) and pan/drag CPU + GPU p95 stay under `8.33 ms`.
- `~/kelvin-build/lane-cargo <lane> xtask comments` -> exit 0.

## Done criteria

- [ ] `~/kelvin-build/lane-cargo <lane> test -p kelvin-render` passes
- [ ] `~/kelvin-build/lane-cargo <lane> xtask comments` exits 0
- [ ] Settled 2D PNGs on `pic_programmer` and `jetson` match baseline (0 differing pixels, including translucent copper + knockouts + highlights)
- [ ] `jetson` graphics footprint drops by >= 400 MB (from ~1,031 MB to <= 630 MB)
- [ ] Metal `canvas: scene gpu` reports valid samples (`n > 0`) on M4 Pro
- [ ] Pan & drag main-thread CPU and GPU p95 <= 8.33 ms on M4 Pro
- [ ] `plans/README.md` status row updated

## STOP conditions

Stop and report back if:
- `composite.wgsl` performs cross-layer operations (other than ordered alpha-over blending and knockout groups) that cannot be partitioned into chunks of `COVERAGE_BATCH_SLICES` — report the exact cross-layer dependency in `composite.wgsl` so the chunking boundary can be designed around it.
- Any pixel diff appears on translucent layers or highlighted nets after chunked compositing.
- `wgpu 30` on Metal rejects `RenderPassTimestampWrites` without a specific feature flag.

## Maintenance notes

- Pair this plan with Plan 005 (CPU primitive drop + `Shared<ZoneTriangulations>`) to reach the overall `<600 MB` resting RAM bar.
- Re-benchmark on Windows RTX 4070 Ti and UHD 770 after landing to confirm DX12 pan/drag drop under 8.33 ms as well.
