# Plan 008: Studio 3D single BoardAdapter, half-res SSAO with bilateral upsample, bake scratch reuse, and zero-copy 3D exports

> **Executor instructions**: Follow this plan step by step. Run every
> verification command and confirm the expected result before moving to the
> next step. If anything in the "STOP conditions" section occurs, stop and
> report — do not improvise. When done, update the status row for this plan
> in `plans/README.md` — unless a reviewer dispatched you and told you they
> maintain the index.
>
> **Drift check (run first)**:
> `git diff --stat 7a14361b8..HEAD -- crates/app/src/viewer3d/mod.rs crates/app/src/viewer3d/studio.rs crates/render/src/model3d/pbr/scene.rs crates/render/src/model3d/pbr/renderer.rs crates/render/src/model3d/pbr/bake.rs crates/render/src/export/gltf.rs crates/render/src/export/pcb3d.rs crates/engine/src/pcb/export/vrml/exporter_vrml.rs`
> If any in-scope file changed since this plan was written, compare the
> "Current state" excerpts against the live code before proceeding; on a
> mismatch, treat it as a STOP condition.

## Status

- **Priority**: P2
- **Effort**: L
- **Risk**: MED
- **Depends on**: none
- **Category**: performance
- **Planned at**: commit `7a14361b8`, 2026-12-05

## Why this matters

Studio 3D load time, close-up frame time, and 3D export latency each carry large avoidable waste:

1. **Duplicate `BoardAdapter` build (`crates/app/src/viewer3d/mod.rs:199-219`, `crates/render/src/model3d/pbr/scene.rs:111-115,176-192`)**: Opening Studio 3D spawns a parallel second `BoardAdapter::new(...)` + `init_settings(...)` (`as_made`) that re-tessellates every copper, pad, zone, drill, and outline layer just to read `as_made.layers.layer_map` for `F_MASK`, `B_MASK`, `F_SILKS`, and `B_SILKS` (`pbr/scene.rs:113-114`)! That doubles 3D load RAM and CPU work.
2. **Full-resolution SSAO (`crates/render/src/model3d/pbr/renderer.rs:474-481,747-756`)**: `targets.ao` is allocated at full framebuffer size (`size`) and `fs_ssao` runs per full-res pixel against the MSAA depth target — pushing close-up Studio 3D frames to ~10.97 ms (over the 8.33 ms / 120 Hz budget). Computing SSAO at half resolution with a depth-aware bilateral upsample cuts SSAO fragment cost by ~4× and brings close-up frames under 8.33 ms.
3. **Unnecessary per-bake GPU allocations (`crates/render/src/model3d/pbr/bake.rs:70-92,121-138`)**: `Mipper::run` allocates a brand-new `uniform_buffer` and `bind_group` on every single mip/blur step (~20+ allocations per slope bake), and `bake_slope` allocates two transient full-surface `R16Float` textures (`across`, `height`) every time layer visibility toggles.
4. **Slow byte-by-byte glTF serialization (`crates/render/src/export/gltf.rs:78-101`)**: `Buffer::floats` and `Buffer::indices` allocate temporary `Vec<u8>`s via `.iter().flatten().flat_map(|v| v.to_le_bytes()).collect()` instead of zero-copy `bytemuck::cast_slice` on little-endian targets (or direct `extend_from_slice`).
5. **Triple `Board` clone & temp-disk roundtrips in `pcb3d` export (`crates/render/src/export/pcb3d.rs:100-123,291-303`)**: `pcb3d` clones `Board` for stand-ins/fallback (`pcb3d.rs:296`), clones again in `sanitize::for_vrml(&board)` (`pcb3d.rs:303`), clones a third time in `jobs::loaded_from(input.board.clone(), ...)` (`pcb3d.rs:109`), and writes 8 SVGs + VRML to temp disk only to immediately read them back into memory for zipping.
6. **VRML 1 nm drill guard audit (`crates/engine/src/pcb/export/vrml/exporter_vrml.rs:450-510`)**: `export_vrml_via_holes` checks `if hole_radius <= 0.0` (line 459), and `export_vrml_pad_hole` computes `hole_drill = hole_drill_w.min(hole_drill_h)` (line 480) — verify degenerate tiny drills (e.g., 1 nm = 1 IU) cannot trigger `nsides`/libtess/boolean blowups or zero-area contour crashes while preserving KiCad VRML oracle parity.

## Current state

Current code excerpts:

```rust
// crates/app/src/viewer3d/mod.rs:199-220
    let mut adapter = BoardAdapter::new(board.clone(), Arc::new(connectivity), dimension_shapes, cfg);
    adapter.color_settings = colors;
    let visible = adapter.visible_layers();
    adapter.set_visible_layers(&visible);
    let footprint_box = |index: usize| footprint_bbox(&board, &board.footprints[index], true).unwrap_or_default();
    let mut status = Reporter::default();
    let as_made_input = studio::as_made_settings(&adapter).map(|settings| (settings, adapter.connectivity.clone(), adapter.color_settings.clone()));
    let (result, as_made) = std::thread::scope(|scope| {
        let as_made = as_made_input.map(|((cfg, visible), connectivity, colors)| {
            let board = board.clone();
            let footprint_box = &footprint_box;
            scope.spawn(move || {
                let mut as_made = BoardAdapter::new(board, connectivity, dimension_shapes, cfg);
                as_made.color_settings = colors;
                as_made.set_visible_layers(&visible);
                as_made.init_settings(footprint_box, &mut Reporter::default()).ok().map(|()| as_made)
            })
        });
        let result = adapter.init_settings(&footprint_box, &mut status);
        (result, as_made.and_then(|thread| thread.join().ok().flatten()))
    });
```

```rust
// crates/render/src/model3d/pbr/scene.rs:111-115
fn side_layers(adapter: &BoardAdapter, as_made: &BoardAdapter, copper: PcbLayerId, mask: PcbLayerId, silk: PcbLayerId, plated: Option<&Vec<Object2d>>, body: BakeLayer) -> [BakeLayer; 4] {
    let copper_objects = adapter.layers.layer_map.get(&copper).into_iter().flatten().chain(plated.into_iter().flatten());
    let made = |layer: PcbLayerId| as_made.layers.layer_map.get(&layer).into_iter().flatten();
    [bake_layer(copper_objects), bake_layer(made(mask)), bake_layer(made(silk)), body]
}
```

```rust
// crates/render/src/model3d/pbr/renderer.rs:475-481
        self.targets = Some(Targets {
            size,
            hdr_multisampled: make("studio hdr multisampled", SAMPLES, HDR, attachment),
            hdr: make("studio hdr", 1, HDR, attachment | binding),
            depth: make("studio depth", SAMPLES, DEPTH, attachment | binding),
            ao: make("studio ao", 1, wgpu::TextureFormat::R8Unorm, attachment | binding),
        });
```

```rust
// crates/render/src/model3d/pbr/bake.rs:70-82, 126-129
    fn run(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, encoder: &mut wgpu::CommandEncoder, source: &wgpu::TextureView, target: &wgpu::TextureView, format: wgpu::TextureFormat, entry: &'static str, uniform: BlurUniform) {
        let pipeline = self.pipeline_for(device, format, entry);
        let uniform = uniform_buffer(device, queue, "studio pass", &uniform);
        let group = bind_group(device, "studio mip", &self.layout, &[
            wgpu::BindingResource::TextureView(source),
            wgpu::BindingResource::Sampler(&self.sampler),
            uniform.as_entire_binding(),
        ]);
        ...
    }
    ...
    let across = texture(device, spec("studio height across")).create_view(&Default::default());
    let height = texture(device, spec("studio height")).create_view(&Default::default());
```

```rust
// crates/render/src/export/gltf.rs:78-101
    fn floats<const N: usize>(&mut self, values: &[[f32; N]], kind: &str, bounded: bool) -> usize {
        let bytes: Vec<u8> = values.iter().flatten().flat_map(|v| v.to_le_bytes()).collect();
        let view = self.view(&bytes, Some(ARRAY_BUFFER));
        ...
    }

    fn indices(&mut self, indices: &[u32], vertices: usize) -> usize {
        let (kind, bytes): (u32, Vec<u8>) = if vertices < usize::from(u16::MAX) {
            (UNSIGNED_SHORT, indices.iter().flat_map(|&i| (i as u16).to_le_bytes()).collect())
        } else {
            (UNSIGNED_INT, indices.iter().flat_map(|i| i.to_le_bytes()).collect())
        };
        let view = self.view(&bytes, Some(ELEMENT_ARRAY_BUFFER));
        ...
    }
```

Repo conventions to follow:
- **No comments** in Rust code (`xtask comments`).
- **Visual verification (`AGENTS.md` + `docs/design-bar.md`)**: Any change in Studio 3D shaders (`ssao`, `composite`, `bake`) MUST be verified by capturing `--snap` screenshots (close-up and overview) before and after and checking visual fidelity (no AO haloing/bleeding across silhouette edges).
- **Porting rule**: `crates/engine/src/pcb/export/vrml/` is a KiCad port (`// Port of KiCad 10.0.8 ...`). Any deviation for a crash guard MUST be recorded in `docs/deviations.md` ONLY if it fixes a real crash/hang, and MUST NOT change valid oracle outputs.

## Commands you will need

| Purpose | Command | Expected on success |
| --- | --- | --- |
| Check render + app + engine | `~/kelvin-build/lane-cargo <lane> check -p kelvin-engine -p kelvin-render -p kelvin-app` | exit 0, 0 errors |
| Comment gate | `~/kelvin-build/lane-cargo <lane> xtask comments` | exit 0, 0 violations |
| Render & export tests | `~/kelvin-build/lane-cargo <lane> test -p kelvin-render` | all pass |
| VRML oracle check | `~/kelvin-build/pc-sh <lane> 'cargo xtask oracle vrml'` | 100% match vs KiCad |
| Studio 3D snap (visual gate) | `~/kelvin-build/lane-cargo <lane> run --bin kelvin-app -- --snap <out.png> ...` | crisp render, no AO halos |

## Scope

**In scope** (the only files you should modify):
- `crates/app/src/viewer3d/mod.rs`
- `crates/app/src/viewer3d/studio.rs` (only `as_made_settings` lines 65–110)
- `crates/render/src/model3d/pbr/scene.rs`
- `crates/render/src/model3d/pbr/renderer.rs`
- `crates/render/src/model3d/pbr/bake.rs`
- `crates/render/src/model3d/pbr/*.wgsl` (SSAO + composite shaders for half-res SSAO & depth-aware bilateral upsample)
- `crates/render/src/export/gltf.rs`
- `crates/render/src/export/pcb3d.rs`
- `crates/engine/src/pcb/export/vrml/exporter_vrml.rs` (only if the drill audit uncovers a real crash/hang; if so, also `docs/deviations.md`)
- `crates/engine/src/pcb/plot/jobs.rs` (only if adding an in-memory SVG plot helper alongside existing file-based `export_svg_of`)

**Out of scope** (do NOT touch):
- `crates/app/src/viewer3d/studio.rs:269-344` capture progress/cancel UI (Plan 011)
- `crates/app/src/viewer3d/models_panel.rs` (Plan 012)
- `crates/app/src/viewer3d/stage.rs` reduced motion (Plan 012)
- `crates/render/src/scene.rs` / `crates/render/src/compositor.rs` 2D renderer (Plans 004 & 005)

## Git workflow

- Branch: `lane/p008-studio3d-exports` from `v02`
- Commit per verified step; no comments in Rust code; do not push/merge into `v02`

## Steps

### Step 1: Eliminate the parallel second `BoardAdapter` in `viewer3d/mod.rs`

1. Read `crates/app/src/viewer3d/studio.rs:65-115` and the `BoardAdapter::init_settings` implementation in `crates/engine` (grep `fn init_settings`) to see the exact difference between `adapter` and `as_made`.
2. Verify what `as_made_settings` actually changes (typically: showing `F_MASK`/`B_MASK`/`F_SILKS`/`B_SILKS` when the user turned them off in viewer flags, or disabling certain view-only overrides so Studio PBR always has the manufactured mask/silk channels).
3. Instead of spawning a full second `BoardAdapter` that duplicates copper, pads, zones, board body, holes, and inner layers:
   - Add a targeted method on `BoardAdapter` (or `create_layers` helper) that builds ONLY the missing 2D polygon lists for `[F_MASK, B_MASK, F_SILKS, B_SILKS]` (only for the subset of those 4 layers that differ between `adapter` and `as_made_settings`), returning a lightweight `HashMap<PcbLayerId, Vec<Object2d>>` (`AsMadeLayers`).
   - Update `StudioScene::new(&adapter, &scene, as_made_layers: Option<&HashMap<PcbLayerId, Vec<Object2d>>>)` in `crates/render/src/model3d/pbr/scene.rs:111-115,176-192` to read `mask`/`silk` from `as_made_layers` when present and fall back to `adapter.layers.layer_map`.
   - Remove the `std::thread::scope` second `BoardAdapter::new` in `crates/app/src/viewer3d/mod.rs:205-219`.
   - **Verify**: `~/kelvin-build/lane-cargo <lane> test -p kelvin-render` passes; Studio 3D renders identically whether mask/silk are toggled on or off in viewer flags.

### Step 2: Half-res SSAO with depth-aware bilateral upsample in `pbr/renderer.rs`

1. Read `crates/render/src/model3d/pbr/renderer.rs` around `ssao`, `composite`, `Targets`, and the WGSL shader files referenced by `pbr/renderer.rs`.
2. In `ensure_targets` (`pbr/renderer.rs:468-483`):
   - Allocate `targets.ao` at half resolution: `let ao_size = (size.0.div_ceil(2), size.1.div_ceil(2));`.
   - Optionally allocate a matching half-res linear depth texture (`R32Float` or `R16Float`, `ao_size`) OR sample the full-res depth target at `2 * pixel_coord` inside `fs_ssao` and perform a 2×2 depth-weighted bilateral upsample inside `fs_composite` (using full-res depth vs the 4 neighboring half-res AO texels).
   - **Preferred (simplest, fewest passes)**:
     - Add one small `ao_depth` (`R32Float`, `ao_size`) downsample pass (or write linear depth in `Rg16Float` alongside AO in `fs_ssao`, where `.r = ao`, `.g = linear_depth`!). Writing `Rg16Float` (`ao`, `linear_depth`) in `fs_ssao` adds **zero** extra render passes!
     - In `fs_ssao`, compute screen UV / pixel coordinates over `ao_size`, sampling full-res MSAA depth at `clamp(vec2<i32>(pos.xy) * 2, ...)` and writing `vec2<f32>(ao, center_linear_depth)`.
     - In `fs_composite`, sample the 4 neighboring `ao` texels around the current full-res pixel, weight each by `spatial_bilinear_weight * exp(-abs(sample_depth - center_depth) / depth_sigma)` (with a safe fallback sum guard `max(weight_sum, 1e-4)`), and multiply into indirect/ambient lighting.
3. Capture before/after `--snap` images of a close-up Studio 3D scene (with tall SMD components next to the board) and verify zero dark halos on silhouettes and frame time `< 8.33 ms`.
   - **Verify**: `~/kelvin-build/lane-cargo <lane> test -p kelvin-render` passes and close-up `--snap` passes visual inspection.

### Step 3: Reuse scratch textures and uniform buffers in `pbr/bake.rs`

1. Read `crates/render/src/model3d/pbr/bake.rs:1-145`.
2. On `Mipper`:
   - Add a reusable dynamic-offset uniform buffer (or small ring of pre-allocated `wgpu::Buffer` slots aligned to `min_uniform_buffer_offset_alignment`, e.g., 256 bytes × 64 slots) written via `queue.write_buffer` once before encoding the blur/mip passes instead of creating a new `uniform_buffer` per `Mipper::run` call.
   - Cache the two `HEIGHT_FORMAT` scratch textures (`across`, `height`) keyed by `size: (u32, u32)` on `Mipper` (recreating only if `surface_size` changes), and release them if `Mipper::clear_scratch()` is called or when the renderer drops.
   - **Verify**: `~/kelvin-build/lane-cargo <lane> test -p kelvin-render` passes and slope-map Studio 3D renders identically when toggling copper/mask/silk visibility.

### Step 4: Zero-copy `bytemuck::cast_slice` in `export/gltf.rs`

1. Check `crates/render/Cargo.toml` for `bytemuck` (already used by `wgpu` rendering code; confirm exact dependency).
2. In `crates/render/src/export/gltf.rs:78-101`:
   - In `Buffer::floats`, on `#[cfg(target_endian = "little")]`, pass `bytemuck::cast_slice(values)` directly to `self.view(..., Some(ARRAY_BUFFER))` without allocating a temporary `Vec<u8>`. Keep a `#[cfg(not(target_endian = "little"))]` fallback (or reserve+push into `self.bytes` directly).
   - Compute `min` and `max` in a single pass over `values` (no `N` separate passes or heap `Vec<f32>` allocations — use `[f32; N]` stack arrays).
   - In `Buffer::indices`, when `vertices >= usize::from(u16::MAX)` on little-endian, pass `bytemuck::cast_slice(indices)` directly to `self.view(..., Some(ELEMENT_ARRAY_BUFFER))`. For the `u16` path, pre-size `self.bytes` (`reserve(indices.len() * 2)`) and write directly instead of allocating an intermediate `Vec<u8>`.
   - **Verify**: Existing glTF export tests pass and produce byte-identical `.glb` output!

### Step 5: Eliminate triple `Board` clone & temp-disk SVG roundtrip in `export/pcb3d.rs`

1. Read `crates/render/src/export/pcb3d.rs` completely (lines 1–360) and `crates/render/src/export/sanitize.rs` (or wherever `sanitize::for_vrml` lives).
2. Avoid redundant `Board` clones:
   - Use `Cow<'_, Board>` in `pcb3d()` so when `options.synthesize` is false, `input.board` is borrowed with zero clone!
   - When `options.synthesize` is true, apply `sanitize::for_vrml` in-place (`sanitize::for_vrml_in_place(&mut board)`) instead of cloning the synthesized board a second time.
   - Check `plot()` (`pcb3d.rs:100-123`): inspect `crates/engine/src/pcb/plot/jobs.rs` around `export_svg_of`. If `jobs::export_svg_of` can expose an in-memory helper `export_svg_strings(&job, &board, file, project) -> Result<Vec<(PcbLayerId, String)>, ...>` (avoiding both `input.board.clone()` and writing+reading 8 temporary SVG files), add it and call it from `pcb3d::plot`. If `export_svg_of` deeply depends on `std::fs::File` paths, at minimum eliminate the unnecessary `Board` clone by borrowing `&Board` where possible.
   - **Verify**: `~/kelvin-build/lane-cargo <lane> test -p kelvin-render pcb3d` passes and produces identical `.pcb3d` archive contents.

### Step 6: Audit 1 nm drill guard in `crates/engine/src/pcb/export/vrml/`

1. Read `crates/engine/src/pcb/export/vrml/exporter_vrml.rs:450-540` and `crates/engine/src/pcb/export/vrml/vrml_layer.rs` around `add_circle` / `add_slot`.
2. Write a unit test with a synthetic board containing:
   - A via with `drill = 1` (1 nm = 1 IU), `drill = 0`, and `drill = -1`.
   - A pad with `drill.size = V2::new(1, 1)`, `V2::new(1, 0)`, and oval `V2::new(1, 1_000_000)`.
3. Run `board_vrml_text` on that synthetic board:
   - Check whether `min_seg_length`, `get_arc_to_segment_count`, `VrmlLayer::add_circle`, or `libtess` panics, divides by zero, produces NaN/Inf in VRML output, or hangs.
   - If a bug is found: add the minimal guard (e.g., skipping/clamping degenerate sub-tolerance zero-area holes that would produce `NaN`/panic) and document the crash guard in `docs/deviations.md` per `AGENTS.md` porting rules.
   - If no bug reproduces: keep the regression unit test proving 1 nm drills export cleanly with zero NaN/Inf/panic.
   - **Verify**: `~/kelvin-build/lane-cargo <lane> test -p kelvin-engine vrml` passes and `cargo xtask oracle vrml` has 0 diffs.

## Test plan

- `crates/app/src/viewer3d/` & `crates/render/src/model3d/pbr/`: verify Studio 3D scene build with `F_MASK`/`F_SILKS` disabled in viewer settings still renders manufactured mask/silk identically to before, using only one `BoardAdapter`.
- Visual `--snap` test on Studio 3D close-up & overview before/after half-res SSAO + bilateral upsample; inspect screenshots for edge preservation and report measured GPU frame time.
- `crates/render/src/export/gltf.rs`: assert byte-identical `.glb` output on a test mesh with both `< 65535` and `>= 65535` vertices.
- `crates/render/src/export/pcb3d.rs`: assert `.pcb3d` zip entries and SVG contents match before/after removing extra `Board` clones and disk roundtrips.
- `crates/engine/src/pcb/export/vrml/`: unit test for 0 nm, 1 nm, and slot-1 nm drills asserting `Ok`, finite coordinates (no `NaN`/`inf`), and fast completion.
- `~/kelvin-build/lane-cargo <lane> xtask comments` -> 0 violations.

## Done criteria

- Only one `BoardAdapter` is constructed when opening Studio 3D.
- Studio 3D SSAO runs at half resolution with depth-aware bilateral upsample and passes visual `--snap` check + `< 8.33 ms` close-up target.
- `pbr/bake.rs` reuses scratch height textures and uniform buffer slots.
- `export/gltf.rs` uses zero-copy `bytemuck::cast_slice` with byte-identical output.
- `export/pcb3d.rs` eliminates redundant `Board` clones (and SVG temp-disk roundtrip if `plot` supports in-memory output).
- 1 nm VRML drill regression test passes with 0 oracle diffs.

## STOP conditions

- If half-res SSAO produces visible dark ringing/halos on fine QFN pins or SMD leads even after bilateral depth weighting, STOP and report the close-up `--snap` comparison before shipping (consider a 1-pass separable bilateral blur or tuned depth threshold).
- If `BoardAdapter::init_settings` mutates shared fields that make extracting mask/silk-only polygons impossible without breaking KiCad 3D viewer parity, STOP and report the exact coupling.
- If `export_vrml` fix alters any `xtask oracle vrml` corpus file output, STOP — oracle parity is non-negotiable.

## Maintenance notes

- Keep `StudioScene` decoupled from `BoardAdapter` internals via the narrow `AsMadeLayers` map so future 3D layer additions do not reintroduce duplicate adapter builds.
